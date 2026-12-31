//! All instances here are invented. The product's own rules decide, without a
//! connection.
use super::*;
use crate::tests::{activate, observe, tree};
use gpui_kit::{TestAppContext, VisualTestContext};
use observation::{
    Address, Details, Event, Opened, Outdated, PROTOCOL, Process, Reading, Report, Resources,
    Roster, Snapshot, Update, Visit,
};
use std::{
    cell::RefCell,
    time::{Duration, SystemTime},
};

type Cx<'a> = &'a mut VisualTestContext;

/// What the page asked of the product.
#[derive(Clone, Debug, PartialEq)]
enum Call {
    Ask(InstanceKey, Action),
    Confirm(u64),
    Dismiss,
}

#[derive(Default)]
struct Product {
    roster: Roster,
    visit: Option<Visit>,
    actions: Actions,
    asked: u64,
    calls: Vec<Call>,
}

const NOW: SystemTime = SystemTime::UNIX_EPOCH;

fn key(name: &str) -> InstanceKey {
    ("default".into(), name.into())
}

fn listed(project: &str, name: &str, kind: &str, status: &str) -> Instance {
    Instance {
        project: project.into(),
        name: name.into(),
        kind: kind.into(),
        status: status.into(),
        image: None,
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

fn reading(count: u64) -> Reading {
    let process = |pid| Process {
        pid,
        parent: 0,
        name: "worker".into(),
        state: "S".into(),
        started_at: None,
        cpu_seconds: 0.,
        memory: 0,
        details: Details::new(vec!["worker".into()], None),
    };
    let none: Vec<Address> = vec![];
    Reading::new(
        (1..=count).map(process).collect(),
        count,
        none,
        Resources::default(),
    )
}

struct Page<'a> {
    view: Entity<Workspace>,
    product: Rc<RefCell<Product>>,
    w: Cx<'a>,
}

impl<'a> Page<'a> {
    /// The page of `default/web`, in this status.
    fn new(cx: &'a mut TestAppContext, status: &str) -> Self {
        Self::of(cx, listed("default", "web", "container", status))
    }

    fn of(cx: &'a mut TestAppContext, instance: Instance) -> Self {
        cx.update(crate::initialize);
        let product = Rc::new(RefCell::new(Product::default()));
        let other = listed("default", "other", "container", "Running");
        let opened = instance.key();
        product.borrow_mut().roster.complete(vec![instance, other]);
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
                let visits = owner.clone();
                view.offer_instances(
                    || {},
                    move |key| {
                        let mut product = visits.borrow_mut();
                        product.actions.leave();
                        product.visit = key.map(Visit::new);
                    },
                    cx,
                );
                let (ask, confirm, dismiss) = (owner.clone(), owner.clone(), owner.clone());
                view.offer_actions(
                    move |key, action| {
                        let product = &mut *ask.borrow_mut();
                        product.asked += 1;
                        product.calls.push(Call::Ask(key.clone(), action));
                        let id = product.asked;
                        product.actions.ask(id, key, action, &product.roster);
                        id
                    },
                    move |id| {
                        let product = &mut *confirm.borrow_mut();
                        product.calls.push(Call::Confirm(id));
                        product.actions.confirm(id);
                    },
                    move || {
                        let product = &mut *dismiss.borrow_mut();
                        product.calls.push(Call::Dismiss);
                        product.actions.dismiss();
                    },
                    cx,
                );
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
        page.show();
        page.open(&opened);
        page
    }

    fn open(&mut self, key: &InstanceKey) -> String {
        let view = self.view.clone();
        let rows = self.product.borrow().roster.snapshot().rows;
        let row = rows.iter().find(|row| row.key() == *key).unwrap().clone();
        self.w.update(|w, cx| {
            let view = view.read(cx).projects.clone();
            view.update(cx, |view, cx| {
                view.open_listed(row, w, cx);
            })
        });
        self.show()
    }

    /// Send the product's state to the window.
    fn show(&mut self) -> String {
        let product = self.product.clone();
        let product = &mut *product.borrow_mut();
        product.actions.follow(&product.roster);
        if let Some(visit) = &mut product.visit {
            visit.follow(&product.roster, NOW);
        }
        let observation = self
            .view
            .read_with(self.w, |view, _| view.observation.clone());
        let update = Update {
            observation,
            detail: String::new(),
            restricted: false,
            access: None,
            instances: Some(product.roster.snapshot()),
            opened: product
                .visit
                .as_ref()
                .map(|visit| -> Opened { visit.snapshot() }),
        };
        let actions = product.actions.clone();
        let view = self.view.clone();
        self.w.update(|w, cx| {
            view.update(cx, |view, cx| {
                view.receive(update, cx);
                view.receive_actions(actions, w, cx);
            })
        });
        self.settle()
    }

    /// Close animations are short, and time stands still in tests.
    fn settle(&mut self) -> String {
        tree(self.w);
        self.w.executor().advance_clock(Duration::from_secs(1));
        tree(self.w)
    }

    fn change(&mut self, change: impl FnOnce(&mut Product)) -> String {
        change(&mut self.product.borrow_mut());
        self.show()
    }

    fn status(&mut self, status: &str) -> String {
        let instance = listed("default", "web", "container", status);
        self.change(|product| product.roster.upsert(vec![instance]))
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
        }
        self.show()
    }

    fn click(&mut self, id: &'static str) -> String {
        let bounds = self.w.debug_bounds(id).unwrap_or_else(|| panic!("{id}"));
        self.w.simulate_click(bounds.center(), Default::default());
        self.show()
    }

    fn calls(&self) -> Vec<Call> {
        std::mem::take(&mut self.product.borrow_mut().calls)
    }

    fn focused(&mut self, pick: impl FnOnce(&Projects) -> FocusHandle) -> bool {
        let handle = self
            .view
            .read_with(self.w, |view, cx| pick(view.projects.read(cx)));
        self.w.update(|w, _| handle.is_focused(w))
    }

    fn focus(&mut self, pick: impl FnOnce(&Projects) -> FocusHandle) {
        let handle = self
            .view
            .read_with(self.w, |view, cx| pick(view.projects.read(cx)));
        self.w.update(|w, cx| w.focus(&handle, cx));
        tree(self.w);
    }

    /// Ask for an action and answer the read.
    fn ready(&mut self, id: &'static str, status: &str) -> String {
        self.click(id);
        self.checked(Ok(subject(status)))
    }

    /// Confirm a stop.
    fn stopping(&mut self) -> String {
        self.ready("action-stop", "Running");
        self.click("action-confirm")
    }
}

fn first(view: &Projects) -> FocusHandle {
    view.board.actions[0].clone()
}
fn second(view: &Projects) -> FocusHandle {
    view.board.actions[1].clone()
}
fn cancel(view: &Projects) -> FocusHandle {
    view.board.dialog.as_ref().unwrap().cancel.clone()
}
fn accept(view: &Projects) -> FocusHandle {
    view.board.dialog.as_ref().unwrap().accept.clone()
}
fn back(view: &Projects) -> FocusHandle {
    view.instances.opened.as_ref().unwrap().back().clone()
}

fn nodes(tree: &str) -> Vec<serde_json::Value> {
    let dump: serde_json::Value = serde_json::from_str(tree).unwrap();
    let nodes = dump["nodes"].as_object().unwrap();
    nodes.values().map(|node| node["aria"].clone()).collect()
}

fn labels(tree: &str, role: &str) -> Vec<String> {
    let nodes = nodes(tree).into_iter().filter(|node| node["role"] == role);
    nodes
        .map(|node| node["label"].as_str().unwrap_or_default().to_owned())
        .collect()
}

/// The buttons of this module, sorted.
fn buttons(tree: &str) -> Vec<String> {
    let ours = ["Start ", "Stop ", "Restart ", "Force ", "Dismiss"];
    let mut found = labels(tree, "Button");
    found.retain(|label| ours.iter().any(|start| label.starts_with(start)));
    found.sort();
    found
}

/// The description of a button, which says why it is disabled.
fn described(tree: &str, label: &str) -> Option<String> {
    let nodes = nodes(tree);
    let node = nodes.iter().find(|node| node["label"] == label).unwrap();
    node["description"].as_str().map(str::to_owned)
}

/// The dialog's title and text.
fn dialog(tree: &str) -> Option<(String, String)> {
    let nodes = nodes(tree);
    let node = nodes.iter().find(|node| node["role"] == "AlertDialog")?;
    let part = |name: &str| node[name].as_str().unwrap_or_default().to_owned();
    Some((part("label"), part("description")))
}

fn said(tree: &str) -> String {
    let mut live = labels(tree, "Status");
    // The dialog has a region of its own while it is open.
    live.retain(|text| !text.is_empty());
    live.join(" | ")
}

const START: &str = "Start web in project default";
const STOP: &str = "Stop web in project default";
const RESTART: &str = "Restart web in project default";
const RESTART_OTHER: &str = "Restart other in project default";

// Buttons and reasons

#[gpui_kit::test]
fn each_status_offers_its_actions_or_a_reason(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Stopped");
    let changing = "The instance is changing.";
    let unknown = "This app does not know this status.";
    for (status, offered, reason) in [
        ("Stopped", &[START][..], None),
        ("Running", &[RESTART, STOP], None),
        ("Ready", &[RESTART, STOP], None),
        (
            "Frozen",
            &[],
            Some("The instance is paused. Use incus resume first."),
        ),
        (
            "Error",
            &[],
            Some("Incus reports an error. Use incus info to see it."),
        ),
        ("Starting", &[], Some(changing)),
        ("Stopping", &[], Some(changing)),
        ("Aborting", &[], Some(changing)),
        ("Freezing", &[], Some(changing)),
        ("Thawed", &[], Some(changing)),
        ("", &[], Some(unknown)),
        ("Dreaming", &[], Some(unknown)),
    ] {
        let shown = page.status(status);
        assert_eq!(buttons(&shown), offered, "{status}");
        for button in offered {
            assert_eq!(described(&shown, button), None);
        }
        assert_eq!(
            page.w.debug_bounds("action-reason").is_some(),
            reason.is_some()
        );
        if let Some(reason) = reason {
            assert!(labels(&shown, "Group").contains(&reason.into()), "{status}");
        }
    }
    assert_eq!(page.calls(), []);
}

#[gpui_kit::test]
fn docker_instances_offer_nothing(cx: &mut TestAppContext) {
    let engine = listed("macus-docker", "engine", "virtual-machine", "Running");
    let mut page = Page::of(cx, engine);
    let shown = page.show();
    assert!(buttons(&shown).is_empty());
    assert!(
        shown.contains("Docker manages this instance. Use the docker command to start or stop it.")
    );
    // Also while another instance is changing.
    let other = Subject {
        kind: "container".into(),
        ..subject("Running")
    };
    let shown = page.change(|product| {
        product
            .actions
            .ask(1, key("other"), Action::Stop, &product.roster);
        product.actions.checked(Ok(other));
        product.actions.confirm(1).unwrap();
    });
    assert!(buttons(&shown).is_empty());
    assert!(shown.contains("Docker manages this instance."));
    assert!(!shown.contains("Not available while"));
}

#[gpui_kit::test]
fn a_list_that_is_not_current_disables_the_actions(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    page.focus(second);
    for (why, reason) in [
        (
            Outdated::Interrupted,
            "Not available. The live list was interrupted.",
        ),
        (
            Outdated::Closed,
            "Not available. Incus is closed to clients, for example during an upgrade.",
        ),
    ] {
        let shown = page.change(|product| product.roster.outdated(why));
        assert_eq!(buttons(&shown), [RESTART, STOP]);
        for button in [RESTART, STOP] {
            assert_eq!(described(&shown, button).as_deref(), Some(reason));
        }
        page.click("action-stop");
        page.keys("enter");
        page.keys("space");
        assert_eq!(page.calls(), []);
    }
    // They come back with the list.
    let instance = listed("default", "web", "container", "Running");
    let shown = page.change(|product| product.roster.complete(vec![instance]));
    assert_eq!(described(&shown, STOP), None);
    page.click("action-stop");
    assert_eq!(page.calls(), [Call::Ask(key("web"), Action::Stop)]);
}

#[gpui_kit::test]
fn tab_reaches_the_actions_after_the_way_back(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    page.change(|p| {
        let visit = p.visit.as_mut().unwrap();
        visit.report(Report::Reading(reading(3)), NOW);
    });
    page.focus(back);
    page.keys("tab");
    assert!(page.focused(first));
    page.keys("tab");
    assert!(page.focused(second));
    page.keys("tab");
    assert!(!page.focused(first) && !page.focused(second) && !page.focused(back));
    // No other key does anything.
    page.focus(back);
    for keys in [
        "s",
        "r",
        "t",
        "f",
        "cmd-s",
        "cmd-r",
        "cmd-t",
        "cmd-.",
        "cmd-backspace",
        "delete",
        "backspace",
        "ctrl-s",
        "ctrl-r",
        "shift-s",
        "alt-s",
    ] {
        let shown = page.keys(keys);
        assert!(dialog(&shown).is_none(), "{keys}");
    }
    assert_eq!(page.calls(), []);
}

#[gpui_kit::test]
fn focus_moves_only_from_a_button_that_is_gone(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    // From Stop, which has no place any more, to the first action.
    page.focus(second);
    page.status("Stopped");
    assert!(page.focused(first));
    // Without an action, to the way back.
    page.status("Frozen");
    assert!(page.focused(back));
    // Elsewhere, focus stays.
    page.status("Running");
    assert!(page.focused(back));
    let overview = page
        .view
        .read_with(page.w, |view, _| view.focus(crate::Page::Now).clone());
    page.focus(|_| overview.clone());
    page.status("Stopped");
    assert!(page.focused(|_| overview));
}

#[gpui_kit::test]
fn without_the_offer_there_is_no_button(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    let view = page.view.clone();
    page.w.update(|_, cx| {
        let view = view.read(cx).projects.clone();
        view.update(cx, |view, cx| {
            view.board.control = None;
            cx.notify();
        })
    });
    let shown = page.show();
    assert!(buttons(&shown).is_empty() && page.w.debug_bounds("action-reason").is_none());
}

// Confirmation

#[gpui_kit::test]
fn the_confirmation_says_what_happens(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Stopped");
    let created = "Created 2023-11-14 22:13";
    let container = format!("Project default · Container · {created}");
    let machine = format!("Project default · Virtual machine · {created}");
    let ends =
        "Everything in it stops, including open terminals and connections. Its disk is kept.";
    let time = "It has 60 seconds to shut down.";
    let runs = "Its programs will run and use CPU and memory.";
    let plain = subject;
    let vm = |status| Subject {
        kind: "virtual-machine".into(),
        ..subject(status)
    };
    let saved = Subject {
        saved_memory: true,
        ..subject("Stopped")
    };
    let temporary = Subject {
        temporary: true,
        ..subject("Stopped")
    };
    for (id, answer, processes, title, lines) in [
        (
            "action-start",
            plain("Stopped"),
            0,
            "Start web?",
            vec![&container[..], runs],
        ),
        (
            "action-start",
            vm("Stopped"),
            0,
            "Start web?",
            vec![&machine, runs],
        ),
        (
            "action-start",
            saved,
            0,
            "Start web?",
            vec![&container, runs, "It continues from its saved memory."],
        ),
        (
            "action-start",
            temporary,
            0,
            "Start web?",
            vec![
                &container,
                runs,
                "It is temporary. Incus will delete it when it stops.",
            ],
        ),
        (
            "action-stop",
            plain("Running"),
            0,
            "Stop web?",
            vec![&container, ends, time],
        ),
        (
            "action-stop",
            plain("Running"),
            12,
            "Stop web?",
            vec![&container, ends, "It has 12 processes now.", time],
        ),
        (
            "action-stop",
            vm("Running"),
            1,
            "Stop web?",
            vec![&machine, ends, "It has 1 process now.", time],
        ),
        (
            "action-restart",
            plain("Running"),
            12,
            "Restart web?",
            vec![
                &container,
                ends,
                "It has 12 processes now.",
                time,
                "Then it starts again.",
            ],
        ),
    ] {
        page.status(&answer.status);
        page.change(|product| {
            let mut visit = Visit::new(key("web"));
            visit.follow(&product.roster, NOW);
            if processes > 0 {
                visit.report(Report::Reading(reading(processes)), NOW);
            }
            product.visit = Some(visit);
        });
        let checking = page.click(id);
        assert_eq!(
            dialog(&checking),
            Some((title.into(), "Checking web…".into()))
        );
        let ready = page.checked(Ok(answer));
        let (name, text) = dialog(&ready).unwrap();
        assert_eq!(name, title);
        let text: Vec<_> = text.lines().collect();
        assert_eq!(text.len(), lines.len(), "{text:?}");
        for (line, expected) in text.iter().zip(&lines) {
            assert!(line.starts_with(expected), "{line} / {expected}");
        }
        page.keys("escape");
    }
    // A reading that is not live does not count.
    page.status("Running");
    page.change(|product| {
        let visit = product.visit.as_mut().unwrap();
        visit.report(Report::Reading(reading(5)), NOW);
        visit.report(Report::Pending, NOW);
    });
    page.change(|product| {
        let visit = product.visit.as_mut().unwrap();
        visit.report(Report::Busy, NOW);
    });
    let ready = page.ready("action-stop", "Running");
    assert!(!dialog(&ready).unwrap().1.contains("processes now"));
}

#[gpui_kit::test]
fn only_the_confirm_button_confirms(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    // Each of these closes it at once.
    for keys in ["enter", "space", "escape"] {
        page.focus(second);
        let open = page.keys("enter");
        assert!(dialog(&open).is_some());
        assert!(page.focused(cancel));
        let closed = page.keys(keys);
        assert!(dialog(&closed).is_none(), "{keys}");
        assert!(page.focused(second), "{keys}");
        let asked = Call::Ask(key("web"), Action::Stop);
        assert_eq!(page.calls(), [asked, Call::Dismiss], "{keys}");
        // The page is still open.
        assert!(page.w.debug_bounds("back").is_some());
    }

    // The check can be over before the page hears of it.
    let stop = page.w.debug_bounds("action-stop").unwrap().center();
    page.w.simulate_click(stop, Default::default());
    assert!(page.focused(cancel));
    page.checked(Ok(subject("Running")));
    assert!(page.focused(cancel));
    page.keys("escape");
    page.calls();

    // While the app checks, Confirm takes neither focus nor a press.
    page.click("action-stop");
    page.click("action-confirm");
    page.keys("tab");
    assert!(!page.focused(accept));
    page.focus(cancel);
    let ready = page.checked(Ok(subject("Running")));
    assert!(page.focused(cancel) && dialog(&ready).is_some());
    assert_eq!(page.calls().len(), 1);

    // A click on the text leaves focus on Cancel. One outside does nothing.
    let mut text = page.w.debug_bounds("action-cancel").unwrap().center();
    text.x -= px(150.);
    page.w.simulate_click(text, Default::default());
    assert!(page.focused(cancel));
    page.w
        .simulate_click(gpui_kit::point(px(5.), px(300.)), Default::default());
    let still = page.show();
    assert!(dialog(&still).is_some());
    assert_eq!(page.calls(), []);

    // On the button, it confirms, once.
    page.focus(cancel);
    page.keys("tab");
    assert!(page.focused(accept));
    let closed = page.keys("enter enter");
    assert!(dialog(&closed).is_none());
    assert_eq!(page.calls(), [Call::Confirm(5)]);
}

/// The instance can change after the last state on the page and before the
/// product gets the confirmation. The owner must see that nothing was sent.
#[gpui_kit::test]
fn a_confirmation_that_comes_too_late_says_so(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    // An earlier result must not stand in for this one.
    page.stopping();
    page.finish(Outcome::Done);
    page.ready("action-stop", "Running");
    page.calls();
    {
        let product = &mut *page.product.borrow_mut();
        let removed = [key("web")];
        product.roster.remove(&removed);
        product.actions.follow(&product.roster);
    }
    page.focus(|view| view.board.dialog.as_ref().unwrap().accept.clone());
    let late = page.keys("enter");
    assert_eq!(page.calls(), [Call::Confirm(2)]);
    assert!(dialog(&late).is_none());
    let expected = "web in project default was not stopped. web in project default was removed or renamed. Nothing was sent.";
    assert_eq!(said(&late), expected);
    // It stays until the owner has read it.
    let title = "web was not stopped".to_string();
    assert!(labels(&page.show(), "Group").contains(&title));
    let read = page.click("action-dismiss");
    assert!(!labels(&read, "Group").contains(&title));
    assert!(!labels(&page.show(), "Group").contains(&title));
}

/// The product keeps only its newest state for the page. Leaving right after
/// the confirmation can hide the one with the reason.
#[gpui_kit::test]
fn leaving_does_not_lose_that_nothing_was_sent(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    page.stopping();
    page.finish(Outcome::Done);
    page.ready("action-stop", "Running");
    let before = page.product.borrow().actions.clone();
    {
        let product = &mut *page.product.borrow_mut();
        product.actions.lose(Blocked::NotCurrent, None);
    }
    page.focus(accept);
    activate(page.w, "enter");
    // News from before the confirmation does not bring the old result back.
    let view = page.view.clone();
    page.w.update(|w, cx| {
        view.update(cx, |view, cx| view.receive_actions(before, w, cx));
    });
    assert!(!said(&page.settle()).contains("was stopped"));
    assert!(page.w.debug_bounds("action-line").is_none());
    let left = page.click("back");
    assert!(page.product.borrow().actions.ask.is_none());
    let expected = "web in project default was not stopped. The live list is no longer current. Nothing was sent.";
    assert_eq!(said(&left), expected);
    assert!(page.w.debug_bounds("action-line").is_some());
}

/// The same name in another installation is another instance.
#[gpui_kit::test]
fn a_result_stays_with_its_installation(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    let unknown = Outcome::Unknown {
        accepted: true,
        status: None,
    };
    let note = "This was in the installation selected before.";
    for (outcome, title) in [
        (Outcome::Done, "web in project default was stopped"),
        (
            unknown,
            "Unknown whether web in project default was stopped",
        ),
    ] {
        page.status("Running");
        page.stopping();
        page.finish(outcome);
        assert!(page.w.debug_bounds("action-line").is_some());
        let other = page.change(|p| p.actions.lose(Blocked::OtherInstallation, None));
        // The open page has the same name, and shows nothing of it.
        assert!(page.w.debug_bounds("action-line").is_none());
        assert_eq!(buttons(&other), [RESTART, STOP]);
        assert!(said(&other).contains(note));
        // Nor does the next question speak of an earlier request.
        let ready = page.ready("action-stop", "Running");
        assert!(!dialog(&ready).unwrap().1.contains("An earlier request"));
        page.click("action-cancel");
        // Now says where it belongs, and nothing about its status today.
        page.status("Stopped");
        page.click("back");
        assert!(page.w.debug_bounds("action-line").is_none());
        let list = page.click("go-now");
        assert!(labels(&list, "Group").contains(&title.into()));
        assert!(list.contains(note) && !list.contains("It is stopped now."));
        page.click("action-dismiss");
        assert!(page.w.debug_bounds("action-line").is_none());
        page.open(&key("web"));
    }
}

#[gpui_kit::test]
fn a_new_action_replaces_what_was_not_sent(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    page.ready("action-stop", "Running");
    {
        let product = &mut *page.product.borrow_mut();
        product.actions.lose(Blocked::NotCurrent, None);
    }
    let late = page.click("action-confirm");
    assert!(said(&late).starts_with("web in project default was not stopped."));
    let running = page.stopping();
    assert!(said(&running).starts_with("Stopping web in project default."));
    let ended = page.finish(Outcome::Done);
    assert_eq!(said(&ended), "web in project default was stopped.");
}

/// News that is older than the confirmation does not answer it.
#[gpui_kit::test]
fn the_buttons_wait_for_the_answer_to_a_confirmation(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    let view = page.view.clone();
    // Nor does news that is older than the question close that.
    let nothing = page.product.borrow().actions.clone();
    let stop = page.w.debug_bounds("action-stop").unwrap().center();
    page.w.simulate_click(stop, Default::default());
    page.w.update(|w, cx| {
        view.update(cx, |view, cx| view.receive_actions(nothing, w, cx));
    });
    assert_eq!(dialog(&page.settle()).unwrap().1, "Checking web…");
    page.checked(Ok(subject("Running")));
    page.calls();
    let before = page.product.borrow().actions.clone();
    page.focus(|view| view.board.dialog.as_ref().unwrap().accept.clone());
    activate(page.w, "enter");
    page.w.update(|w, cx| {
        view.update(cx, |view, cx| view.receive_actions(before, w, cx));
    });
    page.settle();
    let stop = page.w.debug_bounds("action-stop").unwrap().center();
    page.w.simulate_click(stop, Default::default());
    assert_eq!(page.calls(), [Call::Confirm(1)]);
    let running = page.show();
    assert!(said(&running).starts_with("Stopping web in project default."));
    assert!(dialog(&running).is_none());
}

/// Kit fades a dialog out. The next one can open before that has ended.
#[gpui_kit::test]
fn a_closing_dialog_is_not_the_next_one(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    page.ready("action-stop", "Running");
    let confirm = page.w.debug_bounds("action-confirm").unwrap().center();
    let stop = page.w.debug_bounds("action-stop").unwrap().center();
    let restart = page.w.debug_bounds("action-restart").unwrap().center();
    activate(page.w, "escape");
    // A press on what is still visible of it does nothing.
    page.w.simulate_click(confirm, Default::default());
    tree(page.w);
    page.w.simulate_click(restart, Default::default());
    let both = tree(page.w);
    page.w.simulate_click(stop, Default::default());
    tree(page.w);
    assert!(both.contains("Restart web?"));
    let asked = |action| Call::Ask(key("web"), action);
    let calls = page.calls();
    assert_eq!(calls[..2], [asked(Action::Stop), Call::Dismiss]);
    assert!(!calls.iter().any(|call| matches!(call, Call::Confirm(_))));
}

/// Only a press on the open dialog counts, and only when it can be confirmed.
#[gpui_kit::test]
fn an_answer_belongs_to_one_dialog(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    let answer = |page: &mut Page, id, yes| {
        let view = page.view.clone();
        page.w.update(|w, cx| {
            let view = view.read(cx).projects.clone();
            view.update(cx, |view, cx| view.answer(id, yes, w, cx));
        });
    };
    page.ready("action-stop", "Running");
    page.keys("escape");
    page.click("action-restart");
    page.calls();
    // The new one is not checked yet.
    answer(&mut page, 2, true);
    page.checked(Ok(subject("Running")));
    // The old one has closed.
    answer(&mut page, 1, true);
    answer(&mut page, 1, false);
    assert!(dialog(&page.show()).is_some());
    // There is one at a time.
    let view = page.view.clone();
    page.w.update(|w, cx| {
        let view = view.read(cx).projects.clone();
        view.update(cx, |view, cx| {
            let from = view.board.actions[0].clone();
            view.ask_action(key("web"), Action::Stop, &from, w, cx)
        });
    });
    assert_eq!(page.calls(), []);
    answer(&mut page, 2, true);
    assert_eq!(page.calls(), [Call::Confirm(2)]);
}

/// The button that opened it can be gone when it closes.
#[gpui_kit::test]
fn focus_returns_to_a_place_that_is_there(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    page.focus(second);
    page.keys("enter");
    page.status("Frozen");
    let closed = page.keys("escape");
    assert!(dialog(&closed).is_none() && buttons(&closed).is_empty());
    assert!(page.focused(back));
}

#[gpui_kit::test]
fn a_double_click_confirms_once(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    page.ready("action-restart", "Running");
    let at = page.w.debug_bounds("action-confirm").unwrap().center();
    page.w.simulate_click(at, Default::default());
    page.w.simulate_click(at, Default::default());
    page.show();
    let asked = Call::Ask(key("web"), Action::Restart);
    assert_eq!(page.calls(), [asked, Call::Confirm(1)]);
}

#[gpui_kit::test]
fn the_dialog_names_its_buttons_for_assistive_technology(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    // One on the page, one in the dialog.
    let pressable = |tree: &str| {
        let nodes = nodes(tree).into_iter();
        let stop = nodes.filter(|node| node["label"] == STOP);
        let presses: Vec<_> = stop.map(|node| !node["on_action"].is_null()).collect();
        assert_eq!(presses.len(), 2);
        presses.into_iter().filter(|press| *press).count()
    };
    let checking = page.click("action-stop");
    assert_eq!(pressable(&checking), 1);
    let ready = page.checked(Ok(subject("Running")));
    assert_eq!(pressable(&ready), 2);
    assert!(labels(&ready, "Button").contains(&"Cancel".into()));
    assert!(said(&ready).contains("Everything in it stops"));
}

// One instance

#[gpui_kit::test]
fn the_dialog_never_becomes_available_again(cx: &mut TestAppContext) {
    type Change = fn(&mut Product);
    let web = |status| listed("default", "web", "container", status);
    let cases: [(Change, &str); 6] = [
        (
            |p| p.roster.remove(&[key("web")]),
            "web was removed or renamed. Nothing was sent.",
        ),
        (
            |p| {
                let stopped = listed("default", "web", "container", "Stopped");
                p.roster.upsert(vec![stopped]);
            },
            "The status of web no longer fits this action. Nothing was sent.",
        ),
        (
            |p| p.roster.outdated(Outdated::Interrupted),
            "The live list is no longer current. Nothing was sent.",
        ),
        (
            |p| p.actions.lose(Blocked::AccessRemoved, None),
            "Macus no longer trusts this app with workloads. Nothing was sent.",
        ),
        (
            |p| p.actions.lose(Blocked::OtherInstallation, None),
            "Another installation was selected. Nothing was sent.",
        ),
        // The product closed it for a reason the page did not get.
        (
            |p| p.actions.dismiss(),
            "This action is no longer offered for web. Nothing was sent.",
        ),
    ];
    let mut page = Page::new(cx, "Running");
    for (change, reason) in cases {
        for checked in [false, true] {
            let restore = vec![
                web("Running"),
                listed("default", "other", "container", "Running"),
            ];
            page.change(|p| {
                p.actions = Actions::default();
                p.roster.complete(restore.clone());
                p.visit = Some(Visit::new(key("web")));
            });
            page.click("action-stop");
            if checked {
                page.checked(Ok(subject("Running")));
                page.focus(accept);
            }
            let shown = page.change(change);
            assert_eq!(dialog(&shown), Some(("Stop web?".into(), reason.into())));
            // Focus does not stay on a button that can do nothing.
            assert!(page.focused(cancel), "{reason}");
            assert!(labels(&shown, "Button").contains(&"Close".into()));
            // Everything is as before, and it still cannot be confirmed.
            page.change(|p| {
                p.roster.complete(restore);
                p.actions.checked(Ok(subject("Running")));
            });
            // Not even if the product says so.
            let mut again = page.product.borrow().actions.clone();
            if let Some(ask) = &mut again.ask {
                ask.state = AskState::Ready(subject("Running"));
            }
            let view = page.view.clone();
            page.w.update(|w, cx| {
                view.update(cx, |view, cx| view.receive_actions(again, w, cx));
            });
            assert!(tree(page.w).contains(reason));
            page.calls();
            page.click("action-confirm");
            page.keys("tab enter");
            let calls = page.calls();
            assert!(
                !calls.iter().any(|call| matches!(call, Call::Confirm(_))),
                "{calls:?}"
            );
            if dialog(&page.show()).is_some() {
                page.click("action-cancel");
            }
            assert!(dialog(&page.show()).is_none());
        }
    }
}

#[gpui_kit::test]
fn a_refused_check_explains_itself(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    for (answer, reason) in [
        (
            Ok(Subject {
                temporary: true,
                ..subject("Running")
            }),
            "web is temporary. Incus deletes it when it stops, so Macus does not stop it here. Nothing was sent.",
        ),
        (
            Err(Blocked::Unreadable),
            "The app could not check web. Nothing was sent.",
        ),
        (
            Err(Blocked::Gone),
            "web was removed or renamed. Nothing was sent.",
        ),
    ] {
        page.click("action-restart");
        let shown = page.checked(answer);
        assert_eq!(dialog(&shown).unwrap().1, reason);
        assert!(said(&shown).ends_with(reason));
        page.click("action-confirm");
        page.click("action-cancel");
        let asked = Call::Ask(key("web"), Action::Restart);
        assert_eq!(page.calls(), [asked, Call::Dismiss]);
    }
}

#[gpui_kit::test]
fn hiding_the_window_closes_the_dialog(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    page.ready("action-stop", "Running");
    let view = page.view.clone();
    // The second time, there is nothing to close.
    for _ in 0..2 {
        page.w.update(|w, cx| {
            let view = view.read(cx).projects.clone();
            view.update(cx, |view, cx| view.cancel_action(w, cx));
        });
    }
    assert!(dialog(&page.show()).is_none());
    let asked = Call::Ask(key("web"), Action::Stop);
    assert_eq!(page.calls(), [asked, Call::Dismiss]);
}

/// The product no longer sees that the page is gone, so the view says so.
#[gpui_kit::test]
fn another_page_withdraws_the_question(cx: &mut TestAppContext) {
    for to in [crate::Page::Now, crate::Page::History] {
        let mut page = Page::new(cx, "Running");
        page.ready("action-stop", "Running");
        let view = page.view.clone();
        page.w
            .update(|w, cx| view.update(cx, |view, cx| view.select(to, w, cx)));
        let asked = Call::Ask(key("web"), Action::Stop);
        assert_eq!(page.calls(), [asked, Call::Dismiss]);
        // It stays, says so and can no longer be confirmed.
        assert!(
            dialog(&page.show())
                .unwrap()
                .1
                .contains("Nothing was sent.")
        );
        page.click("action-confirm");
        page.click("action-cancel");
        assert_eq!(page.calls(), [Call::Dismiss]);
        assert!(dialog(&page.show()).is_none());
    }
}

// Progress and results

#[gpui_kit::test]
fn other_news_is_said_during_an_action(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    let running = page.stopping();
    let step = "Stopping web in project default.";
    assert!(said(&running).starts_with(step));
    let news = page.status("Stopped");
    assert!(!said(&news).contains(step) && !said(&news).is_empty());
    // The step is not repeated after it.
    assert_eq!(said(&page.show()), said(&news));
    let ended = page.finish(Outcome::Done);
    assert_eq!(said(&ended), "web in project default was stopped.");
}

#[gpui_kit::test]
fn each_result_is_shown_and_said_once(cx: &mut TestAppContext) {
    let private = "cannot open example-device";
    let message = || Message::new(private);
    let quiet = "You can leave this page.";
    let mut page = Page::new(cx, "Running");
    for (outcome, title, body, shows) in [
        (
            Outcome::Done,
            "web in project default was stopped",
            "",
            false,
        ),
        (
            Outcome::NotSent(Blocked::NoConnection),
            "web in project default was not stopped",
            "The app could not reach Macus. Nothing was sent.",
            false,
        ),
        (
            Outcome::NotSent(Blocked::Replaced),
            "web in project default was not stopped",
            "web in project default is no longer the same instance, or it was changed. Nothing was sent.",
            false,
        ),
        (
            Outcome::Refused {
                gone: false,
                message: message(),
            },
            "Macus refused to stop web in project default",
            "Nothing changed.",
            true,
        ),
        (
            Outcome::Refused {
                gone: true,
                message: None,
            },
            "Macus refused to stop web in project default",
            "The instance no longer exists.",
            false,
        ),
        (
            Outcome::OutOfTime { force: false },
            "web in project default did not shut down in 60 seconds",
            "It may still stop later.",
            false,
        ),
        (
            Outcome::Failed(message()),
            "Incus could not stop web in project default",
            "",
            true,
        ),
        (
            Outcome::Unknown {
                accepted: false,
                status: Some("Stopped".into()),
            },
            "Unknown whether web in project default was stopped",
            "Macus may have received this request. The app did not send it again.",
            false,
        ),
        (
            Outcome::Unknown {
                accepted: true,
                status: None,
            },
            "Unknown whether web in project default was stopped",
            "Macus accepted this request, but the app does not know how it ended. It did not send it again.",
            false,
        ),
    ] {
        let progress = page.stopping();
        let words = said(&progress);
        assert!(words.starts_with("Stopping web in project default. It has 60 seconds"));
        assert!(words.ends_with(quiet));
        assert_eq!(
            described(&progress, STOP).unwrap(),
            "Not available while stopping web."
        );
        // It says so once. Other news of the page can come in between.
        assert_eq!(said(&page.show()), words);

        let ended = page.finish(outcome);
        let expected = [format!("{title}."), body.into()].join(" ");
        assert_eq!(said(&ended), expected.trim());
        // On its own page the title is short.
        let short = title.replace(" in project default", "");
        assert!(labels(&ended, "Group").contains(&short), "{short}");
        assert_eq!(ended.contains(private), shows, "{title}");
        assert!(!said(&ended).contains(private));
        assert_eq!(buttons(&ended), ["Dismiss this result", RESTART, STOP]);

        let read = page.click("action-dismiss");
        assert_eq!(buttons(&read), [RESTART, STOP]);
        assert!(!said(&read).contains(title));
        assert_eq!(page.calls().len(), 2);
    }
}

#[gpui_kit::test]
fn the_same_result_twice_is_shown_twice(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    for dismissed in [true, true, false, false] {
        page.ready("action-stop", "Running");
        let confirm = page.w.debug_bounds("action-confirm").unwrap().center();
        page.w.simulate_click(confirm, Default::default());
        // The last result is over at once.
        let confirmed = page.settle();
        assert!(page.w.debug_bounds("action-line").is_none());
        assert!(!said(&confirmed).contains("was stopped"));
        // The page can miss that the action ran.
        let ended = page.finish(Outcome::Done);
        assert!(said(&ended).contains("was stopped"));
        assert!(page.w.debug_bounds("action-line").is_some());
        if dismissed {
            page.click("action-dismiss");
            assert!(page.w.debug_bounds("action-line").is_none());
        }
    }
}

#[gpui_kit::test]
fn an_unknown_result_adds_what_the_list_says(cx: &mut TestAppContext) {
    let unknown = || Outcome::Unknown {
        accepted: true,
        status: None,
    };
    let mut page = Page::new(cx, "Running");
    page.stopping();
    assert!(!page.finish(unknown()).contains("It is stopped now."));
    assert!(page.status("Stopped").contains("It is stopped now."));
    // Not from a list that is out of date.
    let old = page.change(|p| p.roster.outdated(Outdated::Interrupted));
    assert!(!old.contains("It is stopped now."));
    let rows = vec![listed("default", "web", "container", "Stopped")];
    page.change(|p| p.roster.complete(rows));

    // The next confirmation mentions it, also after it was dismissed.
    page.click("action-dismiss");
    let ready = page.ready("action-start", "Stopped");
    assert!(
        dialog(&ready)
            .unwrap()
            .1
            .ends_with("An earlier request may still be running.")
    );
    page.click("action-confirm");
    page.finish(unknown());
    assert!(page.status("Running").contains("It is running now."));

    // The status cannot tell about a restart.
    page.ready("action-restart", "Running");
    page.click("action-confirm");
    let shown = page.finish(unknown());
    assert!(shown.contains("Started in the summary shows when it last started."));
    assert!(!shown.contains("It is running now."));
}

#[gpui_kit::test]
fn a_started_machine_may_still_boot(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Stopped");
    page.click("action-start");
    page.checked(Ok(Subject {
        kind: "virtual-machine".into(),
        ..subject("Stopped")
    }));
    let progress = page.click("action-confirm");
    assert_eq!(
        said(&progress),
        "Starting web in project default. You can leave this page."
    );
    let ended = page.finish(Outcome::Done);
    assert_eq!(
        said(&ended),
        "web in project default was started. The virtual machine may still be booting."
    );
}

#[gpui_kit::test]
fn the_list_shows_an_action_after_leaving(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    page.stopping();
    page.calls();
    // The other instance does not show it, but cannot be changed meanwhile.
    page.click("back");
    let other = page.open(&key("other"));
    assert!(page.w.debug_bounds("action-line").is_none());
    let label = "Stop other in project default";
    let busy = "Not available while stopping web in project default.";
    assert_eq!(described(&other, label).as_deref(), Some(busy));
    page.click("action-stop");
    assert_eq!(page.calls(), []);

    let list = page.click("back");
    let title = "Stopping web in project default";
    assert!(labels(&list, "Group").contains(&title.into()));
    // A change from another client does not end it.
    page.status("Frozen");
    let list = page.show();
    assert!(labels(&list, "Group").contains(&title.into()));
    let ended = page.finish(Outcome::OutOfTime { force: true });
    let title = "web in project default did not shut down in 60 seconds";
    assert!(labels(&ended, "Group").contains(&title.into()));
    // Leaving ended the offer to force it. The other one can be changed again.
    assert_eq!(
        buttons(&ended),
        ["Dismiss this result", RESTART_OTHER, label]
    );
    page.focus(|view| view.board.dismiss.clone());
    page.keys("enter");
    assert!(page.w.debug_bounds("action-line").is_none());
}

// Force

#[gpui_kit::test]
fn force_follows_only_a_clean_attempt_out_of_time(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    for (id, label, title, again) in [
        (
            "action-stop",
            "Force stop web in project default",
            "Force stop web?",
            false,
        ),
        (
            "action-restart",
            "Force restart web in project default",
            "Force restart web?",
            true,
        ),
    ] {
        page.ready(id, "Running");
        page.click("action-confirm");
        let ended = page.finish(Outcome::OutOfTime { force: true });
        assert!(buttons(&ended).contains(&label.into()));
        assert_eq!(said(&ended).contains("may not start again"), again);
        page.calls();

        page.click("action-force");
        let ready = page.checked(Ok(subject("Running")));
        let (name, text) = dialog(&ready).unwrap();
        assert_eq!(name, title);
        assert!(
            text.contains("It ends at once, as if the power was cut. Unsaved data may be lost.")
        );
        assert_eq!(text.contains("Then it starts again."), again);
        assert!(!text.contains("60 seconds"));
        assert!(page.focused(cancel));
        // It is not sent without its own confirmation.
        assert!(matches!(page.calls()[..], [Call::Ask(_, action)] if action.is_forced()));
        page.click("action-confirm");
        assert_eq!(page.calls().len(), 1);
        let ended = page.finish(Outcome::Done);
        let done = if again { "restarted" } else { "stopped" };
        assert_eq!(said(&ended), format!("web in project default was {done}."));
    }
}

#[gpui_kit::test]
fn the_buttons_of_a_result_come_into_view_with_the_focus(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    page.change(|p| {
        let visit = p.visit.as_mut().unwrap();
        visit.report(Report::Reading(reading(30)), NOW);
    });
    page.w
        .simulate_resize(gpui_kit::size(gpui_kit::px(800.), gpui_kit::px(540.)));
    page.stopping();
    page.finish(Outcome::OutOfTime { force: true });
    let top = |page: &mut Page| {
        let view = page.view.clone();
        page.w
            .update(|_, cx| view.read(cx).projects.read(cx).scroll.offset().y)
    };
    for pick in [
        (|view: &Projects| view.board.force.clone()) as fn(&Projects) -> FocusHandle,
        |view| view.board.dismiss.clone(),
    ] {
        page.focus(back);
        page.w.update(|_, cx| {
            let scroll = &page.view.read(cx).projects.read(cx).scroll;
            scroll.set_offset(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-90.)));
        });
        tree(page.w);
        assert!(top(&mut page) < gpui_kit::px(0.));
        page.focus(pick);
        assert_eq!(top(&mut page), gpui_kit::px(0.));
    }
}

#[gpui_kit::test]
fn the_offer_to_force_ends(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "Running");
    let offered = |shown: &str| {
        buttons(shown)
            .iter()
            .any(|label| label.starts_with("Force"))
    };
    // It stops after all. Focus was on the button.
    page.stopping();
    assert!(offered(&page.finish(Outcome::OutOfTime { force: true })));
    page.focus(|view| view.board.force.clone());
    let stopped = page.status("Stopped");
    assert!(!offered(&stopped) && buttons(&stopped).contains(&START.into()));
    assert!(page.focused(first));

    // It was dismissed, and stays so when the offer ends.
    page.status("Running");
    page.stopping();
    page.finish(Outcome::OutOfTime { force: true });
    page.click("action-dismiss");
    page.status("Stopped");
    assert!(page.w.debug_bounds("action-line").is_none());

    // The owner leaves and returns.
    page.status("Running");
    page.stopping();
    page.finish(Outcome::OutOfTime { force: true });
    page.click("back");
    assert!(!offered(&page.show()));
    assert!(!offered(&page.open(&key("web"))));

    // Without a current list it waits, like the other buttons.
    page.stopping();
    page.finish(Outcome::OutOfTime { force: true });
    let label = "Force stop web in project default";
    let old = page.change(|p| p.roster.outdated(Outdated::Interrupted));
    let reason = "Not available. The live list was interrupted.";
    assert_eq!(described(&old, label).as_deref(), Some(reason));
    page.calls();
    page.click("action-force");
    assert_eq!(page.calls(), []);
    let rows = vec![listed("default", "web", "container", "Running")];
    let back = page.change(|p| p.roster.complete(rows));
    assert_eq!(described(&back, label), None);
    page.click("action-force");
    let asked = Call::Ask(key("web"), Action::ForceStop);
    assert_eq!(page.calls(), [asked]);
    page.click("action-cancel");

    // Another failure offers nothing.
    page.stopping();
    assert!(!offered(&page.finish(Outcome::Failed(None))));
}

#[gpui_kit::test]
fn a_replaced_project_blocks_even_a_ready_instance_question(cx: &mut TestAppContext) {
    check_retired_question(cx, "shop");
}

#[gpui_kit::test]
fn omitting_a_project_blocks_even_a_ready_instance_question(cx: &mut TestAppContext) {
    check_retired_question(cx, "ci");
}

fn check_retired_question(cx: &mut TestAppContext, next: &str) {
    let mut page = Page::of(cx, listed("shop", "web", "container", "Running"));
    let catalog = |page: &mut Page, name: &str, id: &str| {
        let project = Workspace::agent_project(name, id);
        let view = page.view.clone();
        page.w.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.receive_agent_projects(vec![project], cx)
            })
        });
        page.settle()
    };
    catalog(&mut page, "shop", "first");
    page.ready("action-stop", "Running");
    page.focus(accept);
    let delayed = page.product.borrow().actions.clone();
    page.calls();
    let shown = catalog(&mut page, next, "second");
    assert_eq!(page.calls(), [Call::Dismiss]);
    assert!(page.product.borrow().visit.is_none());
    assert!(shown.contains("Nothing was sent."));
    assert!(page.focused(cancel));
    let view = page.view.clone();
    page.w
        .update(|w, cx| view.update(cx, |view, cx| view.receive_actions(delayed, w, cx)));
    assert!(page.settle().contains("Nothing was sent."));
    page.click("action-confirm");
    assert!(page.calls().is_empty());
}
