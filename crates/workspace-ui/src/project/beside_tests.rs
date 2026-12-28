//! All instances and readings here are invented. The product's own rules
//! decide, without a connection.
use super::*;
use crate::{
    WindowLayout,
    parts::DetailsPanel,
    tests::{activate, announced, buttons, labels, nodes, observe, tree},
    workspace::Workspace,
};
use gpui_kit::{Bounds, MouseUpEvent, Pixels, Point, TestAppContext, VisualTestContext};
use observation::{
    Action, Actions, Address, AskState, Blocked, Details, Event, Outcome, PROTOCOL, Process,
    Reading, Report, Resources, Roster, Snapshot, Subject, Update, Visit,
};
use std::{
    cell::RefCell,
    time::{Duration, SystemTime},
};
use tiles::Look;

type Cx<'a> = &'a mut VisualTestContext;

/// What the window asked of the product, by the name of the instance.
#[derive(Clone, Debug, PartialEq)]
enum Call {
    Select(Option<String>),
    Open(Option<String>),
    Ask(String, Action),
    Confirm,
    Dismiss,
    Shell,
}
use Call::*;

fn on(name: &str) -> Option<String> {
    Some(name.into())
}

#[derive(Default)]
struct Product {
    roster: Roster,
    visit: Option<Visit>,
    actions: Actions,
    asked: u64,
    calls: Vec<Call>,
}

impl Product {
    /// As the adapter does, only without the wait: a reading of the same
    /// instance goes on, and what was asked about another one ends.
    fn follow(&mut self, key: Option<InstanceKey>) {
        self.actions.leave();
        if self.visit.as_ref().map(|visit| visit.snapshot().key) != key {
            self.visit = key.map(Visit::new);
        }
    }
}

const NOW: SystemTime = SystemTime::UNIX_EPOCH;

fn listed(project: &str, name: &str, status: &str) -> Instance {
    Instance {
        project: project.into(),
        name: name.into(),
        kind: "container".into(),
        status: status.into(),
        image: Some("Sample 1".into()),
    }
}

fn subject(status: &str) -> Subject {
    Subject {
        kind: "container".into(),
        status: status.into(),
        created: NOW + Duration::from_secs(1_700_000_000),
        uuid: Some("example-uuid".into()),
        temporary: false,
        saved_memory: false,
    }
}

/// Two agents among the processes, two addresses, and 1 of 4 GiB.
fn reading() -> Report {
    read(&["init", "claude", "claude"])
}

fn read(processes: &[&str]) -> Report {
    let process = |(pid, name): (u64, &&str)| Process {
        pid,
        parent: 0,
        name: (*name).into(),
        state: "S".into(),
        started_at: None,
        cpu_seconds: 0.,
        memory: 0,
        details: Details::new(vec![(*name).into(), "example-value".into()], None),
    };
    let address = |address: &str| Address {
        address: address.into(),
        interface: None,
    };
    Report::Reading(Reading::new(
        (1..).zip(processes).map(process).collect(),
        processes.len() as u64,
        vec![address("192.0.2.7"), address("2001:db8::7")],
        Resources {
            cpus: Some(2),
            cpu_percent: Some(12.),
            memory_total: Some(4 << 30),
            memory_available: Some(3 << 30),
        },
    ))
}

struct Page<'a> {
    view: Entity<Workspace>,
    product: Rc<RefCell<Product>>,
    w: Cx<'a>,
}

impl<'a> Page<'a> {
    /// The page of `default`, with these running instances.
    fn new(cx: &'a mut TestAppContext, names: &[&str]) -> Self {
        let rows = names.iter().map(|name| listed("default", name, "Running"));
        Self::of(cx, rows.collect())
    }

    fn of(cx: &'a mut TestAppContext, rows: Vec<Instance>) -> Self {
        cx.update(crate::initialize);
        let product = Rc::new(RefCell::new(Product::default()));
        product.borrow_mut().roster.complete(rows);
        let slot = Rc::new(RefCell::new(None));
        let (made, owner) = (slot.clone(), product.clone());
        let (_, w) = cx.add_window_view(move |w, cx| {
            let view = cx.new(|cx| {
                let live = observe(Event::Authenticated(Snapshot {
                    principal: "owner".into(),
                    target: "Host A".into(),
                    protocol: PROTOCOL,
                    health: Health::Ready,
                    access_history: true,
                }));
                let mut view = Workspace::new(live, w, cx);
                view.bind(w, cx, |_, _| {});
                let name = |key: &Option<InstanceKey>| key.as_ref().map(|key| key.1.clone());
                let (opens, selects) = (owner.clone(), owner.clone());
                let open = move |key| {
                    let mut product = opens.borrow_mut();
                    product.calls.push(Open(name(&key)));
                    product.follow(key);
                };
                view.offer_instances(|| {}, open, cx);
                let select = move |key| {
                    let mut product = selects.borrow_mut();
                    product.calls.push(Select(name(&key)));
                    product.follow(key);
                };
                view.offer_details(select, cx);
                let (ask, confirm, dismiss) = (owner.clone(), owner.clone(), owner.clone());
                view.offer_actions(
                    move |key, action| {
                        let product = &mut *ask.borrow_mut();
                        product.asked += 1;
                        product.calls.push(Ask(key.1.clone(), action));
                        let id = product.asked;
                        product.actions.ask(id, key, action, &product.roster);
                        id
                    },
                    move |id| {
                        let product = &mut *confirm.borrow_mut();
                        product.calls.push(Confirm);
                        product.actions.confirm(id);
                    },
                    move || {
                        let product = &mut *dismiss.borrow_mut();
                        product.calls.push(Dismiss);
                        product.actions.dismiss();
                    },
                    cx,
                );
                let shell = move |_, _: &mut Window, _: &mut Context<Workspace>| {
                    owner.borrow_mut().calls.push(Shell);
                    None
                };
                view.offer_shell(shell, cx);
                view.select(crate::Page::Instances, w, cx);
                view
            });
            *made.borrow_mut() = Some(view.clone());
            crate::window_root(view, WindowLayout::Sidebar, w, cx)
        });
        w.simulate_accessibility_activation();
        w.update(|w, _| w.activate_window());
        let view = slot.borrow_mut().take().unwrap();
        let mut page = Self { view, product, w };
        page.resize(1280., 820.);
        page.show();
        page
    }

    fn resize(&mut self, width: f32, height: f32) {
        self.w
            .simulate_resize(gpui_kit::size(px(width), px(height)));
        tree(self.w);
    }

    fn update(&mut self) -> Update {
        let product = &mut *self.product.borrow_mut();
        product.actions.follow(&product.roster);
        if let Some(visit) = &mut product.visit {
            visit.follow(&product.roster, NOW);
        }
        let observation = self
            .view
            .read_with(self.w, |view, _| view.observation.clone());
        Update {
            observation,
            detail: String::new(),
            restricted: false,
            access: None,
            instances: Some(product.roster.snapshot()),
            opened: product.visit.as_ref().map(Visit::snapshot),
        }
    }

    fn receive(&mut self, update: Update) -> String {
        let actions = self.product.borrow().actions.clone();
        let view = self.view.clone();
        self.w.update(|w, cx| {
            view.update(cx, |view, cx| {
                view.receive(update, cx);
                view.receive_actions(actions, w, cx);
            })
        });
        tree(self.w)
    }

    /// Send the product's state to the window.
    fn show(&mut self) -> String {
        let update = self.update();
        self.receive(update)
    }

    fn change(&mut self, change: impl FnOnce(&mut Product)) -> String {
        change(&mut self.product.borrow_mut());
        self.show()
    }

    fn report(&mut self, report: Report) -> String {
        self.change(|product| {
            let visit = product.visit.as_mut().expect("an instance to read");
            visit.follow(&product.roster, NOW);
            visit.report(report, NOW + Duration::from_secs(86_400));
        })
    }

    fn checked(&mut self, answer: Result<Subject, Blocked>) -> String {
        self.change(|product| product.actions.checked(answer))
    }

    fn finish(&mut self, outcome: Outcome) -> String {
        self.change(|product| product.actions.finish(outcome))
    }

    /// Press and release each key.
    fn keys(&mut self, keys: &str) -> String {
        for key in keys.split(' ') {
            activate(self.w, key);
            tree(self.w);
        }
        self.show()
    }

    fn area(&mut self, id: &str) -> Option<Bounds<Pixels>> {
        self.w
            .debug_bounds(Box::leak(id.to_owned().into_boxed_str()))
    }

    fn click(&mut self, id: &str) -> String {
        let bounds = self.area(id).unwrap_or_else(|| panic!("{id}"));
        self.press(bounds.center(), 1)
    }

    fn press(&mut self, position: Point<Pixels>, click_count: usize) -> String {
        self.w.simulate_event(MouseDownEvent {
            position,
            click_count,
            button: MouseButton::Left,
            ..Default::default()
        });
        self.w.simulate_event(MouseUpEvent {
            position,
            click_count,
            button: MouseButton::Left,
            ..Default::default()
        });
        self.show()
    }

    /// Select this instance with the mouse, and forget the calls for it.
    fn select(&mut self, name: &str) -> String {
        let shown = self.click(&format!("tile-default/{name}"));
        self.calls();
        shown
    }

    fn calls(&self) -> Vec<Call> {
        std::mem::take(&mut self.product.borrow_mut().calls)
    }

    fn projects<T>(&mut self, read: impl FnOnce(&Projects, &Window, &App) -> T) -> T {
        let view = self.view.clone();
        self.w
            .update(|w, cx| read(view.read(cx).projects.read(cx), w, cx))
    }

    fn selected(&mut self) -> Option<String> {
        self.projects(|view, _, _| {
            let list = &view.instances;
            let at = list.cursor.selected()?;
            Some(list.rows()?.get(at)?.name.clone())
        })
    }

    fn beside(&mut self) -> Option<String> {
        self.projects(|view, _, _| Some(view.instances.beside()?.key().1.clone()))
    }

    fn on_list(&mut self) -> bool {
        self.projects(|view, w, cx| view.instances.focus_handles(cx)[0].is_focused(w))
    }

    fn focus_list(&mut self) {
        let list = self.projects(|view, _, cx| view.instances.focus_handles(cx)[0].clone());
        self.w.update(|w, cx| w.focus(&list, cx));
        tree(self.w);
    }

    /// The label of what has the focus.
    fn focused(&mut self) -> String {
        focused(&tree(self.w))
    }

    fn tab(&mut self) -> String {
        self.w.update(|w, cx| w.focus_next(cx));
        self.focused()
    }

    fn tab_to(&mut self, label: &str) {
        let found = (0..20).any(|_| self.tab() == label);
        assert!(found, "{label}");
    }
}

fn focused(tree: &str) -> String {
    let dump: serde_json::Value = serde_json::from_str(tree).unwrap();
    let id = dump["gpui_focus"].as_str().unwrap_or_default();
    let label = &dump["nodes"][id]["aria"]["label"];
    label.as_str().unwrap_or_default().to_owned()
}

/// The value of a fact in the details.
fn fact(tree: &str, name: &str) -> String {
    let start = format!("{name}: ");
    let found = labels(tree, "Group");
    let mut found = found.iter().filter_map(|label| label.strip_prefix(&start));
    let value = found.next().unwrap_or_else(|| panic!("{name}")).to_owned();
    assert_eq!(found.next(), None, "{name}");
    value
}

/// The buttons of the details.
fn offered(tree: &str) -> Vec<String> {
    let mut found = buttons(tree);
    found.retain(|label| !["Icons", "List"].contains(&label.as_str()));
    found
}

const WEB: &str = "web in project default";

#[gpui_kit::test]
fn the_facts_of_the_list_show_at_once_and_the_reading_follows(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, &["db", "web"]);
    assert_eq!(page.beside(), None);
    assert_eq!(page.area("details-panel"), None);
    let first = page.click("tile-default/web");
    assert_eq!(page.calls(), [Select(on("web"))]);
    assert_eq!(page.beside(), on("web"));
    for (name, value) in [
        ("Type", "Container"),
        ("Image", "Sample 1"),
        // Missing, and never zero.
        ("Address", "—"),
        ("CPU", "—"),
        ("Memory", "—"),
        ("Agents", "—"),
    ] {
        assert_eq!(fact(&first, name), value);
    }
    assert!(labels(&first, "Heading").contains(&"web".into()));
    assert!(first.contains("Waiting for the first reading"));
    let names = ["Open terminal of", "Open", "Restart", "Stop"].map(|v| format!("{v} {WEB}"));
    assert_eq!(offered(&first), names);
    let button = page.area("open-instance").unwrap();

    let live = page.report(reading());
    for (name, value) in [
        ("Address", "192.0.2.7, 1 more"),
        ("CPU", "12.0% of 2 CPUs"),
        ("Memory", "1 GiB of 4 GiB"),
        ("Agents", "Claude Code (2)"),
    ] {
        assert_eq!(fact(&live, name), value);
    }
    assert!(!live.contains("Waiting") && !live.contains("example-value"));
    assert_eq!(page.area("panel-reading"), None);
    // The first reading moves no button.
    assert_eq!(page.area("open-instance"), Some(button));
    // Nothing of it is announced.
    assert_eq!(announced(&live), "Live list.");
    assert_eq!(page.calls(), []);

    let more = page.report(read(&["codex", "claude", "init", "claude"]));
    assert_eq!(fact(&more, "Agents"), "Claude Code (2), Codex");

    // Known values without agents are not missing ones.
    let empty = Reading::new(vec![], 0, vec![], Resources::default());
    let empty = page.report(Report::Reading(empty));
    assert_eq!(fact(&empty, "Agents"), "None found");
    assert_eq!(fact(&empty, "Memory"), "—");
}

#[gpui_kit::test]
fn each_state_of_the_reading_has_its_words(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, &["web"]);
    let words = [
        (Report::NoShell, "Macus cannot read the processes", true),
        (Report::BadName, "This instance cannot be watched", true),
        (Report::AgentSilent, "agent does not answer", true),
        (Report::Closed, "Reading was interrupted", true),
        (Report::TooLarge, "larger than Macus can read", true),
        (Report::Busy, "already watches eight instances", true),
        (Report::Lost, "Reading was interrupted", true),
        (Report::Incompatible, "do not match", true),
        (Report::Pending, "Waiting for the first reading", false),
    ];
    for known in [false, true] {
        for (report, mut said, mut speaks) in words.clone() {
            // Values that are there are not current when it starts again.
            if known && report == Report::Pending {
                (said, speaks) = ("Reading was interrupted", true);
            }
            let case = format!("{report:?} {known}");
            page.select("web");
            if known {
                page.report(reading());
            }
            let shown = page.report(report.clone());
            let notes = labels(&shown, "Group");
            let mut notes = notes.iter().filter(|label| label.contains(said));
            let note = notes.next().unwrap_or_else(|| panic!("{case}"));
            assert_eq!(notes.next(), None, "{case}");
            assert!(page.area("panel-reading").is_some(), "{case}");
            // Once for the owner who cannot see it, with the name.
            let spoken = announced(&shown);
            assert_eq!(spoken.starts_with("web. "), speaks, "{case}: {spoken}");
            assert_eq!(announced(&page.show()), spoken, "{case}");
            // Values are last known, or missing.
            let past = note.starts_with("Last known values");
            assert_eq!(note.contains("Not current since 1970-01-0"), past, "{case}");
            let cpu = if past { "12.0% of 2 CPUs" } else { "—" };
            assert_eq!(fact(&shown, "CPU"), cpu, "{case}");
            // None of them stops an action.
            assert!(offered(&shown).contains(&format!("Stop {WEB}")), "{case}");
            page.keys("escape");
        }
    }
}

#[gpui_kit::test]
fn a_list_that_is_not_current_offers_no_action(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, &["web"]);
    page.select("web");
    page.report(reading());
    let lost = page.change(|product| product.roster.outdated(observation::Outdated::Interrupted));
    assert!(page.area("action-reason").is_some());
    let spoken = announced(&lost);
    assert!(!spoken.starts_with("web. "), "{spoken}");
    page.calls();
    for button in ["action-stop", "action-restart"] {
        page.click(button);
    }
    assert_eq!(page.calls(), []);
    // It can still be opened.
    page.click("open-instance");
    assert_eq!(page.calls(), [Open(on("web"))]);
}

#[gpui_kit::test]
fn a_stopped_instance_waits_for_nothing(cx: &mut TestAppContext) {
    let mut page = Page::of(cx, vec![listed("default", "web", "Stopped")]);
    let shown = page.click("tile-default/web");
    assert!(shown.contains("The instance is not running"));
    assert!(!shown.contains("Waiting for the first reading"));
    let start = format!("Start {WEB}");
    assert!(offered(&shown).contains(&start) && !shown.contains(&format!("Stop {WEB}")));

    // What was read does not stay when it stops.
    let running = listed("default", "web", "Running");
    page.change(|product| product.roster.upsert(vec![running]));
    page.report(reading());
    let stopped = listed("default", "web", "Stopped");
    let shown = page.change(|product| product.roster.upsert(vec![stopped]));
    assert!(shown.contains("Its status is Stopped."));
    assert_eq!(fact(&shown, "CPU"), "—");
}

#[gpui_kit::test]
fn a_held_arrow_never_shows_the_reading_of_another(cx: &mut TestAppContext) {
    let names: Vec<_> = (0..20).map(|n| format!("web-{n:02}")).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let mut page = Page::new(cx, &names);
    page.select("web-00");
    page.report(reading());
    // An answer that was on its way when the selection moved on.
    let late = page.update().opened;
    for name in &names[1..] {
        activate(page.w, "right");
        tree(page.w);
        let mut update = page.update();
        update.opened = late.clone();
        let shown = page.receive(update);
        assert_eq!(page.selected(), on(name));
        assert_eq!(page.beside(), on(name));
        assert_eq!(fact(&shown, "CPU"), "—", "{name}");
        assert!(page.on_list());
    }
    // Each was left at once for the next. The product waits for the rest.
    let selected: Vec<_> = names[1..].iter().map(|name| Select(on(name))).collect();
    assert_eq!(page.calls(), selected);
    // The end of the row changes nothing.
    page.keys("right");
    assert_eq!(page.calls(), []);
    let shown = page.report(reading());
    assert_eq!(fact(&shown, "CPU"), "12.0% of 2 CPUs");
}

#[gpui_kit::test]
fn a_deleted_instance_says_so_and_offers_nothing(cx: &mut TestAppContext) {
    for from in ["list", "button", "question"] {
        let mut page = Page::new(cx, &["db", "web", "zoo"]);
        page.select("web");
        page.report(reading());
        match from {
            "button" => page.tab_to(&format!("Open {WEB}")),
            "question" => {
                page.click("action-stop");
                page.checked(Ok(subject("Running")));
            }
            _ => {}
        }
        page.calls();
        let key = ("default".to_owned(), "web".to_owned());
        let gone = page.change(|product| product.roster.remove(&[key]));
        assert!(gone.contains("This instance no longer exists"), "{from}");
        assert!(announced(&gone).starts_with("web. This instance no longer exists"));
        assert_eq!(offered(&gone), [""; 0], "{from}");
        assert_eq!(page.area("confirmation"), None);
        assert_eq!((page.beside(), page.selected()), (on("web"), None));
        // The keyboard is back among the instances.
        assert!(page.on_list(), "{from}");
        assert!(!page.calls().contains(&Confirm));

        // One with the same name is another one.
        let back = listed("default", "web", "Running");
        let still = page.change(|product| product.roster.upsert(vec![back]));
        assert!(still.contains("This instance no longer exists"));
        assert_eq!(page.selected(), None);
        page.keys("escape");
        assert_eq!(page.beside(), None);
        assert_eq!(page.calls(), [Select(None)]);
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn a_confirmation_takes_the_place_of_the_buttons(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, &["web"]);
    page.select("web");
    page.report(reading());
    page.tab_to(&format!("Stop {WEB}"));
    let asked = page.keys("enter");
    // Only the read before the question.
    assert_eq!(page.calls(), [Ask("web".into(), Action::Stop)]);
    assert!(asked.contains("Checking web…"));
    assert_eq!(offered(&asked), ["Cancel", &format!("Stop {WEB}")]);
    assert_eq!(page.focused(), "Cancel");
    assert_eq!(page.area("open-instance"), None);
    // It cannot be confirmed before the answer.
    page.click("action-confirm");
    assert_eq!(page.calls(), []);

    let ready = page.checked(Ok(subject("Running")));
    assert!(labels(&ready, "Heading").contains(&"Stop web?".into()));
    assert!(announced(&ready).starts_with("Stop web?"));
    assert!(
        page.area("details-panel")
            .unwrap()
            .contains(&page.area("confirmation").unwrap().center())
    );
    // Kit's dialog stays for the page of the instance.
    assert!(labels(&ready, "AlertDialog").is_empty());
    assert_eq!(page.focused(), "Cancel");
    // Return on Cancel is a no.
    let no = page.keys("enter");
    assert_eq!(page.calls(), [Dismiss]);
    assert!(offered(&no).contains(&format!("Open {WEB}")));
    assert_eq!(page.focused(), format!("Stop {WEB}"));

    // Escape goes one level at a time.
    page.keys("enter");
    page.checked(Ok(subject("Running")));
    page.calls();
    page.keys("escape");
    assert_eq!(page.calls(), [Dismiss]);
    assert_eq!(page.focused(), format!("Stop {WEB}"));
    assert_eq!(page.selected(), on("web"));
    page.keys("escape");
    assert_eq!(page.calls(), [Select(None)]);
    assert_eq!((page.beside(), page.selected()), (None, None));
    assert!(page.on_list());

    // Only this sends it, once.
    page.select("web");
    page.click("action-stop");
    page.checked(Ok(subject("Running")));
    page.calls();
    assert_eq!(page.tab(), format!("Stop {WEB}"));
    let sent = page.keys("enter");
    assert_eq!(page.calls(), [Confirm]);
    assert!(sent.contains(&format!("Stopping {WEB}")));
    assert_eq!(page.area("confirmation"), None);
}

#[gpui_kit::test]
fn whatever_ends_a_confirmation_sends_nothing(cx: &mut TestAppContext) {
    type End = fn(&mut Page);
    let ends: [(&str, End); 8] = [
        ("another", |page| _ = page.click("tile-default/db")),
        ("double click", |page| {
            let at = page.area("tile-default/db").unwrap().center();
            page.press(at, 1);
            page.press(at, 2);
        }),
        ("escape", |page| _ = page.keys("escape escape")),
        ("cancel", |page| _ = page.click("action-cancel")),
        ("sidebar", |page| _ = page.click("go-now")),
        ("project", |page| _ = page.click("project-other")),
        ("list lost", |page| {
            let mut update = page.update();
            update.instances.as_mut().unwrap().state = InstanceState::Removed;
            page.receive(update);
        }),
        ("gone", |page| {
            let key = ("default".to_owned(), "web".to_owned());
            page.change(|product| product.roster.remove(&[key]));
        }),
    ];
    for ready in [false, true] {
        for (name, end) in ends {
            let rows = [("default", "db"), ("default", "web"), ("other", "app")];
            let rows = rows.map(|(project, name)| listed(project, name, "Running"));
            let mut page = Page::of(cx, rows.into());
            page.select("web");
            page.click("action-restart");
            if ready {
                page.checked(Ok(subject("Running")));
            }
            assert!(page.area("confirmation").is_some());
            page.calls();
            end(&mut page);
            assert_eq!(page.area("confirmation"), None, "{name}");
            // Neither at once nor with a late answer or a key.
            page.show();
            assert_eq!(page.area("confirmation"), None, "{name}");
            let calls = page.calls();
            assert!(!calls.contains(&Confirm), "{name}: {calls:?}");
            let state = page.product.borrow().actions.clone();
            assert!(state.run.is_none(), "{name}");
            let asks = |ask: &observation::Ask| matches!(ask.state, AskState::Ready(_));
            assert!(!state.ask.as_ref().is_some_and(asks), "{name}");
        }
    }
}

#[gpui_kit::test]
fn an_action_that_no_longer_fits_can_only_be_closed(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, &["web"]);
    page.select("web");
    page.click("action-stop");
    let shown = page.checked(Err(Blocked::Temporary));
    assert!(shown.contains("Nothing was sent."));
    assert_eq!(offered(&shown)[0], "Close");
    page.calls();
    page.click("action-confirm");
    assert_eq!(page.calls(), []);
    page.click("action-cancel");
    assert_eq!(page.calls(), [Dismiss]);
    assert_eq!(page.area("confirmation"), None);
}

#[gpui_kit::test]
fn an_action_shows_its_progress_and_result(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, &["db", "web"]);
    page.select("web");
    page.click("action-stop");
    page.checked(Ok(subject("Running")));
    let sent = page.click("action-confirm");
    let title = "Stopping web";
    // Once, in the details, and not above the tiles as well.
    let lines = |shown: &str, title: &str| {
        let found = labels(shown, "Group");
        found.iter().filter(|l| l.contains(title)).count()
    };
    assert_eq!(lines(&sent, title), 1);
    let panel = page.area("details-panel").unwrap();
    assert!(panel.contains(&page.area("action-line").unwrap().center()));
    page.calls();
    page.click("action-stop");
    assert_eq!(page.calls(), [], "one at a time");

    // The page says it while the details are about another one.
    let other = page.click("tile-default/db");
    assert_eq!(lines(&other, title), 1);
    let panel = page.area("details-panel").unwrap();
    assert!(!panel.contains(&page.area("action-line").unwrap().center()));
    page.select("web");

    let late = page.finish(Outcome::OutOfTime { force: true });
    let left = page.area("action-force").is_none();
    // Going to another instance ended the offer to force it.
    assert!(left && offered(&late).contains(&"Dismiss this result".into()));
    page.click("action-dismiss");
    assert_eq!(page.area("action-line"), None);

    // Without leaving, it can be forced after a question of its own.
    page.click("action-stop");
    page.checked(Ok(subject("Running")));
    page.click("action-confirm");
    page.finish(Outcome::OutOfTime { force: true });
    page.calls();
    page.click("action-force");
    assert_eq!(page.calls(), [Ask("web".into(), Action::ForceStop)]);
    page.checked(Ok(subject("Running")));
    assert_eq!(page.focused(), "Cancel");
    page.keys("escape");
    assert_eq!(page.calls(), [Dismiss]);
    assert!(page.area("action-force").is_some());
}

#[gpui_kit::test]
fn a_hidden_window_keeps_the_selection_and_drops_the_reading(cx: &mut TestAppContext) {
    use gpui_kit::WindowVisibility;
    let mut page = Page::new(cx, &["db", "web"]);
    page.select("web");
    page.report(reading());
    page.w.simulate_visibility_change(WindowVisibility::Hidden);
    page.w.run_until_parked();
    let empty = page.projects(|view, _, _| {
        let list = &view.instances;
        list.data.is_none() && list.beside.as_ref().unwrap().data.is_none()
    });
    assert!(empty);
    page.w.simulate_visibility_change(WindowVisibility::Visible);
    // The product stops and starts the reading by itself.
    page.product.borrow_mut().visit.as_mut().unwrap().hide();
    let shown = page.show();
    assert_eq!(page.calls(), []);
    assert_eq!((page.selected(), page.beside()), (on("web"), on("web")));
    assert_eq!(fact(&shown, "CPU"), "—");
    let shown = page.report(reading());
    assert_eq!(fact(&shown, "CPU"), "12.0% of 2 CPUs");
}

#[gpui_kit::test]
fn the_page_goes_on_with_the_reading_of_the_details(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, &["db", "web"]);
    page.select("web");
    page.report(reading());
    page.click("open-instance");
    // Neither closed nor asked for twice.
    assert_eq!(page.calls(), [Open(on("web"))]);
    assert_eq!(page.beside(), None);
    let shown = page.show();
    assert!(!shown.contains("Waiting for the first reading"));
    assert!(shown.contains("CPU: 12.0% of 2 CPUs"));
    // Back to the same details, with a reading of their own.
    page.keys("escape");
    assert_eq!(page.calls(), [Open(None), Select(on("web"))]);
    assert_eq!(page.beside(), on("web"));
    assert!(page.on_list());

    // Return right after the selection asks for the page only once.
    page.keys("home");
    page.calls();
    page.keys("right enter");
    assert_eq!(page.calls(), [Select(on("web")), Open(on("web"))]);
    let first = page.show();
    assert!(first.contains("Waiting for the first reading"));
}

#[gpui_kit::test]
fn the_small_panel_on_now_leads_to_the_details(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, &["db", "web"]);
    page.click("go-now");
    page.calls();
    page.click("row-default/web");
    assert_eq!(page.calls(), [], "The small panel reads nothing");
    page.click("panel-go-on");
    assert_eq!(page.selected(), on("web"));
    assert_eq!(page.beside(), on("web"));
    assert!(page.on_list());
    // One reading, for the details. The instance did not open.
    assert_eq!(page.calls(), [Select(on("web"))]);
    let shown = page.report(reading());
    assert!(!fact(&shown, "Memory").is_empty());
    page.click("go-now");
    assert_eq!(page.calls(), [Select(None)]);
}

#[gpui_kit::test]
fn two_presses_open_the_instance_pressed_first(cx: &mut TestAppContext) {
    let names = ["a", "b", "c", "d", "e", "f"];
    for (width, height) in [(1280., 820.), (800., 540.)] {
        for look in [Look::Tiles, Look::List] {
            let mut page = Page::new(cx, &names);
            page.resize(width, height);
            page.click(match look {
                Look::Tiles => "show-tiles",
                Look::List => "show-list",
            });
            for (at, name) in names.into_iter().enumerate().take(3) {
                let cell = page.area(&format!("instance-cell-{at}-0")).unwrap();
                page.calls();
                page.press(cell.center(), 1);
                assert_eq!(page.selected(), on(name));
                page.press(cell.center(), 2);
                let calls = page.calls();
                assert_eq!(calls, [Select(on(name)), Open(on(name))], "{look:?}");
                page.keys("escape escape");
            }
            // A press on a button of the details does not count for it.
            page.focus_list();
            page.keys("home up");
            page.calls();
            assert_eq!(page.beside(), on("a"), "{width} {look:?}");
            let stop = page.area("action-stop").unwrap().center();
            page.press(stop, 1);
            page.press(stop, 2);
            let calls = page.calls();
            assert!(
                !calls.iter().any(|call| matches!(call, Open(_) | Confirm)),
                "{calls:?}"
            );
        }
    }
}

#[gpui_kit::test]
fn open_terminal_leads_to_the_tab_and_starts_no_shell(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, &["web"]);
    page.select("web");
    page.report(reading());
    let shown = page.click("open-terminal");
    assert_eq!(page.calls(), [Open(on("web"))]);
    assert!(page.area("open-shell").is_some());
    assert!(
        focused(&shown).starts_with("Open shell"),
        "{}",
        focused(&shown)
    );
    page.keys("enter");
    assert_eq!(page.calls(), [Shell]);

    // Where no shell can open there is nothing to press.
    let mut page = Page::of(cx, vec![listed("default", "web", "Stopped")]);
    page.select("web");
    page.click("open-terminal");
    assert_eq!(page.calls(), []);
}

/// The button says it to assistive technology, and the panel shows it once.
#[gpui_kit::test]
fn a_disabled_open_terminal_says_why(cx: &mut TestAppContext) {
    let name = |shown: &str| {
        let mut found = offered(shown);
        found.retain(|label| label.starts_with("Open terminal of"));
        assert_eq!(found.len(), 1, "{found:?}");
        found.remove(0)
    };
    let mut page = Page::new(cx, &["web"]);
    assert_eq!(name(&page.select("web")), format!("Open terminal of {WEB}"));
    assert_eq!(page.area("terminal-reason"), None);
    for (status, why, area) in [
        // The state of the reading says it.
        (
            "Stopped",
            "The instance is not running. Its status is Stopped.",
            "panel-reading",
        ),
        // The reason for the missing actions says it.
        ("Frozen", "The instance is paused.", "action-reason"),
    ] {
        let row = listed("default", "web", status);
        let shown = page.change(|product| product.roster.upsert(vec![row]));
        assert_eq!(name(&shown), format!("Open terminal of {WEB}. {why}"));
        assert!(page.area(area).is_some(), "{status}");
        assert_eq!(page.area("terminal-reason"), None, "{status}");
    }
    // Nothing else says it: the actions are missing for another reason.
    let mut row = listed("default", "web", "Frozen");
    row.kind = "other".into();
    let shown = page.change(|product| product.roster.upsert(vec![row]));
    let why = "No terminal. The instance is paused.";
    assert!(labels(&shown, "Group").contains(&why.into()), "{shown}");
    assert!(page.area("terminal-reason").is_some());
    let row = listed("default", "web", "Running");
    page.change(|product| product.roster.upsert(vec![row]));
    let lost = page.change(|product| product.roster.outdated(observation::Outdated::Interrupted));
    let why = "The list of instances is not current.";
    assert_eq!(name(&lost), format!("Open terminal of {WEB}. {why}"));
    assert!(page.area("action-reason").is_some());
    assert_eq!(page.area("terminal-reason"), None);
}

#[gpui_kit::test]
fn tab_goes_from_the_instances_to_the_details(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, &["db", "web"]);
    let shown = page.select("web");
    let mut order = Vec::new();
    for _ in 0..4 {
        order.push(page.tab());
    }
    let names = ["Open terminal of", "Open", "Restart", "Stop"].map(|v| format!("{v} {WEB}"));
    assert_eq!(order, names);
    let nodes = nodes(&shown);
    let details = nodes.iter().filter(|node| node["label"] == "Details");
    assert_eq!(
        details.map(|node| node["role"].clone()).collect::<Vec<_>>(),
        ["Group"]
    );
}

#[gpui_kit::test]
fn the_smallest_window_has_room_for_all_of_it(cx: &mut TestAppContext) {
    let long = "a-long-name-".repeat(5);
    let names = ["db", "web", long.as_str()];
    let mut page = Page::new(cx, &names);
    page.resize(800., 540.);
    for look in ["show-tiles", "show-list"] {
        page.click(look);
        for (at, name) in ["a-long", "db", "web"].into_iter().enumerate() {
            // The first of the list can be the long one.
            let rows = page.projects(|view, _, _| view.instances.rows().unwrap());
            let at = rows
                .iter()
                .position(|r| r.name.starts_with(name))
                .unwrap_or(at);
            page.focus_list();
            page.keys("home");
            for _ in 0..at {
                page.keys(if look == "show-list" { "down" } else { "right" });
            }
            page.report(reading());
            let panel = page.area("details-panel").unwrap();
            assert_eq!(panel.size.width, px(DetailsPanel::WIDTH));
            assert_eq!((panel.right(), panel.bottom()), (px(800.), px(540.)));
            let list = page.area("instances").unwrap();
            assert!(list.right() <= panel.left(), "{list:?} {panel:?}");
            if look == "show-list" {
                // The name and the state.
                assert!(page.area(&format!("instance-cell-{at}-1")).is_some());
                assert!(page.area(&format!("instance-cell-{at}-2")).is_none());
            }
            // Each button comes into view with the focus.
            page.click("action-stop");
            page.checked(Ok(subject("Running")));
            for id in ["action-cancel", "action-confirm"] {
                tree(page.w);
                let button = page.area(id).unwrap();
                let inside = button.top() >= panel.top() && button.bottom() <= panel.bottom();
                assert!(inside && button.right() <= panel.right(), "{id} {button:?}");
                page.tab();
            }
            page.keys("escape");
        }
        page.keys("escape");
    }
}

#[test]
fn words_say_each_thing_once() {
    let mut words = Words::default();
    let mut say = |page: &str, step: Option<&str>| {
        let said = words.say(page.into(), step.map(str::to_owned));
        (said, words.speaks())
    };
    assert_eq!(say("Live list.", None), ("Live list.".into(), false));
    assert_eq!(say("Live list.", Some("web.")), ("web.".into(), true));
    assert_eq!(say("Live list.", Some("web.")), ("web.".into(), true));
    // The page has said its own already.
    assert_eq!(say("Live list.", None), (String::new(), false));
    assert_eq!(say("Lost.", None), ("Lost.".into(), false));
}
