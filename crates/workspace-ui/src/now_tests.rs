//! Every fact here is invented. Nothing connects anywhere.
use super::*;
use crate::{
    place::Place,
    sidebar::tests::{App, instance, live, snapshot},
    tests::{announced, labels, nodes, observe},
};
use gpui_kit::{TestAppContext, size};
use observation::{ConnectFailure, Event, Health, Outdated, Snapshot};

const SOME: [(&str, &str); 3] = [("default", "db"), ("default", "web"), ("other", "shop")];

fn heading(tree: &str) -> String {
    let all = nodes(tree).into_iter();
    let mut first = all.filter(|node| node["role"] == "Heading" && node["level"] == 1);
    let heading = first.next().expect("a heading")["label"].clone();
    assert!(first.next().is_none(), "Only one heading of level 1");
    heading.as_str().unwrap().to_owned()
}

fn button(tree: &str, label: &str) -> bool {
    labels(tree, "Button").contains(&label.into())
}

/// A connection that was live, and then was lost.
fn lost() -> Observation {
    let mut lost = live();
    let generation = lost.begin();
    lost.apply(&generation, Event::Offline);
    lost
}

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

#[gpui_kit::test]
fn now_says_the_state_of_macus_in_every_connection(cx: &mut TestAppContext) {
    let health = |health| {
        observe(Event::Authenticated(Snapshot {
            health,
            ..snapshot("Host A")
        }))
    };
    let mut app = App::new(cx, &SOME);
    for (observation, words) in [
        (health(Health::Ready), "Macus is ready"),
        (health(Health::Starting), "Macus is starting"),
        (health(Health::Stopped), "Macus is stopped"),
        (health(Health::Failed), "Macus has a problem"),
        (observe(Event::Offline), "Macus isn't answering"),
        (lost(), "Macus isn't answering"),
        (observe(Event::Missing), "Macus isn't set up here"),
        (observe(Event::Denied), "Macus refused access"),
        (
            observe(Event::Incompatible),
            "This app can't read this version of Macus",
        ),
        (observe(Event::Outdated), "Macus needs an update"),
    ] {
        for (width, height) in [(1280., 820.), (800., 540.)] {
            app.w.simulate_resize(size(px(width), px(height)));
            let shown = app.receive(observation.clone(), Default::default());
            assert_eq!(heading(&shown), words);
            assert!(announced(&shown).starts_with(words), "{words}");
            let (bar, title) = (app.area("title-bar"), app.area("situation"));
            assert!(title.top() >= bar.bottom() && title.right() <= px(width));
            // The bar repeats nothing.
            assert!(app.find("page-title").is_none());
        }
    }
}

#[gpui_kit::test]
fn connecting_to_workloads_asks_once_by_pointer_and_by_keyboard(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    let shown = app.only(InstanceState::NotConnected);
    // It says what it allows and how to undo it.
    assert!(shown.contains(UNDO) && shown.contains(CONNECT));
    assert!(button(&shown, "Connect to workloads"));
    assert!(!shown.contains("Instances\""));
    app.click("connect-workloads");
    assert_eq!(app.connects.get(), 1);
    app.only(InstanceState::Connecting);
    app.click("connect-workloads");
    app.keys("enter");
    assert_eq!(app.connects.get(), 1, "Another request is under way");
    // It failed, for a reason that the page gives.
    let shown = app.only(InstanceState::Failed(ConnectFailure::Refused));
    assert!(announced(&shown).contains("Macus is ready"));
    app.focus_sidebar();
    app.keys("tab tab tab");
    assert_eq!(app.focused(), "Connect to workloads");
    app.keys("enter");
    assert_eq!(app.connects.get(), 2);
    let shown = app.show();
    assert!(!button(&shown, "Connect to workloads"));
    assert_eq!(
        app.focused(),
        "Now",
        "The button that had the focus is gone"
    );
}

#[gpui_kit::test]
fn try_again_asks_the_host_and_changes_nothing_else(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    assert!(app.find("try-again").is_none());
    for observation in [lost(), observe(Event::Offline)] {
        let retries = app.retries.get();
        let shown = app.receive(observation, Default::default());
        assert!(button(&shown, "Try Again"));
        let after = app.click("try-again");
        assert_eq!(app.retries.get(), retries + 1);
        app.keys("enter");
        assert_eq!(app.retries.get(), retries + 2);
        assert_eq!(announced(&after), announced(&shown));
    }
    for event in [
        Event::Missing,
        Event::Denied,
        Event::Outdated,
        Event::Incompatible,
    ] {
        app.receive(observe(event), Default::default());
        assert!(app.find("try-again").is_none(), "It cannot help");
    }
    // Without the host's part there is no such button.
    app.act(|view, _, _| view.again = None);
    app.receive(lost(), Default::default());
    assert!(app.find("try-again").is_none());
}

#[gpui_kit::test]
fn a_lost_connection_keeps_the_list_with_its_time(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    let list = app.roster.snapshot();
    let shown = app.receive(lost(), list);
    assert_eq!(heading(&shown), "Macus isn't answering");
    assert!(shown.contains("This is what it looked like"));
    assert!(shown.contains("Work may still be going on inside."));
    let rows = labels(&shown, "Button").into_iter();
    let rows: Vec<_> = rows
        .filter(|row| row.starts_with("db, default, Running"))
        .collect();
    assert_eq!(rows.len(), 1, "{shown}");
    assert!(shown.contains("Last known"));
    assert!(
        !button(&shown, "db, default, Running"),
        "Not as if it were now"
    );
    assert!(!shown.contains("instances are running"));
    // The connection is back.
    let back = app.show();
    assert!(button(&back, "db, default, Running"));
    assert!(!back.contains("Last known"));
}

#[gpui_kit::test]
fn a_list_that_is_not_current_says_why(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    for (why, words) in [
        (Outdated::Closed, "Incus is closed"),
        (Outdated::Unavailable, "cannot read the instances"),
        (Outdated::Interrupted, "was interrupted"),
        (Outdated::Incompatible, "Check the installed versions"),
        (Outdated::TooLarge, "larger than this app can read"),
    ] {
        app.roster.outdated(why);
        let shown = app.show();
        assert!(shown.contains(words), "{words}");
        assert!(announced(&shown).contains(words), "{words}");
        assert!(shown.contains("Last known"));
        assert!(!shown.contains("instances are running"));
    }
    let shown = app.only(InstanceState::Waiting);
    assert!(shown.contains("Waiting for your instances."));
}

#[gpui_kit::test]
fn without_instances_and_agents_it_offers_the_first_steps(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[], &[]);
    let shown = app.tree();
    assert_eq!(heading(&shown), "Nothing here yet");
    assert!(shown.contains("No agent has access yet."));
    assert!(!shown.contains("No instances"));
    app.click("invite-agent");
    let ready = app.tree();
    assert!(labels(&ready, "Heading").contains(&"Connect an agent".into()));
    app.click("ready-done");
    assert_eq!(app.place(), Place::Now);
}

#[gpui_kit::test]
fn the_lists_open_instances_and_agents_by_keyboard(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &SOME, &[Agent::ClaudeCode, Agent::Codex]);
    app.focus_sidebar();
    // Past the buttons in the bar.
    app.keys("tab tab tab");
    assert_eq!(app.focused(), "db, default, Running");
    app.keys("down down down");
    assert_eq!(app.focused(), "shop, other, Running");
    app.keys("home end up");
    assert_eq!(app.focused(), "web, default, Running");
    app.keys("enter");
    assert_eq!(app.visits.take(), [Some(("default".into(), "web".into()))]);
    assert_eq!(app.place(), Place::Project("default".into()));
    let shown = app.tree();
    assert_eq!(heading(&shown), "web");
    app.click("go-now");
    app.focus_sidebar();
    app.keys("tab tab tab tab down");
    assert!(app.focused().starts_with("Codex, Can make changes."));
    let shown = app.keys("enter");
    assert!(labels(&shown, "Heading").contains(&"Connect an agent".into()));
    app.click("ready-done");
    // And by pointer.
    app.click("row-other/shop");
    assert_eq!(app.place(), Place::Project("other".into()));
    app.visits.take();
    app.click("go-now");
    assert_eq!(app.visits.take(), [None]);
    app.click("row-agent-0");
    assert!(app.find("ready").is_some());
}

/// The lists share the scrolling of the page. Only the one with the focus moves
/// it, also when the cursor of the other one is out of view.
#[gpui_kit::test]
fn the_page_scrolls_to_the_list_in_use(cx: &mut TestAppContext) {
    let names: Vec<_> = (0..40).map(|n| format!("i-{n:02}")).collect();
    let rows: Vec<_> = names.iter().map(|name| ("default", &**name)).collect();
    let mut app = App::with(cx, &rows, &[Agent::ClaudeCode, Agent::Codex]);
    app.w.simulate_resize(size(px(800.), px(540.)));
    app.focus_sidebar();
    app.keys("tab tab tab");
    let first = app.area("row-default/i-00");
    app.keys("down");
    assert_eq!(app.area("row-default/i-00"), first, "Nothing had to move");
    for (keys, row) in [
        ("down down", "row-default/i-03"),
        ("end", "row-default/i-39"),
        ("up", "row-default/i-38"),
        ("tab down", "row-agent-1"),
        ("up", "row-agent-0"),
        ("shift-tab home", "row-default/i-00"),
    ] {
        app.keys(keys);
        // Once more for what the last drawing moved.
        app.tree();
        let area = app.area(row);
        assert!(
            area.top() >= px(0.) && area.bottom() <= px(540.),
            "{keys}: {area:?}"
        );
    }
}

/// The row under the cursor stays the same instance while others come and go.
#[gpui_kit::test]
fn the_cursor_stays_on_its_instance(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    app.focus_sidebar();
    app.keys("tab tab tab down");
    assert_eq!(app.focused(), "web, default, Running");
    app.roster.upsert(vec![instance("default", "aaa")]);
    app.show();
    assert_eq!(app.focused(), "web, default, Running");
    app.roster.remove(&[("default".into(), "web".into())]);
    app.show();
    assert_eq!(app.focused(), "shop, other, Running", "The next one");
    app.roster.complete(Vec::new());
    app.show();
    assert_eq!(app.focused(), "Now", "The list is gone");
}

#[gpui_kit::test]
fn notices_stand_between_the_heading_and_the_lists(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    assert!(app.find("notices").is_none());
    app.act(|view, _, cx| {
        let installation = Installation {
            location: Location::OutsideApplications,
            inspect: None,
        };
        view.present(installation, cx);
    });
    let list = app.roster.snapshot();
    let update = observation::Update {
        observation: live(),
        detail: "Upgrade · verifying · Instance access closed".into(),
        restricted: true,
        access: None,
        instances: Some(list),
        opened: None,
    };
    app.act(|view, _, cx| view.receive(update, cx));
    let shown = app.tree();
    assert!(shown.contains("Move Macus to Applications"));
    assert!(shown.contains("Instance access closed"));
    let (hello, notices) = (app.area("hello"), app.area("notices"));
    let lists = app.area("lists");
    assert!(hello.bottom() <= notices.top() && notices.bottom() <= lists.top());
}

#[gpui_kit::test]
fn the_lists_stand_side_by_side_only_with_room(cx: &mut TestAppContext) {
    let long = "w".repeat(63);
    let mut app = App::new(cx, &[("default", "db"), (&long, &long)]);
    for (width, height, beside) in [
        (1280., 820., true),
        (960., 640., false),
        (800., 540., false),
    ] {
        app.w.simulate_resize(size(px(width), px(height)));
        app.tree();
        let (instances, agents) = (app.area("instances"), app.area("agents"));
        assert_eq!(agents.left() >= instances.right(), beside, "{width}");
        assert_eq!(agents.top() >= instances.bottom(), !beside, "{width}");
        for list in [instances, agents] {
            assert!(list.right() <= px(width - SIDE), "{width}: {list:?}");
        }
        let row = app.area(&format!("row-{long}/{long}"));
        assert!(row.right() <= instances.right(), "{width}");
    }
}

/// A changing number is not news.
#[gpui_kit::test]
fn a_change_of_an_instance_is_not_announced(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    let said = announced(&app.tree());
    assert_eq!(said, "Macus is ready");
    app.roster.remove(&[("other".into(), "shop".into())]);
    let shown = app.show();
    assert!(shown.contains("2 of 2 instances are running."));
    assert_eq!(announced(&shown), said);
}

#[gpui_kit::test]
fn every_page_has_one_heading_and_one_live_region(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    let mut regions = Vec::new();
    for (go, title) in [
        ("go-now", "Macus is ready"),
        ("project-other", "other"),
        ("go-history", "History"),
        ("project-default", "default"),
        ("agent-0", "Connect an agent"),
    ] {
        let shown = app.click(go);
        assert_eq!(heading(&shown), title);
        let live = nodes(&shown)
            .into_iter()
            .filter(|node| node["role"] == "Status");
        regions.push(live.count());
        if title == "Connect an agent" {
            app.click("ready-done");
        }
    }
    assert_eq!(regions, [1; 5]);
}

/// Where the table "Where everything goes" of the design says that it is.
#[gpui_kit::test]
fn everything_has_its_new_place(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    let now = app.tree();
    // Gone on Macus: the name row and the appearance switch, and the pages
    // that others replace.
    let buttons = labels(&now, "Button");
    for gone in [
        "Overview",
        "Connection",
        "Instances",
        "Access history",
        "System",
        "Light",
    ] {
        assert!(!buttons.contains(&gone.into()), "{gone}");
    }
    for gone in ["appearance-buttons", "context", "inspect"] {
        assert!(app.find(gone).is_none(), "{gone}");
    }
    assert!(!now.contains("View connection") && !now.contains("View history"));
    assert!(button(&now, "Connect an agent"));
    // The facts are in Settings, not here.
    for elsewhere in ["Host A", "Registration", "Last verified", "Installation"] {
        assert!(!now.contains(elsewhere), "{elsewhere}");
    }
    // The table of one project.
    let project = app.click("project-default");
    assert!(app.find("instances").is_some());
    assert!(project.contains("2 instances on"));
    assert!(!project.contains("shop"));
    // The first 10,000 are all that the app reads.
    let mut list = app.roster.snapshot();
    list.more = true;
    assert!(app.receive(live(), list.clone()).contains(&access::more()));
    app.click("go-now");
    assert!(app.receive(live(), list).contains(&access::more()));
    let history = app.click("go-history");
    assert!(history.contains("Requests recorded on this Mac"));
}

#[gpui_kit::test]
fn the_keys_scroll_the_page_also_after_a_visit_to_a_project(cx: &mut TestAppContext) {
    let names: Vec<_> = (0..60).map(|i| format!("i-{i:02}")).collect();
    let all: Vec<_> = names.iter().map(|name| ("default", &**name)).collect();
    let mut app = App::new(cx, &all);
    app.click("project-default");
    app.click("go-now");
    app.keys("pagedown");
    let offset = app.view.read_with(app.w, |view, _| view.scroll.offset().y);
    assert!(offset < px(0.));
}
