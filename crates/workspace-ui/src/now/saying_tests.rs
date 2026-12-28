//! Every fact here is invented. Nothing connects anywhere.
use super::super::tests::{SOME, button, heading, lost};
use super::*;
use crate::{
    sidebar::tests::{App, instance, live, snapshot},
    tests::{announced, labels, observe},
};
use gpui_kit::{TestAppContext, size};
use observation::{ConnectFailure, Event, Health, Observation, Outdated, Snapshot, Update};
use std::time::Duration;

const LOOK: &str = "Try Again";
const JOIN: &str = "Connect to workloads";

#[test]
fn the_sentence_counts_the_instances() {
    let rows = |running: usize, all: usize| -> InstanceRows {
        let row = |n: usize| {
            let mut row = instance("default", &format!("sample-{n}"));
            if n >= running {
                row.status = "Stopped".into();
            }
            Arc::new(row)
        };
        (0..all).map(row).collect::<Vec<_>>().into()
    };
    for (running, all, more, words) in [
        (1, 1, false, "Your one instance is running."),
        (0, 1, false, "Your one instance is not running."),
        (0, 3, false, "None of your 3 instances is running."),
        (1, 3, false, "1 of 3 instances is running."),
        (3, 3, false, "3 of 3 instances are running."),
        (0, 3, true, "0 of the first 3 instances are running."),
        (2, 3, true, "2 of the first 3 instances are running."),
    ] {
        assert_eq!(count(&rows(running, all), more), words);
    }
}

/// What Now has to say in one state.
struct Case {
    observation: Observation,
    list: InstanceState,
    heading: &'static str,
    sentence: String,
    main: Option<&'static str>,
    /// Of the first instance, as a screen reader says it.
    row: Option<&'static str>,
}

impl Case {
    /// Macus is ready, and the list decides.
    fn ready(list: InstanceState, sentence: &str) -> Self {
        Self {
            observation: live(),
            list,
            heading: READY,
            sentence: sentence.into(),
            main: None,
            row: None,
        }
    }

    /// Macus is not ready. The word of the product stands behind the sentence.
    fn other(observation: Observation, heading: &'static str, sentence: &str) -> Self {
        Self {
            observation,
            heading,
            ..Self::ready(InstanceState::Waiting, &format!("{sentence} {DETAIL}."))
        }
    }

    fn list(self, list: InstanceState) -> Self {
        Self { list, ..self }
    }

    fn main(self, main: &'static str) -> Self {
        Self {
            main: Some(main),
            ..self
        }
    }

    fn row(self, row: &'static str) -> Self {
        Self {
            row: Some(row),
            ..self
        }
    }
}

const READY: &str = "Macus is ready";
const LOST: &str = "Macus isn’t answering";
/// What the product says about its state.
const DETAIL: &str = "Runtime · sample";
const LAST: &str = "db, default, Running, last known";

/// A connection that the app ended itself.
fn rechecking() -> Observation {
    let mut live = live();
    let generation = live.begin();
    live.apply(&generation, Event::Rechecking);
    live
}

fn health(health: Health) -> Observation {
    observe(Event::Authenticated(Snapshot {
        health,
        ..snapshot("Host A")
    }))
}

/// Every state of the design, with its list.
fn states() -> Vec<Case> {
    use InstanceState::*;
    let old = |why, sentence: &str| Case::ready(NotCurrent(why), sentence).row(LAST);
    let looking = "Waiting for a verified response from the selected installation.";
    // The list is here, but Macus is not ready.
    let not_ready = |state, heading| {
        let sentence = "Receiving authenticated observations from the selected installation.";
        Case::other(health(state), heading, sentence).list(NotCurrent(Outdated::Unavailable))
    };
    let mut first = Observation::new(Product::Macus, "Sample");
    first.begin();
    vec![
        Case::ready(Current, "3 of 3 instances are running.").row("db, default, Running"),
        Case::ready(NotConnected, CONNECT).main(JOIN),
        Case::ready(Connecting, CONNECT).main(JOIN),
        Case::ready(Failed(ConnectFailure::Refused), CONNECT).main(JOIN),
        Case::ready(Removed, CONNECT).main(JOIN),
        Case::ready(Waiting, "Waiting for your instances."),
        old(
            Outdated::Closed,
            "Incus is closed to clients, for example during an upgrade.",
        ),
        old(
            Outdated::Unavailable,
            "Macus cannot read the instances right now.",
        ),
        old(Outdated::Interrupted, "The live list was interrupted."),
        old(
            Outdated::Incompatible,
            "This app cannot read the list Macus sent. Check the installed versions.",
        ),
        old(
            Outdated::TooLarge,
            "The list is larger than this app can read.",
        ),
        not_ready(Health::Starting, "Macus is starting"),
        not_ready(Health::Stopped, "Macus is stopped"),
        not_ready(Health::Failed, "Macus has a problem"),
        // The app ended the connection itself, so nothing was lost.
        Case::other(rechecking(), "Looking for Macus", looking)
            .list(Current)
            .row(LAST),
        Case::other(first, "Looking for Macus", looking),
        // There was no list, so there is nothing to remember.
        Case::other(
            lost(),
            LOST,
            "The service disconnected. Last known health is stale until a new verified response arrives.",
        )
        .main(LOOK),
        Case::other(
            observe(Event::Offline),
            LOST,
            "The local service is unreachable. Check its status on this machine.",
        )
        .main(LOOK),
        Case::other(
            observe(Event::Missing),
            "Macus isn’t set up here",
            "No service is configured for this installation. Complete setup in the host product.",
        ),
        Case::other(
            observe(Event::Denied),
            "Macus refused access",
            "The service refused access. Check your permissions for this installation.",
        ),
        Case::other(
            observe(Event::Incompatible),
            "This app can’t read this version of Macus",
            "This client cannot read the service version. Check the installed versions.",
        ),
        Case::other(
            observe(Event::Outdated),
            "Macus needs an update",
            "The service is running, but its version does not offer live status.",
        ),
        Case::other(
            Observation::new(Product::Macus, "Sample"),
            "This build can’t look for Macus",
            "This build has no live adapter. The local installation has not been checked.",
        ),
    ]
}

/// The app gets this state.
fn give(app: &mut App, observation: Observation, state: InstanceState) -> String {
    let known = matches!(state, InstanceState::Current | InstanceState::NotCurrent(_));
    let list = match known {
        true => app.roster.snapshot(),
        false => Instances::default(),
    };
    let update = Update {
        observation,
        detail: DETAIL.into(),
        restricted: false,
        access: None,
        instances: Some(Instances { state, ..list }),
        opened: None,
    };
    app.act(|view, _, cx| view.receive(update, cx));
    app.tree()
}

#[gpui_kit::test]
fn every_state_has_one_heading_one_sentence_and_what_helps(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    for case in states() {
        for (width, height) in [(1280., 820.), (800., 540.)] {
            app.w.simulate_resize(size(px(width), px(height)));
            let shown = give(&mut app, case.observation.clone(), case.list);
            let what = format!("{} {:?}", case.heading, case.list);
            assert_eq!(heading(&shown), case.heading);
            let groups = labels(&shown, "Group");
            assert!(groups.contains(&case.sentence), "{what}: {groups:?}");
            assert!(announced(&shown).starts_with(case.heading), "{what}");
            // At most one main button, and only where it helps.
            for main in [LOOK, JOIN, "Create instance"] {
                assert_eq!(button(&shown, main), case.main == Some(main), "{what}");
            }
            // Nothing is current that is not.
            let mut rows = labels(&shown, "Button");
            rows.retain(|row| row.starts_with("db, default, "));
            assert_eq!(rows, Vec::from_iter(case.row), "{what}");
            // The access of agents was read before, so the words say so.
            let old = labels(&shown, "Heading").contains(&"Agents, last known".into());
            let known = app.find("agents").is_some();
            assert_eq!(
                old,
                known && !crate::page::is_ready(&case.observation),
                "{what}"
            );
            // The page begins below the bar, which repeats nothing.
            let (bar, title) = (app.area("title-bar"), app.area("situation"));
            assert!(title.top() >= bar.bottom() && title.right() <= px(width));
            assert!(app.find("page-title").is_none());
        }
    }
}

/// The app does not know what goes on in an instance, who uses it, or whether
/// somebody waits for the owner.
#[gpui_kit::test]
fn no_text_claims_anything_about_work_or_requests(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    let check = |app: &mut App, shown: String| {
        let roles = ["Heading", "Group", "Button", "Status"];
        let all = roles.map(|role| labels(&shown, role)).concat();
        let all = all.join("\n").to_lowercase();
        for claim in [
            "quiet",
            "nothing needs",
            "nobody",
            "no one",
            "idle",
            "busy",
            "working",
            "task",
            "approv",
            "request",
            "needs you",
            "at the gate",
            "waiting for you.",
        ] {
            assert!(!all.contains(claim), "{claim} in {all}");
        }
        app.find("situation").expect("the heading");
    };
    for case in states() {
        let shown = give(&mut app, case.observation, case.list);
        check(&mut app, shown);
    }
    let shown = give(&mut app, lost(), InstanceState::Current);
    check(&mut app, shown);
    app.roster.complete(Vec::new());
    let shown = app.show();
    check(&mut app, shown);
}

/// The lists offer only what the app can do.
#[gpui_kit::test]
fn an_empty_list_offers_what_is_possible(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[], &[]);
    // This host has no form for a new instance.
    let shown = app.tree();
    assert_eq!(heading(&shown), "Nothing here yet");
    assert!(shown.contains("Connect an agent and let it create one."));
    assert!(!button(&shown, "Create instance"));
    offer_creation(&mut app);
    let shown = app.tree();
    let words = "Create an instance, or connect an agent and let it create one.";
    assert!(announced(&shown).ends_with(words));
    assert!(button(&shown, "Create instance") && button(&shown, "Connect an agent"));
    let form = app.click("create-instance");
    assert_eq!(heading(&form), "Create an instance");
}

fn offer_creation(app: &mut App) {
    app.act(|view, _, cx| view.offer_creation(|| 1, || (), || (), |_, _| (), cx));
}

/// Lost at this time, by the clock of the app.
fn lost_since(at: SystemTime) -> Observation {
    let mut lost = live();
    let generation = lost.begin();
    lost.apply_at(&generation, Event::Offline, at);
    lost
}

#[gpui_kit::test]
fn a_lost_connection_has_its_time_if_that_is_known(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    let clock = app.view.read_with(app.w, |view, _| view.clock);
    let now = jiff::Timestamp::try_from(clock()).unwrap();
    let now = now.to_zoned_datetime(TimeZone::system());
    let morning = now.with().hour(10).minute(48).build().unwrap();
    let before = morning.checked_sub(jiff::Span::new().days(1)).unwrap();
    let at = |time: &jiff::ZonedDateTime| {
        SystemTime::UNIX_EPOCH + Duration::from_secs(time.timestamp().as_second() as u64)
    };
    let day = before.strftime("%-d %B %Y");
    let far = SystemTime::UNIX_EPOCH + Duration::from_secs(1 << 40);
    for (lost, words) in [
        (at(&morning), " at 10:48".to_owned()),
        (at(&before), format!(" on {day} at 10:48")),
        // The clock of this Mac was set outside the calendar.
        (far, String::new()),
    ] {
        let shown = give(&mut app, lost_since(lost), InstanceState::Current);
        let sentence = format!("This is what it looked like{words}. {INSIDE}");
        assert!(labels(&shown, "Group").contains(&sentence), "{sentence}");
        assert!(labels(&shown, "Heading").contains(&format!("Last known{words}")));
        let row = match words.is_empty() {
            true => LAST.to_owned(),
            false => format!("db, default, Running{words}"),
        };
        assert!(button(&shown, &row), "{row}");
        // The time is on the page, but it is not news.
        assert_eq!(
            announced(&shown),
            format!("{LOST}. This is what it looked like. {INSIDE}")
        );
    }
}

#[gpui_kit::test]
fn each_change_is_announced_once(cx: &mut TestAppContext) {
    use InstanceState::*;
    let mut app = App::new(cx, &SOME);
    let mut said = vec![announced(&app.tree())];
    let lost = lost();
    // An attempt that fails is not another loss.
    let mut failed = lost.clone();
    let generation = failed.begin();
    let trying = failed.clone();
    failed.apply(&generation, Event::Offline);
    for (observation, state) in [
        (live(), Current),
        (lost, Current),
        (trying, Current),
        (failed.clone(), Current),
        (failed, NotCurrent(Outdated::Interrupted)),
        (live(), Waiting),
        (live(), Current),
        (live(), Current),
        (live(), NotConnected),
        (live(), Connecting),
        (live(), Connecting),
        (live(), Current),
    ] {
        let words = announced(&give(&mut app, observation, state));
        if said.last() != Some(&words) {
            said.push(words);
        }
    }
    let lost = format!("{LOST}. This is what it looked like. {INSIDE}");
    let waiting = "Macus is ready. Waiting for your instances.";
    assert_eq!(said[..4], [READY, &lost, waiting, READY]);
    assert_eq!(said.len(), 7, "{said:?}");
    assert!(said[4].contains("Not connected to workloads."));
    assert!(said[5].contains("Connecting to workloads."));
    assert_eq!(said[6], READY);
}

#[gpui_kit::test]
fn a_notice_is_announced_when_it_comes(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    let update = Update {
        observation: live(),
        detail: "Upgrade · verifying · Instance access closed".into(),
        restricted: true,
        access: None,
        instances: Some(app.roster.snapshot()),
        opened: None,
    };
    app.act(|view, _, cx| view.receive(update, cx));
    let shown = app.tree();
    let notice = "Not everything works right now. Upgrade · verifying · Instance access closed";
    // The words of the line itself.
    assert!(labels(&shown, "Group").contains(&notice.into()));
    assert_eq!(announced(&shown), format!("{READY}. {notice}."));
    // Why the page that was open is gone.
    app.act(|view, _, _| {
        view.map = None;
        view.removed = Some(observation::Page::Map);
    });
    let shown = app.show();
    let gone = "This page is gone. Map is unavailable for this installation. Showing Now.";
    assert!(labels(&shown, "Group").contains(&gone.into()));
    assert_eq!(announced(&shown), format!("{READY}. {gone}"));
}

/// What access allows and how to take it back is there before it is given, also
/// if somebody took it back.
#[gpui_kit::test]
fn access_is_explained_before_the_button_is_pressed(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    let allows = "This app uses it to show instances, to create one, and to start, stop or restart one when you confirm.";
    let removed = "Macus no longer trusts this app";
    let failed = "Macus did not accept this app.";
    for (state, reason, explained) in [
        (InstanceState::NotConnected, allows, true),
        (InstanceState::Removed, removed, true),
        (
            InstanceState::Failed(ConnectFailure::Refused),
            failed,
            false,
        ),
        (
            InstanceState::Connecting,
            "Asking Macus to trust this app.",
            false,
        ),
    ] {
        let shown = app.only(state);
        assert!(shown.contains(reason), "{state:?}");
        assert_eq!(shown.contains(allows), explained, "{state:?}");
        assert_eq!(shown.contains(UNDO), explained, "{state:?}");
        // It is announced, without what the owner can read any time.
        assert!(announced(&shown).contains(reason), "{state:?}");
        assert!(!announced(&shown).contains(UNDO), "{state:?}");
    }
}

/// Another button can come in the place of the one with the focus. A key that
/// was pressed for the first one must not press it.
#[gpui_kit::test]
fn a_button_that_goes_leaves_its_focus_to_no_other(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    offer_creation(&mut app);
    app.receive(lost(), Default::default());
    app.click("try-again");
    app.keys("enter enter");
    assert_eq!((app.focused(), app.retries.get()), (LOOK.into(), 3));
    // Macus answers while the owner still presses.
    let shown = app.only(InstanceState::NotConnected);
    assert!(button(&shown, JOIN));
    assert_eq!(app.focused(), "Now");
    app.keys("enter space enter");
    assert_eq!(app.connects.get(), 0, "Nobody chose to connect");
    // It connects, and there is nothing yet.
    app.click("connect-workloads");
    app.only(InstanceState::Connecting);
    assert_eq!(app.focused(), JOIN, "It is still there");
    app.roster.complete(Vec::new());
    let shown = app.show();
    assert!(button(&shown, "Create instance"));
    assert_eq!(app.focused(), "Now");
    app.keys("enter");
    assert_eq!(app.place(), Place::Now, "No form opened");
    // Somebody else creates one.
    app.keys("tab tab tab");
    assert_eq!(app.focused(), "Create instance");
    app.roster.upsert(vec![instance("default", "db")]);
    app.show();
    assert_eq!(app.focused(), "Now");
    // And the connection is lost again.
    app.receive(lost(), Default::default());
    assert_eq!(app.focused(), "Now");
}
