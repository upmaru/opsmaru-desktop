use super::*;
use macus_helper::{Folder, Location, Refusal, Stream, decode};
use observation::setup::Run;
use std::{
    cell::RefCell,
    path::Path,
    pin::pin,
    task::{Context, Poll, Waker},
};

const HERE: Location = Location::Stable(Folder::System);
const HELPER: &str = "/Applications/Macus.app/Contents/Helpers/macus";

/// Nothing in these tests waits for anything outside of them.
fn now<T>(work: impl Future<Output = T>) -> T {
    match pin!(work).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("it waits"),
    }
}

/// A recorded reply, through the adapter's own decoder.
fn reply(name: &str) -> Result<Outcome, Error> {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../macus-helper/tests/fixtures"
    );
    let body = std::fs::read(format!("{folder}/{name}.json")).unwrap();
    let request = if name.starts_with("plan") {
        Request::Plan
    } else {
        Request::Inspect
    };
    let state = Path::new("/Users/example/.tama/incus-mac");
    decode(request, state, Path::new(HELPER), Some(0), &body, b"").map_err(Error::Helper)
}

/// The answer, and what was asked for it.
fn looked(
    location: Location,
    inspection: Result<Outcome, Error>,
    plan: Result<Outcome, Error>,
) -> (Answer, Vec<Request>) {
    let asked = RefCell::new(Vec::new());
    let replies = RefCell::new((Some(inspection), Some(plan)));
    let answer = now(look(location, async |request| {
        asked.borrow_mut().push(request);
        let mut replies = replies.borrow_mut();
        match request {
            Request::Inspect => replies.0.take().unwrap(),
            Request::Plan => replies.1.take().unwrap(),
            other => panic!("{other:?}"),
        }
    }));
    (answer, asked.into_inner())
}

fn plan() -> Plan {
    match reply("plan-fresh") {
        Ok(Outcome::Plan(plan)) => plan,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_copy_that_cannot_stay_asks_for_nothing() {
    let location = Location::Refused(Refusal::Translocated);
    let (answer, asked) = looked(location, reply("inspect-none"), reply("plan-fresh"));
    assert_eq!(answer, Answer::Moved(workspace_ui::Location::Translocated));
    assert_eq!(asked, []);
}

#[test]
fn only_a_mac_that_this_copy_can_set_up_gets_a_plan() {
    for name in ["inspect-none", "inspect-current"] {
        let (answer, asked) = looked(HERE, reply(name), reply("plan-fresh"));
        assert_eq!(answer, Answer::Review(plan()));
        assert_eq!(asked, [Request::Inspect, Request::Plan]);
    }
    // Another copy wrote the same kind of reply about itself.
    let other = "/usr/local/src/macus/.build/release/macus";
    let body = format!(
        r#"{{"executable":"{other}","installation":"other","state_directory":"/Users/example/.tama/incus-mac"}}"#
    );
    let state = Path::new("/Users/example/.tama/incus-mac");
    let inspected = decode(
        Request::Inspect,
        state,
        Path::new(HELPER),
        Some(0),
        body.as_bytes(),
        b"",
    );
    let missing = "/Users/example/Downloads/Macus.app/Contents/Helpers/macus";
    let homebrew = "/opt/homebrew/opt/macus/bin/macus";
    for (inspection, expected) in [
        (reply("inspect-homebrew"), Answer::Homebrew(homebrew.into())),
        (
            inspected.map_err(Error::Helper),
            Answer::Other(other.into()),
        ),
        (reply("inspect-missing"), Answer::Missing(missing.into())),
        (
            Err(Error::Helper(Failure::InvalidRequest)),
            Answer::Incompatible,
        ),
        (Err(Error::Helper(Failure::Protocol)), Answer::Unclear),
        (Err(Error::Refused), Answer::Unclear),
        (Err(Error::Deadline), Answer::Unclear),
        (Ok(Outcome::Removed { removed: true }), Answer::Unclear),
    ] {
        let (answer, asked) = looked(HERE, inspection, reply("plan-fresh"));
        assert_eq!(answer, expected);
        assert_eq!(asked, [Request::Inspect]);
    }
}

#[test]
fn a_plan_that_fails_says_why() {
    let why = Message::new("Macus needs Apple silicon.");
    for (plan, expected) in [
        (
            Ok(Outcome::Impossible(why.clone())),
            Answer::Impossible(why),
        ),
        (
            Err(Error::Helper(Failure::InvalidRequest)),
            Answer::Incompatible,
        ),
        (Err(Error::Helper(Failure::Protocol)), Answer::Incompatible),
        (Err(Error::Helper(Failure::Timeout)), Answer::Unclear),
        (Err(Error::Limit(Stream::Stdout)), Answer::Unclear),
        (reply("inspect-none"), Answer::Unclear),
    ] {
        assert_eq!(looked(HERE, reply("inspect-none"), plan).0, expected);
    }
}

/// What came of the press, and whether setup was started.
fn begun(
    seen: Option<Plan>,
    answer: Answer,
    result: Result<Begun, Error>,
    standing: Standing,
) -> (Started, bool) {
    let mut started = false;
    let start = async || {
        started = true;
        result
    };
    let result = now(begin(seen, async { answer }, start, || standing));
    (result, started)
}

#[test]
fn setup_starts_only_as_the_owner_saw_it() {
    let going = Standing {
        run: Some(Run::new("sample".into(), std::time::UNIX_EPOCH)),
        published: false,
    };
    let start = |seen, answer| begun(seen, answer, Ok(Begun::Going), going.clone());
    for seen in [Some(plan()), None] {
        let (result, started) = start(seen, Answer::Review(plan()));
        assert_eq!(result, Started::Going(Box::new(going.clone())));
        assert!(started);
    }
    let other = Plan {
        disk_gib: 1,
        ..plan()
    };
    for (seen, answer) in [
        (Some(plan()), Answer::Review(other)),
        (Some(plan()), Answer::Homebrew("macus".into())),
        (None, Answer::Other("macus".into())),
        (None, Answer::Unclear),
        (
            None,
            Answer::Moved(workspace_ui::Location::OutsideApplications),
        ),
    ] {
        let (result, started) = start(seen, answer.clone());
        assert_eq!(result, Started::Changed(answer));
        assert!(!started);
    }
}

#[test]
fn only_silence_leaves_the_outcome_open() {
    let start = |result| {
        let answer = Answer::Review(plan());
        begun(None, answer, result, Standing::default()).0
    };
    let why = Message::new("Another start runs.");
    assert_eq!(
        start(Ok(Begun::Refused(why.clone()))),
        Started::Refused(why)
    );
    assert_eq!(start(Err(Error::Deadline)), Started::Silent);
    assert_eq!(start(Err(Error::Refused)), Started::Refused(None));
    assert_eq!(start(Err(Error::Spawn)), Started::Refused(None));
    for error in [Error::Io, Error::Busy] {
        assert!(matches!(start(Err(error)), Started::Refused(Some(_))));
    }
}

/// The terminal binds its keys when the app starts. They belong to it alone.
#[gpui_kit::test]
fn the_keys_of_the_terminal_do_nothing_here(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{ClipboardItem, base::Root, prelude::*};
    use observation::{Observation, Product};
    cx.update(|cx| {
        workspace_ui::initialize(cx);
        terminal::init(cx);
        cx.write_to_clipboard(ClipboardItem::new_string("mine".into()));
    });
    let looks = Rc::new(std::cell::Cell::new(0));
    let count = looks.clone();
    let host = Host {
        location: workspace_ui::Location::System,
        standing: Standing::default(),
        follow: Rc::new(|| Box::pin(std::future::pending())),
        check: Rc::new(move || {
            count.set(count.get() + 1);
            Box::pin(std::future::pending())
        }),
        start: Rc::new(|_| panic!("nobody asked for setup")),
        diagnostics: Rc::new(|| panic!("nobody asked for a copy")),
        enrolled: Rc::new(|| false),
    };
    let (_, w) = cx.add_window_view(move |w, cx| {
        let view = cx.new(|cx| {
            let observation = Observation::new(Product::Macus, "Test");
            let mut view = workspace_ui::Workspace::new(observation, w, cx);
            view.offer_shell(|_, _, _| panic!("nobody asked for a shell"), cx);
            view.offer_setup(host, w, cx);
            view
        });
        Root::new(view, w, cx)
    });
    w.update(|w, _| w.activate_window());
    w.run_until_parked();
    w.simulate_keystrokes("ctrl-tab ctrl-shift-tab cmd-a cmd-c cmd-v cmd-k ctrl-c a escape");
    let kept = w.update(|_, cx| cx.read_from_clipboard().unwrap().text());
    assert_eq!(kept.as_deref(), Some("mine"));
    assert_eq!(looks.get(), 0);
    // The focus never left Get Started.
    let key = gpui_kit::Keystroke::parse("enter").unwrap();
    w.simulate_event(gpui_kit::KeyDownEvent {
        keystroke: key.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    w.simulate_event(gpui_kit::KeyUpEvent { keystroke: key });
    w.run_until_parked();
    assert_eq!(looks.get(), 1);
}
