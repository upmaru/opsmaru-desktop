//! Every fact here is invented. Nothing connects anywhere.
use super::*;
use crate::{
    now::tests::{SOME, lost},
    page::Facts,
    place::Place,
    scene::Damaged,
    sidebar::tests::{App, instance, live, snapshot},
    tests::{labels, nodes, observe},
};
use gpui_kit::TestAppContext;
use observation::{Event, Health, Instances, Snapshot};

/// The description of the only picture.
fn picture(tree: &str) -> String {
    let mut all = nodes(tree)
        .into_iter()
        .filter(|node| node["role"] == "Image");
    let found = all.next().expect("a picture")["label"].clone();
    assert!(all.next().is_none(), "Only one picture");
    found.as_str().unwrap().to_owned()
}

/// Each instance or agent in the picture, from back to front.
fn shown(tree: &str) -> Vec<String> {
    let all = picture(tree);
    let parts = all.trim_end_matches('.').split(". ").skip(1);
    parts.map(Into::into).collect()
}

fn names(count: usize) -> Vec<String> {
    (0..count).map(|n| format!("i-{n:02}")).collect()
}

fn app<'a>(cx: &'a mut TestAppContext, count: usize, agents: &[Agent]) -> App<'a> {
    let names = names(count);
    let rows: Vec<_> = names.iter().map(|name| ("default", &**name)).collect();
    App::with(cx, &rows, agents)
}

fn status(app: &mut App, key: (&str, &str), status: &str) -> String {
    let mut changed = instance(key.0, key.1);
    changed.status = status.into();
    app.roster.upsert(vec![changed]);
    app.show()
}

#[gpui_kit::test]
fn it_shows_the_instances_and_agents_that_there_are(cx: &mut TestAppContext) {
    for (count, start, more) in [
        (0, "Picture of no instances", None),
        (1, "Picture of 1 instance", None),
        (5, "Picture of 5 instances", None),
        (6, "Picture of 6 instances", Some("1 more")),
        (17, "Picture of 17 instances", Some("12 more")),
    ] {
        for outside in 0..=Agent::ALL.len() {
            let mut app = app(cx, count, &Agent::ALL[..outside]);
            let tree = app.tree();
            let said = picture(&tree);
            let agents = match outside {
                0 => "no agents with access".into(),
                1 => "1 agent with access".into(),
                n => format!("{n} agents with access"),
            };
            assert!(
                said.starts_with(&format!("{start} and {agents}.")),
                "{said}"
            );
            let shown = shown(&tree);
            let inside = shown.iter().filter(|part| part.starts_with("i-"));
            assert_eq!(inside.count(), count.min(5), "{said}");
            let changes = shown.iter().filter(|part| part.ends_with(": Changes"));
            assert_eq!(changes.count(), outside, "{said}");
            for agent in &Agent::ALL[..outside] {
                let label = format!("label {}", agent_name(*agent));
                assert!(app.find(&label).is_some(), "{label}");
            }
            assert_eq!(app.find("more").is_some(), more.is_some(), "{count}");
            if let Some(more) = more {
                assert!(shown.contains(&more.into()), "{said}");
            }
        }
    }
}

#[gpui_kit::test]
fn a_very_long_list_has_five_in_the_ring(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[]);
    let mut all: Vec<_> = (0..10_005)
        .map(|n| {
            let mut instance = instance("default", &format!("i-{n:05}"));
            instance.status = "Stopped".into();
            instance
        })
        .collect();
    all[9_000].status = "Running".into();
    app.roster.complete(all);
    let tree = app.show();
    let said = picture(&tree);
    assert!(
        said.starts_with("Picture of at least 10000 instances"),
        "{said}"
    );
    let shown = shown(&tree);
    assert!(shown.contains(&"i-09000: Running".into()), "{said}");
    assert!(shown.contains(&"At least 9995 more".into()), "{said}");
}

/// Running ones come first when Now opens. After that nothing jumps.
#[gpui_kit::test]
fn an_instance_keeps_its_place_until_the_owner_leaves(cx: &mut TestAppContext) {
    let mut app = app(cx, 17, &[]);
    for n in 0..14 {
        status(&mut app, ("default", &format!("i-{n:02}")), "Stopped");
    }
    // Now was open all the time.
    let before = shown(&app.tree());
    assert_eq!(before.len(), 6, "{before:?}");
    assert!(before.contains(&"i-00: Stopped".into()));
    app.click("go-history");
    let opened = shown(&app.click("go-now"));
    for running in ["i-14", "i-15", "i-16"] {
        assert!(
            opened.contains(&format!("{running}: Running")),
            "{opened:?}"
        );
    }
    assert!(opened.contains(&"12 more".into()), "{opened:?}");
    let places = |app: &mut App| {
        ["i-00", "i-01", "i-14", "i-15", "i-16"].map(|name| {
            let area = app.area(&format!("label {name}"));
            // The word below a name can change its width.
            (area.center().x.round(), area.top())
        })
    };
    let at = places(&mut app);

    // Another client starts and stops some.
    for (name, word) in [
        ("i-00", "Running"),
        ("i-05", "Running"),
        ("i-14", "Stopped"),
    ] {
        status(&mut app, ("default", name), word);
    }
    let after = shown(&app.tree());
    assert!(after.contains(&"i-00: Running".into()), "{after:?}");
    assert!(after.contains(&"i-14: Stopped".into()), "{after:?}");
    assert_eq!(places(&mut app), at);
    // The connection is lost and comes back.
    let list = app.roster.snapshot();
    app.receive(lost(), list);
    app.only(InstanceState::Waiting);
    app.show();
    assert_eq!(places(&mut app), at);
    // Only a deleted one makes room, for one that runs.
    app.roster.remove(&[("default".into(), "i-01".into())]);
    let shown = shown(&app.show());
    assert!(shown.contains(&"i-05: Running".into()), "{shown:?}");
    assert!(shown.contains(&"11 more".into()), "{shown:?}");
}

#[gpui_kit::test]
fn equal_names_in_two_projects_are_two_instances(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[("a", "web"), ("b", "web")], &[]);
    assert_eq!(shown(&app.tree()), ["web: Running", "web: Running"]);
    let mut one = shown(&status(&mut app, ("b", "web"), "Stopped"));
    one.sort();
    assert_eq!(one, ["web: Running", "web: Stopped"]);
    app.roster.remove(&[("a".into(), "web".into())]);
    assert_eq!(shown(&app.show()), ["web: Stopped"]);
}

#[gpui_kit::test]
fn every_status_has_its_word_and_no_guess(cx: &mut TestAppContext) {
    use scene::State::*;
    let mut app = App::with(cx, &[("default", "web")], &[]);
    for (word, drawn) in [
        ("Running", Running),
        ("Ready", Running),
        ("Stopped", Stopped),
        ("Starting", Stopped),
        ("Stopping", Stopped),
        ("Aborting", Stopped),
        ("Freezing", Stopped),
        ("Frozen", Stopped),
        ("Thawed", Stopped),
        ("Error", Stopped),
        ("Something new", Other),
        ("", Other),
    ] {
        assert_eq!(drawing(word), drawn, "{word}");
        let tree = status(&mut app, ("default", "web"), word);
        let word = if word.is_empty() { "Unknown" } else { word };
        assert_eq!(shown(&tree), [format!("web: {word}")]);
        // The list says the same.
        assert!(labels(&tree, "Button").contains(&format!("web, default, {word}")));
    }
    // The one that this app has created now.
    let mut list = app.roster.snapshot();
    list.making = Some(("default".into(), "web".into()));
    let tree = app.receive(live(), list);
    assert_eq!(shown(&tree), ["web: Creating"]);
}

#[gpui_kit::test]
fn it_does_not_say_what_the_app_does_not_know(cx: &mut TestAppContext) {
    let entry = cx.update(|cx| cx.focus_handle());
    let p = cx.update(|cx| {
        crate::initialize(cx);
        palette(cx)
    });
    let rows: InstanceRows = [Arc::new(instance("default", "web"))].into();
    let list = |state| Instances {
        state,
        rows: rows.clone(),
        ..Default::default()
    };
    let standing = Standing::HasAccess {
        access: Access::LookOnly,
        expires: std::time::SystemTime::UNIX_EPOCH,
        earlier: None,
    };
    let starting = observe(Event::Authenticated(Snapshot {
        health: Health::Starting,
        ..snapshot("Host A")
    }));
    let empty = "Picture of an empty ring with the Upmaru orb.";
    for (observation, instances, agents, known, says) in [
        // Not connected to workloads, and the access could not be read.
        (live(), None, false, false, empty),
        (
            live(),
            None,
            true,
            true,
            "Picture of 1 agent with access. Codex: Look only.",
        ),
        (
            live(),
            Some(list(InstanceState::Current)),
            false,
            false,
            "Picture of 1 instance. web: Running.",
        ),
        (
            live(),
            Some(list(InstanceState::Current)),
            false,
            true,
            "Picture of 1 instance and no agents with access. web: Running.",
        ),
        // The access is from before, and this picture has its colors.
        (starting, None, true, true, empty),
        (observe(Event::Missing), None, false, false, empty),
        (
            observe(Event::Offline),
            None,
            true,
            true,
            "Last known picture of 1 agent with access. Codex: Look only.",
        ),
    ] {
        let mut facts = Facts::new(observation, entry.clone(), Default::default());
        facts.offers_instances = true;
        facts.instances = instances;
        facts.agents = Vec::from_iter(agents.then_some((Agent::Codex, standing)));
        facts.agents_known = known;
        let scene = Ring::default().scene(&facts, &Saying::new(&facts, p));
        assert_eq!(scene.describe(), says);
    }
}

#[gpui_kit::test]
fn what_was_last_known_says_so(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    let list = app.roster.snapshot();
    let said = picture(&app.receive(lost(), list));
    assert!(
        said.starts_with("Last known picture of 3 instances"),
        "{said}"
    );
    // The day comes first if it was not today.
    let timed = said.matches(": Running at ").count() + said.matches(": Running on ").count();
    assert_eq!(timed, 3, "{said}");
    app.roster.outdated(observation::Outdated::Closed);
    let said = picture(&app.show());
    assert!(
        said.starts_with("Last known picture of 3 instances"),
        "{said}"
    );
    assert_eq!(said.matches(": Running.").count(), 3, "{said}");
}

/// The window is this much wider than the page.
const BESIDE: f32 = sidebar::WIDTH;

#[gpui_kit::test]
fn the_layout_follows_the_width_and_the_text(cx: &mut TestAppContext) {
    let long = "w".repeat(63);
    let mut app = App::with(cx, &[("default", &long), ("default", "db")], &Agent::ALL);
    let other = agent_name(Agent::Other);
    for (width, beside, named) in [
        (1400., true, true),
        (1060., true, true),
        (1000., true, true),
        (999., false, true),
        (620., false, true),
        (619., false, false),
        (576., false, false),
    ] {
        app.w.simulate_resize(size(px(width + BESIDE), px(820.)));
        app.tree();
        let (hello, picture) = (app.area("hello"), app.area("picture"));
        assert_eq!(hello.bottom() <= picture.top(), !beside, "{width}");
        assert!(picture.left() >= px(BESIDE) && picture.right() <= px(width + BESIDE));
        assert!(app.area("lists").top() >= picture.bottom() - px(TUCK));
        for name in [&*long, "db", "Claude Code", "Codex", other] {
            let label = app.find(&format!("label {name}"));
            assert_eq!(label.is_some(), named, "{width}: {name}");
            let Some(label) = label else { continue };
            assert!(
                picture.dilate(px(0.5)).contains(&label.origin),
                "{width}: {name}"
            );
            assert!(label.right() <= picture.right(), "{width}: {name}");
            assert!(label.bottom() <= picture.bottom(), "{width}: {name}");
            assert!(!label.intersects(&hello), "{width}: {name}");
        }
    }
}

/// What the owner can press comes before the picture, and a long explanation
/// never runs into it.
#[gpui_kit::test]
fn a_card_or_a_long_sentence_stands_above_the_picture(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    app.only(InstanceState::NotConnected);
    let (card, picture) = (app.area("connect-workloads"), app.area("picture"));
    assert!(app.area("hello").bottom() <= card.top() && card.bottom() <= picture.top());
    for (detail, beside) in [("", true), (&*"A reason that goes on. ".repeat(12), false)] {
        let update = observation::Update {
            observation: observe(Event::Offline),
            detail: detail.into(),
            restricted: false,
            access: None,
            instances: None,
            opened: None,
        };
        app.act(|view, _, cx| view.receive(update, cx));
        app.tree();
        let (hello, picture) = (app.area("hello"), app.area("picture"));
        assert_eq!(hello.bottom() > picture.top(), beside, "{detail}");
    }
}

#[gpui_kit::test]
fn the_count_of_the_others_leads_to_the_list(cx: &mut TestAppContext) {
    let mut app = app(cx, 17, &[Agent::Codex]);
    for (width, height) in [(1280., 820.), (960., 640.), (800., 540.)] {
        app.w.simulate_resize(size(px(width), px(height)));
        app.act(|view, _, _| view.scroll.set_offset(Default::default()));
        let tree = app.tree();
        // For the keyboard and a screen reader the list itself follows.
        assert!(!labels(&tree, "Button").contains(&"12 more".into()));
        if app.area("more").bottom() > px(height) {
            app.keys("pagedown");
        }
        app.click("more");
        assert_eq!(app.focused(), "i-00, default, Running", "{width}");
        let row = app.area("row-default/i-00");
        assert!(row.top() >= px(theme::HEADER), "{width}: {row:?}");
        assert!(row.bottom() <= px(height), "{width}: {row:?}");
        assert_eq!(app.place(), Place::Now);
    }
}

#[gpui_kit::test]
fn the_page_works_without_the_picture(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Damaged));
    let mut app = app(cx, 6, &[Agent::Codex]);
    let tree = app.tree();
    assert!(app.find("more").is_none() && app.find("label Codex").is_none());
    assert!(tree.contains("6 of 6 instances are running."));
    assert!(
        picture(&tree).contains("6 instances"),
        "It says what it was for"
    );
    let buttons = labels(&tree, "Button");
    assert!(buttons.contains(&"i-00, default, Running".into()));
    assert!(buttons.iter().any(|name| name.starts_with("Codex, ")));
}

#[test]
fn the_dots_leave_the_text_free_and_fade_out() {
    let area = |x, y, w, h| Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
    let picture = area(224., 0., 1060., 600.);
    let hello = area(248., 60., 340., 100.);
    let beside = |x, y| shade([x, y], picture, Some(hello));
    // On the text, and around it.
    assert_eq!(beside(300., 80.), 0.);
    assert_eq!(beside(260., 150.), 0.);
    let mut before = 0.;
    for x in [500., 520., 530., 540., 900.] {
        let now = beside(x, 100.);
        assert!(now >= before, "{x}");
        before = now;
    }
    assert_eq!(before, 1.);
    // They are whole beside the bar, and gone at the end of the picture.
    assert_eq!(beside(900., 10.), 1.);
    assert_eq!(beside(900., 460.), 1.);
    assert!(beside(900., 540.) < 0.5);
    assert_eq!(beside(900., 600.), 0.);
    // Below text they begin softly too.
    let below = |y| shade([900., y], picture, None);
    assert_eq!((below(0.), below(300.), below(600.)), (0., 1., 0.));
}

#[gpui_kit::test]
fn the_dots_are_behind_the_page(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    app.tree();
    let count = app.w.update(|window, _| {
        let small = |b: Bounds<gpui_kit::ScaledPixels>| b.size.width.as_f32() <= 4.;
        let quads = window.painted_quads();
        quads.iter().filter(|quad| small(quad.bounds)).count()
    });
    assert!(count > 800, "{count}");
}
