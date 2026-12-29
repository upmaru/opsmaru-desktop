//! Every instance, agent and shell here is invented.
use super::{
    LONGEST, Rc,
    search::{Index, Results, SHOWN, Target},
};
use crate::{
    page::Facts,
    place::Place,
    shell::{Console, ShellNews},
    sidebar::{
        tests::{App as Mac, instance, live},
        this_mac,
    },
    tests::{announced, labels, nodes},
};
use gpui_kit::{
    AnyView, App, Bounds, Context, Entity, FocusHandle, IntoElement, KeyBinding, Modifiers,
    MouseButton, Pixels, Render, ScrollDelta, ScrollEvent, TestAppContext, Window, div, point,
    prelude::*, px, size,
};
use observation::{
    Action, Actions, InstanceState, Instances, Observation, Outdated, Page, Product, ShellState,
    Subject, Update, Visit,
    pairing::{Access, Agent, Standing},
};
use std::{
    cell::Cell,
    sync::Arc,
    time::{Duration, Instant, UNIX_EPOCH},
};

const LIST: [(&str, &str); 4] = [
    ("default", "web"),
    ("default", "db"),
    ("shop", "web"),
    ("shop", "web-build"),
];

// The search

/// Everything is there and can be used.
fn facts(rows: &[(&str, &str)]) -> Facts {
    let access = Standing::HasAccess {
        access: Access::LookOnly,
        expires: UNIX_EPOCH + Duration::from_secs(1_800_000_000),
        earlier: None,
    };
    let rows = rows.iter().map(|(p, n)| Arc::new(instance(p, n)));
    let entry = TestAppContext::single().update(|cx| cx.focus_handle());
    let seen = Observation::new(Product::Macus, "Sample");
    let mut facts = Facts {
        instances: Some(Instances {
            state: InstanceState::Current,
            rows: rows.collect(),
            ..Default::default()
        }),
        agents: vec![(Agent::Codex, access)],
        pages: vec![Page::Now, Page::Map, Page::Instances, Page::History],
        ..Facts::new(seen, entry, Default::default())
    };
    facts.can.create = true;
    facts.can.connect_agent = true;
    facts.can.settings = true;
    facts
}

fn names(results: &Results) -> Vec<String> {
    results.items.iter().map(|item| item.spoken()).collect()
}

fn found(rows: &[(&str, &str)], text: &str) -> Vec<String> {
    names(&Index::new(&facts(rows)).search(text, None))
}

#[test]
fn exact_names_are_first_then_beginnings_then_the_others() {
    let rows = [
        ("a", "my-web"),
        ("a", "web-build"),
        ("b", "web"),
        ("web", "db"),
    ];
    assert_eq!(
        found(&rows, "web"),
        [
            "web project",
            "web in b, Running",
            "web-build in a, Running",
            "my-web in a, Running",
            "db in web, Running",
        ]
    );
    // Two words can be in the name and in the project.
    assert_eq!(
        found(&rows, "web a"),
        ["my-web in a, Running", "web-build in a, Running"]
    );
}

#[test]
fn letter_case_other_scripts_and_spaces_around_do_not_matter() {
    let rows = [("Läden", "KASSE"), ("店", "倉庫-一"), ("shop", "Straße")];
    for (text, name) in [
        ("kasse", "KASSE in Läden, Running"),
        ("  KaSSe ", "KASSE in Läden, Running"),
        ("LÄDEN", "Läden project"),
        ("倉", "倉庫-一 in 店, Running"),
        ("STRAß", "Straße in shop, Running"),
    ] {
        assert_eq!(found(&rows, text)[0], name, "{text}");
    }
    assert!(found(&rows, "кассе").is_empty());
}

#[test]
fn without_text_there_is_everything_but_the_instances() {
    let expected = [
        "Now page",
        "Map page",
        "History page",
        "shop project",
        "default project",
        "Codex agent, can only look",
        "Create instance in default",
        "Connect an agent",
        "Settings",
        &format!("{} in Settings", this_mac()),
    ];
    let mut names = found(&LIST, "");
    let mut expected = expected.map(str::to_owned);
    // The order of the projects is that of the sidebar.
    names[3..5].sort();
    expected[3..5].sort();
    assert_eq!(names, expected);
}

#[test]
fn a_command_that_fits_better_comes_before_the_places() {
    let rows = [("shop", "create-more"), ("shop", "settings-old")];
    assert_eq!(found(&rows, "settings")[0], "Settings");
    let results = Index::new(&facts(&rows)).search("settings", None);
    let commands: Vec<_> = results
        .items
        .iter()
        .map(|i| i.target.is_command())
        .collect();
    assert_eq!(commands, [true, true, false]);
    // Each kind stays together.
    let results = Index::new(&facts(&rows)).search("create", None);
    let commands: Vec<_> = results
        .items
        .iter()
        .map(|i| i.target.is_command())
        .collect();
    assert!(commands.is_sorted() || commands.is_sorted_by(|a, b| a >= b));
}

#[test]
fn each_command_is_there_only_while_it_can_be_used() {
    let commands = |change: fn(&mut Facts)| {
        let mut facts = facts(&LIST);
        change(&mut facts);
        let results = Index::new(&facts).search("", None);
        let commands = results.items.into_iter().filter(|i| i.target.is_command());
        commands.map(|item| item.target).collect::<Vec<_>>()
    };
    let create = Target::Go(Place::NewInstance);
    let (connect, settings, mac) = (Target::ConnectAgent, Target::Settings, Target::ThisMac);
    assert_eq!(
        commands(|_| ()),
        [
            create.clone(),
            connect.clone(),
            settings.clone(),
            mac.clone()
        ]
    );
    assert_eq!(
        commands(|f| f.can.create = false),
        [connect.clone(), settings.clone(), mac.clone()]
    );
    assert_eq!(
        commands(|f| f.can.connect_agent = false),
        [create.clone(), settings, mac]
    );
    assert_eq!(commands(|f| f.can.settings = false), [create, connect]);
}

/// An instance and its details are two targets, each the same in any state.
#[test]
fn an_instance_stays_the_same_target_in_another_state() {
    let running = instance("default", "web");
    let mut stopped = running.clone();
    stopped.status = "Stopped".into();
    let ways: [fn(Arc<observation::Instance>) -> Place; 2] = [Place::Instance, Place::Details];
    let [page, details] = ways.map(|way| {
        let [one, two] = [&running, &stopped].map(|i| Target::Go(way(Arc::new(i.clone()))));
        assert!(one != two && one.is(&two));
        assert_eq!(one.id(), two.id());
        one
    });
    assert!(!page.is(&details));
    assert_ne!(page.id(), details.id());
}

#[test]
fn no_more_than_fifty_are_shown_and_the_others_are_counted() {
    let rows: Vec<_> = (0..300).map(|n| format!("box-{n:03}")).collect();
    let rows: Vec<_> = rows.iter().map(|name| ("shop", name.as_str())).collect();
    let index = Index::new(&facts(&rows));
    let results = index.search("box", None);
    assert_eq!((results.items.len(), results.total), (SHOWN, 300));
    // The chosen one is among them for as long as it fits.
    let last = Target::Go(Place::Instance(Arc::new(instance("shop", "box-299"))));
    let results = index.search("box", Some(&last));
    assert_eq!((results.items.len(), results.total), (SHOWN, 300));
    assert_eq!(results.position(&last), Some(SHOWN - 1));
    assert_eq!(index.search("box-1", Some(&last)).position(&last), None);
}

#[test]
fn ten_thousand_instances_are_searched_quickly() {
    let rows: Vec<_> = (0..10_000).map(|n| format!("box-{n:05}")).collect();
    let rows: Vec<_> = rows.iter().map(|name| ("shop", name.as_str())).collect();
    let facts = facts(&rows);
    let start = Instant::now();
    let index = Index::new(&facts);
    let made = start.elapsed();
    let start = Instant::now();
    assert_eq!(index.search("9999", None).total, 1);
    assert_eq!(index.search("box", None).total, 10_000);
    assert_eq!(index.search("nothing like it", None).total, 0);
    let searched = start.elapsed();
    println!("made in {made:?}, searched three times in {searched:?}");
    // Far above what a slow machine needs without optimization.
    assert!(made + searched < Duration::from_secs(3));
}

// The panel

/// Command-K as the app binds it.
fn mac<'a>(cx: &'a mut TestAppContext, list: &[(&str, &str)]) -> Mac<'a> {
    let app = Mac::new(cx, list);
    app.w.update(|_, cx| {
        cx.bind_keys([KeyBinding::new("cmd-k", crate::titlebar::Find, None)]);
    });
    app
}

fn input(app: &mut Mac, text: &str) -> String {
    app.w.simulate_input(text);
    app.tree()
}

/// What the list shows, in its order, and which one is chosen.
fn options(app: &mut Mac) -> (Vec<String>, Option<String>) {
    let shown = app.tree();
    let mut options: Vec<_> = nodes(&shown)
        .into_iter()
        .filter(|node| node["role"] == "ListBoxOption")
        .collect();
    options.sort_by_key(|node| node["position_in_set"].as_u64());
    let name = |node: &serde_json::Value| node["label"].as_str().unwrap().to_owned();
    let chosen = options.iter().find(|node| node["selected"] == true);
    let chosen = chosen.map(name);
    (options.iter().map(name).collect(), chosen)
}

fn chosen(app: &mut Mac) -> String {
    options(app).1.unwrap_or_default()
}

fn is_open(app: &mut Mac) -> bool {
    app.tree();
    app.find("find-panel").is_some()
}

#[gpui_kit::test]
fn the_keys_and_the_button_open_it_with_the_focus_in_its_field(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    assert!(!is_open(&mut app));
    for by_key in [true, false] {
        let shown = match by_key {
            true => app.keys("cmd-k"),
            false => app.click("find"),
        };
        assert!(is_open(&mut app));
        assert_eq!(app.focused(), "Find or do something");
        assert_eq!(labels(&shown, "Dialog"), ["Find"]);
        assert_eq!(labels(&shown, "ListBox"), ["Results"]);
        // It has nothing else for Tab, and the page below gets no keys.
        app.keys("tab");
        assert_eq!(app.focused(), "Find or do something");
        app.keys("shift-tab");
        assert_eq!(app.focused(), "Find or do something");
        // The same keys again change nothing.
        app.keys("cmd-k");
        assert!(is_open(&mut app));
        app.keys("escape");
        assert!(!is_open(&mut app));
        assert_eq!(app.place(), Place::Now);
    }
}

#[gpui_kit::test]
fn part_of_a_name_and_return_open_the_instance(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    app.keys("cmd-k");
    let shown = input(&mut app, "BUILD");
    assert_eq!(chosen(&mut app), "web-build in shop, Running");
    assert_eq!(
        announced(&shown),
        "web-build in shop, Running. 1 of 1 result."
    );
    let shown = app.keys("enter");
    assert!(!is_open(&mut app));
    assert_eq!(app.place(), Place::Project("shop".into()));
    assert!(labels(&shown, "Heading").contains(&"web-build".into()));
    let web = ("shop".to_owned(), "web-build".to_owned());
    assert_eq!(app.visits.borrow().last(), Some(&Some(web)));
    // The next time it starts anew.
    app.keys("cmd-k");
    assert_eq!(chosen(&mut app), "Now page");
}

#[gpui_kit::test]
fn the_same_name_in_two_projects_is_there_twice(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    app.keys("cmd-k");
    input(&mut app, "web");
    let (names, first) = options(&mut app);
    assert_eq!(
        names,
        [
            "web in default, Running",
            "web in shop, Running",
            "web-build in shop, Running",
        ]
    );
    assert_eq!(first.as_deref(), Some("web in default, Running"));
    // The arrows stop at both ends and leave the text alone.
    app.keys("up");
    assert_eq!(chosen(&mut app), names[0]);
    let shown = app.keys("down");
    assert_eq!(announced(&shown), "web in shop, Running. 2 of 3 results.");
    app.keys("down down down");
    assert_eq!(chosen(&mut app), names[2]);
    app.keys("up enter");
    let web = ("shop".to_owned(), "web".to_owned());
    assert_eq!(app.visits.borrow().last(), Some(&Some(web)));
}

#[gpui_kit::test]
fn a_press_chooses_and_a_press_outside_closes(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    app.keys("cmd-k");
    input(&mut app, "history");
    app.click("find-result-0");
    assert!(!is_open(&mut app));
    assert_eq!(app.place(), Place::History);
    app.keys("cmd-k");
    // Over the entry of Now, which must not get the press.
    let entry = app.area("go-now").center();
    app.w.simulate_click(entry, Default::default());
    assert!(!is_open(&mut app));
    assert_eq!(app.place(), Place::History);
    // A press on the panel beside the results keeps the field.
    app.keys("cmd-k");
    let panel = app.area("find-panel");
    let beside = panel.origin + gpui_kit::point(px(12.), px(6.));
    app.w.simulate_click(beside, Default::default());
    assert!(is_open(&mut app));
    assert_eq!(app.focused(), "Find or do something");
}

#[gpui_kit::test]
fn a_press_opens_nothing_else_when_the_list_changes_under_it(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    app.keys("cmd-k");
    input(&mut app, "web");
    let first = app.area("find-result-0").center();
    let (left, none) = (MouseButton::Left, Modifiers::default());
    app.w.simulate_mouse_down(first, left, none);
    // Another one is there at the release.
    app.roster.upsert(vec![instance("aaa", "web")]);
    app.show();
    assert_eq!(options(&mut app).0[0], "web in aaa, Running");
    let visits = app.visits.borrow().len();
    app.w.simulate_mouse_up(first, left, none);
    app.tree();
    assert!(is_open(&mut app));
    assert_eq!(app.visits.borrow().len(), visits);
}

#[gpui_kit::test]
fn without_a_match_it_says_so_and_keeps_the_text(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    app.keys("cmd-k");
    let shown = input(&mut app, "zebra");
    assert_eq!(options(&mut app), (vec![], None));
    let words = "Nothing matches “zebra”.";
    assert!(labels(&shown, "Label").contains(&words.into()));
    assert_eq!(announced(&shown), words);
    app.keys("enter down up");
    assert!(is_open(&mut app));
    assert_eq!(announced(&app.tree()), words);
    app.keys("backspace backspace backspace backspace backspace");
    assert_eq!(chosen(&mut app), "Now page");
}

#[gpui_kit::test]
fn it_takes_no_more_than_256_characters(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    app.keys("cmd-k");
    // Each is three bytes long.
    let most = "倉".repeat(LONGEST);
    let shown = input(&mut app, &most);
    assert_eq!(announced(&shown), format!("Nothing matches “{most}”."));
    let shown = input(&mut app, "x");
    assert_eq!(announced(&shown), format!("Nothing matches “{most}”."));
}

#[gpui_kit::test]
fn the_others_are_counted_in_the_panel(cx: &mut TestAppContext) {
    let names: Vec<_> = (0..300).map(|n| format!("box-{n:03}")).collect();
    let list: Vec<_> = names.iter().map(|name| ("shop", &**name)).collect();
    let mut app = mac(cx, &list);
    app.keys("cmd-k");
    let shown = input(&mut app, "box");
    assert!(labels(&shown, "Label").contains(&"250 more".into()));
    assert!(announced(&shown).ends_with("1 of 300 results."));
    // The chosen one is always in view, also in the smallest window.
    app.w.simulate_resize(size(px(800.), px(540.)));
    for _ in 0..49 {
        app.keys("down");
    }
    app.tree();
    let (list, row) = (app.area("find-results"), app.area("find-result-49"));
    assert!(row.top() >= list.top() && row.bottom() <= list.bottom());
    let panel = app.area("find-panel");
    assert!(panel.bottom() <= px(540.) && panel.top() >= px(0.));
    app.keys("up");
    assert!(chosen(&mut app).starts_with("box-048"));
}

#[gpui_kit::test]
fn the_chosen_result_stays_the_same_while_the_list_changes(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    app.keys("cmd-k");
    input(&mut app, "web");
    app.keys("down");
    assert_eq!(chosen(&mut app), "web in shop, Running");
    app.roster
        .upsert(vec![instance("aaa", "web"), instance("shop", "web2")]);
    app.show();
    assert_eq!(chosen(&mut app), "web in shop, Running");
    let mut stopped = instance("shop", "web");
    stopped.status = "Stopped".into();
    app.roster.upsert(vec![stopped]);
    app.show();
    assert_eq!(chosen(&mut app), "web in shop, Stopped");
    // It goes away before Return.
    app.roster.remove(&[("shop".into(), "web".into())]);
    let shown = app.show();
    assert_eq!(options(&mut app).1, None);
    assert_eq!(announced(&shown), "web is gone.");
    assert!(labels(&shown, "Label").contains(&"web is gone.".into()));
    let visits = app.visits.borrow().len();
    app.keys("enter");
    assert!(is_open(&mut app));
    assert_eq!(app.visits.borrow().len(), visits);
    assert_eq!(app.place(), Place::Now);
    // It comes back and is the chosen one again.
    app.roster.upsert(vec![instance("shop", "web")]);
    app.show();
    assert_eq!(chosen(&mut app), "web in shop, Running");
    // From what is gone, the arrows go on at its place.
    app.roster.remove(&[("shop".into(), "web".into())]);
    app.show();
    app.keys("down");
    assert_eq!(chosen(&mut app), "web-build in shop, Running");
}

/// 300 instances match, and the chosen one is far down.
fn far_down<'a>(cx: &'a mut TestAppContext, width: f32, height: f32) -> Mac<'a> {
    let names: Vec<_> = (0..300).map(|n| format!("box-{n:03}")).collect();
    let list: Vec<_> = names.iter().map(|name| ("shop", &**name)).collect();
    let mut app = mac(cx, &list);
    app.w.simulate_resize(size(px(width), px(height)));
    app.keys("cmd-k");
    input(&mut app, "box");
    for _ in 0..40 {
        app.keys("down");
    }
    assert!(in_view(&mut app, "find-result-40"));
    app
}

/// All of it is in the part of the list that shows.
fn in_view(app: &mut Mac, id: &str) -> bool {
    let (list, item) = (app.area("find-results"), app.area(id));
    item.top() >= list.top() && item.bottom() <= list.bottom()
}

const SIZES: [(f32, f32); 2] = [(800., 540.), (1280., 820.)];

#[gpui_kit::test]
fn a_chosen_result_far_down_that_goes_away_is_seen_to_be_gone(cx: &mut TestAppContext) {
    for (width, height) in SIZES {
        let mut app = far_down(&mut *cx, width, height);
        app.roster.remove(&[("shop".into(), "box-040".into())]);
        let shown = app.show();
        assert_eq!(announced(&shown), "box-040 is gone.");
        assert!(in_view(&mut app, "find-gone"), "{width}");
        let visits = app.visits.borrow().len();
        app.keys("enter");
        assert!(is_open(&mut app));
        assert_eq!(app.visits.borrow().len(), visits);
        assert_eq!(app.place(), Place::Now);
        // Another change while it is gone leaves the list where the owner has
        // moved it.
        let before = wheel(&mut app, -200.);
        app.roster.upsert(vec![stopped("box-100")]);
        app.show();
        assert_eq!(app.area("find-result-0"), before);
        // It comes back at its place.
        app.roster.upsert(vec![instance("shop", "box-040")]);
        app.show();
        assert!(chosen(&mut app).starts_with("box-040"));
        assert!(in_view(&mut app, "find-result-40"), "{width}");
        // From what is gone, the arrows go on at its place.
        app.roster.remove(&[("shop".into(), "box-040".into())]);
        app.show();
        app.keys("down");
        assert!(chosen(&mut app).starts_with("box-041"));
        assert!(in_view(&mut app, "find-result-40"), "{width}");
    }
}

#[gpui_kit::test]
fn a_chosen_result_that_moves_stays_in_view(cx: &mut TestAppContext) {
    for (width, height) in SIZES {
        let mut app = far_down(&mut *cx, width, height);
        let earlier = (0..9).map(|n| instance("shop", &format!("box-00{n}-a")));
        app.roster.upsert(earlier.collect());
        app.show();
        assert!(chosen(&mut app).starts_with("box-040"));
        assert!(in_view(&mut app, "find-result-49"), "{width}");
        // With so many before it that it is the last one shown.
        let earlier = (0..9).map(|n| instance("shop", &format!("box-01{n}-a")));
        app.roster.upsert(earlier.collect());
        app.show();
        assert!(chosen(&mut app).starts_with("box-040"));
        assert!(in_view(&mut app, "find-result-49"), "{width}");
        // Those before it go away.
        let earlier = (0..30).map(|n| ("shop".into(), format!("box-{n:03}")));
        app.roster.remove(&earlier.collect::<Vec<_>>());
        app.show();
        assert!(chosen(&mut app).starts_with("box-040"));
        assert!(in_view(&mut app, "find-result-28"), "{width}");
    }
}

#[gpui_kit::test]
fn a_new_state_does_not_move_the_list(cx: &mut TestAppContext) {
    for (width, height) in SIZES {
        let mut app = far_down(&mut *cx, width, height);
        let before = wheel(&mut app, 900.);
        assert!(!in_view(&mut app, "find-result-40"));
        app.roster
            .upsert(vec![stopped("box-040"), stopped("box-002")]);
        app.show();
        assert!(chosen(&mut app).ends_with("Stopped"));
        assert_eq!(app.area("find-result-0"), before, "{width}");
        // Nor do others that come behind it.
        app.roster.upsert(vec![instance("shop", "box-041-a")]);
        app.show();
        assert_eq!(app.area("find-result-0"), before, "{width}");
    }
}

fn stopped(name: &str) -> observation::Instance {
    observation::Instance {
        status: "Stopped".into(),
        ..instance("shop", name)
    }
}

/// Move the list with the wheel. Where its first row is then.
fn wheel(app: &mut Mac, by: f32) -> Bounds<Pixels> {
    let before = app.area("find-result-0");
    let position = app.area("find-results").center();
    app.w.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(by))),
        ..Default::default()
    });
    app.tree();
    let after = app.area("find-result-0");
    assert_ne!(before, after);
    after
}

#[gpui_kit::test]
fn without_access_it_offers_the_rest_and_says_why(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    for (state, words) in [
        (InstanceState::NotConnected, "not connected to workloads"),
        (InstanceState::Removed, "not connected to workloads"),
        (InstanceState::Waiting, "waits for the list"),
    ] {
        app.only(state);
        let shown = app.keys("cmd-k");
        let (names, _) = options(&mut app);
        assert!(names.contains(&"Map page".into()) && names.contains(&"Settings".into()));
        assert!(!names.iter().any(|name| name.ends_with("project")));
        let said = announced(&shown);
        assert!(said.contains("Instances cannot be searched yet."), "{said}");
        assert!(said.contains(words), "{said}");
        let shown = input(&mut app, "web");
        assert!(announced(&shown).contains("Instances cannot be searched yet."));
        app.keys("escape");
    }
}

#[gpui_kit::test]
fn what_is_only_last_known_is_marked(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    app.keys("cmd-k");
    input(&mut app, "build");
    let mut list = app.roster.snapshot();
    list.state = InstanceState::NotCurrent(Outdated::Interrupted);
    app.receive(live(), list);
    assert_eq!(chosen(&mut app), "web-build in shop, last known: Running");
    assert!(app.find("find-note").is_some());
}

#[gpui_kit::test]
fn closing_gives_the_focus_back(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    app.focus_sidebar();
    app.keys("tab tab tab down");
    let before = app.focused();
    assert_eq!(before, "web, default, Running");
    for close in ["escape", "press"] {
        app.keys("cmd-k");
        input(&mut app, "x");
        match close {
            "press" => {
                app.w
                    .simulate_click(gpui_kit::point(px(4.), px(400.)), Default::default());
            }
            key => {
                app.keys(key);
            }
        }
        assert!(!is_open(&mut app), "{close}");
        assert_eq!(app.focused(), before, "{close}");
    }
    // What had the focus goes while Find is open.
    app.keys("cmd-k");
    app.roster.complete(Vec::new());
    app.show();
    assert!(is_open(&mut app));
    app.keys("escape");
    assert_eq!(app.focused(), "Now");
}

/// The small panel on Now goes when Find takes the focus, and its buttons with
/// it.
#[gpui_kit::test]
fn the_small_panel_closes_below_it(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    for (from, button) in [
        ("row-default/web", "Show in default"),
        ("spot-default/web", "Show in default"),
        ("row-agent-0", "Manage…"),
    ] {
        app.click(from);
        assert_eq!(app.focused(), button, "{from}");
        app.keys("cmd-k");
        assert!(is_open(&mut app), "{from}");
        assert!(app.find("small-panel").is_none(), "{from}");
        input(&mut app, "x");
        app.keys("escape");
        assert!(!is_open(&mut app), "{from}");
        assert!(app.find("small-panel").is_none(), "{from}");
        assert_eq!(app.focused(), "Now", "{from}");
        // The keys work from there.
        app.keys("cmd-k");
        assert!(is_open(&mut app), "{from}");
        app.keys("escape");
        // And Find leads on from the panel.
        app.click(from);
        app.keys("cmd-k");
        input(&mut app, "history");
        app.keys("enter");
        assert_eq!(app.place(), Place::History, "{from}");
        assert_ne!(app.focused(), "", "{from}");
        app.click("go-now");
        assert!(app.find("small-panel").is_none(), "{from}");
    }
}

#[gpui_kit::test]
fn another_page_from_the_menu_closes_it(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    app.keys("cmd-k");
    app.act(|view, window, cx| view.select(Page::History, window, cx));
    assert!(!is_open(&mut app));
    assert_eq!(app.place(), Place::History);
}

#[gpui_kit::test]
fn each_command_does_what_it_says(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    app.keys("cmd-k");
    input(&mut app, "connect an");
    app.keys("enter");
    assert!(!is_open(&mut app) && app.find("ready").is_some());
    app.click("ready-done");
    app.keys("cmd-k");
    input(&mut app, "claude");
    assert_eq!(chosen(&mut app), "Claude Code agent, can make changes");
    app.keys("enter");
    assert!(app.find("ready").is_some());
    app.click("ready-done");
    // Not while the host cannot create any.
    app.keys("cmd-k");
    input(&mut app, "create");
    assert_eq!(options(&mut app).0, [""; 0]);
}

#[gpui_kit::test]
fn typing_sends_and_reads_nothing(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    let asked = |app: &Mac| {
        (
            app.connects.get(),
            app.retries.get(),
            app.reads.get(),
            app.visits.borrow().len(),
        )
    };
    let before = asked(&app);
    app.keys("cmd-k");
    for letter in ["w", "e", "b", " ", "s", "h"] {
        input(&mut app, letter);
        app.keys("down up");
    }
    app.keys("escape");
    assert_eq!(asked(&app), before);
}

// A shell on the page below

gpui_kit::actions!(find_tests, [Clear]);

/// It takes Command-K, as the terminal does.
struct Plain {
    focus: FocusHandle,
    cleared: Rc<Cell<usize>>,
}

impl Render for Plain {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("fake")
            .debug_selector(|| "fake".into())
            .size_full()
            .key_context("Fake")
            .on_action(cx.listener(|this, _: &Clear, _, _| {
                this.cleared.set(this.cleared.get() + 1);
            }))
            .track_focus(&self.focus)
    }
}

/// A shell that was used.
struct Fake(Entity<Plain>);

impl Console for Fake {
    fn view(&self) -> AnyView {
        self.0.clone().into()
    }
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.0.read(cx).focus.clone()
    }
    fn used(&self, _: &App) -> bool {
        true
    }
    fn set_state(&self, _: ShellState, _: String, _: &mut Window, _: &mut App) {}
}

/// Close animations are short, and time stands still in tests.
fn settle(app: &mut Mac) -> String {
    app.tree();
    let clock = app.w.executor();
    clock.advance_clock(Duration::from_millis(400));
    app.tree()
}

/// Go to an instance with Find, and get its reading.
fn open_db(app: &mut Mac) {
    app.keys("cmd-k");
    input(app, "db");
    app.keys("enter");
    let mut visit = Visit::new(("default".into(), "db".into()));
    visit.follow(&app.roster, UNIX_EPOCH);
    let update = Update {
        observation: live(),
        detail: String::new(),
        restricted: false,
        access: None,
        instances: Some(app.roster.snapshot()),
        opened: Some(visit.snapshot()),
    };
    app.act(|view, _, cx| view.receive(update, cx));
    app.tree();
}

#[gpui_kit::test]
fn a_used_shell_asks_first_and_keeps_its_own_command_k(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    let cleared = Rc::<Cell<usize>>::default();
    let count = cleared.clone();
    app.act(|view, _, cx| {
        cx.bind_keys([KeyBinding::new("cmd-k", Clear, Some("Fake"))]);
        view.offer_actions(|_, _| 1, |_| {}, || {}, cx);
        view.offer_shell(
            move |_, _, cx| {
                let cleared = count.clone();
                let focus = cx.focus_handle().tab_stop(true);
                Some(Box::new(Fake(cx.new(|_| Plain { focus, cleared }))))
            },
            cx,
        );
    });
    open_db(&mut app);
    app.click("tab-Terminal");
    app.click("open-shell");
    app.act(|view, window, cx| {
        let open = ShellNews::State(ShellState::Open { paused: false });
        view.receive_shell(open, window, cx);
    });
    // Command-K is for the shell while it has the focus.
    let shell = app.area("fake").center();
    app.w.simulate_click(shell, Default::default());
    app.keys("cmd-k");
    assert_eq!(cleared.get(), 1);
    assert!(!is_open(&mut app));
    for end in [false, true] {
        // The button in the title bar still opens Find.
        app.click("find");
        assert!(is_open(&mut app));
        input(&mut app, "history");
        app.keys("enter");
        assert!(!is_open(&mut app));
        // It is the same question as from the sidebar.
        let shown = settle(&mut app);
        assert!(shown.contains("End the shell in db?"));
        assert_eq!(app.place().page(), Page::Instances);
        app.click(if end { "shell-end" } else { "shell-keep" });
        settle(&mut app);
        assert_eq!(app.place() == Place::History, end);
    }
}

/// Answer the app when it asks whether to stop `db`, and count what it sends.
fn asks(app: &mut Mac) -> Rc<Cell<usize>> {
    let confirmed = Rc::<Cell<usize>>::default();
    let count = confirmed.clone();
    let confirm = move |_| count.set(count.get() + 1);
    app.act(|view, _, cx| view.offer_actions(|_, _| 1, confirm, || {}, cx));
    confirmed
}

fn ask(app: &mut Mac) -> String {
    app.click("action-stop");
    let mut actions = Actions::default();
    let key = ("default".to_owned(), "db".to_owned());
    assert!(actions.ask(1, key, Action::Stop, &app.roster));
    actions.checked(Ok(Subject {
        kind: "container".into(),
        status: "Running".into(),
        created: UNIX_EPOCH,
        uuid: None,
        temporary: false,
        saved_memory: false,
    }));
    app.act(|view, window, cx| view.receive_actions(actions, window, cx));
    settle(app)
}

/// The dialog on the page of an instance comes first, so Find does not open.
#[gpui_kit::test]
fn a_dialog_stays_and_is_not_confirmed(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    let confirmed = asks(&mut app);
    open_db(&mut app);
    let shown = ask(&mut app);
    assert_eq!(labels(&shown, "AlertDialog").len(), 1, "{shown}");
    let shown = app.keys("cmd-k");
    assert!(!is_open(&mut app));
    assert_eq!(labels(&shown, "AlertDialog").len(), 1);
    assert_eq!(confirmed.get(), 0);
}

#[gpui_kit::test]
fn a_confirmation_in_the_details_stays_below_find(cx: &mut TestAppContext) {
    let mut app = mac(cx, &LIST);
    let confirmed = asks(&mut app);
    for (text, place) in [
        ("history", Place::History),
        ("shop", Place::Project("shop".into())),
    ] {
        app.click("project-default");
        app.click("tile-default/db");
        ask(&mut app);
        assert!(app.find("confirmation").is_some());
        assert_eq!(app.focused(), "Cancel");
        // It stays while Find is open, and gets none of the keys.
        app.keys("cmd-k");
        assert!(is_open(&mut app));
        input(&mut app, "zebra");
        app.keys("enter tab enter");
        assert!(is_open(&mut app));
        assert!(app.find("confirmation").is_some());
        app.keys("escape");
        assert!(!is_open(&mut app));
        assert!(app.find("confirmation").is_some());
        assert_eq!(app.focused(), "Cancel");
        // Another place ends it.
        app.keys("cmd-k");
        input(&mut app, text);
        app.keys("enter");
        assert_eq!(app.place(), place);
        assert!(app.find("confirmation").is_none());
        app.click("project-default");
        assert!(app.find("confirmation").is_none());
        assert_eq!(confirmed.get(), 0);
    }
}
