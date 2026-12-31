//! Every instance and shell here is invented. The console only counts.
use super::*;
use crate::tests::{activate, observe, tree};
use gpui_kit::{TestAppContext, VisualTestContext};
use observation::{
    Action, Event, Instance, InstanceKey, Instances, Outdated, PROTOCOL, Roster, Snapshot, Update,
    Visit,
};
use std::{
    cell::{Cell, RefCell},
    time::SystemTime,
};

type Cx<'a> = &'a mut VisualTestContext;

/// What the host was asked for and what it can say.
#[derive(Default)]
struct Host {
    opened: RefCell<Vec<String>>,
    /// Consoles that are not dropped yet.
    alive: Cell<usize>,
    used: Cell<bool>,
    keys: Cell<usize>,
    /// The last state and name of the terminal.
    told: RefCell<Option<(ShellState, String)>>,
    refuses: Cell<bool>,
    left: Cell<usize>,
}

struct Fake {
    host: Rc<Host>,
    view: Entity<Plain>,
}

struct Plain(FocusHandle, Rc<Host>);

impl Render for Plain {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("fake")
            .size_full()
            .track_focus(&self.0)
            .on_key_down({
                let host = self.1.clone();
                move |_, _, _| host.keys.set(host.keys.get() + 1)
            })
            .child("private-output")
    }
}

impl Console for Fake {
    fn view(&self) -> AnyView {
        self.view.clone().into()
    }
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.view.read(cx).0.clone()
    }
    fn used(&self, _: &App) -> bool {
        self.host.used.get()
    }
    fn set_state(&self, state: ShellState, name: String, _: &mut Window, _: &mut App) {
        self.host.told.replace(Some((state, name)));
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.host.alive.set(self.host.alive.get() - 1);
    }
}

struct Fixture<'a> {
    view: Entity<Workspace>,
    host: Rc<Host>,
    roster: Roster,
    visit: Rc<RefCell<Option<Visit>>>,
    w: Cx<'a>,
}

fn web(status: &str) -> Instance {
    Instance {
        project: "default".into(),
        name: "web".into(),
        kind: "container".into(),
        status: status.into(),
        image: None,
    }
}

fn live() -> Observation {
    observe(Event::Authenticated(Snapshot {
        principal: "owner".into(),
        target: "Host A".into(),
        protocol: PROTOCOL,
        health: Health::Ready,
        access_history: true,
    }))
}

const OPEN: ShellNews = ShellNews::State(ShellState::Open { paused: false });
const PAUSED: ShellNews = ShellNews::State(ShellState::Open { paused: true });

fn ended(why: ShellEnd) -> ShellNews {
    ShellNews::State(ShellState::Ended(why))
}

impl<'a> Fixture<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        Self::with(cx, true)
    }

    fn with(cx: &'a mut TestAppContext, offered: bool) -> Self {
        cx.update(crate::initialize);
        let mut roster = Roster::default();
        roster.complete(vec![web("Running")]);
        let host = Rc::<Host>::default();
        let visit = Rc::<RefCell<Option<Visit>>>::default();
        let slot = Rc::new(RefCell::new(None));
        let (made, opener, visits) = (slot.clone(), host.clone(), visit.clone());
        let (_, w) = cx.add_window_view(move |w, cx| {
            let view = cx.new(|cx| {
                let mut view = Workspace::new(live(), w, cx);
                view.bind(w, cx, |_, _| {});
                view.offer_instances(
                    || {},
                    move |key: Option<InstanceKey>| {
                        if key.is_none() {
                            opener.left.set(opener.left.get() + 1);
                        }
                        visits.replace(key.map(Visit::new));
                    },
                    cx,
                );
                view.offer_actions(|_, _: Action| 1, |_| {}, || {}, cx);
                view.select(Page::Instances, w, cx);
                view
            });
            *made.borrow_mut() = Some(view.clone());
            crate::window_root(view, WindowLayout::Sidebar, w, cx)
        });
        w.simulate_resize(size(px(800.), px(540.)));
        w.simulate_accessibility_activation();
        w.update(|w, _| w.activate_window());
        let view = slot.borrow_mut().take().unwrap();
        let mut page = Self {
            view,
            host,
            roster,
            visit,
            w,
        };
        if offered {
            let host = page.host.clone();
            page.act(|view, _, cx| {
                view.offer_shell(
                    move |user, _, cx| {
                        host.opened.borrow_mut().push(user.name().into());
                        if host.refuses.get() {
                            return None;
                        }
                        host.alive.set(host.alive.get() + 1);
                        host.used.set(false);
                        let view =
                            cx.new(|cx| Plain(cx.focus_handle().tab_stop(true), host.clone()));
                        let host = host.clone();
                        Some(Box::new(Fake { host, view }))
                    },
                    cx,
                );
            });
        }
        page.show();
        page.act(|view, w, cx| {
            view.projects
                .update(cx, |view, cx| view.open_instance(0, w, cx))
        });
        page.show();
        page
    }

    /// With the Terminal tab chosen.
    fn terminal(cx: &'a mut TestAppContext) -> Self {
        let mut page = Self::new(cx);
        page.click("tab-Terminal");
        page
    }

    /// With an open shell.
    fn open(cx: &'a mut TestAppContext) -> Self {
        let mut page = Self::terminal(cx);
        page.click("open-shell");
        page.tell(OPEN);
        page
    }

    fn act(&mut self, act: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
        let view = self.view.clone();
        self.w
            .update(|w, cx| view.update(cx, |view, cx| act(view, w, cx)));
        self.w.run_until_parked();
    }

    /// Send the list and the reading.
    fn show(&mut self) -> String {
        let mut visit = self.visit.borrow_mut();
        if let Some(visit) = visit.as_mut() {
            visit.follow(&self.roster, SystemTime::UNIX_EPOCH);
        }
        let update = Update {
            observation: self
                .view
                .read_with(self.w, |view, _| view.observation.clone()),
            detail: String::new(),
            restricted: false,
            access: None,
            instances: Some(self.roster.snapshot()),
            opened: visit.as_ref().map(Visit::snapshot),
        };
        drop(visit);
        self.act(|view, _, cx| view.receive(update, cx));
        tree(self.w)
    }

    /// Macus no longer trusts the app with workloads.
    fn distrust(&mut self) -> String {
        let update = Update {
            observation: live(),
            detail: String::new(),
            restricted: false,
            access: None,
            instances: Some(Instances {
                state: InstanceState::Removed,
                rows: Default::default(),
                more: false,
                making: None,
            }),
            opened: None,
        };
        self.act(|view, _, cx| view.receive(update, cx));
        self.settle()
    }

    fn status(&mut self, status: &str) -> String {
        self.roster.upsert(vec![web(status)]);
        self.show()
    }

    fn tell(&mut self, news: ShellNews) -> String {
        self.act(|view, w, cx| view.receive_shell(news, w, cx));
        self.settle()
    }

    /// Close animations are short, and time stands still in tests.
    fn settle(&mut self) -> String {
        tree(self.w);
        self.w.executor().advance_clock(Duration::from_millis(400));
        self.w.run_until_parked();
        tree(self.w)
    }

    fn click(&mut self, id: &'static str) -> String {
        let bounds = self.w.debug_bounds(id).unwrap_or_else(|| panic!("{id}"));
        self.w.simulate_click(bounds.center(), Default::default());
        self.settle()
    }

    fn key(&mut self, key: &str) -> String {
        activate(self.w, key);
        self.settle()
    }

    fn name(&mut self, name: &str) -> String {
        let name = name.to_owned();
        self.act(|view, w, cx| {
            let user = view
                .projects
                .read(cx)
                .instances
                .opened
                .as_ref()
                .unwrap()
                .shell
                .user
                .clone();
            w.focus(&user.focus_handle(cx), cx);
        });
        self.w.simulate_keystrokes("secondary-a backspace");
        self.w.simulate_input(&name);
        self.settle()
    }

    fn focused(&mut self, pick: impl FnOnce(&Shell, &App) -> FocusHandle) -> bool {
        let view = self.view.clone();
        self.w.update(|w, cx| {
            let opened = view.read(cx).projects.read(cx).instances.opened.as_ref();
            pick(&opened.unwrap().shell, cx).is_focused(w)
        })
    }

    fn terminal_focused(&mut self) -> bool {
        self.focused(|shell, cx| shell.console.as_ref().unwrap().focus_handle(cx))
    }

    /// The instance that is open.
    fn title(&mut self) -> Option<String> {
        self.view.read_with(self.w, |view, cx| {
            let opened = view.projects.read(cx).instances.opened.as_ref();
            opened.map(|open| open.key().1.clone())
        })
    }

    fn page(&mut self) -> (Page, bool) {
        self.view.read_with(self.w, |view, cx| {
            (view.page, view.projects.read(cx).instances.opened.is_some())
        })
    }
}

fn nodes(tree: &str) -> Vec<serde_json::Value> {
    let dump: serde_json::Value = serde_json::from_str(tree).unwrap();
    let nodes = dump["nodes"].as_object().unwrap();
    nodes.values().map(|node| node["aria"].clone()).collect()
}

fn labels(tree: &str, role: &str) -> Vec<String> {
    let nodes = nodes(tree).into_iter().filter(|node| node["role"] == role);
    let mut found: Vec<_> = nodes
        .map(|node| node["label"].as_str().unwrap_or_default().to_owned())
        .collect();
    found.sort();
    found
}

fn said(tree: &str) -> String {
    let mut live = labels(tree, "Status");
    live.retain(|text| !text.is_empty());
    live.join(" | ")
}

fn dialog(tree: &str) -> Option<(String, String)> {
    let nodes = nodes(tree);
    let node = nodes.iter().find(|node| node["role"] == "AlertDialog")?;
    let part = |name: &str| node[name].as_str().unwrap_or_default().to_owned();
    Some((part("label"), part("description")))
}

fn button(tree: &str, label: &str) -> Option<serde_json::Value> {
    let ours = |node: &serde_json::Value| node["role"] == "Button" && node["label"] == label;
    nodes(tree).into_iter().find(ours)
}

fn state(tree: &str) -> Vec<String> {
    let mut all = labels(tree, "Heading");
    all.retain(|text| {
        ["shell", "Shell", "paused"]
            .iter()
            .any(|word| text.contains(word))
    });
    all
}

fn tabs(tree: &str) -> Vec<(String, bool)> {
    let nodes = nodes(tree).into_iter().filter(|node| node["role"] == "Tab");
    let mut found: Vec<_> = nodes
        .map(|node| {
            let label = node["label"].as_str().unwrap().to_owned();
            (label, node["selected"] == true)
        })
        .collect();
    found.sort();
    found
}

fn on(terminal: bool) -> Vec<(String, bool)> {
    vec![("Details".into(), !terminal), ("Terminal".into(), terminal)]
}

// Tabs

#[gpui_kit::test]
fn the_page_opens_on_its_details_every_time(cx: &mut TestAppContext) {
    let mut page = Fixture::new(cx);
    let tree = page.settle();
    assert_eq!(tabs(&tree), on(false));
    assert_eq!(labels(&tree, "TabList"), ["Instance"]);
    assert!(page.w.debug_bounds("instance-summary").is_some());
    assert!(!tree.contains("Nothing here changes the instance"));

    let tree = page.click("tab-Terminal");
    assert_eq!(tabs(&tree), on(true));
    assert!(page.w.debug_bounds("instance-summary").is_none());
    assert!(button(&tree, "Open shell").is_some());

    // The choice is not kept, and neither is the user.
    page.name("sample");
    page.click("back");
    page.show();
    page.act(|view, w, cx| {
        view.projects
            .update(cx, |view, cx| view.open_instance(0, w, cx))
    });
    let tree = page.show();
    assert_eq!(tabs(&tree), on(false));
    page.click("tab-Terminal");
    let tree = page.click("open-shell");
    assert_eq!(state(&tree), ["Opening a shell as root"]);
    assert_eq!(*page.host.opened.borrow(), ["root"]);
}

#[gpui_kit::test]
fn tabs_follow_the_keyboard_and_assistive_technology(cx: &mut TestAppContext) {
    let mut page = Fixture::new(cx);
    page.act(|view, w, cx| {
        let back = view
            .projects
            .read(cx)
            .instances
            .opened
            .as_ref()
            .unwrap()
            .back()
            .clone();
        w.focus(&back, cx);
    });
    page.key("tab");
    assert!(
        page.focused(|shell, _| shell.tabs.clone()) || {
            let view = page.view.clone();
            page.w.update(|w, cx| {
                let opened = view
                    .read(cx)
                    .projects
                    .read(cx)
                    .instances
                    .opened
                    .as_ref()
                    .unwrap();
                opened.shell.tabs.contains_focused(w, cx)
            })
        }
    );
    // Moving does not choose.
    assert_eq!(tabs(&page.key("right")), on(false));
    assert_eq!(tabs(&page.key("enter")), on(true));
    assert_eq!(tabs(&page.key("left")), on(true));
    assert_eq!(tabs(&page.key("space")), on(false));
    // The next control after the tabs is an action.
    page.key("tab");
    let view = page.view.clone();
    let on_action = page.w.update(|w, cx| {
        let handles = view.read(cx).projects.read(cx).action_handles(false);
        handles[0].is_focused(w)
    });
    assert!(on_action);

    let bounds = page.w.debug_bounds("tab-Terminal").unwrap();
    let tree = page.settle();
    let tab = nodes(&tree);
    let tab = tab
        .iter()
        .find(|node| node["role"] == "Tab" && node["label"] == "Terminal")
        .unwrap();
    assert!(tab["on_action"].to_string().contains("Click"), "{tab}");
    assert!(bounds.size.height >= px(24.));
}

#[gpui_kit::test]
fn a_shell_and_the_reading_continue_across_tabs(cx: &mut TestAppContext) {
    let mut page = Fixture::open(cx);
    page.host.used.set(true);
    let tree = page.click("tab-Details");
    assert_eq!(dialog(&tree), None);
    assert_eq!(page.host.alive.get(), 1);
    assert_eq!(page.host.left.get(), 0);
    assert!(!tree.contains("private-output"));
    page.click("tab-Terminal");
    assert_eq!(page.host.alive.get(), 1);
    assert!(page.w.debug_bounds("shell-terminal").is_some());
    assert_eq!(page.host.opened.borrow().len(), 1);
}

#[gpui_kit::test]
fn without_a_shell_from_the_host_there_are_no_tabs(cx: &mut TestAppContext) {
    let mut page = Fixture::with(cx, false);
    let tree = page.settle();
    assert_eq!(tabs(&tree), []);
    assert!(!tree.contains("Terminal"));
    assert!(page.w.debug_bounds("instance-summary").is_some());
}

/// Every control of the bar at every size, with the longest texts and names.
#[gpui_kit::test]
fn the_title_bar_has_room_for_everything(cx: &mut TestAppContext) {
    let mut page = Fixture::new(cx);
    let long = "w".repeat(63);
    for (name, current) in [("web", true), (&long, true), (&long, false)] {
        page.click("back");
        let named = Instance {
            name: name.into(),
            ..web("Running")
        };
        page.roster.complete(vec![named]);
        page.show();
        page.act(|view, w, cx| {
            view.projects
                .update(cx, |view, cx| view.open_instance(0, w, cx))
        });
        page.show();
        page.click("tab-Terminal");
        page.click("open-shell");
        page.tell(OPEN);
        if !current {
            page.roster.outdated(Outdated::Interrupted);
            page.show();
        }
        for (width, height) in [(1280., 820.), (960., 640.), (800., 540.)] {
            page.w.simulate_resize(size(px(width), px(height)));
            let tree = page.settle();
            let mut find = |id| page.w.debug_bounds(id);
            let row = [
                "back",
                "page-title",
                "instance-state",
                "tab-Details",
                "tab-Terminal",
                "action-restart",
                "action-stop",
                "find",
            ];
            let row: Vec<_> = row.into_iter().filter_map(&mut find).collect();
            // A small window has the state below the name.
            let narrow = width < 900.;
            assert_eq!(row.len(), 8 - usize::from(narrow), "{width}");
            let state = ["Running", "Running, last known"][usize::from(!current)];
            match narrow {
                true => {
                    let below = format!("{state} · default");
                    assert!(labels(&tree, "Label").contains(&below), "{below}");
                }
                false => {
                    let whole = format!("Status: {state}");
                    assert!(labels(&tree, "Group").contains(&whole), "{whole}");
                }
            }
            for pair in row.windows(2) {
                assert!(pair[0].right() <= pair[1].left(), "{width} {pair:?}");
            }
            assert!(row.last().unwrap().right() <= px(width));
            // The name gets shorter and is read whole.
            assert!(labels(&tree, "Heading").contains(&name.to_owned()));
            assert!(row[1].size.width >= px(60.), "{width} {:?}", row[1]);
            let bar = page.w.debug_bounds("title-bar").unwrap();
            for control in &row {
                assert!(control.top() >= bar.top() && control.bottom() <= bar.bottom());
            }
            // One panel holds the rest of the page.
            let panel = page.w.debug_bounds("shell-panel").unwrap();
            assert_eq!(panel.right(), px(width - EDGE));
            assert_eq!(panel.bottom(), px(height - EDGE));
            assert!(bar.bottom() <= panel.top());
            let state = page.w.debug_bounds("shell-state").unwrap();
            let terminal = page.w.debug_bounds("shell-terminal").unwrap();
            assert!(state.bottom() <= terminal.top());
            assert!(terminal.bottom() <= panel.bottom());
            assert!(terminal.size.height >= px(300.), "{terminal:?}");
        }
    }
}

// States

#[gpui_kit::test]
fn a_shell_opens_once_for_the_chosen_user(cx: &mut TestAppContext) {
    let mut page = Fixture::terminal(cx);
    assert_eq!(
        said(&page.settle()),
        format!("No shell open. {NOTE}"),
        "before the first shell"
    );
    page.name("sample-user");
    let bounds = page.w.debug_bounds("open-shell").unwrap().center();
    // Without a frame in between, as with a fast double click.
    page.w.simulate_click(bounds, Default::default());
    page.w.simulate_click(bounds, Default::default());
    let tree = page.settle();
    assert_eq!(*page.host.opened.borrow(), ["sample-user"]);
    assert_eq!(state(&tree), ["Opening a shell as sample-user"]);
    assert_eq!(said(&tree), "Opening a shell as sample-user.");
    assert_eq!(button(&tree, "Open shell"), None);
    // Nothing takes keys yet, and focus is not lost.
    assert!(page.w.debug_bounds("shell-terminal").is_none());
    assert!(page.focused(|shell, _| shell.panel.clone()));

    let tree = page.tell(OPEN);
    assert_eq!(state(&tree), ["Shell open as sample-user"]);
    assert!(page.terminal_focused());
    let told = page.host.told.borrow().clone().unwrap();
    assert_eq!(told.0, ShellState::Open { paused: false });
    assert_eq!(told.1, "Terminal, web, shell open as sample-user");
}

#[gpui_kit::test]
fn focus_is_not_taken_from_where_the_owner_went(cx: &mut TestAppContext) {
    let mut page = Fixture::terminal(cx);
    page.click("open-shell");
    page.click("tab-Details");
    let tree = page.tell(OPEN);
    assert!(!page.terminal_focused());
    // The other tab says it as well, and then goes on with its own.
    assert_eq!(said(&tree), "Shell open as root.");
    let tree = page.tell(ended(ShellEnd::Exited(Some(0))));
    assert_eq!(said(&tree), "Shell ended.");
    let tree = page.status("Stopped");
    assert!(said(&tree).starts_with("The instance is not running."));
}

#[gpui_kit::test]
fn names_are_checked_before_anything_is_sent(cx: &mut TestAppContext) {
    let mut page = Fixture::terminal(cx);
    for name in ["", "a b", "-root", ".x", "root;id", "é", &"a".repeat(33)] {
        let tree = page.name(name);
        assert!(
            labels(&tree, "Group").contains(&INVALID.to_owned()),
            "{name}"
        );
        assert_eq!(said(&tree), INVALID);
        page.click("open-shell");
        assert!(page.host.opened.borrow().is_empty(), "{name}");
    }
    let tree = page.name("web-1.a_b");
    assert!(!tree.contains(INVALID));
    assert_eq!(said(&tree), "", "the state is not news");
    page.click("open-shell");
    assert_eq!(*page.host.opened.borrow(), ["web-1.a_b"]);
}

#[gpui_kit::test]
fn an_instance_that_cannot_have_a_shell_says_why(cx: &mut TestAppContext) {
    let mut page = Fixture::terminal(cx);
    for (status, why) in [
        (
            "Stopped",
            "The instance is not running. Its status is Stopped.",
        ),
        ("Frozen", "The instance is paused."),
    ] {
        let tree = page.status(status);
        assert_eq!(state(&tree), ["No shell can open now"]);
        assert_eq!(said(&tree), format!("No shell can open now. {why}"));
        page.click("open-shell");
    }
    page.status("Running");
    page.roster.outdated(Outdated::Interrupted);
    let tree = page.show();
    let why = "The list of instances is not current.";
    assert_eq!(said(&tree), format!("No shell can open now. {why}"));
    page.click("open-shell");
    page.roster.complete(vec![]);
    let tree = page.show();
    let why = "The instance no longer exists.";
    assert_eq!(said(&tree), format!("No shell can open now. {why}"));
    page.click("open-shell");
    assert!(page.host.opened.borrow().is_empty());
}

#[gpui_kit::test]
fn every_end_has_its_words(cx: &mut TestAppContext) {
    use ShellEnd::*;
    let mut page = Fixture::terminal(cx);
    let cut = |why: &str| format!("{why} {PROBABLY}");
    for (why, title, body) in [
        (Exited(None), "Shell ended", String::new()),
        (Exited(Some(0)), "Shell ended", String::new()),
        (
            Exited(Some(129)),
            "Shell ended",
            "Its exit status was 129.".into(),
        ),
        (Stopped, "Shell ended", "The instance stopped.".into()),
        (Gone, "Shell ended", "The instance no longer exists.".into()),
        (
            TimeLimit,
            "Shell ended",
            cut("Macus reached its time limit for a connection."),
        ),
        (Closed, "Shell ended", cut("Macus ended the connection.")),
        (Lost, "Shell ended", cut("The connection was lost.")),
        (
            Busy,
            "The shell did not open",
            "Macus is busy with other connections. Try again later.".into(),
        ),
        (
            NotOpened,
            "The shell did not open",
            "Macus did not confirm an open shell. The app did not ask again.".into(),
        ),
        (
            NoSh,
            "The shell did not open",
            "This image has no sh, which a shell needs.".into(),
        ),
        (
            NoSu,
            "The shell did not open",
            "This image has no su, so only root can open a shell.".into(),
        ),
        (
            AgentSilent,
            "The shell did not open",
            "The virtual machine’s agent does not answer. It may still be starting, or it has no Incus agent.".into(),
        ),
        (
            Unavailable(NoShell::NotRunning),
            "The shell did not open",
            "The instance is not running.".into(),
        ),
    ] {
        let ran = title == "Shell ended";
        let count = page.host.opened.borrow().len();
        page.click("open-shell");
        assert_eq!(page.host.opened.borrow().len(), count + 1, "{why:?}");
        page.tell(OPEN);
        assert!(page.terminal_focused());
        let tree = page.tell(ended(why));
        assert_eq!(state(&tree), [title], "{why:?}");
        assert_eq!(said(&tree), format!("{title}. {body}").trim(), "{why:?}");
        // Only a shell that ran has something to read.
        assert_eq!(page.w.debug_bounds("shell-terminal").is_some(), ran);
        assert_eq!(page.host.alive.get(), usize::from(ran), "{why:?}");
        if ran {
            assert!(page.terminal_focused(), "{why:?}");
            let told = page.host.told.borrow().clone().unwrap();
            assert_eq!(told.1, "Terminal, web, shell ended");
        } else {
            assert!(page.focused(|shell, _| shell.open.clone()), "{why:?}");
        }
        assert!(button(&tree, "Open shell").is_some());
    }
}

#[gpui_kit::test]
fn an_ended_shell_also_says_why_no_other_can_open(cx: &mut TestAppContext) {
    let mut page = Fixture::open(cx);
    page.tell(ended(ShellEnd::Exited(Some(1))));
    let tree = page.status("Stopped");
    let why = "Its exit status was 1. No shell can open now. The instance is not running. Its status is Stopped.";
    assert!(labels(&tree, "Group").contains(&why.to_owned()));
    // That is no new state of the shell.
    assert_eq!(said(&tree), "Shell ended. Its exit status was 1.");
    page.click("open-shell");
    assert_eq!(page.host.opened.borrow().len(), 1);
    // Nothing opens by itself when it runs again.
    page.status("Running");
    assert_eq!(page.host.opened.borrow().len(), 1);
    page.click("open-shell");
    assert_eq!(page.host.opened.borrow().len(), 2);
    assert_eq!(page.host.alive.get(), 1);
}

#[gpui_kit::test]
fn a_host_without_a_shell_is_an_answer(cx: &mut TestAppContext) {
    let mut page = Fixture::terminal(cx);
    page.host.refuses.set(true);
    let tree = page.click("open-shell");
    assert_eq!(state(&tree), ["The shell did not open"]);
    assert!(page.focused(|shell, _| shell.open.clone()));
}

#[gpui_kit::test]
fn a_pause_and_the_bell_are_said_once(cx: &mut TestAppContext) {
    let mut page = Fixture::open(cx);
    let tree = page.tell(PAUSED);
    assert_eq!(state(&tree), ["The instance is paused"]);
    let told = page.host.told.borrow().clone().unwrap();
    assert_eq!(
        told,
        (
            ShellState::Open { paused: true },
            "Terminal, web, paused".into()
        )
    );
    let tree = page.tell(OPEN);
    assert_eq!(said(&tree), "Shell open as root.");

    let tree = page.tell(ShellNews::Bell);
    assert_eq!(said(&tree), "Bell");
    // The text stays, so the next one is not announced.
    page.w.executor().advance_clock(Duration::from_secs(2));
    assert_eq!(said(&page.tell(ShellNews::Bell)), "Bell");

    let tree = page.tell(ShellNews::Refused);
    assert_eq!(said(&tree), REFUSED);
    assert!(labels(&tree, "Group").contains(&REFUSED.to_owned()));
    page.w.executor().advance_clock(Duration::from_secs(6));
    let tree = page.settle();
    assert!(!labels(&tree, "Group").contains(&REFUSED.to_owned()));
    let tree = page.tell(ended(ShellEnd::Lost));
    assert!(said(&tree).starts_with("Shell ended."));
}

// Leaving

const QUESTION: (&str, &str) = ("End the shell in web?", "Programs running in it will end.");

fn asked(tree: &str) -> bool {
    match dialog(tree) {
        None => false,
        Some((title, body)) => {
            assert_eq!((title.as_str(), body.as_str()), QUESTION);
            true
        }
    }
}

#[gpui_kit::test]
fn a_review_takes_keys_from_a_used_terminal_and_yields_to_quit(cx: &mut TestAppContext) {
    use crate::workspace::overlay::tests::{install, open};
    let mut page = Fixture::open(cx);
    page.host.used.set(true);
    let answers = Rc::new(Cell::new(0));
    page.act(|v, _, cx| install(v, cx, answers.clone()));
    assert!(said(&page.settle()).contains("1 waiting request"));
    assert!(page.terminal_focused());
    page.key("x");
    assert_eq!(page.host.keys.get(), 1);
    for quit in [false, true] {
        page.act(|v, w, cx| assert!(open(v, "first", answers.clone(), w, cx)));
        assert_eq!(focused(&mut page), "Deny");
        for key in ["x", "tab", "shift-tab", "down", "home"] {
            page.key(key);
            assert!(!page.terminal_focused());
        }
        assert_eq!(page.host.keys.get(), 1);
        if quit {
            assert!(!may_quit(&mut page));
            assert!(asked(&page.settle()));
            page.act(|v, w, cx| assert!(!open(v, "first", answers.clone(), w, cx)));
            page.click("shell-keep");
        } else {
            page.key("escape");
        }
        assert!(page.w.debug_bounds("request-card").is_none());
        assert!(page.terminal_focused());
        assert_eq!(page.host.alive.get(), 1);
        assert_eq!(answers.get(), 0);
    }
    page.key("x");
    assert_eq!(page.host.keys.get(), 2);
}

#[gpui_kit::test]
fn keeping_a_used_shell_returns_to_the_answer_without_a_second_focus_trap(cx: &mut TestAppContext) {
    use crate::{request::Outcome, workspace::overlay::tests::start_answer};
    let mut page = Fixture::open(cx);
    page.host.used.set(true);
    for answer in [Some(Outcome::Unknown), None] {
        let sent = Rc::new(Cell::new(0));
        page.act(|v, w, cx| start_answer(v, w, cx, sent.clone(), answer.clone()));
        page.settle();
        page.click("request-approve");
        assert!(!may_quit(&mut page));
        assert!(asked(&page.settle()));
        assert!(page.w.debug_bounds("request-card").is_none());
        page.w.executor().advance_clock(Duration::from_secs(2));
        assert!(asked(&page.settle()));
        assert_eq!(focused(&mut page), "Keep shell");
        page.key("tab");
        assert_eq!(focused(&mut page), "End shell");
        page.key("shift-tab");
        page.key("enter");
        assert!(page.w.debug_bounds("request-card").is_some());
        assert_eq!(
            focused(&mut page),
            if answer.is_some() { "Close" } else { "Cancel" }
        );
        assert!(!may_quit(&mut page));
        page.settle();
        page.click("shell-keep");
        assert!(page.w.debug_bounds("request-card").is_some());
        page.key("escape");
        assert!(page.terminal_focused());
        assert_eq!(sent.get(), 1);
    }
}

#[gpui_kit::test]
fn a_quit_question_cannot_restore_a_dismissed_answer(cx: &mut TestAppContext) {
    use crate::{request::Outcome, workspace::overlay::tests::start_answer};
    use gpui_kit::WindowVisibility;
    for event in ["hide", "denied", "unsent", "quit"] {
        let mut page = Fixture::open(cx);
        page.host.used.set(true);
        let sent = Rc::new(Cell::new(0));
        let outcome = if event == "unsent" {
            Outcome::NotSent
        } else {
            Outcome::Unknown
        };
        page.act(|v, w, cx| start_answer(v, w, cx, sent.clone(), Some(outcome)));
        page.settle();
        page.click("request-approve");
        assert!(!may_quit(&mut page));
        assert!(asked(&page.settle()));
        match event {
            "hide" => {
                page.w.simulate_visibility_change(WindowVisibility::Hidden);
                page.w.simulate_visibility_change(WindowVisibility::Visible);
            }
            "denied" => page.act(|v, _, cx| v.replace(observe(Event::Denied), cx)),
            _ => {}
        }
        page.w.executor().advance_clock(Duration::from_secs(2));
        page.settle();
        if event == "quit" {
            page.click("shell-end");
            assert_eq!(page.host.alive.get(), 0);
        } else if page.w.debug_bounds("shell-keep").is_some() {
            page.click("shell-keep");
        }
        assert!(page.w.debug_bounds("request-card").is_none(), "{event}");
        page.act(|v, _, _| assert!(!v.has_card(), "{event}"));
        assert_eq!(sent.get(), 1);
    }
}

/// The card of the +, over a terminal that the owner used, with an address.
fn over_a_used_shell<'a>(
    cx: &'a mut TestAppContext,
) -> (Fixture<'a>, crate::workspace::overlay::tests::Played) {
    let macus = crate::workspace::overlay::tests::Played::default();
    let mut page = Fixture::open(cx);
    page.host.used.set(true);
    page.act(|v, w, cx| macus.offer_with_an_agent(v, w, cx));
    page.settle();
    assert!(page.terminal_focused());
    page.act(|v, w, cx| assert!(v.rehearse_project_card(None, w, cx)));
    page.settle();
    (page, macus)
}

/// Say yes to an address.
fn send_address(page: &mut Fixture) {
    page.key("shift-tab");
    page.key("shift-tab");
    page.w.simulate_input("acme/billing");
    page.settle();
    page.click("project-card-main");
}

#[gpui_kit::test]
fn a_project_card_takes_keys_from_a_used_terminal_and_yields_to_quit(cx: &mut TestAppContext) {
    let (mut page, macus) = over_a_used_shell(cx);
    let card = |page: &mut Fixture| page.w.debug_bounds("project-card").is_some();
    for key in [
        "x",
        "tab",
        "x",
        "shift-tab",
        "shift-tab",
        "x",
        "down",
        "home",
    ] {
        page.key(key);
        assert!(!page.terminal_focused(), "{key}");
    }
    assert_eq!(page.host.keys.get(), 0);
    page.key("escape");
    assert!(!card(&mut page) && page.terminal_focused());
    page.key("x");
    assert_eq!(page.host.keys.get(), 1);
    // The question about the shell takes the place of a card without an answer.
    page.act(|v, w, cx| assert!(v.rehearse_project_card(None, w, cx)));
    page.settle();
    assert!(!may_quit(&mut page));
    assert!(asked(&page.settle()) && !card(&mut page));
    page.act(|v, w, cx| assert!(!v.rehearse_project_card(None, w, cx)));
    page.click("shell-keep");
    assert!(!card(&mut page) && page.terminal_focused());
    assert_eq!(page.host.alive.get(), 1);
    assert!(macus.sent.borrow().is_empty());
}

#[gpui_kit::test]
fn what_was_sent_waits_below_the_question_to_quit(cx: &mut TestAppContext) {
    use crate::project_card::{Key, Outcome};
    let opened = || {
        Outcome::Opened(Key {
            id: "sample".into(),
            name: "billing".into(),
        })
    };
    // The answer below the question, and whether the card comes back.
    for (answer, back) in [
        (None, true),
        (Some(Outcome::Unknown), true),
        (Some(Outcome::Refused), false),
        (Some(Outcome::NotSent), false),
        (Some(opened()), false),
    ] {
        let (mut page, macus) = over_a_used_shell(cx);
        send_address(&mut page);
        assert_eq!(macus.sent.borrow().len(), 1);
        assert!(!may_quit(&mut page));
        assert!(asked(&page.settle()));
        assert!(page.w.debug_bounds("project-card").is_none());
        let before = page.w.update(|w, cx| w.focused(cx));
        macus.answer.replace(answer);
        page.w.executor().advance_clock(Duration::from_secs(2));
        assert!(asked(&page.settle()));
        assert_eq!(focused(&mut page), "Keep shell");
        // Not even for a moment does the card take the focus.
        assert!(before.is_some() && before == page.w.update(|w, cx| w.focused(cx)));
        page.act(|v, _, _| assert_eq!(v.has_card(), back));
        // End shell still quits, and does not open a project.
        page.act(|v, _, cx| {
            let question = v.projects.read(cx).shells.question.as_ref();
            assert!(question.is_some_and(|question| question.to == Leave::Quit));
        });
        page.click("shell-keep");
        assert_eq!(page.w.debug_bounds("project-card").is_some(), back);
        if back {
            assert!(!page.terminal_focused());
            page.key("escape");
        }
        // The page did not change below the question.
        assert!(page.terminal_focused());
        assert_eq!(page.host.alive.get(), 1);
        assert_eq!(macus.sent.borrow().len(), 1);
    }
}

#[gpui_kit::test]
fn a_confirmed_quit_drops_the_card_and_an_opened_project_asks_first(cx: &mut TestAppContext) {
    use crate::project_card::{Key, Outcome};
    let (mut page, macus) = over_a_used_shell(cx);
    send_address(&mut page);
    // Another page can only show once the owner ends the shell.
    macus.answer.replace(Some(Outcome::Opened(Key {
        id: "sample".into(),
        name: "billing".into(),
    })));
    page.w.executor().advance_clock(Duration::from_secs(1));
    assert!(asked(&page.settle()));
    page.click("shell-keep");
    assert!(page.terminal_focused());

    page.act(|v, w, cx| assert!(v.rehearse_project_card(None, w, cx)));
    page.settle();
    send_address(&mut page);
    assert!(!may_quit(&mut page));
    page.settle();
    page.click("shell-end");
    page.act(|v, _, _| assert!(!v.has_card()));
    assert_eq!(page.host.alive.get(), 0);
    assert_eq!(macus.sent.borrow().len(), 2);
}

/// Each way out of the page.
type Way = (&'static str, fn(&mut Fixture), (Page, bool));

fn ways() -> [Way; 9] {
    fn outside(page: &mut Fixture, key: &str) {
        page.act(|view, w, cx| {
            let back = view
                .projects
                .read(cx)
                .instances
                .opened
                .as_ref()
                .unwrap()
                .back()
                .clone();
            w.focus(&back, cx);
        });
        page.key(key);
    }
    let list = (Page::Instances, false);
    [
        (
            "back",
            |page| {
                page.click("back");
            },
            list,
        ),
        ("escape", |page| outside(page, "escape"), list),
        ("command", |page| outside(page, "cmd-["), list),
        (
            "page",
            |page| {
                page.click("go-now");
            },
            (Page::Now, false),
        ),
        (
            "history",
            |page| {
                page.click("go-history");
            },
            (Page::History, false),
        ),
        (
            "map",
            |page| {
                page.click("go-map");
            },
            (Page::Map, false),
        ),
        (
            "its project",
            |page| {
                page.click("project-default");
            },
            list,
        ),
        (
            "another project",
            |page| {
                page.click("project-other");
            },
            list,
        ),
        // As the map and Now do it.
        (
            "another instance",
            |page| page.act(|view, w, cx| view.go(crate::place::Place::Instance(db()), w, cx)),
            (Page::Instances, true),
        ),
    ]
}

/// In another project than the one with the shell.
fn db() -> Arc<Instance> {
    let mut db = web("Running");
    (db.project, db.name) = ("other".into(), "db".into());
    db.into()
}

/// Back to the instance with the shell, from wherever a way led.
fn return_to_terminal(page: &mut Fixture) {
    page.act(|view, w, cx| view.go(crate::place::Place::Project("default".into()), w, cx));
    page.show();
    page.act(|view, w, cx| {
        view.projects
            .update(cx, |view, cx| view.open_instance(0, w, cx))
    });
    page.show();
    page.click("tab-Terminal");
}

#[gpui_kit::test]
fn an_unused_shell_ends_without_a_question(cx: &mut TestAppContext) {
    let mut page = Fixture::terminal(cx);
    page.roster.upsert(vec![Arc::unwrap_or_clone(db())]);
    page.show();
    for (name, leave, to) in ways() {
        page.click("open-shell");
        page.tell(OPEN);
        leave(&mut page);
        let tree = page.settle();
        assert!(!asked(&tree), "{name}");
        assert_eq!(page.page(), to, "{name}");
        assert_eq!(page.title().is_some(), to.1, "{name}");
        assert_ne!(page.title().as_deref(), Some("web"), "{name}");
        assert_eq!(page.host.alive.get(), 0, "{name}");
        return_to_terminal(&mut page);
    }
}

#[gpui_kit::test]
fn a_used_shell_ends_only_when_the_owner_says_so(cx: &mut TestAppContext) {
    let mut page = Fixture::terminal(cx);
    page.roster.upsert(vec![Arc::unwrap_or_clone(db())]);
    page.show();
    for (name, leave, to) in ways() {
        page.click("open-shell");
        page.tell(OPEN);
        page.host.used.set(true);
        // Keep it, by the button that has focus and by Escape.
        for keep in ["enter", "escape"] {
            leave(&mut page);
            assert!(asked(&page.settle()), "{name}");
            let tree = page.key(keep);
            assert!(!asked(&tree), "{name} {keep}");
            assert_eq!(page.page(), (Page::Instances, true), "{name} {keep}");
            assert_eq!(page.host.alive.get(), 1, "{name} {keep}");
            assert_eq!(tabs(&tree), on(true));
        }
        // The other button is one step further.
        leave(&mut page);
        page.settle();
        page.key("tab");
        let tree = page.key("enter");
        assert!(!asked(&tree), "{name}");
        assert_eq!(page.page(), to, "{name}");
        assert_eq!(page.title().is_some(), to.1, "{name}");
        assert_ne!(page.title().as_deref(), Some("web"), "{name}");
        assert_eq!(page.host.alive.get(), 0, "{name}");
        return_to_terminal(&mut page);
    }
    // And once from the other instance, on the way back from it.
    assert_eq!(page.host.left.get(), ways().len() + 1);
}

#[gpui_kit::test]
fn the_question_works_with_the_pointer(cx: &mut TestAppContext) {
    let mut page = Fixture::open(cx);
    page.host.used.set(true);
    page.click("back");
    page.click("shell-keep");
    assert_eq!(page.host.alive.get(), 1);
    page.click("back");
    page.click("shell-end");
    assert_eq!(page.page(), (Page::Instances, false));
    assert_eq!(page.host.alive.get(), 0);
}

#[gpui_kit::test]
fn a_shell_that_ended_needs_no_question(cx: &mut TestAppContext) {
    let mut page = Fixture::open(cx);
    page.host.used.set(true);
    page.tell(ended(ShellEnd::Lost));
    assert!(!asked(&page.click("back")));
    assert_eq!(page.page(), (Page::Instances, false));
}

#[gpui_kit::test]
fn the_question_goes_when_the_shell_ends_by_itself(cx: &mut TestAppContext) {
    let mut page = Fixture::open(cx);
    page.host.used.set(true);
    assert!(asked(&page.click("back")));
    page.tell(ended(ShellEnd::Exited(Some(0))));
    let tree = page.settle();
    assert!(!asked(&tree));
    // The last output stays until the owner leaves.
    assert_eq!(page.page(), (Page::Instances, true));
    assert_eq!(state(&tree), ["Shell ended"]);
}

#[gpui_kit::test]
fn hiding_the_window_keeps_the_shell(cx: &mut TestAppContext) {
    use gpui_kit::WindowVisibility::{Hidden, Visible};
    let mut page = Fixture::open(cx);
    page.host.used.set(true);
    page.w.simulate_visibility_change(Hidden);
    page.w.run_until_parked();
    assert_eq!(page.host.alive.get(), 1);
    assert_eq!(page.host.left.get(), 0);
    page.w.simulate_visibility_change(Visible);
    let tree = page.settle();
    assert!(!asked(&tree));
    assert_eq!(state(&tree), ["Shell open as root"]);
    // An ended one does not claim that the list is out of date meanwhile.
    page.tell(ended(ShellEnd::Exited(Some(0))));
    let tree = page.settle();
    assert!(!tree.contains("No shell can open now"));
    let tree = page.show();
    assert!(button(&tree, "Open shell").is_some());
}

#[gpui_kit::test]
fn quitting_asks_only_about_a_used_shell(cx: &mut TestAppContext) {
    let mut page = Fixture::open(cx);
    let may = may_quit;
    assert!(may(&mut page));
    page.host.used.set(true);
    assert!(!may(&mut page));
    assert!(asked(&page.settle()));
    // A second try does not ask twice, and the last wish counts.
    assert!(!may(&mut page));
    page.key("escape");
    assert_eq!(page.host.alive.get(), 1);
    assert!(!may(&mut page));
    page.settle();
    page.click("shell-end");
    assert_eq!(page.host.alive.get(), 0);
    page.tell(ended(ShellEnd::Lost));
    assert!(may(&mut page));
}

#[gpui_kit::test]
fn lost_access_drops_the_shell_without_a_question(cx: &mut TestAppContext) {
    let mut page = Fixture::open(cx);
    page.host.used.set(true);
    page.tell(ended(ShellEnd::Withdrawn));
    assert_eq!(page.host.alive.get(), 0);
    assert!(page.w.debug_bounds("shell-terminal").is_none());

    page.click("open-shell");
    page.tell(OPEN);
    page.host.used.set(true);
    assert!(asked(&page.click("back")));
    let tree = page.distrust();
    assert!(!asked(&tree));
    assert_eq!(page.page(), (Page::Now, false));
    assert_eq!(page.host.alive.get(), 0);
}

#[gpui_kit::test]
fn focus_is_never_lost_with_the_page(cx: &mut TestAppContext) {
    let mut page = Fixture::new(cx);
    // On a tab, whose handle Kit keeps.
    page.click("tab-Terminal");
    page.distrust();
    let view = page.view.clone();
    let focused = page
        .w
        .update(|w, cx| view.read(cx).focus(Page::Instances).is_focused(w));
    assert!(focused);
}

/// Page Up and the like must not move a page that does not scroll.
#[gpui_kit::test]
fn page_keys_leave_the_terminal_tab_alone(cx: &mut TestAppContext) {
    let mut page = Fixture::terminal(cx);
    page.act(|view, w, cx| {
        let back = view
            .projects
            .read(cx)
            .instances
            .opened
            .as_ref()
            .unwrap()
            .back()
            .clone();
        w.focus(&back, cx);
    });
    page.key("end");
    let offset = page.view.read_with(page.w, |view, _| view.scroll.offset());
    assert_eq!(offset, Default::default());
}

/// A Mac with Homebrew's Macus and no server yet. Counts the looks at it.
fn first_run(looks: &Rc<Cell<usize>>) -> crate::setup::Host {
    use crate::setup::{Answer, Host};
    use std::future::{pending, ready};
    let looks = looks.clone();
    Host {
        location: crate::Location::System,
        standing: Default::default(),
        follow: Rc::new(|| Box::pin(pending())),
        check: Rc::new(move || {
            looks.set(looks.get() + 1);
            Box::pin(ready(Answer::Homebrew("/sample".into())))
        }),
        start: Rc::new(|_| panic!("nobody asked for setup")),
        diagnostics: Rc::new(|| panic!("nobody asked for a copy")),
        enrolled: Rc::new(|| false),
    }
}

fn may_quit(page: &mut Fixture) -> bool {
    let may = Rc::new(Cell::new(false));
    let answer = may.clone();
    page.act(move |view, w, cx| answer.set(view.may_quit(w, cx)));
    may.get()
}

#[gpui_kit::test]
fn the_first_run_never_covers_an_open_shell(cx: &mut TestAppContext) {
    let mut page = Fixture::open(cx);
    page.host.used.set(true);
    let looks = Rc::<Cell<usize>>::default();
    page.act(|view, w, cx| view.offer_setup(first_run(&looks), w, cx));
    page.settle();
    assert_eq!(page.page(), (Page::Instances, true));
    assert_eq!(page.host.alive.get(), 1);
    assert!(page.w.debug_bounds("setup").is_none());
    assert!(page.terminal_focused());
    assert!(!may_quit(&mut page));
    assert!(asked(&page.settle()));
}

/// Settings holds no shell and asks nothing. The question about one belongs to
/// the main window, also while Settings is open.
#[gpui_kit::test]
fn settings_leaves_a_used_shell_and_its_question_alone(cx: &mut TestAppContext) {
    for settings_first in [true, false] {
        let mut page = Fixture::open(cx);
        page.host.used.set(true);
        let main = page.w.update(|w, _| w.window_handle());
        page.act(|view, _, cx| {
            view.offer_settings(|_| {}, cx);
            view.open_settings(None, cx);
        });
        let mut windows = page.w.windows();
        windows.retain(|window| *window != main);
        let [settings] = windows[..] else {
            panic!("{windows:?}")
        };
        let close = |page: &mut Fixture| {
            let closed = settings.update(&mut **page.w, |_, w, _| w.remove_window());
            closed.unwrap();
            page.w.run_until_parked();
        };
        if settings_first {
            close(&mut page);
        }
        assert!(!may_quit(&mut page));
        assert!(asked(&page.settle()));
        assert_eq!(page.host.alive.get(), 1);
        if !settings_first {
            // The question stays, and so does the shell.
            close(&mut page);
            assert!(asked(&page.settle()));
        }
        assert_eq!(page.host.alive.get(), 1);
        page.w.update(|w, _| w.remove_window());
        page.w.run_until_parked();
    }
}

/// Settings does not know about shells, so the main window says it.
#[gpui_kit::test]
fn a_shell_that_ends_behind_settings_is_announced(cx: &mut TestAppContext) {
    let mut page = Fixture::open(cx);
    let main = page.w.update(|w, _| w.window_handle());
    page.act(|view, _, cx| {
        view.offer_settings(|_| {}, cx);
        view.open_settings(None, cx);
    });
    let windows = page.w.windows();
    let settings = windows.into_iter().find(|window| *window != main).unwrap();
    let front = settings.update(&mut **page.w, |_, w, _| w.activate_window());
    front.unwrap();
    page.w.run_until_parked();
    page.act(|view, _, cx| assert!(view.settings_in_front(cx)));
    let tree = page.tell(ended(ShellEnd::Exited(Some(0))));
    assert_eq!(said(&tree), "Shell ended.");
}

/// The keys of the pages behind it do nothing, there is nothing to ask before
/// quitting, and afterwards a shell opens and is protected as ever.
#[gpui_kit::test]
fn a_shell_waits_for_the_end_of_the_first_run(cx: &mut TestAppContext) {
    let mut page = Fixture::new(cx);
    page.key("escape");
    assert_eq!(page.page(), (Page::Instances, false));
    let looks = Rc::<Cell<usize>>::default();
    page.act(|view, w, cx| view.offer_setup(first_run(&looks), w, cx));
    page.show();
    for key in ["down", "up", "escape", "cmd-[", "pagedown", "end"] {
        page.key(key);
        assert_eq!(page.page(), (Page::Instances, false), "{key}");
    }
    assert!(may_quit(&mut page));
    assert_eq!(dialog(&page.settle()), None);
    assert!(page.host.opened.borrow().is_empty());

    // The focus is still on Get Started.
    assert_eq!(looks.get(), 0);
    page.key("enter");
    assert_eq!(looks.get(), 1);
    page.click("continue");
    assert!(page.w.debug_bounds("setup").is_none());
    page.show();
    // Connect, which is done already.
    page.click("continue");
    page.act(|view, w, cx| view.select(Page::Instances, w, cx));
    page.show();
    page.act(|view, w, cx| {
        view.projects
            .update(cx, |view, cx| view.open_instance(0, w, cx))
    });
    page.show();
    page.click("tab-Terminal");
    page.click("open-shell");
    page.tell(OPEN);
    assert!(page.terminal_focused());
    assert!(may_quit(&mut page));
    page.host.used.set(true);
    assert!(!may_quit(&mut page));
    assert!(asked(&page.settle()));
}

/// The page that connects an agent. Counts how often it reads the access.
fn agents(reads: &Rc<Cell<usize>>) -> crate::ready::Host {
    use std::future::{pending, ready};
    let reads = reads.clone();
    crate::ready::Host {
        location: Rc::new(|| crate::Location::System),
        command: Rc::new(|_| Some("sample".into())),
        list: Rc::new(move || {
            reads.set(reads.get() + 1);
            Box::pin(ready(Ok(Default::default())))
        }),
        add: Rc::new(|_, _| Box::pin(pending())),
        remove: Rc::new(|_| Box::pin(pending())),
    }
}

/// Choose **Connect an Agent…** in the menu. False if it is disabled. Then
/// asking for the page in another way must do nothing either.
fn choose(page: &mut Fixture) -> bool {
    tree(page.w);
    let offered = page
        .w
        .update(|w, cx| w.is_action_available(&crate::ready::ConnectAgent, cx));
    page.w.dispatch_action(crate::ready::ConnectAgent);
    page.settle();
    if !offered {
        page.act(|view, w, cx| view.connect_agent(w, cx));
    }
    offered
}

fn shows_ready(page: &mut Fixture) -> bool {
    page.settle();
    page.w.debug_bounds("ready").is_some()
}

/// An open shell below the page that connects an agent.
fn below(cx: &mut TestAppContext, used: bool) -> Fixture<'_> {
    let mut page = Fixture::open(cx);
    page.act(|view, w, cx| view.offer_agents(agents(&Default::default()), w, cx));
    page.host.used.set(used);
    assert!(page.terminal_focused());
    assert!(choose(&mut page));
    assert!(shows_ready(&mut page));
    page
}

/// What has the focus, as assistive technology is told.
fn focused(page: &mut Fixture) -> String {
    let dump: serde_json::Value = serde_json::from_str(&page.settle()).unwrap();
    let node = dump["gpui_focus"].as_str().unwrap_or_default();
    let label = dump["nodes"][node]["aria"]["label"].as_str();
    label.unwrap_or_default().to_owned()
}

fn to_done(page: &mut Fixture) {
    for _ in 0..12 {
        page.key("tab");
        if focused(page) == "Done" {
            return;
        }
    }
    panic!("no way to Done");
}

fn on_page(page: &mut Fixture, which: Page) -> bool {
    let view = page.view.clone();
    page.w
        .update(|w, cx| view.read(cx).focus(which).is_focused(w))
}

#[gpui_kit::test]
fn a_shell_stays_open_below_the_page_that_connects_an_agent(cx: &mut TestAppContext) {
    for used in [false, true] {
        let mut page = Fixture::open(cx);
        let reads = Rc::<Cell<usize>>::default();
        page.act(|view, w, cx| view.offer_agents(agents(&reads), w, cx));
        page.host.used.set(used);
        assert!(choose(&mut page));
        let tree = page.settle();
        assert!(!asked(&tree) && shows_ready(&mut page), "{used}");
        assert_eq!((reads.get(), page.host.alive.get()), (1, 1), "{used}");
        // Nothing of the instance is there to press or read.
        assert!(!page.terminal_focused(), "{used}");
        assert!(page.w.debug_bounds("shell-terminal").is_none());
        assert!(!tree.contains("private-output"));
        // It is open already.
        assert!(!choose(&mut page), "{used}");
        assert_eq!(reads.get(), 1, "{used}");
        // The app goes on reading the instance.
        page.show();
        assert!(shows_ready(&mut page), "{used}");

        let tree = page.click("ready-done");
        assert!(!shows_ready(&mut page));
        assert_eq!(page.page(), (Page::Instances, true));
        assert_eq!(tabs(&tree), on(true));
        assert_eq!(state(&tree), ["Shell open as root"]);
        assert!(page.terminal_focused(), "{used}");
        // The same shell, about which leaving still asks.
        assert_eq!(page.host.opened.borrow().len(), 1);
        assert_eq!((page.host.alive.get(), page.host.left.get()), (1, 0));
        assert_eq!(asked(&page.click("back")), used);
    }
}

#[gpui_kit::test]
fn quitting_over_an_unused_shell_asks_nothing(cx: &mut TestAppContext) {
    let mut page = below(cx, false);
    assert!(may_quit(&mut page));
    assert!(!asked(&page.settle()));
}

#[gpui_kit::test]
fn quitting_over_a_used_shell_asks_on_top(cx: &mut TestAppContext) {
    let mut page = below(cx, true);
    // So that it is clear where the focus returns to.
    to_done(&mut page);
    for keep in ["enter", "escape"] {
        assert!(!may_quit(&mut page), "{keep}");
        assert!(asked(&page.settle()), "{keep}");
        assert!(shows_ready(&mut page), "{keep}");
        let within = page.w.debug_bounds("ready").unwrap();
        for answer in ["shell-keep", "shell-end"] {
            let button = page.w.debug_bounds(answer).unwrap();
            assert!(within.contains(&button.center()), "{answer}");
        }
        // The menu waits, and a second try does not ask twice.
        assert!(!choose(&mut page), "{keep}");
        assert!(!may_quit(&mut page), "{keep}");
        assert!(!asked(&page.key(keep)), "{keep}");
        assert_eq!(focused(&mut page), "Done", "{keep}");
        assert_eq!(page.host.alive.get(), 1, "{keep}");
    }
    // With the pointer.
    assert!(!may_quit(&mut page));
    page.settle();
    page.click("shell-keep");
    assert!(shows_ready(&mut page));
    assert_eq!(page.host.alive.get(), 1);
    page.click("ready-done");
    assert!(page.terminal_focused());

    assert!(choose(&mut page));
    assert!(!may_quit(&mut page));
    page.settle();
    page.click("shell-end");
    assert_eq!(page.host.alive.get(), 0);
}

#[gpui_kit::test]
fn the_question_over_the_page_goes_with_the_shell(cx: &mut TestAppContext) {
    let mut page = below(cx, true);
    assert!(!may_quit(&mut page));
    assert!(asked(&page.settle()));
    page.tell(ended(ShellEnd::Exited(Some(0))));
    assert!(!asked(&page.settle()));
    assert!(shows_ready(&mut page));
    assert!(may_quit(&mut page));
    let tree = page.click("ready-done");
    assert_eq!(state(&tree), ["Shell ended"]);
    assert!(page.terminal_focused());
}

#[gpui_kit::test]
fn a_shell_can_end_below_the_page(cx: &mut TestAppContext) {
    // Whether its last output is still there.
    let ends = [
        (ShellEnd::Exited(Some(0)), "Shell ended", true),
        (ShellEnd::Stopped, "The instance stopped.", true),
        (ShellEnd::Lost, "The connection was lost.", true),
        (ShellEnd::Gone, "The instance no longer exists.", true),
        (ShellEnd::Withdrawn, "No shell open", false),
    ];
    for used in [false, true] {
        for (why, words, kept) in ends {
            let at = format!("{why:?} {used}");
            let mut page = below(cx, used);
            // The page on top keeps the focus.
            to_done(&mut page);
            page.tell(ended(why));
            assert!(shows_ready(&mut page), "{at}");
            assert_eq!(page.host.alive.get(), usize::from(kept), "{at}");
            let tree = page.key("enter");
            assert!(!shows_ready(&mut page), "{at}: still on top");
            assert_eq!(page.page(), (Page::Instances, true), "{at}");
            assert!(said(&tree).contains(words), "{at}: {}", said(&tree));
            if kept {
                assert!(page.terminal_focused(), "{at}");
            } else {
                assert!(page.focused(|shell, _| shell.open.clone()), "{at}");
            }
        }
    }
}

/// The other tab says it too, as it would without the page on top.
#[gpui_kit::test]
fn a_shell_can_end_behind_the_other_tab_and_the_page(cx: &mut TestAppContext) {
    let mut page = Fixture::open(cx);
    page.act(|view, w, cx| view.offer_agents(agents(&Default::default()), w, cx));
    page.click("tab-Details");
    assert!(choose(&mut page));
    page.tell(ended(ShellEnd::Lost));
    let tree = page.click("ready-done");
    assert_eq!(tabs(&tree), on(false));
    assert!(said(&tree).contains("The connection was lost."));
}

#[gpui_kit::test]
fn a_shell_can_open_below_the_page(cx: &mut TestAppContext) {
    for (news, words) in [
        (OPEN, "Shell open as root"),
        (ended(ShellEnd::Busy), "The shell did not open"),
    ] {
        let mut page = Fixture::terminal(cx);
        page.act(|view, w, cx| view.offer_agents(agents(&Default::default()), w, cx));
        page.click("open-shell");
        assert!(choose(&mut page));
        page.tell(news);
        assert!(shows_ready(&mut page));
        to_done(&mut page);
        let tree = page.key("enter");
        assert_eq!(state(&tree), [words]);
        if news == OPEN {
            assert!(page.terminal_focused());
        } else {
            assert!(page.focused(|shell, _| shell.open.clone()));
        }
    }
}

#[gpui_kit::test]
fn an_instance_can_go_below_the_page(cx: &mut TestAppContext) {
    for used in [false, true] {
        let mut page = below(cx, used);
        page.roster.complete(Vec::new());
        page.show();
        page.tell(ended(ShellEnd::Gone));
        assert!(shows_ready(&mut page), "{used}");
        let tree = page.click("ready-done");
        assert_eq!(page.page(), (Page::Instances, true), "{used}");
        let words = "The instance no longer exists.";
        assert!(said(&tree).contains(words), "{used}: {}", said(&tree));
        assert!(page.terminal_focused(), "{used}");
    }
}

#[gpui_kit::test]
fn access_can_go_below_the_page(cx: &mut TestAppContext) {
    for used in [false, true] {
        let mut page = below(cx, used);
        page.distrust();
        assert!(shows_ready(&mut page), "{used}");
        // Nothing is left to ask about.
        assert_eq!(page.host.alive.get(), 0, "{used}");
        assert!(may_quit(&mut page), "{used}");
        let tree = page.click("ready-done");
        assert_eq!(page.page(), (Page::Now, false), "{used}");
        assert!(on_page(&mut page, Page::Now), "{used}");
        assert!(said(&tree).contains("no longer trusts"), "{}", said(&tree));

        // Macus does not let the app in at all.
        let mut page = below(cx, used);
        let update = Update {
            observation: observe(Event::Denied),
            detail: String::new(),
            restricted: false,
            access: None,
            instances: None,
            opened: None,
        };
        page.act(|view, _, cx| view.receive(update, cx));
        assert!(shows_ready(&mut page), "{used}");
        assert_eq!(page.host.alive.get(), 0, "{used}");
        let tree = page.click("ready-done");
        assert!(!page.page().1, "{used}");
        let which = page.page().0;
        assert!(on_page(&mut page, which), "{used}: {which:?}");
        assert!(
            said(&tree).contains("Macus refused access"),
            "{}",
            said(&tree)
        );
    }
}

/// The page does not know what is inside the terminal, such as its question
/// about pasted lines.
#[gpui_kit::test]
fn focus_from_inside_the_terminal_is_not_lost_with_its_instance(cx: &mut TestAppContext) {
    let mut page = Fixture::open(cx);
    page.act(|view, w, cx| view.offer_agents(agents(&Default::default()), w, cx));
    let inside = page.w.update(|w, cx| {
        let inside = cx.focus_handle();
        w.focus(&inside, cx);
        inside
    });
    page.act(|view, w, cx| view.connect_agent(w, cx));
    page.distrust();
    page.click("ready-done");
    assert!(on_page(&mut page, Page::Instances));
    drop(inside);
}

#[gpui_kit::test]
fn a_replaced_project_ends_the_old_console_and_its_question(cx: &mut TestAppContext) {
    check_retired_console(cx, "shop");
}

#[gpui_kit::test]
fn omitting_a_project_ends_the_old_console_and_its_question(cx: &mut TestAppContext) {
    check_retired_console(cx, "ci");
}

fn check_retired_console(cx: &mut TestAppContext, next: &str) {
    let mut page = Fixture::new(cx);
    let instance = Instance {
        project: "shop".into(),
        ..web("Running")
    };
    page.roster.complete(vec![instance]);
    page.show();
    let row = page.roster.snapshot().rows[0].clone();
    page.act(|view, w, cx| {
        view.receive_agent_projects(vec![Workspace::agent_project("shop", "first")], cx);
        view.go(crate::place::Place::Instance(row), w, cx);
    });
    page.show();
    page.click("tab-Terminal");
    page.click("open-shell");
    page.tell(OPEN);
    page.host.used.set(true);
    assert_eq!(page.host.alive.get(), 1);
    assert!(!may_quit(&mut page));
    assert!(asked(&page.settle()));
    page.act(|view, _, cx| {
        view.receive_agent_projects(vec![Workspace::agent_project(next, "second")], cx);
    });
    let shown = page.settle();
    assert_eq!(page.host.alive.get(), 0);
    assert!(!asked(&shown));
    assert!(!shown.contains("private-output"));
    assert_eq!(page.page(), (Page::Instances, false));
    assert!(may_quit(&mut page));
}
