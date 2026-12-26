//! Every instance and shell here is invented. Nothing connects to Macus.
use super::*;
use async_channel::Sender;
use gpui_kit::{TestAppContext, VisualTestContext, base::Root};
use observation::{
    Event as Report, Health, Instance, Observation, PROTOCOL, Product, Roster, Snapshot, Update,
    Visit,
};
use std::{
    cell::RefCell,
    sync::Mutex,
    time::{Duration, Instant, SystemTime},
};

/// What reached the shell.
#[derive(Default)]
struct Seen {
    input: Mutex<Vec<u8>>,
    sizes: Mutex<Vec<ShellSize>>,
    full: Mutex<bool>,
}

struct Fake(Arc<Seen>);

impl Link for Fake {
    fn send(&self, input: Content) -> Result<(), Untaken> {
        if *self.0.full.lock().unwrap() {
            return Err(Untaken::Full);
        }
        self.0.input.lock().unwrap().extend(input.into_bytes());
        Ok(())
    }
    fn resize(&self, size: ShellSize) {
        self.0.sizes.lock().unwrap().push(size);
    }
}

type Ends = (Sender<Content>, Sender<ShellState>);

struct Page<'a> {
    seen: Arc<Seen>,
    /// The other end of the shell.
    ends: Rc<RefCell<Option<Ends>>>,
    /// What the menu was told.
    menu: Rc<RefCell<Vec<bool>>>,
    view: Entity<Workspace>,
    w: &'a mut VisualTestContext,
}

fn instance() -> Instance {
    Instance {
        project: "default".into(),
        name: "web".into(),
        kind: "container".into(),
        status: "Running".into(),
        image: None,
    }
}

fn update() -> Update {
    let mut observation = Observation::new(Product::Macus, "Test");
    let generation = observation.begin();
    let snapshot = Snapshot {
        principal: "owner".into(),
        target: "Host".into(),
        protocol: PROTOCOL,
        health: Health::Ready,
        access_history: true,
    };
    observation.apply(&generation, Report::Authenticated(snapshot));
    let mut roster = Roster::default();
    roster.complete(vec![instance()]);
    let mut visit = Visit::new(instance().key());
    visit.follow(&roster, SystemTime::UNIX_EPOCH);
    Update {
        observation,
        detail: String::new(),
        access: None,
        instances: Some(roster.snapshot()),
        opened: Some(visit.snapshot()),
    }
}

impl<'a> Page<'a> {
    /// A page whose owner has just chosen **Open shell**.
    fn new(cx: &'a mut TestAppContext) -> Self {
        // The terminal and its output have threads of their own.
        cx.executor().allow_parking();
        cx.update(|cx| {
            workspace_ui::initialize(cx);
            terminal::init(cx);
        });
        let seen = Arc::<Seen>::default();
        let ends = Rc::<RefCell<_>>::default();
        let menu = Rc::<RefCell<Vec<bool>>>::default();
        let slot = Rc::<RefCell<Option<Entity<Workspace>>>>::default();
        let (given, link, told, made) = (ends.clone(), seen.clone(), menu.clone(), slot.clone());
        let (_, w) = cx.add_window_view(move |w, cx| {
            let view = cx.new(|cx| {
                let mut view = Workspace::new(update().observation, w, cx);
                view.bind(w, cx, |_, _| {});
                view.offer_instances(|| {}, |_| {}, cx);
                view.offer_shell(
                    move |_, window, cx| {
                        let (send, output) = async_channel::bounded(4);
                        let (tell, states) = async_channel::bounded(1);
                        given.replace(Some((send, tell)));
                        let told = told.clone();
                        let sign = Sign::new(Rc::new(move |open| told.borrow_mut().push(open)));
                        let (link, size) = (Fake(link.clone()), Rc::new(Cell::new(FIRST)));
                        let joined = Joined::new(link, output, states, size, sign, window, cx);
                        Some(Box::new(joined))
                    },
                    cx,
                );
                view
            });
            made.replace(Some(view.clone()));
            Root::new(view, w, cx)
        });
        w.simulate_accessibility_activation();
        w.update(|w, _| w.activate_window());
        let view = slot.borrow().clone().unwrap();
        let page = Self {
            seen,
            ends,
            menu,
            view,
            w,
        };
        page.w.update(|w, cx| {
            page.view.update(cx, |view, cx| {
                view.rehearse_shell(Arc::new(instance()), "root", false, w, cx);
                view.receive(update(), cx);
                view.rehearse_shell(Arc::new(instance()), "root", true, w, cx);
            })
        });
        page
    }

    fn open(cx: &'a mut TestAppContext) -> Self {
        let mut page = Self::new(cx);
        page.tell(ShellState::Open { paused: false });
        page.until("Terminal, web, shell open as root");
        page
    }

    fn tell(&mut self, state: ShellState) {
        let ends = self.ends.borrow();
        ends.as_ref().unwrap().1.force_send(state).unwrap();
    }

    fn print(&mut self, output: &str) {
        let ends = self.ends.borrow();
        let output = Content::new(output);
        ends.as_ref().unwrap().0.send_blocking(output).unwrap();
    }

    fn tree(&mut self) -> String {
        self.w.run_until_parked();
        self.w.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            w.debug_a11y_tree_json().unwrap()
        })
    }

    /// Other threads need a moment.
    fn wait(&mut self, what: &str, mut done: impl FnMut(&mut Self, &str) -> bool) {
        let start = Instant::now();
        loop {
            let tree = self.tree();
            if done(self, &tree) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "{what}: {tree}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn until(&mut self, text: &str) {
        self.wait(text, |_, tree| tree.contains(text));
    }

    fn input(&self) -> Vec<u8> {
        std::mem::take(&mut self.seen.input.lock().unwrap())
    }
}

#[gpui_kit::test]
fn both_directions_and_the_size(cx: &mut TestAppContext) {
    let mut page = Page::open(cx);
    // Its own size replaces the first one.
    let size = *page.seen.sizes.lock().unwrap().last().expect("a size");
    assert!(
        size.columns > 40 && size.rows > 10 && size != FIRST,
        "{size:?}"
    );
    page.print("sample output");
    page.until("sample output");
    page.w.simulate_input("ls");
    page.w.simulate_keystrokes("enter ctrl-c");
    assert_eq!(page.input(), b"ls\r\x03");
    // The terminal answers a program that asks for the cursor.
    page.print("\r\n\x1b[6n");
    page.wait("an answer", |page, _| {
        page.seen.input.lock().unwrap().ends_with(b"R")
    });
    assert_eq!(page.input(), b"\x1b[2;1R");
    page.print("\x07");
    page.until(r#""Bell""#);
    // The window tells the program its new size once.
    let before = page.seen.sizes.lock().unwrap().len();
    page.w
        .simulate_resize(gpui_kit::size(gpui_kit::px(800.), gpui_kit::px(540.)));
    page.tree();
    let sizes = page.seen.sizes.lock().unwrap().clone();
    assert!(
        sizes.len() == before + 1 && sizes[before].rows < size.rows,
        "{sizes:?}"
    );
}

#[gpui_kit::test]
fn input_that_finds_no_room_is_named(cx: &mut TestAppContext) {
    let mut page = Page::open(cx);
    *page.seen.full.lock().unwrap() = true;
    page.w.simulate_input("x");
    page.until("was not sent");
    assert!(page.input().is_empty());
}

#[gpui_kit::test]
fn the_menu_follows_the_shell(cx: &mut TestAppContext) {
    let mut page = Page::new(cx);
    page.until("Opening a shell");
    assert!(page.menu.borrow().is_empty());
    page.tell(ShellState::Open { paused: false });
    page.until("shell open as root");
    page.tell(ShellState::Open { paused: true });
    page.until("Terminal, web, paused");
    assert_eq!(*page.menu.borrow(), [true]);
    // What was typed while it was paused goes nowhere.
    page.w.simulate_input("x");
    assert!(page.input().is_empty());
    page.print("last words");
    page.tell(ShellState::Ended(ShellEnd::Exited(Some(0))));
    page.until("Terminal, web, shell ended");
    page.until("last words");
    assert_eq!(*page.menu.borrow(), [true, false]);
}

/// The shell, its text and both threads go with the page.
#[gpui_kit::test]
fn leaving_ends_everything(cx: &mut TestAppContext) {
    let mut page = Page::open(cx);
    page.print("sample output");
    page.until("sample output");
    let (output, states) = page.ends.borrow().clone().unwrap();
    assert!(!output.is_closed() && !states.is_closed());
    page.w.simulate_keystrokes("cmd-[");
    page.wait("the end", |page, _| {
        // Only this test holds it now.
        Arc::strong_count(&page.seen) == 2 && states.is_closed()
    });
    assert_eq!(*page.menu.borrow(), [true, false]);
    // The thread of the output waits for the adapter, which ends with the link.
    let _ = output.try_send(Content::new("late"));
    page.wait("the output", |_, _| output.is_closed());
}

#[gpui_kit::test]
fn an_adapter_that_stops_is_an_end(cx: &mut TestAppContext) {
    let mut page = Page::new(cx);
    page.ends.take();
    page.until("Macus did not confirm an open shell.");
    let mut page = Page::open(cx);
    page.ends.take();
    page.until("The connection was lost.");
    assert_eq!(*page.menu.borrow(), [true, false]);
}
