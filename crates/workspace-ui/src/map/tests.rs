use super::{
    Facts, Found, FoundAgent, ItemId, Map, MapEvent, Material,
    camera::Camera,
    graph::{Graph, Line, Place, Tone},
    layout::{CARD, Layout, card},
};
use crate::{icons, status::State, theme::palette};
use gpui_kit::{
    Bounds, Context, Entity, Focusable, IntoElement, KeyUpEvent, Keystroke, Modifiers, MouseButton,
    PinchEvent, Pixels, PlatformInput, Point, Render, ScrollDelta, ScrollEvent, TestAppContext,
    TouchPhase, VisualTestContext, Window, div, point, prelude::*, px, size,
};
use observation::{
    ConnectFailure, Event, Health, Instance, InstanceKey, InstanceState, Instances, Observation,
    Outdated, PROTOCOL, ProcessKey, Product, Snapshot,
    pairing::{Access, Agent, Standing},
};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const CURRENT: InstanceState = InstanceState::Current;
const LOST: InstanceState = InstanceState::NotCurrent(Outdated::Interrupted);

fn key(project: &str, name: &str) -> InstanceKey {
    (project.into(), name.into())
}

fn instance(project: &str, name: &str, status: &str) -> Instance {
    Instance {
        project: project.into(),
        name: name.into(),
        kind: "container".into(),
        status: status.into(),
        image: Some("Sample Linux 13".into()),
    }
}

fn access(access: Access) -> Standing {
    Standing::HasAccess {
        access,
        expires: UNIX_EPOCH + Duration::from_secs(1_800_000_000),
        earlier: None,
    }
}

/// Every project has so many instances.
fn facts(projects: &[(&str, usize)]) -> Facts {
    let rows = projects.iter().flat_map(|(project, count)| {
        (0..*count).map(move |n| Arc::new(instance(project, &format!("box-{n:05}"), "Running")))
    });
    Facts {
        observation: seen([Event::Authenticated(verified(Health::Ready))]),
        settings: true,
        agents: vec![
            (Agent::ClaudeCode, access(Access::Changes)),
            (Agent::Codex, access(Access::LookOnly)),
            (Agent::Other, Standing::NoAccess),
        ],
        instances: Some(Instances {
            state: CURRENT,
            rows: rows.collect(),
            more: false,
            making: None,
        }),
        found: vec![],
    }
}

fn verified(health: Health) -> Snapshot {
    Snapshot {
        principal: "owner".into(),
        target: "Host A".into(),
        protocol: PROTOCOL,
        health,
        access_history: true,
    }
}

/// What this app saw of Macus, in this order.
fn seen(events: impl IntoIterator<Item = Event>) -> Observation {
    let mut observation = Observation::new(Product::Macus, "Sample");
    let generation = observation.begin();
    for event in events {
        assert!(observation.apply(&generation, event));
    }
    observation
}

fn lost() -> Observation {
    seen([
        Event::Authenticated(verified(Health::Ready)),
        Event::Offline,
    ])
}

fn small() -> Facts {
    facts(&[("default", 3), ("shop", 2)])
}

fn edit(facts: &mut Facts, change: impl FnOnce(&mut Vec<Arc<Instance>>)) {
    let data = facts.instances.as_mut().unwrap();
    let mut rows = data.rows.to_vec();
    change(&mut rows);
    rows.sort_by_key(|row| row.key());
    data.rows = rows.into_iter().collect();
}

fn found(project: &str, name: &str, agents: u64) -> Found {
    let agent = |pid| FoundAgent {
        process: ProcessKey {
            pid,
            started_at: Some(1),
        },
        agent: observation::Agent::Pi,
        folder: None,
    };
    Found {
        instance: key(project, name),
        current: true,
        agents: (0..agents).map(agent).collect(),
    }
}

fn names(graph: &Graph) -> Vec<&str> {
    graph.items.iter().map(|item| &*item.name).collect()
}

fn of(project: &str, n: usize) -> ItemId {
    ItemId::Instance(key(project, &format!("box-{n:05}")))
}

// What the map says

#[test]
fn a_line_is_access_or_belonging_and_never_work() {
    let mut facts = small();
    facts.found = vec![found("default", "box-00001", 2)];
    let graph = facts.graph();
    for link in &graph.links {
        let fits = match (&link.from, &link.to) {
            (ItemId::Agent(_), ItemId::Host) => link.line == Line::Allowed,
            (ItemId::Host, ItemId::Project(_)) => link.line == Line::Contains,
            (ItemId::Project(project), ItemId::Instance(key)) => {
                *project == key.0 && link.line == Line::Contains
            }
            (ItemId::Instance(key), ItemId::Found(of, _)) => key == of,
            _ => false,
        };
        assert!(fits, "{link:?}");
    }
    let has = |sentence: &str| graph.links.iter().any(|link| link.spoken == sentence);
    let host = &graph.items[2].name;
    assert!(has(&format!(
        "Claude Code has access to the instances on {host}."
    )));
    assert!(has("shop contains box-00001."));
    assert!(has("box-00001 contains pi."));
}

#[test]
fn items_are_read_column_by_column() {
    let mut facts = facts(&[("default", 2), ("shop", 1)]);
    facts.found = vec![found("default", "box-00000", 1)];
    let graph = facts.graph();
    let host = if cfg!(target_os = "macos") {
        "This Mac"
    } else {
        "This device"
    };
    assert_eq!(
        names(&graph),
        [
            "Claude Code",
            "Codex",
            host,
            "default",
            "shop",
            "box-00000",
            "box-00001",
            "box-00000",
            "pi"
        ]
    );
    let spoken: Vec<_> = graph.items.iter().map(|item| item.spoken()).collect();
    assert_eq!(spoken[2], format!("{host}, computer, Ready"));
    assert_eq!(spoken[4], format!("shop, project, 1 instance, on {host}"));
    assert_eq!(spoken[6], "box-00001, instance, Running, in default");
}

#[test]
fn only_agents_with_access_are_there() {
    let mut facts = small();
    facts.agents = vec![
        (Agent::ClaudeCode, Standing::Ended),
        (Agent::Codex, Standing::NoAccess),
        (Agent::Other, Standing::Elsewhere(Access::LookOnly)),
    ];
    let graph = facts.graph();
    let agents = graph.items.iter().filter(|i| i.place == Place::Source);
    let agents: Vec<_> = agents.collect();
    assert_eq!(agents.len(), 1);
    assert!(agents[0].dashed && agents[0].tone == Tone::Bad);
    assert_eq!(graph.links[0].line, Line::NotWorking);
}

#[test]
fn an_earlier_token_that_allows_more_is_not_hidden() {
    let said = |access, earlier| {
        let mut facts = small();
        let expires = SystemTime::now() + Duration::from_secs(86_400);
        let standing = match access {
            Some(access) => Standing::HasAccess {
                access,
                expires,
                earlier,
            },
            None => Standing::Elsewhere(earlier.unwrap()),
        };
        facts.agents = vec![(Agent::Codex, standing)];
        let item = facts.graph().items.swap_remove(0);
        assert_eq!(item.name, "Codex");
        (item.line, item.badge.text, item.detail)
    };
    const ALLOWS: &str = "An earlier token still works. It allows changes.";
    const LOOKS: &str = "An earlier token still works. It can only look.";
    let (look, change) = (Some(Access::LookOnly), Some(Access::Changes));

    let (line, badge, detail) = said(look, change);
    assert_eq!(
        (&*line, &*badge),
        ("Earlier token works", "Earlier token works")
    );
    assert!(detail.starts_with("Its current token can look"), "{detail}");
    assert!(detail.ends_with(ALLOWS), "{detail}");

    let (line, _, detail) = said(look, look);
    assert_eq!(line, "Can only look");
    assert!(detail.ends_with(LOOKS), "{detail}");
    let (line, _, detail) = said(change, look);
    assert_eq!(line, "Can make changes");
    assert!(detail.ends_with(LOOKS), "{detail}");
    let (line, _, detail) = said(None, change);
    assert_eq!(line, "Cannot connect");
    assert!(detail.ends_with(ALLOWS), "{detail}");
    let (_, _, detail) = said(look, None);
    assert!(!detail.contains("earlier"), "{detail}");
}

#[test]
fn a_large_project_shows_a_hundred_and_how_many_more() {
    for (count, cards, rest) in [(0, 0, None), (1, 1, None), (100, 100, None)]
        .into_iter()
        .chain([(101, 100, Some("1 more")), (340, 100, Some("240 more"))])
    {
        let graph = facts(&[("shop", count)]).graph();
        let instances = graph.items.iter().filter(|i| i.kind == "instance");
        assert_eq!(instances.count(), cards, "{count}");
        let more = |item: &&super::Item| item.id == ItemId::More("shop".into());
        let more = graph.items.iter().find(more).map(|item| &*item.name);
        assert_eq!(more, rest, "{count}");
    }
}

#[test]
fn what_is_not_current_is_marked_with_a_word_and_an_icon() {
    let mut facts = small();
    facts.observation = lost();
    facts.instances.as_mut().unwrap().state = LOST;
    let graph = facts.graph();
    for item in &graph.items {
        if item.id == ItemId::Host {
            assert_eq!(item.line, "Not answering");
            continue;
        }
        assert!(item.old && item.line.starts_with("Last known"), "{item:?}");
        assert_eq!(item.icon, icons::STALE, "{item:?}");
    }
    assert!(graph.links.iter().all(|link| link.line == Line::LastKnown));
    assert!(graph.note.unwrap().text.starts_with("Last known"));
}

/// The map and the sidebar have the same word, color and icon.
#[test]
fn this_computer_has_the_one_state_of_macus() {
    let ready = || Event::Authenticated(verified(Health::Ready));
    let observations = [
        seen([]),
        seen([ready()]),
        seen([Event::Authenticated(verified(Health::Starting))]),
        seen([Event::Authenticated(verified(Health::Stopped))]),
        seen([Event::Authenticated(verified(Health::Failed))]),
        lost(),
        seen([ready(), Event::Rechecking]),
        seen([Event::Offline]),
        seen([Event::Missing]),
        seen([Event::Denied]),
        seen([Event::Incompatible]),
        seen([Event::Outdated]),
        Observation::new(Product::Macus, "Sample"),
    ];
    let mut words = vec![];
    for observation in observations {
        let state = State::of(&observation);
        let mut facts = small();
        facts.observation = observation;
        let graph = facts.graph();
        let host = graph.items.iter().find(|item| item.id == ItemId::Host);
        let host = host.unwrap();
        assert_eq!(host.line, state.word());
        assert_eq!(host.badge.text, state.word());
        assert_eq!(host.badge.icon, state.meaning().icon(), "{state:?}");
        assert_eq!(host.badge.tone, Tone::from(state.meaning()), "{state:?}");
        words.push(state);
    }
    words.dedup();
    assert_eq!(words.len(), 13, "{words:?}");
}

#[test]
fn a_reason_fits_in_one_line() {
    for why in [
        Outdated::Closed,
        Outdated::Unavailable,
        Outdated::Interrupted,
        Outdated::Incompatible,
        Outdated::TooLarge,
    ] {
        let mut facts = small();
        facts.instances.as_mut().unwrap().state = InstanceState::NotCurrent(why);
        let note = facts.graph().note.unwrap().text;
        assert!(note.len() < 72 && !note.ends_with('.'), "{note}");
    }
}

/// The projects have the order of the sidebar.
#[test]
fn the_projects_of_docker_come_last() {
    let graph = facts(&[("macus-docker", 1), ("Beta", 1), ("alpha", 1), ("zoo", 1)]).graph();
    let projects = graph.items.iter().filter(|item| item.kind == "project");
    let projects: Vec<_> = projects.map(|item| &*item.name).collect();
    assert_eq!(projects, ["alpha", "Beta", "zoo", "macus-docker"]);
}

#[test]
fn a_map_without_a_list_says_why() {
    let states = [
        (InstanceState::NotConnected, "Connect to workloads"),
        (InstanceState::Removed, "Connect to workloads"),
        (
            InstanceState::Failed(ConnectFailure::DockerOnly),
            "could not",
        ),
        (InstanceState::Waiting, "Waiting"),
        (InstanceState::Connecting, "Waiting"),
        (CURRENT, "No instances yet"),
    ];
    for (state, text) in states {
        let mut facts = facts(&[]);
        facts.instances.as_mut().unwrap().state = state;
        let graph = facts.graph();
        assert_eq!(graph.items.len(), 3, "{state:?}");
        let note = graph.note.expect(text).text;
        assert!(note.contains(text), "{note}");
    }
    let mut missing = facts(&[]);
    missing.observation = seen([Event::Missing]);
    missing.instances = None;
    missing.agents = vec![];
    let graph = missing.graph();
    assert_eq!(graph.items.len(), 1);
    assert!(graph.note.is_none() && graph.links.is_empty());
}

#[test]
fn states_of_an_instance() {
    let mut facts = small();
    edit(&mut facts, |rows| {
        rows[0] = Arc::new(instance("default", "box-00000", "Error"));
        // Text from elsewhere must not reorder or hide what is around it.
        rows[1] = Arc::new(instance("default", "a\u{202e}b\nc", "Frozen"));
    });
    facts.instances.as_mut().unwrap().making = Some(key("shop", "box-00001"));
    let graph = facts.graph();
    let item = |id: ItemId| graph.items.iter().find(|item| item.id == id).unwrap();
    let failed = item(of("default", 0));
    assert!(failed.dashed && failed.tone == Tone::Bad && failed.line == "Error");
    let making = item(of("shop", 1));
    assert!(!making.dashed && making.line == "Creating");
    let line = |id: ItemId| graph.links.iter().find(|link| link.to == id).unwrap().line;
    assert_eq!(line(of("shop", 1)), Line::Making);
    assert_eq!(line(of("default", 0)), Line::Contains);
    let odd = item(ItemId::Instance(key("default", "a\u{202e}b\nc")));
    assert!(!odd.name.contains(['\u{202e}', '\n']), "{:?}", odd.name);
}

// Where everything is

fn places(layout: &Layout, graph: &Graph) -> HashMap<ItemId, Point<Pixels>> {
    let ids = graph.items.iter().map(|item| item.id.clone());
    ids.map(|id| (id.clone(), layout.center(&id).expect("a place")))
        .collect()
}

fn check_apart(layout: &Layout, graph: &Graph) {
    let mut cards: Vec<_> = places(layout, graph).into_iter().collect();
    cards.sort_by(|(_, a), (_, b)| a.x.partial_cmp(&b.x).unwrap());
    for (i, (id, center)) in cards.iter().enumerate() {
        // The next ones start further right than this one ends.
        let near = |(_, other): &&(ItemId, Point<Pixels>)| other.x - center.x < CARD.width;
        for (other, place) in cards[i + 1..].iter().take_while(near) {
            let apart = !card(*center).intersects(&card(*place));
            assert!(apart, "{id:?} {other:?}");
        }
    }
    let whole = layout.bounds();
    for (id, center) in cards {
        assert_eq!(whole.union(&card(center)), whole, "{id:?}");
    }
}

#[test]
fn nothing_overlaps_at_any_size() {
    let sixty: Vec<_> = (0..60).map(|n| format!("project-{n:02}")).collect();
    let sixty: Vec<_> = sixty.iter().map(|name| (&**name, 9)).collect();
    let every: Vec<Vec<(&str, usize)>> = vec![
        vec![],
        vec![("a", 1)],
        vec![("a", 8), ("b", 9)],
        vec![("a", 100), ("b", 101), ("c", 1)],
        vec![("a", 10_000)],
        sixty,
    ];
    for projects in every {
        let mut facts = facts(&projects);
        facts.found = projects
            .iter()
            .map(|(project, _)| found(project, "box-00000", 5))
            .collect();
        let graph = facts.graph();
        let mut layout = Layout::default();
        assert_eq!(layout.arrange(&graph), !projects.is_empty());
        check_apart(&layout, &graph);
    }
}

#[test]
fn items_keep_their_places_while_others_come_and_go() {
    let mut facts = facts(&[("a", 5), ("b", 30), ("c", 2)]);
    let mut layout = Layout::default();
    let first = facts.graph();
    assert!(layout.arrange(&first));
    let mut before = places(&layout, &first);
    // Always the same steps, with numbers that look like chance.
    let mut chance = 7_u32;
    let mut next = |below: usize| {
        chance = chance.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (chance >> 16) as usize % below
    };
    for step in 0..300 {
        edit(&mut facts, |rows| match next(4) {
            0 if rows.len() > 1 => {
                rows.remove(next(rows.len()));
            }
            1 if !rows.is_empty() => {
                let at = next(rows.len());
                let mut row = (*rows[at]).clone();
                row.status = "Stopped".into();
                rows[at] = Arc::new(row);
            }
            _ => {
                let project = ["a", "b", "c", "d"][next(4)];
                let name = format!("new-{step}");
                rows.push(Arc::new(instance(project, &name, "Running")));
            }
        });
        let rows = &facts.instances.as_ref().unwrap().rows;
        let looked = rows[next(rows.len())].key();
        facts.found = vec![found(&looked.0, &looked.1, next(4) as u64)];
        let graph = facts.graph();
        assert!(!layout.arrange(&graph), "{step}");
        let now = places(&layout, &graph);
        for (id, place) in &now {
            if let Some(old) = before.get(id) {
                assert_eq!(old, place, "{step} {id:?}");
            }
        }
        check_apart(&layout, &graph);
        before = now;
    }
}

#[test]
fn a_new_instance_takes_the_place_of_one_that_is_gone() {
    let mut facts = small();
    let mut layout = Layout::default();
    layout.arrange(&facts.graph());
    let free = layout.center(&of("default", 1)).unwrap();
    edit(&mut facts, |rows| {
        rows.retain(|row| row.key() != key("default", "box-00001"));
    });
    layout.arrange(&facts.graph());
    edit(&mut facts, |rows| {
        rows.push(Arc::new(instance("default", "zebra", "Running")));
    });
    layout.arrange(&facts.graph());
    let new = ItemId::Instance(key("default", "zebra"));
    assert_eq!(layout.center(&new), Some(free));
}

#[test]
fn fit_stays_readable_and_shows_the_host() {
    let view = Bounds::new(point(px(0.), px(98.)), size(px(580.), px(390.)));
    for count in [0, 1, 8, 100] {
        let graph = facts(&[("shop", count)]).graph();
        let mut layout = Layout::default();
        layout.arrange(&graph);
        let camera = Camera::fit(layout.bounds(), view);
        assert!((0.85..=1.).contains(&camera.zoom), "{count}");
        let host = camera.bounds(card(Point::default()));
        assert_eq!(view.union(&host), view, "{count}");
    }
}

#[test]
fn zoom_keeps_the_place_under_the_pointer() {
    let mut camera = Camera {
        pan: point(px(120.), px(80.)),
        zoom: 1.,
    };
    let pointer = point(px(300.), px(200.));
    let place = (pointer - camera.pan) / camera.zoom;
    for zoom in [1.2, 9., 0.1, f32::NAN, f32::INFINITY, 1.] {
        camera.zoom_to(zoom, pointer);
        assert!((0.6..=2.5).contains(&camera.zoom), "{zoom}");
        let off = camera.at(place) - pointer;
        assert!(off.magnitude() < 0.01, "{zoom}: {off:?}");
    }
}

// The view

struct Page<'a> {
    window: &'a mut VisualTestContext,
    map: Entity<Map>,
    events: Rc<RefCell<Vec<MapEvent>>>,
}

impl<'a> Page<'a> {
    fn open(cx: &'a mut TestAppContext, facts: Facts, width: f32, height: f32) -> Self {
        cx.update(crate::initialize);
        let events = Rc::new(RefCell::new(vec![]));
        let (sent, mut map) = (events.clone(), None);
        let (_, window) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| Map::new(w, cx).below(px(52.)));
            cx.subscribe(&view, move |_, _, event: &MapEvent, _| {
                sent.borrow_mut().push(event.clone());
            })
            .detach();
            map = Some(view.clone());
            gpui_kit::base::Root::new(view, w, cx)
        });
        window.simulate_resize(size(px(width), px(height)));
        let mut page = Self {
            window,
            map: map.unwrap(),
            events,
        };
        page.receive(facts);
        page
    }

    fn draw(&mut self) {
        // An open card is measured in one frame and may move the map in the
        // next.
        for _ in 0..3 {
            self.window.run_until_parked();
            self.window.update(|w, cx| w.draw(cx).clear(cx));
        }
    }

    fn receive(&mut self, facts: Facts) {
        self.map
            .update(self.window, |map, cx| map.receive(facts, cx));
        self.draw();
    }

    fn focus(&mut self) {
        let map = self.map.clone();
        self.window.update(|w, cx| {
            let focus = map.focus_handle(cx);
            w.focus(&focus, cx);
        });
        self.draw();
    }

    fn press(&mut self, keys: &str) {
        for key in keys.split_whitespace() {
            self.window.simulate_keystrokes(key);
            self.draw();
        }
    }

    fn press_and_release(&mut self, key: &'static str) {
        self.press(key);
        let keystroke = Keystroke::parse(key).unwrap();
        self.window.update(|w, cx| {
            w.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
        });
        self.draw();
    }

    fn read<T>(&mut self, read: impl FnOnce(&Map) -> T) -> T {
        self.map.read_with(self.window, |map, _| read(map))
    }

    fn said(&mut self) -> String {
        self.map.update(self.window, |map, _| map.said())
    }

    fn cursor(&mut self) -> ItemId {
        self.read(|map| map.cursor.clone())
    }

    fn selected(&mut self) -> Option<ItemId> {
        self.read(|map| map.selected.clone())
    }

    /// Where the card of an item is in the window.
    fn place(&mut self, id: &ItemId) -> Bounds<Pixels> {
        self.read(|map| {
            let at = map.index(id).expect("on the map");
            map.camera.bounds(card(map.places[at])) + map.origin.get()
        })
    }

    fn bounds(&mut self, id: &'static str) -> Bounds<Pixels> {
        self.window.debug_bounds(id).expect(id)
    }

    fn click(&mut self, at: Point<Pixels>) {
        self.window.simulate_click(at, Modifiers::default());
        self.draw();
    }

    fn scroll(&mut self, position: Point<Pixels>, delta: ScrollDelta, modifiers: Modifiers) {
        self.window.simulate_event(ScrollEvent {
            position,
            delta,
            modifiers,
            ..Default::default()
        });
        self.draw();
    }

    fn tree(&mut self) -> String {
        self.window.simulate_accessibility_activation();
        self.draw();
        self.window
            .update(|w, _| w.debug_a11y_tree_json().expect("tree"))
    }
}

#[gpui_kit::test]
fn the_keyboard_reaches_every_item_and_opens_it(cx: &mut TestAppContext) {
    let mut page = Page::open(cx, small(), 960., 640.);
    page.focus();
    assert_eq!(page.cursor(), ItemId::Host);
    page.press("right");
    assert!(matches!(page.cursor(), ItemId::Project(_)));
    page.press("up up up");
    assert_eq!(page.cursor(), ItemId::Project("default".into()));
    page.press("right");
    assert_eq!(page.cursor(), of("default", 1));
    page.press("down down");
    assert_eq!(page.cursor(), of("shop", 0));
    // At every edge the cursor stays.
    page.press("right");
    assert_eq!(page.cursor(), of("shop", 0));
    page.press("left left left left");
    assert!(matches!(page.cursor(), ItemId::Agent(_)));

    page.press("end enter");
    assert_eq!(page.selected(), Some(of("shop", 1)));
    assert!(page.events.borrow().is_empty());
    page.press("enter");
    assert_eq!(*page.events.borrow(), [MapEvent::Open(of("shop", 1))]);
    // The open card follows the cursor.
    page.press("up");
    assert_eq!(page.selected(), Some(of("shop", 0)));
    page.press("escape");
    assert_eq!(page.selected(), None);
    page.press("space");
    assert_eq!(page.selected(), Some(of("shop", 0)));
    page.press("space");
    assert_eq!(page.selected(), None);

    // Every item can be reached from the first with arrows alone.
    page.press("home");
    let count = page.read(|map| map.graph.items.len());
    let mut seen = vec![page.cursor()];
    let mut at = 0;
    while let Some(from) = seen.get(at).cloned() {
        for key in ["left", "right", "up", "down"] {
            page.map
                .update(page.window, |map, _| map.cursor = from.clone());
            page.press(key);
            let to = page.cursor();
            if !seen.contains(&to) {
                seen.push(to);
            }
        }
        at += 1;
    }
    assert_eq!(seen.len(), count);
}

#[gpui_kit::test]
fn tab_stops_once_on_the_map_then_on_its_controls(cx: &mut TestAppContext) {
    let mut page = Page::open(cx, small(), 960., 640.);
    page.focus();
    page.press("enter");
    let handles = page.read(|map| {
        let [out, fit, into] = map.controls.clone();
        [map.open.clone(), out, fit, into, map.focus.clone()]
    });
    for (step, handle) in handles.iter().enumerate() {
        page.window.update(|w, cx| w.focus_next(cx));
        page.draw();
        let focused = page.window.update(|w, _| handle.is_focused(w));
        assert!(focused, "{step}");
    }
    // Escape works from the button in the card, and the focus is not lost.
    page.window.update(|w, cx| w.focus(&handles[0], cx));
    page.press("escape");
    assert_eq!(page.selected(), None);
    assert!(page.window.update(|w, _| handles[4].is_focused(w)));
}

#[gpui_kit::test]
fn tab_reaches_the_zoom_buttons_and_keys_press_them(cx: &mut TestAppContext) {
    for key in ["enter", "space"] {
        let mut page = Page::open(cx, small(), 1_280., 820.);
        page.focus();
        let fitted = page.read(|map| map.camera);
        // Zoom out, fit and zoom in, in the order of Tab.
        for (at, zoom) in [1. / 1.2, 1., 1.2].into_iter().enumerate() {
            page.window.update(|w, cx| w.focus_next(cx));
            page.draw();
            let button = page.read(|map| map.controls[at].clone());
            assert!(page.window.update(|w, _| button.is_focused(w)), "{at}");
            page.press_and_release(key);
            let now = page.read(|map| map.camera.zoom);
            assert!((now - zoom).abs() < 0.001, "{key} on {at}: {now}");
            assert!(page.window.update(|w, _| button.is_focused(w)), "{at}");
            assert_eq!(page.selected(), None);
            if at == 1 {
                assert_eq!(page.read(|map| map.camera), fitted);
            }
        }
    }
}

#[gpui_kit::test]
fn zoom_by_keys_and_buttons(cx: &mut TestAppContext) {
    let mut page = Page::open(cx, small(), 1_280., 820.);
    page.focus();
    assert_eq!(page.read(|map| map.camera.zoom), 1.);
    let fitted = page.read(|map| map.camera);
    page.press("+");
    assert_eq!(page.read(|map| map.camera.zoom), 1.2);
    page.press("- -");
    assert!(page.read(|map| map.camera.zoom) < 0.84);
    page.press("- - - -");
    assert_eq!(page.read(|map| map.camera.zoom), 0.6);
    page.press("0");
    assert_eq!(page.read(|map| map.camera), fitted);
    let [out, fit, into] = ["map-zoom-out", "map-fit", "map-zoom-in"].map(|id| page.bounds(id));
    page.click(into.center());
    assert_eq!(page.read(|map| map.camera.zoom), 1.2);
    page.click(out.center());
    page.click(out.center());
    assert!(page.read(|map| map.camera.zoom) < 1.);
    page.click(fit.center());
    assert_eq!(page.read(|map| map.camera), fitted);
    // A click on a control does not reach the map below it.
    assert_eq!(page.selected(), None);
}

#[gpui_kit::test]
fn the_pointer_selects_drags_scrolls_and_pinches(cx: &mut TestAppContext) {
    let mut page = Page::open(cx, small(), 960., 640.);
    let id = of("default", 0);
    let at = page.place(&id).center();
    page.click(at);
    assert_eq!(page.selected(), Some(id.clone()));
    let button = page.bounds("map-open").center();
    page.click(button);
    assert_eq!(*page.events.borrow(), [MapEvent::Open(id.clone())]);
    assert_eq!(page.selected(), Some(id.clone()));

    // Dragging from a card moves the map and selects nothing, even if the
    // list changes meanwhile or the pointer leaves the window. The open card
    // would be in the way here.
    page.click(point(px(700.), px(20.)));
    assert_eq!(page.selected(), None);
    let start = page.place(&of("shop", 1));
    let none = Modifiers::default();
    let left = Some(MouseButton::Left);
    page.window
        .simulate_mouse_down(start.center(), MouseButton::Left, none);
    let by = point(px(-60.), px(-600.));
    page.window
        .simulate_mouse_move(start.center() + by / 2., left, none);
    let mut changed = small();
    edit(&mut changed, |rows| {
        rows.remove(0);
        rows.push(Arc::new(instance("alpha", "new", "Running")));
    });
    page.receive(changed);
    page.window
        .simulate_mouse_move(start.center() + by, left, none);
    page.draw();
    let off = page.place(&of("shop", 1)).origin - (start.origin + by);
    assert!(off.magnitude() < 0.01, "{off:?}");
    page.window
        .simulate_mouse_up(start.center() + by, MouseButton::Left, none);
    page.draw();
    assert_eq!(page.selected(), None);
    page.focus();
    page.press("0");

    let place = page.place(&ItemId::Host);
    let delta = ScrollDelta::Pixels(point(px(10.), px(-20.)));
    page.scroll(place.center(), delta, none);
    let moved = page.place(&ItemId::Host);
    let off = moved.origin - (place.origin + point(px(10.), px(-20.)));
    assert!(off.magnitude() < 0.01, "{off:?}");

    // A wheel, a pinch and a scroll with the main modifier zoom at the pointer.
    let zoom = page.read(|map| map.camera.zoom);
    let wheel = ScrollDelta::Lines(point(0., 3.));
    page.scroll(moved.center(), wheel, none);
    let larger = page.read(|map| map.camera.zoom);
    assert!(larger > zoom);
    let off = page.place(&ItemId::Host).center() - moved.center();
    assert!(off.magnitude() < 0.01);
    let main = page.window.update(|_, cx| Modifiers::secondary_key(cx));
    page.scroll(moved.center(), delta, main);
    let smaller = page.read(|map| map.camera.zoom);
    assert!(smaller < larger);
    page.window.simulate_event(PinchEvent {
        position: moved.center(),
        delta: 0.1,
        modifiers: none,
        phase: TouchPhase::Moved,
    });
    page.draw();
    assert!(page.read(|map| map.camera.zoom) > smaller);

    // An empty place closes the card.
    page.press("0");
    page.map
        .update(page.window, |map, cx| map.select(Some(ItemId::Host), cx));
    page.draw();
    page.click(point(px(700.), px(20.)));
    assert_eq!(page.selected(), None);
}

#[gpui_kit::test]
fn the_map_cannot_be_lost(cx: &mut TestAppContext) {
    let mut page = Page::open(cx, small(), 800., 540.);
    let view = Bounds::new(Point::default(), size(px(800.), px(540.)));
    for (x, y) in [(9_000., 0.), (-9_000., 0.), (0., 9_000.), (0., -9_000.)] {
        let delta = ScrollDelta::Pixels(point(px(x), px(y)));
        page.scroll(view.center(), delta, Modifiers::default());
        let whole = page.read(|map| map.camera.bounds(map.layout.bounds()));
        assert!(whole.intersects(&view), "{x} {y}: {whole:?}");
    }
}

#[gpui_kit::test]
fn the_cursor_is_never_covered(cx: &mut TestAppContext) {
    for (width, height) in [(960., 640.), (800., 540.), (580., 540.)] {
        let mut large = facts(&[("a", 12), ("b", 3), ("c", 101)]);
        large.found = vec![found("b", "box-00001", 3)];
        let mut page = Page::open(&mut *cx, large, width, height);
        page.focus();
        page.press("home enter");
        let count = page.read(|map| map.graph.items.len());
        let legend = page.bounds("map-legend");
        for step in 0..count {
            let id = page.read(|map| map.graph.items[step].id.clone());
            page.map
                .update(page.window, |map, cx| map.go_to(Some(step), cx));
            page.draw();
            let (place, open) = (page.place(&id), page.bounds("map-facts"));
            let view = Bounds::new(Point::default(), size(px(width), px(height)));
            assert_eq!(view.union(&place), view, "{width} {id:?} {place:?}");
            assert!(!place.intersects(&open), "{width} {id:?}");
            assert!(!place.intersects(&legend), "{width} {id:?}");
        }
    }
}

#[gpui_kit::test]
fn changes_do_not_move_what_is_in_view(cx: &mut TestAppContext) {
    let mut page = Page::open(cx, small(), 960., 640.);
    let mut facts = small();
    let before = page.place(&of("shop", 0));
    for n in 0..12 {
        edit(&mut facts, |rows| {
            let name = format!("new-{n}");
            rows.push(Arc::new(instance("default", &name, "Running")));
        });
        page.receive(facts.clone());
        assert_eq!(page.place(&of("shop", 0)), before, "{n}");
    }
    facts.instances.as_mut().unwrap().state = LOST;
    facts.observation = lost();
    page.receive(facts);
    assert_eq!(page.place(&of("shop", 0)), before);
    // Coming back to the page may arrange it anew.
    page.map.update(page.window, |map, cx| map.tidy(cx));
    page.draw();
    assert_ne!(page.place(&of("shop", 0)), before);
}

#[gpui_kit::test]
fn an_item_can_be_selected_before_the_map_is_drawn(cx: &mut TestAppContext) {
    let mut page = Page::open(cx, facts(&[]), 800., 540.);
    let id = of("e", 99);
    page.map.update(page.window, |map, cx| {
        let projects = ["a", "b", "c", "d", "e"].map(|name| (name, 100));
        map.receive(facts(&projects), cx);
        map.tidy(cx);
        map.select(Some(id.clone()), cx);
    });
    page.draw();
    let (place, open) = (page.place(&id), page.bounds("map-facts"));
    let view = Bounds::new(Point::default(), size(px(800.), px(540.)));
    assert_eq!(view.union(&place), view);
    assert!(!place.intersects(&open));
}

#[gpui_kit::test]
fn coming_back_arranges_the_newest_list(cx: &mut TestAppContext) {
    let next = facts(&[("a", 3), ("b", 12), ("c", 1)]);
    let ids = [of("a", 0), of("b", 11), of("c", 0), ItemId::Host];
    let mut fresh = Page::open(cx, next.clone(), 960., 640.);
    let places = ids.clone().map(|id| fresh.place(&id));
    let mut back = Page::open(cx, facts(&[("b", 2), ("old", 5)]), 960., 640.);
    back.map.update(back.window, |map, cx| {
        map.receive(next, cx);
        map.tidy(cx);
    });
    back.draw();
    assert_eq!(ids.map(|id| back.place(&id)), places);
}

#[gpui_kit::test]
fn an_open_card_does_not_pull_the_map_back(cx: &mut TestAppContext) {
    let mut page = Page::open(cx, small(), 960., 640.);
    let id = of("shop", 1);
    page.map
        .update(page.window, |map, cx| map.select(Some(id.clone()), cx));
    page.draw();
    let delta = ScrollDelta::Pixels(point(px(150.), px(120.)));
    page.scroll(point(px(300.), px(300.)), delta, Modifiers::default());
    let (moved, height) = (page.place(&id), page.bounds("map-facts").size.height);
    // The card grows with the new facts.
    let mut facts = small();
    edit(&mut facts, |rows| {
        let mut row = instance("shop", "box-00001", "Running");
        row.image = Some("Sample Linux with a long description ".repeat(4));
        let at = rows.iter().position(|old| old.key() == row.key()).unwrap();
        rows[at] = Arc::new(row);
    });
    page.receive(facts);
    assert!(page.bounds("map-facts").size.height > height);
    assert_eq!(page.place(&id), moved);
}

#[gpui_kit::test]
fn agents_that_arrive_later_come_into_view(cx: &mut TestAppContext) {
    let mut first = small();
    let agents = std::mem::take(&mut first.agents);
    let mut page = Page::open(cx, first.clone(), 800., 540.);
    first.agents = agents;
    page.receive(first);
    assert!(page.place(&ItemId::Agent(Agent::ClaudeCode)).left() >= px(0.));
}

#[gpui_kit::test]
fn a_deleted_card_leaves_the_keyboard_on_its_project(cx: &mut TestAppContext) {
    let mut page = Page::open(cx, small(), 960., 640.);
    page.focus();
    page.press("end enter");
    assert_eq!(page.cursor(), of("shop", 1));
    let mut facts = small();
    edit(&mut facts, |rows| {
        rows.pop();
    });
    page.receive(facts.clone());
    assert_eq!(page.cursor(), ItemId::Project("shop".into()));
    assert_eq!(page.selected(), None);
    facts.instances.as_mut().unwrap().state = InstanceState::Removed;
    page.receive(facts);
    assert_eq!(page.cursor(), ItemId::Host);
}

/// All of the card is in the part of the map that nothing covers.
fn in_view(page: &mut Page, id: &ItemId) -> bool {
    let place = page.place(id);
    let clear = page.read(|map| map.clear() + map.origin.get());
    clear.union(&place) == clear
}

/// The keyboard is on the last instance of `shop`, far below its project.
fn at_the_end(page: &mut Page) {
    page.focus();
    page.press("end");
    assert_eq!(page.cursor(), of("shop", 95));
    assert!(in_view(page, &of("shop", 95)));
    for id in [ItemId::Project("shop".into()), ItemId::Host] {
        assert!(!in_view(page, &id), "{id:?}");
    }
}

const SIZES: [(f32, f32); 2] = [(960., 640.), (800., 540.)];

/// A place on the map without a card or a control.
fn empty_place(page: &mut Page) -> Point<Pixels> {
    page.read(|map| {
        let clear = map.clear() + map.origin.get();
        let free = |at: &Point<Pixels>| {
            let whole = |place| map.camera.bounds(card(place)) + map.origin.get();
            !map.places.iter().any(|place| whole(*place).contains(at))
        };
        let steps = (0..60).map(|step| clear.origin + point(px(10.), px(5. * step as f32)));
        steps.into_iter().find(free).unwrap()
    })
}

#[gpui_kit::test]
fn a_deleted_card_far_away_brings_its_project_into_view(cx: &mut TestAppContext) {
    for (width, height) in SIZES {
        let first = facts(&[("default", 3), ("shop", 96)]);
        let mut page = Page::open(&mut *cx, first.clone(), width, height);
        at_the_end(&mut page);
        let mut facts = first.clone();
        edit(&mut facts, |rows| {
            rows.pop();
        });
        page.receive(facts.clone());
        let project = ItemId::Project("shop".into());
        assert_eq!(page.cursor(), project);
        assert!(in_view(&mut page, &project), "{width}");
        // Only once: what the owner does then stays.
        let delta = ScrollDelta::Pixels(point(px(-300.), px(-200.)));
        page.scroll(point(px(400.), px(300.)), delta, Modifiers::default());
        let moved = page.place(&project);
        assert!(!in_view(&mut page, &project));
        edit(&mut facts, |rows| {
            rows.pop();
        });
        page.receive(facts);
        assert_eq!(page.place(&project), moved, "{width}");

        // The project goes away too.
        page.receive(first.clone());
        at_the_end(&mut page);
        let mut facts = first;
        edit(&mut facts, |rows| rows.retain(|row| row.project != "shop"));
        page.receive(facts);
        assert_eq!(page.cursor(), ItemId::Host);
        assert!(in_view(&mut page, &ItemId::Host), "{width}");
    }
}

#[gpui_kit::test]
fn a_deleted_card_does_not_move_the_map_before_it_has_the_focus(cx: &mut TestAppContext) {
    for (width, height) in SIZES {
        let mut facts = facts(&[("default", 3), ("shop", 96)]);
        let mut page = Page::open(&mut *cx, facts.clone(), width, height);
        at_the_end(&mut page);
        let zoom = page.read(|map| map.controls[0].clone());
        page.window.update(|w, cx| w.focus(&zoom, cx));
        page.draw();
        let before = page.read(|map| map.camera);
        edit(&mut facts, |rows| {
            rows.pop();
        });
        page.receive(facts.clone());
        let project = ItemId::Project("shop".into());
        assert_eq!(page.cursor(), project);
        assert_eq!(page.read(|map| map.camera), before);
        assert!(page.window.update(|w, _| zoom.is_focused(w)));
        // A press on the map gives it the focus without the ring, and must not
        // move the map below the pointer. The ring comes with the first key.
        let empty = empty_place(&mut page);
        page.click(empty);
        assert_eq!(page.selected(), None);
        assert!(page.window.update(|w, cx| {
            let map = page.map.read(cx);
            map.focus.is_focused(w)
        }));
        assert_eq!(page.read(|map| map.camera), before);
        page.press("a");
        assert!(in_view(&mut page, &project), "{width}");
    }
}

#[gpui_kit::test]
fn a_map_that_the_owner_fits_after_a_card_was_deleted_stays_so(cx: &mut TestAppContext) {
    for (width, height) in SIZES {
        // The last project is outside the fitted map.
        let mut facts = facts(&[("default", 96), ("shop", 96)]);
        let mut page = Page::open(&mut *cx, facts.clone(), width, height);
        let fitted = page.read(|map| map.camera);
        page.focus();
        page.press("end");
        // The pointer hides the ring, and the map keeps the focus.
        let none = Modifiers::default();
        page.window
            .simulate_mouse_move(point(px(300.), px(300.)), None, none);
        page.draw();
        edit(&mut facts, |rows| {
            rows.pop();
        });
        page.receive(facts);
        let project = ItemId::Project("shop".into());
        assert_eq!(page.cursor(), project);
        assert!(page.read(|map| map.strayed));
        let fit = page.bounds("map-fit").center();
        page.click(fit);
        assert_eq!(page.read(|map| map.camera), fitted, "{width}");
        assert!(!in_view(&mut page, &project));
        let empty = empty_place(&mut page);
        page.click(empty);
        // The ring shows, and the map still follows the window.
        page.press("a");
        assert_eq!(page.read(|map| map.camera), fitted, "{width}");
        assert!(!page.read(|map| map.moved));
    }
}

#[gpui_kit::test]
fn the_focus_comes_back_to_a_card_in_view(cx: &mut TestAppContext) {
    for (width, height) in SIZES {
        let mut facts = facts(&[("default", 3), ("shop", 96)]);
        let mut page = Page::open(&mut *cx, facts.clone(), width, height);
        at_the_end(&mut page);
        page.window.update(|w, cx| w.blur(cx));
        edit(&mut facts, |rows| {
            rows.pop();
        });
        page.receive(facts);
        page.focus();
        assert!(in_view(&mut page, &ItemId::Project("shop".into())));
    }
}

/// A page that shows the map, or something else.
struct Pages(Entity<Map>, bool);

impl Render for Pages {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().children(self.1.then(|| self.0.clone()))
    }
}

#[gpui_kit::test]
fn nothing_happens_while_it_is_not_shown(cx: &mut TestAppContext) {
    cx.update(crate::initialize);
    let (pages, window) = cx.add_window_view(|w, cx| Pages(cx.new(|cx| Map::new(w, cx)), true));
    let map = pages.read_with(window, |pages, _| pages.0.clone());
    let receive = |window: &mut VisualTestContext, count| {
        map.update(window, |map, cx| map.receive(facts(&[("shop", count)]), cx));
        window.run_until_parked();
        map.read_with(window, |map, _| (map.settled, map.graph.clone()))
    };
    assert_eq!(receive(window, 1).0, 1);
    pages.update(window, |pages, cx| {
        pages.1 = false;
        cx.notify();
    });
    window.run_until_parked();
    for count in 2..20 {
        assert_eq!(receive(window, count).0, 1);
    }
    pages.update(window, |pages, cx| {
        pages.1 = true;
        cx.notify();
    });
    window.run_until_parked();
    // Only the newest facts count, and the same facts again cost no layout.
    let (settled, graph) = map.read_with(window, |map, _| (map.settled, map.graph.clone()));
    assert_eq!((settled, graph.items.len()), (2, 3 + 1 + 19));
    assert!(Rc::ptr_eq(&graph, &receive(window, 19).1));
}

#[gpui_kit::test]
fn assistive_technology_reads_items_then_connections(cx: &mut TestAppContext) {
    let mut large = facts(&[("a", 101), ("b", 1)]);
    let long = "n".repeat(63);
    edit(&mut large, |rows| {
        rows.push(Arc::new(instance("b", &long, "Running")));
    });
    let mut page = Page::open(cx, large.clone(), 800., 540.);
    page.focus();
    let tree = page.tree();
    let items = page.read(|map| map.graph.items.clone());
    let mut from = 0;
    for item in &items {
        let label = format!(r#""label": "{}""#, item.spoken());
        let at = tree[from..].find(&label);
        from += at.unwrap_or_else(|| panic!("{label} is missing or out of order"));
    }
    for sentence in [
        "a contains box-00000.".to_owned(),
        "a contains 1 more.".to_owned(),
        format!("b contains {long}."),
    ] {
        let at = tree[from..].find(&sentence);
        from += at.unwrap_or_else(|| panic!("{sentence}"));
    }
    assert!(tree.contains("Kinds of lines: Allowed, Contains"));
    // The state is announced, and then an open card.
    let state = large.instances.as_mut().unwrap();
    state.state = LOST;
    page.receive(large);
    let note = "Last known. The live list was interrupted";
    assert!(page.tree().contains(&format!(r#""label": "{note}""#)));
    assert_eq!(page.said(), format!("{note}."));
    page.press("end enter");
    let said = page.said();
    let card = format!("{long}. Last known: Running. Container in b");
    assert!(said.starts_with(&card), "{said}");
}

/// A screen reader reads the card it moves to. The live region adds only what
/// it cannot know.
#[gpui_kit::test]
fn moving_through_the_map_is_not_announced(cx: &mut TestAppContext) {
    let mut lost = small();
    lost.instances.as_mut().unwrap().state = LOST;
    let mut page = Page::open(cx, small(), 960., 640.);
    page.focus();
    assert_eq!(page.said(), "");
    page.press("right down up left end home");
    assert_eq!(page.said(), "");
    page.press("end enter");
    assert!(page.said().starts_with("box-00001. Running. "));
    // The open card follows in silence, until another is opened.
    page.press("up");
    assert_eq!(page.selected(), Some(of("shop", 0)));
    assert_eq!(page.said(), "");
    page.press("space space");
    assert!(page.said().starts_with("box-00000. Running. "));
    // Its facts change while it is open.
    let mut stopped = small();
    edit(&mut stopped, |rows| {
        let row = rows
            .iter_mut()
            .find(|row| row.key() == key("shop", "box-00000"));
        *row.unwrap() = Arc::new(instance("shop", "box-00000", "Stopped"));
    });
    page.receive(stopped);
    assert!(page.said().starts_with("box-00000. Stopped. "));
    // What is new for the whole map comes first, and once.
    page.receive(lost.clone());
    assert_eq!(page.said(), "Last known. The live list was interrupted.");
    page.press("escape");
    assert_eq!(page.said(), "");
    page.receive(small());
    assert_eq!(page.said(), "");
    // The owner comes back to a map that is still old.
    page.receive(lost);
    page.press("enter escape");
    assert_eq!(page.said(), "");
    page.map.update(page.window, |map, cx| map.tidy(cx));
    page.draw();
    assert_eq!(page.said(), "Last known. The live list was interrupted.");
}

/// The facts of an open card are spoken when they change, also after the owner
/// moved to it in silence or something else was spoken.
#[gpui_kit::test]
fn a_change_of_the_open_card_is_announced(cx: &mut TestAppContext) {
    let status = |name: &str, status: &str| {
        let mut facts = small();
        edit(&mut facts, |rows| {
            let row = rows.iter_mut().find(|row| row.key() == key("shop", name));
            *row.unwrap() = Arc::new(instance("shop", name, status));
        });
        facts
    };
    let mut page = Page::open(cx, small(), 960., 640.);
    page.focus();
    page.press("end enter up");
    assert_eq!(page.selected(), Some(of("shop", 0)));
    assert_eq!(page.said(), "");
    // Another card changes.
    page.receive(status("box-00001", "Stopped"));
    assert_eq!(page.said(), "");
    page.receive(status("box-00000", "Stopped"));
    assert!(page.said().starts_with("box-00000. Stopped. "));
    // The connection is lost, and then the card is not as it was.
    let mut lost = small();
    lost.instances.as_mut().unwrap().state = LOST;
    page.receive(lost);
    assert_eq!(page.said(), "Last known. The live list was interrupted.");
    page.receive(status("box-00000", "Frozen"));
    assert!(page.said().starts_with("box-00000. "), "{}", page.said());
    // Closed, it says nothing.
    page.press("escape");
    page.receive(small());
    assert_eq!(page.said(), "");
}

/// No key leaves the map or skips a column, whatever is on it, and the item is
/// always in view.
#[gpui_kit::test]
fn the_arrows_stop_at_every_edge(cx: &mut TestAppContext) {
    let mut waiting = facts(&[]);
    waiting.instances.as_mut().unwrap().state = InstanceState::NotConnected;
    let mut missing = facts(&[]);
    missing.observation = seen([Event::Missing]);
    missing.instances = None;
    missing.agents = vec![];
    let large = facts(&[("a", 101), ("b", 1), ("c", 7)]);
    for (name, facts) in [
        ("small", small()),
        ("large", large),
        ("no access", waiting),
        ("no answer", missing),
    ] {
        let mut page = Page::open(&mut *cx, facts, 800., 540.);
        page.focus();
        let items = page.read(|map| {
            let items = map.graph.items.iter().zip(&map.places);
            items
                .map(|(item, at)| (item.id.clone(), *at))
                .collect::<Vec<_>>()
        });
        for (id, at) in &items {
            for (press, x, y) in [
                ("left", -1., 0.),
                ("right", 1., 0.),
                ("up", 0., -1.),
                ("down", 0., 1.),
            ] {
                page.map
                    .update(page.window, |map, _| map.cursor = id.clone());
                page.press(press);
                let to = page.cursor();
                let found = items.iter().find(|(id, _)| *id == to).unwrap().1;
                let step = found - *at;
                let along = step.x.as_f32() * x + step.y.as_f32() * y;
                let beyond = |straight: bool| {
                    items.iter().any(|(_, other)| {
                        let step = (*other - *at).map(|v| v.as_f32());
                        step.x * x + step.y * y > 1. && (!straight || step.x == 0.)
                    })
                };
                let what = format!("{name}: {press} from {id:?} to {to:?}");
                // Left and right always have a next column. Up and down reach
                // the next of the column, and may go on in one beside it.
                if beyond(x == 0.) {
                    assert_ne!(to, *id, "{what}");
                } else if !beyond(false) {
                    assert_eq!(to, *id, "{what}");
                }
                assert!(to == *id || along > 1., "{what}");
                let (view, card) = (page.bounds("map"), page.place(&to));
                let seen = view.contains(&card.origin) && view.contains(&card.bottom_right());
                assert!(seen, "{what} is out of view");
            }
        }
    }
}

#[gpui_kit::test]
fn only_cards_in_view_are_drawn(cx: &mut TestAppContext) {
    let projects = [("a", 100), ("b", 100), ("c", 100), ("d", 100), ("e", 100)];
    let mut page = Page::open(cx, facts(&projects), 960., 640.);
    let drawn = page.window.debug_bounds("map-item box-00099");
    assert!(drawn.is_none(), "{drawn:?}");
    page.focus();
    page.press("end");
    assert!(page.window.debug_bounds("map-item box-00099").is_some());
}

#[gpui_kit::test]
fn lines_can_be_seen_in_every_appearance(cx: &mut TestAppContext) {
    let light = |color: u32| {
        let channel = |shift: u32| (f64::from(color >> shift & 255) / 255.).powf(2.2);
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0) + 0.05
    };
    let contrast = |a: u32, b: u32| (light(a) / light(b)).max(light(b) / light(a));
    cx.update(crate::initialize);
    for (mode, material) in [
        (gpui_kit::component::ThemeMode::Light, Material::Solid),
        (gpui_kit::component::ThemeMode::Dark, Material::Solid),
        (gpui_kit::component::ThemeMode::Light, Material::Contrast),
        (gpui_kit::component::ThemeMode::Dark, Material::Contrast),
    ] {
        cx.update(|cx| {
            cx.set_global(material);
            crate::theme::apply(cx, mode, None);
            let p = palette(cx);
            for line in Line::ALL {
                let solid = material == Material::Contrast;
                let color = super::canvas::shade(line, false, solid, p);
                let color = crate::theme::over(color, p.canvas);
                let ratio = contrast(color, p.canvas);
                assert!(ratio >= 3., "{mode:?} {material:?} {line:?} {ratio}");
            }
        });
    }
}
