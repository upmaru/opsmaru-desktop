//! Every fact here is invented. Nothing connects anywhere.
use super::*;
use crate::{
    now::tests::{SOME, lost},
    project::{Projects, tiles::Look},
    sidebar::tests::{App, grant, instance},
    tests::{labels, nodes, observe},
};
use gpui_kit::TestAppContext;
use observation::Event;

/// The name of the open panel, and what it says from top to bottom.
fn panel(tree: &str) -> Option<(String, Vec<String>)> {
    let all = nodes(tree);
    let text = |node: &serde_json::Value| node["label"].as_str().map(str::to_owned);
    let open = all.iter().find(|node| node["role"] == "Dialog")?;
    let facts = all.iter().filter(|node| node["role"] == "Group");
    let facts = facts.filter_map(text).filter(|text| {
        let fields = ["Status", "Project", "Type", "Image", "Access", "Last known"];
        let field = text.split_once(": ").map(|(field, _)| field);
        field.is_some_and(|f| fields.iter().any(|name| f.starts_with(name)))
    });
    Some((text(open)?, facts.collect()))
}

fn name(tree: &str) -> Option<String> {
    panel(tree).map(|(name, _)| name)
}

/// To the beginning or the end of the page.
fn scroll(app: &mut App, end: bool) {
    app.act(|view, _, cx| {
        let last = -view.scroll.max_offset().y;
        let y = if end { last } else { px(0.) };
        view.scroll.set_offset(point(px(0.), y));
        cx.notify();
    });
    app.tree();
}

#[gpui_kit::test]
fn a_row_opens_the_panel_and_gets_the_focus_back(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &SOME, &[Agent::Codex]);
    let mut web = instance("default", "web");
    (web.kind, web.image) = ("virtual-machine".into(), Some("Sample Linux".into()));
    app.roster.upsert(vec![web]);
    assert_eq!(panel(&app.show()), None);
    app.focus_sidebar();
    app.keys("tab tab tab down");
    let shown = app.keys("enter");
    let facts = [
        "Status: Running",
        "Project: default",
        "Type: Virtual machine",
        "Image: Sample Linux",
    ];
    let facts = facts.map(String::from).to_vec();
    assert_eq!(panel(&shown), Some(("web".into(), facts)));
    assert_eq!(app.focused(), "Show in default");
    app.keys("shift-tab");
    assert_eq!(app.focused(), "Close");
    for leave in ["enter", "escape"] {
        assert_eq!(panel(&app.keys(leave)), None, "{leave}");
        assert_eq!(app.focused(), "web, default, Running", "{leave}");
        app.keys("enter");
    }
    app.keys("escape");
    // The agent too.
    app.keys("tab");
    assert!(app.focused().starts_with("Codex, "));
    let (title, facts) = panel(&app.keys("space")).unwrap();
    assert_eq!(title, "Codex");
    assert_eq!(facts[0], "Access: Can make changes");
    assert!(facts[1].starts_with("Access ends: 3 January 2027") || facts[1].contains("4 January"));
    assert_eq!(app.focused(), "Manage…");
    app.keys("escape");
    assert!(app.focused().starts_with("Codex, "));
    // No reading of an instance, and none of the access of agents.
    assert!(app.visits.take().is_empty());
    assert_eq!(app.place(), Place::Now);
}

#[gpui_kit::test]
fn the_picture_opens_the_same_panel_as_the_row(cx: &mut TestAppContext) {
    let agents = [Agent::ClaudeCode, Agent::Codex];
    let mut app = App::with(cx, &SOME, &agents);
    app.focus_sidebar();
    for (size, labeled) in [
        ((1280., 820.), true),
        ((960., 700.), true),
        ((800., 640.), false),
    ] {
        app.w
            .simulate_resize(gpui_kit::size(px(size.0), px(size.1)));
        for (row, spot, label) in [
            ("row-default/web", "spot-default/web", "label web"),
            ("row-other/shop", "spot-other/shop", "label shop"),
            ("row-agent-0", "spot-agent-0", "label Claude Code"),
            ("row-agent-1", "spot-agent-1", "label Codex"),
        ] {
            // A row can be out of view.
            scroll(&mut app, true);
            let from_row = panel(&app.click(row));
            assert!(from_row.is_some(), "{size:?}: {row}");
            app.keys("escape");
            app.focus_sidebar();
            scroll(&mut app, false);
            assert_eq!(app.find(label).is_some(), labeled, "{size:?}: {label}");
            for part in [Some(spot), labeled.then_some(label)].into_iter().flatten() {
                assert_eq!(panel(&app.click(part)), from_row, "{size:?}: {part}");
                app.keys("escape");
                assert_eq!(app.focused(), "Now", "Where it was");
            }
        }
    }
    assert!(app.visits.take().is_empty());
}

/// Inside the window, clear of the bar, and beside what it is about.
#[gpui_kit::test]
fn the_panel_stays_inside_the_window(cx: &mut TestAppContext) {
    let long = "w".repeat(63);
    let rows = [
        ("default", "a"),
        ("default", "b"),
        (&*long, &*long),
        ("x", "c"),
        ("x", "d"),
    ];
    let mut app = App::with(cx, &rows, &Agent::ALL);
    for (width, height) in [(1280., 820.), (960., 640.), (800., 540.)] {
        app.w.simulate_resize(gpui_kit::size(px(width), px(height)));
        for end in [false, true] {
            let window = Bounds::from_corners(
                point(px(sidebar::WIDTH), px(theme::HEADER)),
                point(px(width), px(height)),
            );
            let things = rows
                .iter()
                .map(|(project, name)| format!("{project}/{name}"));
            let things = things.chain((0..3).map(|i| format!("agent-{i}")));
            for (thing, from) in things.flat_map(|t| [(t.clone(), "spot"), (t, "row")]) {
                app.focus_sidebar();
                scroll(&mut app, end);
                let id = format!("{from}-{thing}");
                let at = format!("{id} at {width}, {end}");
                let about = app
                    .find(&id)
                    .filter(|about| window.contains(&about.center()));
                let Some(about) = about else { continue };
                assert!(panel(&app.click(&id)).is_some(), "{at}");
                let shown = app.area("small-panel");
                assert!(window.contains(&shown.origin), "{at}: {shown:?}");
                assert!(window.contains(&shown.bottom_right()), "{at}: {shown:?}");
                // Its button is in view.
                let button = app.area("panel-go-on");
                assert!(button.bottom() < shown.bottom(), "{at}");
                assert!(button.right() < shown.right(), "{at}");
                // With 3 agents and names this long no window is high enough
                // for every row.
                if from == "spot" && !thing.contains(&long) {
                    assert!(!shown.intersects(&about), "{at}: {shown:?} on {about:?}");
                }
                app.keys("escape");
            }
        }
    }
}

#[gpui_kit::test]
fn a_deleted_instance_takes_its_panel_along(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    let web = ("default".to_owned(), "web".to_owned());
    // From the picture. Another one with the same name stays open.
    app.roster.upsert(vec![instance("other", "web")]);
    app.show();
    app.click("spot-other/web");
    app.roster.remove(std::slice::from_ref(&web));
    assert_eq!(name(&app.show()).as_deref(), Some("web"));
    assert_eq!(app.focused(), "Show in other");
    app.roster.remove(&[("other".into(), "web".into())]);
    assert_eq!(panel(&app.show()), None);
    assert_eq!(app.focused(), "db, default, Running", "The list");
    // From the list, where the next one takes its place.
    app.roster.upsert(vec![instance("default", "web")]);
    app.show();
    app.click("row-default/web");
    app.roster.remove(&[web]);
    assert_eq!(panel(&app.show()), None);
    assert_eq!(app.focused(), "shop, other, Running");
    // The last one.
    app.click("row-other/shop");
    app.roster.complete(Vec::new());
    assert_eq!(panel(&app.show()), None);
    assert_eq!(app.focused(), "Now");
    assert!(app.visits.take().is_empty());
}

#[gpui_kit::test]
fn an_agent_without_access_takes_its_panel_along(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &SOME, &[]);
    let ends = [
        (Agent::ClaudeCode, 600),
        (Agent::Codex, 1200),
        (Agent::Other, 1800),
    ];
    let grants = ends.map(|(agent, end)| (agent, grant(end)));
    app.grants.replace(grants.into_iter().collect());
    // This page reads the access again.
    app.click("connect-agent");
    app.click("ready-done");
    // From the list. The panel stays when another agent goes.
    app.click("row-agent-1");
    assert_eq!(name(&app.wait_until(601)).as_deref(), Some("Codex"));
    assert_eq!(app.focused(), "Manage…");
    assert_eq!(panel(&app.wait_until(1201)), None);
    let last = app.focused();
    assert!(last.starts_with("Other MCP client, "), "The list: {last}");
    // From the picture, and the last one.
    app.focus_sidebar();
    assert!(panel(&app.click("spot-agent-0")).is_some());
    assert_eq!(app.focused(), "Manage…");
    assert_eq!(panel(&app.wait_until(1801)), None);
    assert!(app.find("row-agent-2").is_none());
    assert_eq!(app.focused(), "Now");
}

#[gpui_kit::test]
fn an_open_panel_follows_what_the_app_knows(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    app.click("row-default/web");
    let status = |tree: &str| panel(tree).unwrap().1[0].clone();
    let mut web = instance("default", "web");
    web.status = "Stopped".into();
    app.roster.upsert(vec![web]);
    assert_eq!(status(&app.show()), "Status: Stopped");
    // The connection is lost. The row says when.
    let list = app.roster.snapshot();
    let last = status(&app.receive(lost(), list));
    assert!(last.starts_with("Last known: Stopped "), "{last}");
    assert_eq!(app.focused(), "Show in default");
    // Nothing is known any more.
    let shown = app.receive(observe(Event::Denied), Default::default());
    assert_eq!(panel(&shown), None);
    assert_eq!(app.focused(), "Now");
    // An agent of a Macus that does not answer.
    app.show();
    app.click("row-agent-0");
    let list = app.roster.snapshot();
    let last = status(&app.receive(lost(), list));
    assert_eq!(last, "Last known: Can make changes");
}

#[gpui_kit::test]
fn the_panel_closes_when_the_owner_goes_on(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &SOME, &[Agent::Codex]);
    // A press beside it does only that.
    app.click("row-default/db");
    let shown = app.click("row-other/shop");
    assert_eq!(panel(&shown), None);
    assert_eq!(app.focused(), "db, default, Running");
    // Tab goes on, and nothing covers what gets the focus.
    app.keys("enter");
    assert!(app.find("small-panel").is_some());
    assert_eq!(panel(&app.keys("tab")), None);
    assert_ne!(app.focused(), "Show in default");
    // Another page, and back.
    app.click("row-default/db");
    app.click("go-history");
    assert_eq!(panel(&app.click("go-now")), None);
    // It leads to the access of the agent.
    app.click("spot-agent-0");
    let shown = app.click("panel-go-on");
    assert!(labels(&shown, "Heading").contains(&"Connect an agent".into()));
    let back = app.click("ready-done");
    assert_eq!(panel(&back), None);
}

/// The instance whose details show beside the others, if it is also selected.
fn beside(app: &mut App) -> Option<InstanceKey> {
    app.view.read_with(app.w, |view, cx| {
        let list = &view.projects.read(cx).instances;
        let key = list.beside()?.key().clone();
        let at = list.cursor.selected()?;
        (list.rows()?.get(at)?.key() == key).then_some(key)
    })
}

#[gpui_kit::test]
fn show_in_opens_the_project_with_the_instance_selected(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    app.roster.upsert(vec![instance("other", "web")]);
    app.show();
    let key = |project: &str, name: &str| Some((project.to_owned(), name.to_owned()));
    // From a row and from the picture, also with an equal name elsewhere.
    for (from, project) in [
        ("row-default/web", "default"),
        ("spot-other/web", "other"),
        ("spot-default/web", "default"),
    ] {
        app.click(from);
        // The owner went on in the sidebar once, before a list was back.
        app.act(|view, _, cx| {
            view.projects
                .update(cx, |projects, _| projects.instances.stay_away())
        });
        app.click("panel-go-on");
        assert_eq!(app.place(), Place::Project(project.into()), "{from}");
        assert_eq!(beside(&mut app), key(project, "web"), "{from}");
        assert!(app.focused().starts_with("web, "), "{from}");
        app.click("go-now");
    }
    // As a list, where the focus is on the table and the row is selected.
    app.act(|view, _, cx| {
        let list = |projects: &mut Projects, cx: &mut Context<Projects>| {
            projects.instances.show_as(Look::List, cx)
        };
        view.projects.update(cx, list);
    });
    app.click("row-default/web");
    app.click("panel-go-on");
    assert_eq!(beside(&mut app), key("default", "web"));
    // The keys go on from there. Escape closes the details first.
    app.keys("up");
    assert_eq!(beside(&mut app), key("default", "db"));
    app.keys("escape");
    assert_eq!(beside(&mut app), None);
    assert_eq!(app.place(), Place::Project("default".into()));
    // Later the page starts without a selection, as always.
    app.click("go-now");
    app.click("project-default");
    assert_eq!(beside(&mut app), None);
    assert!(app.visits.take().is_empty(), "No instance opened");
}

#[gpui_kit::test]
fn show_in_never_selects_another_instance(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    let web = Arc::new(instance("default", "web"));
    // It is deleted between the press and the next list.
    app.act(|view, window, cx| view.go(Place::Details(web.clone()), window, cx));
    app.roster.remove(&[web.key()]);
    app.show();
    app.click("go-now");
    app.act(|view, window, cx| view.go(Place::Details(web.clone()), window, cx));
    app.tree();
    assert_eq!(app.place(), Place::Project("default".into()));
    assert_eq!(beside(&mut app), None);
    // From an open instance, which closes.
    let [db, shop] = [("default", "db"), ("other", "shop")].map(|(p, n)| Arc::new(instance(p, n)));
    app.act(|view, window, cx| view.go(Place::Instance(db.clone()), window, cx));
    app.tree();
    app.act(|view, window, cx| view.go(Place::Details(shop.clone()), window, cx));
    app.tree();
    assert_eq!(app.visits.take(), [Some(db.key()), None]);
    assert_eq!(app.place(), Place::Project("other".into()));
    assert_eq!(beside(&mut app), Some(shop.key()));
}

#[gpui_kit::test]
fn the_page_scrolls_below_the_panel(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    app.w.simulate_resize(gpui_kit::size(px(800.), px(540.)));
    app.tree();
    app.click("spot-default/db");
    let before = app.area("spot-default/db");
    app.keys("pagedown");
    assert!(app.area("spot-default/db").top() < before.top());
    let shown = app.area("small-panel");
    assert!(shown.top() >= px(theme::HEADER) && shown.bottom() <= px(540.));
}

#[gpui_kit::test]
fn an_agent_can_be_managed_only_where_the_app_can(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &SOME, &[Agent::Codex]);
    app.click("row-agent-1");
    assert_eq!(app.focused(), "Manage…");
    let page = app.view.read_with(app.w, |view, _| view.first.clone());
    page.update(app.w, |page, cx| {
        let mut facts = (*page.facts).clone();
        facts.can.connect_agent = false;
        page.facts = Rc::new(facts);
        let look = page.look.as_ref().unwrap();
        assert_eq!(page.look_handles(look), std::slice::from_ref(&page.close));
        let saying = Saying::new(&page.facts, palette(cx));
        let says = page.says(&look.thing, &saying);
        assert!(says.unwrap().go_on.is_none());
    });
}

#[gpui_kit::test]
fn an_earlier_token_is_named(cx: &mut TestAppContext) {
    let app = App::with(cx, &SOME, &[Agent::Codex]);
    let page = app.view.read_with(app.w, |view, _| view.first.clone());
    page.update(app.w, |page, cx| {
        let mut facts = (*page.facts).clone();
        facts.agents[0].1 = Standing::HasAccess {
            access: Access::LookOnly,
            expires: std::time::SystemTime::UNIX_EPOCH,
            earlier: Some(Access::Changes),
        };
        page.facts = Rc::new(facts);
        let saying = Saying::new(&page.facts, palette(cx));
        let says = page.says(&Thing::Agent(Agent::Codex), &saying).unwrap();
        assert!(says.note.unwrap().contains("It allows changes."));
    });
}

#[test]
fn it_goes_below_then_above_then_beside() {
    let area = |x, y, w, h| Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
    let clear = area(100., 50., 1000., 700.);
    let panel = size(px(280.), px(300.));
    let at = |about, middle| {
        let at = place(about, middle, panel, clear);
        (f32::from(at.x), f32::from(at.y))
    };
    assert_eq!(at(area(500., 100., 100., 100.), true), (410., 204.));
    assert_eq!(at(area(500., 500., 100., 100.), true), (410., 196.));
    // As a row, from where its text begins.
    assert_eq!(at(area(120., 500., 500., 50.), false), (158., 196.));
    // At the edges.
    assert_eq!(at(area(100., 100., 40., 40.), true).0, 100.);
    assert_eq!(at(area(1050., 100., 40., 40.), true).0, 820.);
    // Without room above and below.
    assert_eq!(at(area(300., 300., 100., 200.), true), (404., 250.));
    assert_eq!(at(area(900., 300., 100., 200.), true), (616., 250.));
    // Without any room it covers its thing, and stays in view.
    assert_eq!(at(area(110., 300., 980., 200.), false), (148., 450.));
    let tall = size(px(280.), px(700.));
    let covers = place(area(110., 300., 980., 50.), false, tall, clear);
    assert_eq!(covers.y, px(50.));
}
