//! Every fact here is invented. Nothing connects anywhere.
use super::*;
use crate::{
    ready,
    tests::{activate, announced, labels, nodes, observe, tree},
};
use gpui_kit::{Bounds, Pixels, TestAppContext, VisualTestContext, size};
use observation::{
    Event, Health, Instance, InstanceKey, InstanceState, Instances, PROTOCOL, Roster, Snapshot,
    Update,
    pairing::{Access, Grant, Grants},
};
use std::{
    cell::{Cell, RefCell},
    future::{pending, ready as at_once},
    rc::Rc,
};

/// 3 January 2027, 18:13 in UTC.
const NOW: u64 = 1_799_000_000;

pub(crate) fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

thread_local! {
    static CLOCK: Cell<u64> = const { Cell::new(NOW) };
}

fn clock() -> SystemTime {
    at(CLOCK.get())
}

pub(crate) fn snapshot(target: &str) -> Snapshot {
    Snapshot {
        principal: "owner".into(),
        target: target.into(),
        protocol: PROTOCOL,
        health: Health::Ready,
        access_history: true,
    }
}

pub(crate) fn live() -> Observation {
    observe(Event::Authenticated(snapshot("Host A")))
}

pub(crate) fn instance(project: &str, name: &str) -> Instance {
    Instance {
        project: project.into(),
        name: name.into(),
        kind: "container".into(),
        status: "Running".into(),
        image: None,
    }
}

/// The app after launch, with everything that the host can offer.
pub(crate) struct App<'a> {
    pub(crate) view: Entity<Workspace>,
    pub(crate) roster: Roster,
    pub(crate) grants: Rc<RefCell<Grants>>,
    pub(crate) connects: Rc<Cell<usize>>,
    pub(crate) retries: Rc<Cell<usize>>,
    /// How often the app read the access of agents.
    pub(crate) reads: Rc<Cell<usize>>,
    /// The instances that it opened and left.
    pub(crate) visits: Rc<RefCell<Vec<Option<InstanceKey>>>>,
    pub(crate) w: &'a mut VisualTestContext,
}

fn host(grants: &Rc<RefCell<Grants>>, reads: &Rc<Cell<usize>>) -> ready::Host {
    let (list, read) = (grants.clone(), reads.clone());
    ready::Host {
        location: Rc::new(|| Location::System),
        command: Rc::new(|_| Some("sample".into())),
        list: Rc::new(move || {
            read.set(read.get() + 1);
            Box::pin(at_once(Ok(list.borrow().clone())))
        }),
        add: Rc::new(|_, _| Box::pin(pending())),
        remove: Rc::new(|_| Box::pin(at_once(Ok(())))),
    }
}

impl<'a> App<'a> {
    pub(crate) fn new(cx: &'a mut TestAppContext, instances: &[(&str, &str)]) -> Self {
        Self::with(cx, instances, &[Agent::ClaudeCode])
    }

    pub(crate) fn with(
        cx: &'a mut TestAppContext,
        instances: &[(&str, &str)],
        agents: &[Agent],
    ) -> Self {
        cx.update(crate::initialize);
        CLOCK.set(NOW);
        let grants = agents.iter().map(|agent| (*agent, grant(3600)));
        let grants = Rc::new(RefCell::new(grants.collect::<Grants>()));
        let connects = Rc::<Cell<usize>>::default();
        let retries = Rc::<Cell<usize>>::default();
        let reads = Rc::<Cell<usize>>::default();
        let visits = Rc::<RefCell<Vec<_>>>::default();
        let mut slot = None;
        let (_, w) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| {
                let mut view = Workspace::new(live(), w, cx);
                view.use_clock(clock);
                view.bind(w, cx, |_, _| {});
                let (connect, visit) = (connects.clone(), visits.clone());
                view.offer_instances(
                    move || connect.set(connect.get() + 1),
                    move |key| visit.borrow_mut().push(key),
                    cx,
                );
                let again = retries.clone();
                view.offer_try_again(move || again.set(again.get() + 1), cx);
                view.offer_settings(|_| {}, cx);
                view.offer_agents(host(&grants, &reads), w, cx);
                view
            });
            slot = Some(view.clone());
            crate::window_root(view, WindowLayout::Sidebar, w, cx)
        });
        w.simulate_resize(size(px(1280.), px(820.)));
        w.simulate_accessibility_activation();
        w.update(|w, _| w.activate_window());
        let mut roster = Roster::default();
        let all = instances.iter().map(|(p, n)| instance(p, n));
        roster.complete(all.collect());
        let mut app = Self {
            view: slot.unwrap(),
            roster,
            grants,
            connects,
            retries,
            reads,
            visits,
            w,
        };
        app.show();
        app
    }

    /// Another installation, whose agents the app reads again.
    pub(crate) fn read_access(&mut self) {
        self.forget_access();
        self.act(|view, _, cx| view.read_agents(cx));
        self.tree();
    }

    /// Nobody knows who has access until it is read again.
    pub(crate) fn forget_access(&mut self) {
        let host = host(&self.grants, &self.reads);
        self.act(|view, w, cx| view.offer_agents(host, w, cx));
        self.tree();
    }

    pub(crate) fn receive(&mut self, observation: Observation, list: Instances) -> String {
        let update = Update {
            observation,
            detail: String::new(),
            restricted: false,
            access: None,
            instances: Some(list),
            opened: None,
        };
        self.act(|view, _, cx| view.receive(update, cx));
        self.tree()
    }

    /// The list as it is now, from a Macus that answers.
    pub(crate) fn show(&mut self) -> String {
        let list = self.roster.snapshot();
        self.receive(live(), list)
    }

    /// No list, for this reason.
    pub(crate) fn only(&mut self, state: InstanceState) -> String {
        let list = Instances {
            state,
            ..Default::default()
        };
        self.receive(live(), list)
    }

    pub(crate) fn act(
        &mut self,
        act: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>),
    ) {
        let view = self.view.clone();
        self.w
            .update(|w, cx| view.update(cx, |view, cx| act(view, w, cx)));
        self.w.run_until_parked();
    }

    pub(crate) fn tree(&mut self) -> String {
        self.w.run_until_parked();
        // What a drawing asks for shows in the next one.
        tree(self.w);
        tree(self.w)
    }

    pub(crate) fn keys(&mut self, keys: &str) -> String {
        for key in keys.split(' ') {
            activate(self.w, key);
            tree(self.w);
        }
        self.tree()
    }

    pub(crate) fn area(&mut self, id: &str) -> Bounds<Pixels> {
        self.find(id).unwrap_or_else(|| panic!("{id}"))
    }

    pub(crate) fn find(&mut self, id: &str) -> Option<Bounds<Pixels>> {
        self.w
            .debug_bounds(Box::leak(id.to_owned().into_boxed_str()))
    }

    pub(crate) fn click(&mut self, id: &str) -> String {
        let bounds = self.area(id);
        self.w.simulate_click(bounds.center(), Default::default());
        self.tree()
    }

    pub(crate) fn place(&mut self) -> Place {
        self.view.read_with(self.w, |view, cx| view.place(cx))
    }

    /// The name of what has the focus.
    pub(crate) fn focused(&mut self) -> String {
        let dump: serde_json::Value = serde_json::from_str(&tree(self.w)).unwrap();
        let focused = dump["gpui_focus"].as_str().unwrap_or_default();
        let label = &dump["nodes"][focused]["aria"]["label"];
        label.as_str().unwrap_or_default().to_owned()
    }

    /// This long after the launch. Access that has ended by then is gone.
    pub(crate) fn wait_until(&mut self, seconds: u64) -> String {
        CLOCK.set(NOW + seconds);
        for _ in 0..=seconds / CHECK.as_secs() {
            self.w.executor().advance_clock(CHECK);
            self.tree();
        }
        self.tree()
    }

    pub(crate) fn focus_sidebar(&mut self) {
        self.act(|view, w, cx| w.focus(&view.side.focus.clone(), cx));
        self.tree();
    }
}

pub(crate) fn grant(seconds: u64) -> Grant {
    Grant {
        access: Access::Changes,
        expires: at(NOW + seconds),
        active: true,
        in_file: true,
    }
}

fn project(name: &str) -> Place {
    Place::Project(name.into())
}

/// The buttons of the sidebar, from top to bottom.
fn entries(app: &mut App) -> Vec<(String, String)> {
    let view = app.view.clone();
    let entries = view.read_with(app.w, |view, cx| view.entries(cx));
    entries
        .iter()
        .map(|entry| (entry.id().to_string(), entry.name().to_string()))
        .collect()
}

/// The entries that assistive technology reads as open. A project also has two
/// controls of which one is on.
fn open(tree: &str) -> Vec<String> {
    let open = |node: &serde_json::Value| {
        node["role"] == "Button"
            && node["toggled"] == "True"
            && node["label"] != "Icons"
            && node["label"] != "List"
    };
    let nodes = nodes(tree).into_iter().filter(open);
    nodes
        .map(|node| node["label"].as_str().unwrap().to_owned())
        .collect()
}

const SOME: [(&str, &str); 4] = [
    ("macus-containers", "engine"),
    ("web", "shop"),
    ("api", "db"),
    ("default", "try"),
];

#[gpui_kit::test]
fn the_entries_have_their_order_and_names(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &SOME, &[Agent::Codex, Agent::ClaudeCode]);
    let shown = app.tree();
    assert_eq!(labels(&shown, "Navigation"), ["Macus"]);
    let names: Vec<_> = entries(&mut app)
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    let expected = [
        "Now",
        "Map",
        "History",
        "api",
        "default",
        "web",
        "macus-containers",
        "Claude Code",
        "Codex",
        this_mac(),
    ];
    assert_eq!(names, expected);
    // Each stands below the one before it, inside the sidebar.
    let mut below = px(0.);
    for (id, name) in entries(&mut app) {
        let area = app.area(&id);
        assert!(area.top() >= below && area.right() < px(WIDTH), "{name}");
        below = area.bottom();
    }
    let buttons = labels(&shown, "Button");
    for name in &expected[..9] {
        assert!(buttons.contains(&(*name).into()), "{name} in {buttons:?}");
    }
    assert!(buttons.contains(&format!("{}, Ready", this_mac())));
    assert!(buttons.contains(&"Find".into()));
    for title in ["Projects", "Agents"] {
        assert!(labels(&shown, "Heading").contains(&title.into()));
    }
}

#[gpui_kit::test]
fn every_place_opens_by_pointer_and_by_keyboard(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    let places = [
        ("go-map", "Map", Place::Map),
        ("go-history", "History", Place::History),
        ("project-api", "api", project("api")),
        ("project-default", "default", project("default")),
        ("project-web", "web", project("web")),
        (
            "project-macus-containers",
            "macus-containers",
            project("macus-containers"),
        ),
        ("go-now", "Now", Place::Now),
    ];
    for (id, name, place) in &places {
        let shown = app.click(id);
        assert_eq!(app.place(), *place, "{name}");
        assert_eq!(open(&shown), [*name]);
        assert_eq!(app.focused(), *name, "The focus stays in the sidebar");
    }
    app.focus_sidebar();
    for (_, name, place) in &places[..6] {
        let before = app.place();
        app.keys("down");
        assert_eq!(app.focused(), *name);
        assert_eq!(app.place(), before, "The arrows open nothing");
        let shown = app.keys(if *name == "api" { "space" } else { "enter" });
        assert_eq!(app.place(), *place);
        assert_eq!(open(&shown), [*name]);
    }
    app.keys("home enter");
    assert_eq!(app.place(), Place::Now);
    // At the ends, the arrows stay.
    app.keys("up");
    assert_eq!(app.focused(), "Now");
    app.keys("end down");
    assert!(app.focused().starts_with(this_mac()));
}

#[gpui_kit::test]
fn tab_visits_the_sidebar_once_and_then_the_bar_and_the_page(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    app.focus_sidebar();
    let mut seen = vec![app.focused()];
    for _ in 0..5 {
        app.keys("tab");
        seen.push(app.focused());
    }
    let agent = "Claude Code, Can make changes. Access ends 3 January 2027.";
    let order = ["Now", "Connect an agent", "Find", "db, api, Running"];
    assert_eq!(seen[..4], order);
    // Day and month depend on the time zone.
    assert_eq!(
        seen[4].split(" Access").next(),
        agent.split(" Access").next()
    );
    assert_eq!(seen[5], "Now", "Around again");
    // From a page back to it, the sidebar is at the open entry.
    app.keys("down down down");
    assert_eq!(app.focused(), "api");
    app.keys("tab shift-tab");
    assert_eq!(app.focused(), "Now");
}

#[gpui_kit::test]
fn this_mac_opens_settings(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    let main = app.w.windows();
    let settings = |app: &mut App| {
        let all = app.w.windows().into_iter();
        all.filter(|window| !main.contains(window))
            .collect::<Vec<_>>()
    };
    for way in ["pointer", "keyboard"] {
        match way {
            "pointer" => app.click("this-mac"),
            _ => {
                app.focus_sidebar();
                app.keys("end enter")
            }
        };
        let windows = settings(&mut app);
        assert_eq!(windows.len(), 1, "{way}");
        assert_eq!(app.place(), Place::Now, "The window stays where it is");
        let mut other = VisualTestContext::from_window(windows[0], app.w);
        other.simulate_accessibility_activation();
        let shown = tree(&mut other);
        // The tab has this name everywhere.
        assert_eq!(labels(&shown, "TabPanel"), ["This Mac"], "{way}");
        assert!(shown.contains("Host A"), "{way}");
        other.update(|w, _| w.remove_window());
        other.run_until_parked();
    }
}

/// 60 projects at the smallest size.
#[gpui_kit::test]
fn many_projects_scroll_and_this_mac_stays(cx: &mut TestAppContext) {
    let names: Vec<_> = (0..59).map(|n| format!("sample-{n:02}")).collect();
    let rows: Vec<_> = names.iter().map(|name| (name.as_str(), "web")).collect();
    let mut app = App::new(cx, &rows);
    app.w.simulate_resize(size(px(800.), px(540.)));
    app.tree();
    let mac = app.area("this-mac");
    assert!(mac.bottom() <= px(540.));
    let all = entries(&mut app);
    assert_eq!(all.len(), 3 + 60 + 1 + 1);
    app.focus_sidebar();
    for (id, name) in &all[1..all.len() - 1] {
        app.keys("down");
        assert_eq!(app.focused(), *name);
        let row = app.area(id);
        assert!(
            row.top() >= px(0.) && row.bottom() <= mac.top(),
            "{name}: {row:?}"
        );
        assert_eq!(app.area("this-mac"), mac);
    }
    app.keys("down");
    assert!(app.focused().starts_with(this_mac()));
    // One that is opened in another way comes into view.
    app.keys("home enter");
    app.act(|view, w, cx| view.go(project("sample-58"), w, cx));
    app.tree();
    let row = app.area("project-sample-58");
    assert!(row.bottom() <= mac.top() && row.size.height == px(theme::ROW));
}

#[gpui_kit::test]
fn the_projects_of_docker_are_last_and_say_who_manages_them(cx: &mut TestAppContext) {
    let docker = [
        ("macus-containers", "shop"),
        ("macus-docker", "engine"),
        ("zoo", "ape"),
    ];
    let mut app = App::new(cx, &docker);
    let names: Vec<_> = entries(&mut app)
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    assert_eq!(
        names[3..7],
        ["default", "zoo", "macus-containers", "macus-docker"]
    );
    for name in ["macus-containers", "macus-docker"] {
        let shown = app.click(&format!("project-{name}"));
        assert!(shown.contains("Docker manages"), "{name}");
        assert!(app.find("create-instance").is_none(), "{name}");
    }
    assert!(!app.click("project-zoo").contains("Docker manages"));
}

#[gpui_kit::test]
fn long_names_end_before_the_controls(cx: &mut TestAppContext) {
    let name = "w".repeat(63);
    let mut app = App::new(cx, &[(&name, &name), ("default", &name)]);
    app.w.simulate_resize(size(px(800.), px(540.)));
    let shown = app.click(&format!("project-{name}"));
    assert!(app.area(&format!("project-{name}")).right() <= px(WIDTH - PADDING));
    // Assistive technology reads all of it.
    assert_eq!(open(&shown), std::slice::from_ref(&name));
    assert!(labels(&shown, "Heading").contains(&name));
    assert!(app.area("page-title").right() <= px(800.));
    // An instance has the control that leads back before its name.
    app.click("project-default");
    app.act(|view, w, cx| {
        view.projects
            .update(cx, |view, cx| view.open_instance(0, w, cx))
    });
    let shown = app.tree();
    assert!(labels(&shown, "Heading").contains(&name));
    let (back, title) = (app.area("back"), app.area("page-title"));
    assert!(back.right() <= title.left() && title.right() <= px(800.));
}

#[gpui_kit::test]
fn an_open_project_stays_when_its_last_instance_goes(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    app.click("project-web");
    app.roster.remove(&[("web".into(), "shop".into())]);
    let shown = app.show();
    assert_eq!(app.place(), project("web"));
    assert_eq!(open(&shown), ["web"]);
    assert!(shown.contains("There are no instances in this project."));
    app.click("project-api");
    assert!(app.find("project-web").is_none());
    // Without any instance, there is still the place for new ones.
    app.roster.complete(Vec::new());
    app.show();
    app.click("go-now");
    let names: Vec<_> = entries(&mut app)
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    assert_eq!(names[..4], ["Now", "Map", "History", "default"]);
}

#[gpui_kit::test]
fn without_access_to_workloads_there_are_no_projects(cx: &mut TestAppContext) {
    let reasons = [
        InstanceState::NotConnected,
        InstanceState::Connecting,
        InstanceState::Removed,
    ];
    let mut app = App::new(cx, &SOME);
    for state in reasons {
        app.show();
        app.click("project-web");
        app.keys("tab tab");
        let shown = app.only(state);
        assert_eq!(app.place(), Place::Now, "{state:?}");
        assert_eq!(app.focused(), "Now", "{state:?}");
        assert!(!shown.contains("Projects"), "{state:?}");
        assert!(app.find("project-default").is_none(), "{state:?}");
        assert!(shown.contains("workloads"), "Now says why: {state:?}");
    }
}

#[gpui_kit::test]
fn another_installation_starts_on_now(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    app.click("project-web");
    let mut other = Observation::new(Product::Macus, "Another installation");
    let generation = other.begin();
    other.apply(&generation, Event::Authenticated(snapshot("Host B")));
    app.receive(other, Default::default());
    assert_eq!(app.place(), Place::Now);
    assert_eq!(app.focused(), "Now");
    assert!(app.find("project-web").is_none());
}

#[gpui_kit::test]
fn agents_are_there_only_while_they_have_access(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &SOME, &[]);
    assert!(
        !labels(&app.tree(), "Heading").contains(&"Agents".into()) || app.find("agent-0").is_none()
    );
    assert!(app.find("sidebar-Agents").is_none());
    // Ready reads the access again.
    let both = [(Agent::ClaudeCode, grant(600)), (Agent::Codex, grant(3600))];
    app.grants.replace(both.into_iter().collect());
    app.click("connect-agent");
    app.click("ready-done");
    assert!(app.find("sidebar-Agents").is_some());
    let shown = app.click("agent-1");
    assert_eq!(open(&shown), ["Codex"]);
    assert!(labels(&shown, "Heading").contains(&"Connect an agent".into()));
    app.click("ready-done");
    assert_eq!(app.place(), Place::Now);

    // The access ends on its own, without another request.
    let reads = app.reads.get();
    app.focus_sidebar();
    app.keys("end up up");
    assert_eq!(app.focused(), "Claude Code");
    CLOCK.set(NOW + 601);
    app.w.executor().advance_clock(CHECK);
    app.tree();
    assert!(app.find("agent-0").is_none() && app.find("agent-1").is_some());
    assert_eq!(app.focused(), "Now", "The focus is not lost");
    CLOCK.set(NOW + 3601);
    for _ in 0..6 {
        app.w.executor().advance_clock(CHECK);
        app.tree();
    }
    assert!(app.find("sidebar-Agents").is_none());
    assert_eq!(app.reads.get(), reads);
}

#[gpui_kit::test]
fn escape_goes_up_one_level_at_a_time(cx: &mut TestAppContext) {
    for back in ["escape", "cmd-["] {
        let mut app = App::new(cx, &SOME);
        app.click("project-web");
        app.act(|view, w, cx| {
            view.projects
                .update(cx, |view, cx| view.open_instance(0, w, cx))
        });
        app.tree();
        let inside = |app: &mut App| {
            let view = app.view.clone();
            view.read_with(app.w, |view, cx| view.projects.read(cx).is_inside())
        };
        assert!(inside(&mut app));
        app.keys(back);
        assert!(!inside(&mut app) && app.place() == project("web"), "{back}");
        // The table selects the instance again. That goes first.
        for _ in 0..2 {
            if app.place() != Place::Now {
                app.keys(back);
            }
        }
        assert_eq!(app.place(), Place::Now, "{back}");
        app.keys(back);
        assert_eq!(app.place(), Place::Now, "Nothing is above it");
        app.click("go-history");
        app.keys(back);
        assert_eq!(app.place(), Place::Now, "{back}");
        assert_eq!(app.focused(), "Now", "{back}");
    }
}

/// Where the window shows a 2 px ring in the focus color, less any part that
/// is clipped.
fn shown_ring(w: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    w.run_until_parked();
    w.update(|w, cx| {
        w.draw(cx).clear(cx);
        let focus = gpui_kit::Hsla::from(rgb(palette(cx).focus));
        let scale = w.scale_factor();
        // GPUI draws one rounded quad in several masked slices.
        w.painted_quads()
            .into_iter()
            .filter(|q| q.border_color == focus && q.border_widths.top.as_f32() == 2. * scale)
            .map(|q| {
                let widths = q.border_widths;
                for side in [widths.right, widths.bottom, widths.left] {
                    assert_eq!(side, widths.top);
                }
                q.content_mask.bounds.intersect(&q.bounds)
            })
            .reduce(|a, b| a.union(&b))
            .map(|b| b.map(|v| px(v.as_f32() / scale)))
    })
}

#[gpui_kit::test]
fn only_keyboard_focus_draws_a_ring_on_an_entry(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    // The sidebar has the focus from the start, before any key.
    assert_eq!(app.focused(), "Now");
    assert_eq!(shown_ring(app.w), None);
    for id in ["go-history", "project-api", "go-now"] {
        app.click(id);
        assert_eq!(shown_ring(app.w), None, "{id} clicked");
    }
    // The next key shows where the focus is.
    app.keys("down");
    let row = app.area("go-map");
    assert_eq!(shown_ring(app.w), Some(row));
    app.keys("up");
    let row = app.area("go-now");
    assert_eq!(shown_ring(app.w), Some(row), "the open entry");
}

/// Nothing says the state twice, and an attempt that fails again says nothing.
#[gpui_kit::test]
fn the_state_of_macus_is_announced_once(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &SOME);
    let list = app.roster.snapshot();
    let mut lost = live();
    let generation = lost.begin();
    lost.apply(&generation, Event::Offline);
    let shown = app.receive(lost.clone(), list.clone());
    let said = announced(&shown);
    assert_eq!(said.matches("Macus isn’t answering").count(), 1, "{said}");
    assert!(labels(&shown, "Button").contains(&format!("{}, Not answering", this_mac())));
    for _ in 0..3 {
        // The next attempt.
        let generation = lost.begin();
        let trying = app.receive(lost.clone(), list.clone());
        assert_eq!(announced(&trying), said);
        lost.apply(&generation, Event::Offline);
        let failed = app.receive(lost.clone(), list.clone());
        assert_eq!(announced(&failed), said);
    }
    let back = app.show();
    assert!(announced(&back).starts_with("Macus is ready"));
}
