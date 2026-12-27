use super::*;
use crate::tests::{activate, observe, tree};
use gpui_kit::{TestAppContext, VisualTestContext, component::ThemeMode, size};
use observation::{Event, Health, Observation, PROTOCOL, Snapshot, Update};
use std::{
    cell::{Cell, RefCell},
    task::{Poll, Waker},
};

/// One reply the test completes by hand. Dropping it records cancellation.
#[derive(Default)]
struct Slot {
    value: RefCell<Option<Registration>>,
    waker: RefCell<Option<Waker>>,
    dropped: Cell<bool>,
}

impl Slot {
    fn reply(&self, registration: Registration) {
        self.value.replace(Some(registration));
        if let Some(waker) = self.waker.take() {
            waker.wake();
        }
    }
}

struct Pending(Rc<Slot>);

impl Future for Pending {
    type Output = Registration;
    fn poll(self: Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> Poll<Registration> {
        match self.0.value.take() {
            Some(value) => Poll::Ready(value),
            None => {
                self.0.waker.replace(Some(cx.waker().clone()));
                Poll::Pending
            }
        }
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.0.dropped.set(true);
    }
}

/// Records each request. `answer` completes new requests immediately.
#[derive(Default)]
struct Helper {
    replies: RefCell<Vec<Rc<Slot>>>,
    answer: RefCell<Option<Registration>>,
}

impl Helper {
    fn new() -> Rc<Self> {
        Rc::default()
    }

    fn answering(registration: Registration) -> Rc<Self> {
        let helper = Self::new();
        helper.answer.replace(Some(registration));
        helper
    }

    fn calls(&self) -> usize {
        self.replies.borrow().len()
    }

    fn last(&self) -> Rc<Slot> {
        self.replies.borrow().last().unwrap().clone()
    }

    fn installation(self: &Rc<Self>, location: Location) -> Installation {
        let helper = self.clone();
        Installation {
            location,
            inspect: Some(Rc::new(move || {
                let slot = Rc::new(Slot::default());
                slot.value.replace(helper.answer.borrow().clone());
                helper.replies.borrow_mut().push(slot.clone());
                Box::pin(Pending(slot))
            })),
        }
    }
}

fn live(target: &str) -> Observation {
    observe(Event::Authenticated(Snapshot {
        principal: "owner".into(),
        target: target.into(),
        protocol: PROTOCOL,
        health: Health::Ready,
        access_history: true,
    }))
}

/// The window of Settings, on This Mac.
fn open(
    cx: &mut TestAppContext,
    obs: Observation,
    installation: Installation,
) -> (Entity<Workspace>, VisualTestContext) {
    cx.update(crate::initialize);
    let (view, w) = cx.add_window_view(|w, cx| {
        let mut view = Workspace::new(obs, w, cx);
        view.bind(w, cx, |_, _| {});
        view.present(installation, cx);
        view.offer_settings(|_| {}, cx);
        view
    });
    w.run_until_parked();
    let before = w.windows();
    view.update(w, |view, cx| {
        view.open_settings(Some(crate::settings::Tab::ThisMac), cx)
    });
    w.run_until_parked();
    let settings = w.windows().into_iter();
    let settings = settings.filter(|window| !before.contains(window)).last();
    let mut w = VisualTestContext::from_window(settings.unwrap(), w);
    w.simulate_accessibility_activation();
    w.update(|w, _| w.activate_window());
    (view, w)
}

/// The tabs, then the check, the only button on this page.
fn focus_check(w: &mut VisualTestContext) {
    for _ in 0..4 {
        if on_check(w) {
            return;
        }
        activate(w, "tab");
    }
    panic!("Tab does not reach the check");
}

/// The check has the focus.
fn on_check(w: &mut VisualTestContext) -> bool {
    let dump: serde_json::Value = serde_json::from_str(&tree(w)).unwrap();
    let focused = dump["gpui_focus"].as_str().unwrap_or_default();
    let label = &dump["nodes"][focused]["aria"]["label"];
    label.as_str().unwrap_or_default().starts_with("Check")
}

/// Every button the window offers. None of them may change a runtime.
fn buttons(tree: &str) -> Vec<String> {
    let dump: serde_json::Value = serde_json::from_str(tree).unwrap();
    let mut labels = dump["nodes"]
        .as_object()
        .unwrap()
        .values()
        .filter(|n| n["aria"]["role"] == "Button")
        .map(|n| n["aria"]["label"].as_str().unwrap_or_default().to_owned())
        .collect::<Vec<_>>();
    labels.sort();
    labels
}

fn assert_read_only(labels: &str) {
    for button in buttons(labels) {
        assert!(
            ["Check installation", "Checking installation",].contains(&button.as_str()),
            "unexpected action {button:?}"
        );
    }
}

const LOCATIONS: [(Location, &str); 8] = [
    (Location::System, "In Applications"),
    (Location::Account, "In your Applications folder"),
    (Location::NotBundled, "Not running as the Macus app"),
    (Location::Translocated, "Running from a temporary copy"),
    (Location::ReadOnlyVolume, "On a read-only volume"),
    (Location::MountedVolume, "On a separately mounted volume"),
    (Location::OutsideApplications, "Outside Applications"),
    (Location::Uncertain, "Location not confirmed"),
];

#[gpui_kit::test]
fn every_location_is_explained_connected_or_not(cx: &mut TestAppContext) {
    for (location, title) in LOCATIONS {
        for obs in [
            live("Host A"),
            observe(Event::Offline),
            observe(Event::Missing),
        ] {
            let helper = Helper::new();
            let (_, mut w) = open(cx, obs, helper.installation(location));
            let w = &mut w;
            let labels = tree(w);
            assert!(labels.contains(&format!("Location: {title}")), "{labels}");
            assert!(labels.contains("Registration: Not checked"));
            assert!(labels.contains("Check installation"));
            let warned = w.debug_bounds("location-warning").is_some();
            assert_eq!(warned, !location.stable(), "{title}");
            if !location.stable() {
                assert!(labels.contains("Move Macus to the Applications folder and reopen it."));
            }
            assert_read_only(&labels);
            assert_eq!(helper.calls(), 0);
        }
    }
}

#[gpui_kit::test]
fn every_registration_is_identified_from_the_keyboard_in_both_themes(cx: &mut TestAppContext) {
    let homebrew = "/opt/homebrew/opt/macus/bin/macus";
    let other = "/usr/local/src/macus/.build/release/macus";
    let missing = "/Users/example/Downloads/Macus.app/Contents/Helpers/macus";
    let cases = [
        (Registration::None, "No registered services", None),
        (Registration::Current, "Registered by this copy", None),
        (
            Registration::Homebrew(homebrew.into()),
            "Registered by Homebrew",
            Some(homebrew),
        ),
        (
            Registration::Other(other.into()),
            "Registered by another installation",
            Some(other),
        ),
        (
            Registration::MissingBundle(missing.into()),
            "Registered by a missing copy",
            Some(missing),
        ),
        (
            Registration::Unavailable(Unavailable::Incompatible),
            "Check unavailable",
            None,
        ),
        (
            Registration::Unavailable(Unavailable::Inconsistent),
            "Ownership unknown",
            None,
        ),
        (
            Registration::Unavailable(Unavailable::Failed),
            "Check failed",
            None,
        ),
    ];
    for (registration, title, path) in cases {
        for obs in [live("Host A"), observe(Event::Offline)] {
            let helper = Helper::answering(registration.clone());
            // A refused location still allows the read-only check.
            let (view, mut w) = open(cx, obs, helper.installation(Location::ReadOnlyVolume));
            let w = &mut w;
            w.simulate_resize(size(px(800.), px(540.)));
            tree(w);
            focus_check(w);
            for mode in [ThemeMode::Dark, ThemeMode::Light] {
                w.update(|_, cx| theme::apply(cx, mode, None));
                tree(w);
                assert!(on_check(w));
                w.update(|_, cx| {
                    // Kit draws its ring around the focused button.
                    assert!(gpui_kit::component::ActiveTheme::theme(cx).focus_ring);
                });
                let button = w.debug_bounds("check-installation").unwrap();
                assert!(
                    button.top() > px(40.) && button.bottom() <= px(540.),
                    "{button:?}"
                );
            }
            activate(w, "enter");
            let labels = tree(w);
            assert_eq!(helper.calls(), 1);
            assert!(
                labels.contains(&format!("Registration: {title}")),
                "{labels}"
            );
            assert!(labels.contains(&format!(
                "Location: On a read-only volume. Registration: {title}."
            )));
            match path {
                Some(path) => assert!(labels.contains(&format!("Registered executable: {path}"))),
                None => assert!(!labels.contains("Registered executable")),
            }
            assert_read_only(&labels);
            w.update(|_, cx| assert!(!view.read(cx).check.eligible()));
            // Unavailable results offer a retry.
            activate(w, "space");
            assert_eq!(helper.calls(), 2);
        }
    }
}

#[gpui_kit::test]
fn launch_observation_and_reconnect_start_no_inspection(cx: &mut TestAppContext) {
    let helper = Helper::new();
    let mut obs = Observation::new(observation::Product::Macus, "Studio");
    let first = obs.begin();
    let (view, mut w) = open(cx, obs.clone(), helper.installation(Location::System));
    let w = &mut w;
    let snapshot = Snapshot {
        principal: "owner".into(),
        target: "Studio host".into(),
        protocol: PROTOCOL,
        health: Health::Ready,
        access_history: true,
    };
    let send = |w: &mut VisualTestContext, obs: &Observation| {
        view.update(w, |v, cx| {
            v.receive(
                Update {
                    observation: obs.clone(),
                    detail: String::new(),
                    restricted: false,
                    access: None,
                    instances: None,
                    opened: None,
                },
                cx,
            )
        });
        tree(w);
    };
    obs.apply(&first, Event::Authenticated(snapshot.clone()));
    send(w, &obs);
    obs.apply(&first, Event::Offline);
    send(w, &obs);
    let retry = obs.begin();
    send(w, &obs);
    obs.apply(&retry, Event::Authenticated(snapshot));
    send(w, &obs);
    let settings = w.update(|w, _| w.window_handle());
    let main = w.windows().into_iter().find(|window| *window != settings);
    let main = &mut VisualTestContext::from_window(main.unwrap(), w);
    main.simulate_accessibility_activation();
    for page in [Page::Now, Page::History, Page::Now] {
        main.update(|window, cx| view.update(cx, |v, cx| v.select(page, window, cx)));
        tree(main);
    }
    let labels = tree(w);
    assert!(labels.contains("Registration: Not checked"), "{labels}");
    assert_eq!(helper.calls(), 0);
    focus_check(w);
    activate(w, "enter");
    assert_eq!(helper.calls(), 1);
}

#[gpui_kit::test]
fn duplicate_requests_cannot_overlap_and_retry_clears_the_result(cx: &mut TestAppContext) {
    let helper = Helper::new();
    let (view, mut w) = open(cx, live("Host A"), helper.installation(Location::Account));
    let w = &mut w;
    focus_check(w);
    activate(w, "enter");
    let checking = tree(w);
    assert!(
        checking.contains("Registration: Checking") && checking.contains("Checking installation")
    );
    activate(w, "enter");
    activate(w, "space");
    view.update(w, |v, cx| v.request_check(cx));
    assert_eq!(helper.calls(), 1);
    helper.last().reply(Registration::Current);
    w.run_until_parked();
    let done = tree(w);
    assert!(
        done.contains("Registration: Registered by this copy"),
        "{done}"
    );
    w.update(|_, cx| assert!(view.read(cx).check.eligible()));
    assert!(on_check(w));
    activate(w, "enter");
    assert_eq!(helper.calls(), 2);
    let retry = tree(w);
    assert!(!retry.contains("Registered by this copy") && retry.contains("Registration: Checking"));
    w.update(|_, cx| assert!(!view.read(cx).check.eligible()));
    helper
        .last()
        .reply(Registration::Unavailable(Unavailable::Failed));
    w.run_until_parked();
    assert!(tree(w).contains("Registration: Check failed"));
    w.update(|_, cx| assert!(!view.read(cx).check.eligible()));
}

#[gpui_kit::test]
fn context_changes_cancel_work_and_ignore_late_replies(cx: &mut TestAppContext) {
    let helper = Helper::new();
    let (view, mut w) = open(cx, live("Host A"), helper.installation(Location::System));
    let w = &mut w;
    focus_check(w);
    activate(w, "enter");
    helper.last().reply(Registration::None);
    w.run_until_parked();
    w.update(|_, cx| assert!(view.read(cx).check.eligible()));

    // A new target of the same selection clears the result and cancels work.
    activate(w, "enter");
    let first = helper.last();
    let token = view.read_with(w, |v, _| v.check.token);
    view.update(w, |v, cx| v.replace(live("Host B"), cx));
    w.run_until_parked();
    assert!(first.dropped.get());
    first.reply(Registration::Current);
    view.update(w, |v, cx| v.finish_check(token, Registration::Current, cx));
    let labels = tree(w);
    assert!(labels.contains("Registration: Not checked"), "{labels}");
    w.update(|_, cx| assert!(!view.read(cx).check.eligible()));

    // Another selection forgets the request bound to the old one.
    focus_check(w);
    activate(w, "enter");
    let second = helper.last();
    let token = view.read_with(w, |v, _| v.check.token);
    let mut other = Observation::new(observation::Product::Macus, "Other state");
    other.begin();
    view.update(w, |v, cx| v.replace(other, cx));
    w.run_until_parked();
    assert!(second.dropped.get());
    second.reply(Registration::Current);
    view.update(w, |v, cx| v.finish_check(token, Registration::Current, cx));
    w.run_until_parked();
    let labels = tree(w);
    assert!(
        labels.contains("Registration: Cannot be checked"),
        "{labels}"
    );
    assert!(!labels.contains("Check installation") && !labels.contains("Registered by"));
    view.update(w, |v, cx| v.request_check(cx));
    assert_eq!(helper.calls(), 3);
    w.update(|_, cx| assert!(!view.read(cx).check.eligible()));
}

#[gpui_kit::test]
fn a_new_target_after_a_reconnect_without_a_snapshot_resets(cx: &mut TestAppContext) {
    let helper = Helper::new();
    let (view, mut w) = open(cx, live("Host A"), helper.installation(Location::System));
    let w = &mut w;
    focus_check(w);
    activate(w, "enter");
    helper.last().reply(Registration::None);
    w.run_until_parked();

    // Reconnecting to the same target keeps the result.
    view.update(w, |v, cx| v.replace(observe(Event::Offline), cx));
    assert!(view.read_with(w, |v, _| v.observation.snapshot().is_none()));
    view.update(w, |v, cx| v.replace(live("Host A"), cx));
    w.update(|_, cx| assert!(view.read(cx).check.eligible()));

    // A check pending through an update without a snapshot is still bound
    // to Host A, so Host B cancels it and clears the result.
    activate(w, "enter");
    let pending = helper.last();
    let token = view.read_with(w, |v, _| v.check.token);
    view.update(w, |v, cx| v.replace(observe(Event::Offline), cx));
    w.run_until_parked();
    assert!(!pending.dropped.get());
    view.update(w, |v, cx| v.replace(live("Host B"), cx));
    w.run_until_parked();
    assert!(pending.dropped.get());
    pending.reply(Registration::Current);
    view.update(w, |v, cx| v.finish_check(token, Registration::Current, cx));
    let labels = tree(w);
    assert!(labels.contains("Registration: Not checked"), "{labels}");
    w.update(|_, cx| assert!(!view.read(cx).check.eligible()));
}

#[gpui_kit::test]
fn disposal_cancels_the_check(cx: &mut TestAppContext) {
    let helper = Helper::new();
    let (view, mut w) = open(cx, live("Host A"), helper.installation(Location::System));
    let w = &mut w;
    focus_check(w);
    activate(w, "enter");
    let pending = helper.last();
    assert!(!pending.dropped.get());
    drop(view);
    // Settings and the main window show the same installation.
    for window in w.windows() {
        let _ = window.update(w, |_, w, _| w.remove_window());
    }
    cx.run_until_parked();
    assert!(pending.dropped.get());
    pending.reply(Registration::Current);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn non_default_selections_offer_no_check(cx: &mut TestAppContext) {
    let (view, mut w) = open(
        cx,
        live("Host A"),
        Installation {
            location: Location::System,
            inspect: None,
        },
    );
    let w = &mut w;
    let labels = tree(w);
    assert!(
        labels.contains("Registration: Cannot be checked"),
        "{labels}"
    );
    assert!(labels.contains("Only the default state can be checked"));
    assert!(!labels.contains("Check installation"));
    assert!(w.debug_bounds("check-installation").is_none());
    assert_read_only(&labels);
    view.update(w, |v, cx| v.request_check(cx));
    w.update(|_, cx| {
        assert!(!view.read(cx).check.pending() && !view.read(cx).check.eligible());
    });
}

#[gpui_kit::test]
fn without_installation_facts_nothing_is_shown(cx: &mut TestAppContext) {
    cx.update(crate::initialize);
    let (_, w) = cx.add_window_view(|w, cx| Workspace::new(live("Host A"), w, cx));
    w.simulate_accessibility_activation();
    let labels = tree(w);
    assert!(!labels.contains("App installation") && !labels.contains("Check installation"));
    assert!(w.debug_bounds("location-warning").is_none());
}
