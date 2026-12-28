//! The map in the app, with the facts that the frame has. Everything here is
//! invented.
use super::*;
use crate::{
    Workspace,
    map::graph::{Line, Place as Spot},
    sidebar::tests::{App as Mac, snapshot},
    tests::{announced, labels},
};
use gpui_kit::{Bounds, Modifiers, MouseButton, Pixels, TestAppContext, point, size};
use observation::{Event, InstanceState, Observation, Page, Product, pairing::Agent};

const LIST: [(&str, &str); 4] = [
    ("api", "db"),
    ("default", "try"),
    ("web", "cart"),
    ("web", "shop"),
];
const AGENTS: [Agent; 2] = [Agent::ClaudeCode, Agent::Codex];

struct App<'a> {
    app: Mac<'a>,
    page: Entity<MapPage>,
}

impl<'a> App<'a> {
    /// The app on Map.
    fn open(cx: &'a mut TestAppContext, list: &[(&str, &str)]) -> Self {
        let mut app = Mac::with(cx, list, &AGENTS);
        let mut page = None;
        app.act(|view, window, cx| {
            // As the frame makes it, but the test keeps it.
            let facts = view.facts(cx);
            let own = cx.new(|cx| MapPage::new(facts, window, cx));
            Workspace::listen(&own, window, cx);
            view.map = Some(Rc::new(own.clone()));
            page = Some(own);
            view.select(Page::Map, window, cx);
        });
        let page = page.unwrap();
        let mut app = Self { app, page };
        app.app.tree();
        assert_eq!(app.app.place(), Place::Map);
        app
    }

    fn read<T>(&mut self, read: impl FnOnce(&Map) -> T) -> T {
        self.page
            .read_with(self.app.w, |page, cx| read(page.map.read(cx)))
    }

    fn select(&mut self, id: ItemId) -> String {
        self.page.update(self.app.w, |page, cx| {
            page.map.update(cx, |map, cx| map.select(Some(id), cx))
        });
        self.app.tree()
    }

    /// Where a card is in the window.
    fn card(&mut self, name: &str) -> Bounds<Pixels> {
        self.app.area(&format!("map-item {name}"))
    }

    fn focus_map(&mut self) {
        self.app.focus_sidebar();
        self.app.keys("tab tab");
        assert_eq!(self.app.focused(), "Map of agents");
    }
}

fn instance(project: &str, name: &str) -> ItemId {
    ItemId::Instance((project.into(), name.into()))
}

#[gpui_kit::test]
fn the_map_shows_what_the_app_knows(cx: &mut TestAppContext) {
    let mut app = App::open(cx, &LIST);
    let shown = app.app.tree();
    let titles = labels(&shown, "Heading");
    assert_eq!(titles.iter().filter(|title| *title == "Map").count(), 1);
    // The one region of the frame, which has nothing to say yet.
    assert_eq!(announced(&shown), "");
    let mac = crate::sidebar::this_mac();
    for card in [
        "Claude Code, agent with access, Can make changes, on".to_owned(),
        "Codex, agent with access, Can make changes, on".to_owned(),
        format!("{mac}, computer, Ready"),
        "web, project, 2 instances, on".into(),
        "shop, instance, Running, in web".into(),
    ] {
        assert!(shown.contains(&card), "{card}");
    }
    app.read(|map| {
        for link in &map.graph.links {
            let agent = matches!(link.from, ItemId::Agent(_));
            assert_eq!(agent, link.line == Line::Allowed, "{link:?}");
            assert!(!agent || link.to == ItemId::Host, "{link:?}");
        }
        let inside = |item: &&super::super::Item| matches!(item.place, Spot::Inside(_));
        assert_eq!(map.graph.items.iter().filter(inside).count(), 0);
    });
    // The dots reach the top of the window, and nothing to read does.
    assert_eq!(app.app.area("map").top(), px(0.));
    for id in ["map-legend", "map-item Claude Code", "map-item cart"] {
        assert!(app.app.area(id).top() >= px(theme::HEADER), "{id}");
    }
}

/// The owner came by the sidebar, and one press of Tab leads to the map.
#[gpui_kit::test]
fn the_map_is_one_stop_after_the_sidebar(cx: &mut TestAppContext) {
    let mut app = App::open(cx, &LIST);
    assert_eq!(app.app.focused(), "Map");
    app.focus_map();
    app.app.keys("tab");
    assert_eq!(app.app.focused(), "Zoom out");
}

#[gpui_kit::test]
fn every_card_leads_to_its_place(cx: &mut TestAppContext) {
    let mut app = App::open(cx, &LIST);
    let open = |app: &mut App, id: ItemId| {
        app.app
            .act(|view, window, cx| view.select(Page::Map, window, cx));
        app.app.tree();
        app.select(id);
        app.app.click("map-open")
    };
    open(&mut app, ItemId::Project("web".into()));
    assert_eq!(app.app.place(), Place::Project("web".into()));
    open(&mut app, instance("web", "shop"));
    let shop = Some(("web".to_owned(), "shop".to_owned()));
    assert_eq!(app.app.visits.borrow().last(), Some(&shop));
    let shown = app.app.tree();
    assert!(labels(&shown, "Heading").contains(&"shop".into()));
    let shown = open(&mut app, ItemId::Agent(Agent::Codex));
    assert!(labels(&shown, "Heading").contains(&"Connect an agent".into()));
    app.app.click("ready-done");
    assert_eq!(app.app.place(), Place::Map);
    let windows = app.app.w.windows().len();
    open(&mut app, ItemId::Host);
    assert_eq!(app.app.w.windows().len(), windows + 1, "Settings");
    assert_eq!(app.app.place(), Place::Map);
}

/// Its project shows the details of the instance after going back, and only
/// then.
#[gpui_kit::test]
fn an_instance_of_the_map_leads_back_to_its_details(cx: &mut TestAppContext) {
    let mut app = App::open(cx, &LIST);
    let open = |app: &mut App, id: ItemId| {
        app.app
            .act(|view, window, cx| view.select(Page::Map, window, cx));
        app.app.tree();
        app.select(id);
        app.app.click("map-open")
    };
    open(&mut app, instance("web", "shop"));
    assert!(app.app.find("instance-panel").is_some());
    assert!(app.app.find("details-panel").is_none());
    app.app.keys("escape");
    let shown = app.app.tree();
    assert_eq!(app.app.place(), Place::Project("web".into()));
    assert!(app.app.find("details-panel").is_some());
    assert!(labels(&shown, "Heading").contains(&"shop".into()));
    // The project itself, or another instance of it, does not keep them.
    open(&mut app, ItemId::Project("web".into()));
    assert_eq!(app.app.place(), Place::Project("web".into()));
    assert!(app.app.find("details-panel").is_none());
    let shown = open(&mut app, instance("web", "cart"));
    let headings = labels(&shown, "Heading");
    assert!(headings.contains(&"cart".into()) && !headings.contains(&"shop".into()));
    app.app.keys("escape");
    let headings = labels(&app.app.tree(), "Heading");
    assert!(app.app.find("details-panel").is_some());
    assert!(headings.contains(&"cart".into()) && !headings.contains(&"shop".into()));
}

#[gpui_kit::test]
fn the_rest_of_a_large_project_is_on_its_page(cx: &mut TestAppContext) {
    let names: Vec<_> = (0..340).map(|n| format!("box-{n:03}")).collect();
    let list: Vec<_> = names.iter().map(|name| ("web", &**name)).collect();
    let mut app = App::open(cx, &list);
    let shown = app.select(ItemId::More("web".into()));
    assert_eq!(
        announced(&shown),
        "240 more. Not shown. The map shows the first 100 instances of web."
    );
    app.app.click("map-open");
    assert_eq!(app.app.place(), Place::Project("web".into()));
}

#[gpui_kit::test]
fn without_a_list_the_map_says_why(cx: &mut TestAppContext) {
    let mut app = App::open(cx, &LIST);
    for (state, words) in [
        (
            InstanceState::NotConnected,
            "Connect to workloads to see instances. The button is on Now.",
        ),
        (InstanceState::Waiting, "Waiting for the list of instances."),
    ] {
        let shown = app.app.only(state);
        assert_eq!(app.app.place(), Place::Map, "{state:?}");
        assert_eq!(announced(&shown), words);
        assert!(app.app.find("map-item Claude Code").is_some());
        assert!(app.app.find("map-item web").is_none());
        // It is also there to read once it was said.
        let note = words.trim_end_matches('.').to_owned();
        assert!(labels(&shown, "Label").contains(&note), "{note}");
    }
}

/// Every card stays where it was, and says that it is old.
#[gpui_kit::test]
fn a_lost_connection_keeps_the_cards(cx: &mut TestAppContext) {
    let mut app = App::open(cx, &LIST);
    let before = app.card("shop");
    let mut lost = Observation::new(Product::Macus, "Test installation");
    let generation = lost.begin();
    lost.apply(&generation, Event::Authenticated(snapshot("Host A")));
    lost.apply(&generation, Event::Offline);
    let list = app.app.roster.snapshot();
    let shown = app.app.receive(lost, list);
    assert_eq!(app.card("shop"), before);
    assert!(shown.contains("shop, instance, Last known: Running, in web"));
    assert_eq!(
        announced(&shown),
        "Last known. The live list was interrupted."
    );
    // The sidebar has the same word for this computer.
    let mac = crate::sidebar::this_mac();
    assert!(shown.contains(&format!("{mac}, computer, Not answering")));
    assert!(shown.contains(&format!("{mac}, Not answering")));
}

#[gpui_kit::test]
fn escape_closes_the_card_and_then_leaves(cx: &mut TestAppContext) {
    let mut app = App::open(cx, &LIST);
    for in_sidebar in [true, false] {
        app.select(instance("web", "shop"));
        match in_sidebar {
            true => app.app.focus_sidebar(),
            false => app.focus_map(),
        }
        app.app.keys("escape");
        assert!(app.app.find("map-facts").is_none(), "{in_sidebar}");
        assert_eq!(app.app.place(), Place::Map, "{in_sidebar}");
    }
    app.app.keys("escape");
    assert_eq!(app.app.place(), Place::Now);
}

#[gpui_kit::test]
fn the_focus_survives_a_deleted_instance(cx: &mut TestAppContext) {
    let mut app = App::open(cx, &LIST);
    app.focus_map();
    app.app.keys("end enter tab");
    assert_eq!(app.app.focused(), "Open instance");
    app.app.roster.remove(&[("web".into(), "shop".into())]);
    app.app.show();
    assert!(app.app.find("map-facts").is_none());
    assert_eq!(app.app.focused(), "Map of agents");
    assert_eq!(
        app.read(|map| map.cursor.clone()),
        ItemId::Project("web".into())
    );
    // Another installation has nothing to do with this map.
    let mut other = Observation::new(Product::Macus, "Another installation");
    let generation = other.begin();
    other.apply(&generation, Event::Authenticated(snapshot("Host B")));
    app.app.receive(other, Default::default());
    assert!(app.app.find("map-item web").is_none());
}

/// The frame draws again for each step of the pointer, and brings its facts
/// each time.
#[gpui_kit::test]
fn dragging_arranges_nothing_until_the_list_changes(cx: &mut TestAppContext) {
    let mut app = App::open(cx, &LIST);
    let settled = app.read(|map| map.settled);
    let none = Modifiers::default();
    let start = app.card("shop");
    let w = &mut app.app.w;
    w.simulate_mouse_down(start.center(), MouseButton::Left, none);
    for step in 1..=10 {
        let by = point(px(-4. * step as f32), px(-6. * step as f32));
        app.app
            .w
            .simulate_mouse_move(start.center() + by, Some(MouseButton::Left), none);
        app.app.tree();
        let off = app.card("shop").origin - (start.origin + by);
        assert!(off.magnitude() < 0.01, "{step}: {off:?}");
    }
    assert_eq!(app.read(|map| map.settled), settled);
    // A new list with the button still held.
    app.app.roster.remove(&[("api".into(), "db".into())]);
    app.app.show();
    assert_eq!(app.read(|map| map.settled), settled + 1);
    let off = app.card("shop").origin - (start.origin + point(px(-40.), px(-60.)));
    assert!(off.magnitude() < 0.01, "{off:?}");
    let end = start.center() + point(px(-40.), px(-60.));
    app.app.w.simulate_mouse_up(end, MouseButton::Left, none);
    app.app.tree();
    assert_eq!(app.read(|map| map.selected.clone()), None);
}

#[gpui_kit::test]
fn coming_back_shows_all_of_it_again(cx: &mut TestAppContext) {
    let mut app = App::open(cx, &LIST);
    let before = app.card("shop");
    app.focus_map();
    app.app.keys("+ + enter");
    assert!(app.card("shop") != before && app.app.find("map-facts").is_some());
    app.app.click("go-now");
    // What came meanwhile is in its order, not below the rest.
    let more = [("api", "db"), ("api", "new")].map(|(p, n)| crate::sidebar::tests::instance(p, n));
    app.app.roster.upsert(more.into());
    app.app.show();
    app.app
        .act(|view, window, cx| view.select(Page::Map, window, cx));
    app.app.tree();
    assert!(app.app.find("map-facts").is_none());
    assert_eq!(app.card("shop").size, before.size);
    assert!(app.card("new").top() < app.card("try").top());
}

#[gpui_kit::test]
fn the_map_opens_readable_at_every_size(cx: &mut TestAppContext) {
    let long = "n".repeat(63);
    let sixty: Vec<_> = (0..60).map(|n| format!("project-{n:02}")).collect();
    let sixty: Vec<_> = sixty.iter().map(|name| (&**name, "box")).collect();
    let boxes: Vec<_> = (0..10_000)
        .map(|n| (format!("project-{:02}", n / 200), format!("box-{n:05}")))
        .collect();
    let boxes: Vec<_> = boxes.iter().map(|(p, n)| (&**p, &**n)).collect();
    let lists: [&[(&str, &str)]; 5] = [&[], &[("web", "a")], &[(&long, &long)], &sixty, &boxes];
    for list in lists {
        for (width, height) in [(1280., 820.), (960., 640.), (800., 540.)] {
            let mut app = App::open(&mut *cx, &[]);
            app.app.w.simulate_resize(size(px(width), px(height)));
            let rows = list
                .iter()
                .map(|(p, n)| crate::sidebar::tests::instance(p, n));
            app.app.roster.complete(rows.collect());
            app.app.show();
            let zoom = app.read(|map| map.camera.zoom);
            assert!(
                (0.85..=1.).contains(&zoom),
                "{width} {}: {zoom}",
                list.len()
            );
            let page = app.app.area("map");
            let mac = app.card(crate::sidebar::this_mac());
            assert_eq!(page.union(&mac), page, "{width} {}", list.len());
            assert_eq!(page.size, size(px(width - 220.), px(height)));
        }
    }
}
