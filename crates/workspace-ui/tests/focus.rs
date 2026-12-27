//! Walks every focusable control of the workspace with Tab and measures its
//! focus ring in rendered frames, and checks how the sidebar marks the open
//! page. Colors come from `tokens.json` rather than the palette.
//!
//! A machine without a GPU says that it skips the pixels and still checks what
//! assistive technology reads. macOS creates the text system only on the main
//! thread, so this test has its own `main`.
#[allow(dead_code)] // These too.
#[path = "../../design-review/src/agents.rs"]
mod agents;
mod ring;
#[allow(dead_code)] // The scenarios are for the review and its example.
#[path = "../../design-review/src/sample.rs"]
mod sample;

use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Entity, HeadlessAppContext, Keystroke, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput, PlatformTextSystem, Point,
    Rgba, TestAppContext, TestDispatcher, VisualTestContext, Window, base::Root, px, size,
};
use ring::{Frame, Ring};
use std::{collections::BTreeSet, future::ready, rc::Rc, sync::Arc};
use workspace_ui::{
    Choice, Desktop, Installation, Location, Registration, WindowLayout, Workspace,
};

/// Names in the sidebar of Macus, and their rows.
const PAGES: [&str; 3] = ["Now", "History", "default"];
const ROWS: [&str; 3] = ["go-now", "go-history", "project-default"];
/// The choice of appearance, which only Omacus has on its pages.
const OPTIONS: [&str; 3] = ["System", "Light", "Dark"];

/// The ring this repository draws.
const fn own(radii: [f32; 4]) -> Ring {
    Ring {
        width: 2.,
        radii,
        band: 0.,
    }
}

/// Kit's ring on a control with a border: the border takes the color and a
/// translucent band goes around it.
const BORDER: Ring = Ring {
    width: 1.,
    radii: [8.; 4],
    band: 3.,
};

struct Tokens(serde_json::Value);

impl Tokens {
    fn read() -> Self {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/tokens.json");
        Self(serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap())
    }

    /// The color as `0xrrggbb` and its alpha.
    fn color(&self, name: &str, appearance: &str) -> (u32, f32) {
        let tokens = self.0["color"]["tokens"].as_array().unwrap();
        let token = tokens.iter().find(|t| t["name"] == name).expect(name);
        let hex = &token["value"][appearance].as_str().unwrap()[1..];
        let part = |digits: &str| u32::from_str_radix(digits, 16).unwrap();
        let alpha = hex.get(6..8).map_or(1., |a| part(a) as f32 / 255.);
        (part(&hex[..6]), alpha)
    }

    /// `nav-selected` at a strength over the solid sidebar.
    fn page(&self, strength: f32, appearance: &str) -> u32 {
        let (panel, _) = self.color("panel", appearance);
        let (ink, alpha) = self.color("nav-selected", appearance);
        let alpha = alpha * strength;
        [16, 8, 0].into_iter().fold(0, |color, shift| {
            let part = |c: u32| ((c >> shift) & 255) as f32;
            let mixed = alpha * part(ink) + (1. - alpha) * part(panel);
            color | (mixed.round() as u32) << shift
        })
    }
}

/// Whether two colors differ by rounding only.
fn same(a: u32, b: u32) -> bool {
    [16, 8, 0]
        .iter()
        .all(|shift| ((a >> shift) & 255).abs_diff((b >> shift) & 255) <= 1)
}

struct Views {
    workspace: Entity<Workspace>,
    desktop: Entity<Desktop<Workspace>>,
}

type Sample = fn() -> observation::Update;

fn listed() -> observation::Update {
    let mut roster = observation::Roster::default();
    roster.complete(vec![observation::Instance {
        project: "default".into(),
        name: "sample-web".into(),
        kind: "container".into(),
        status: "Running".into(),
        image: None,
    }]);
    observation::Update {
        instances: Some(roster.snapshot()),
        ..sample::sample(sample::Scenario::Healthy)
    }
}

/// The listed instance, open with a process that has hidden values.
fn opened() -> observation::Update {
    let mut roster = observation::Roster::default();
    roster.complete(sample::instance_rows());
    let key = ("default".into(), "sample-web".into());
    observation::Update {
        instances: Some(roster.snapshot()),
        opened: Some(sample::opened(sample::Scene::Live, &key)),
        ..sample::sample(sample::Scenario::Healthy)
    }
}

/// As the owner does: select the row and open it, then select a process.
fn select_instance(rig: &mut Rig) {
    while rig.focused() != "Instances table" {
        rig.key("tab");
    }
    rig.key("down");
}

fn open_instance(rig: &mut Rig) {
    rig.receive(opened);
    select_instance(rig);
    for _ in 0..3 {
        rig.key("down");
    }
    rig.key("enter");
    rig.receive(opened);
    rig.key("tab");
    rig.key("down");
    rig.key("down");
}

fn unconnected() -> observation::Update {
    observation::Update {
        instances: Some(Default::default()),
        ..sample::sample(sample::Scenario::Healthy)
    }
}

/// The connection was lost, and nothing is known.
fn offline() -> observation::Update {
    sample::sample(sample::Scenario::Offline)
}

fn history_update() -> observation::Update {
    observation::Update {
        instances: listed().instances,
        access: Some(observation::Access {
            source: observation::AccessSource::Live,
            ..sample::history(40)
        }),
        ..sample::sample(sample::Scenario::Healthy)
    }
}

/// Every control the product can show, in the launcher's `Root`, which handles
/// Tab.
fn build(window: &mut Window, cx: &mut App) -> (Views, Entity<Root>) {
    let workspace = cx.new(|cx| {
        let update = sample::sample(sample::Scenario::Healthy);
        let mut view = Workspace::new(update.observation, window, cx);
        view.bind(window, cx, |_, _| {});
        view.offer_instances(|| {}, |_| {}, cx);
        view.offer_try_again(|| {}, cx);
        view.use_clock(sample::clock);
        view.offer_agents(agents::host(agents::Scene::Both), window, cx);
        let inspect = || Box::pin(ready(Registration::Current)) as workspace_ui::Reply;
        view.present(
            Installation {
                location: Location::System,
                inspect: Some(Rc::new(inspect)),
            },
            cx,
        );
        view
    });
    let desktop = cx.new(|cx| Desktop::new(workspace.clone(), WindowLayout::Sidebar, window, cx));
    let root = cx.new(|cx| Root::new(desktop.clone(), window, cx));
    (Views { workspace, desktop }, root)
}

/// Omacus, whose header has the choice of appearance.
fn build_omacus(window: &mut Window, cx: &mut App) -> (Views, Entity<Root>) {
    let observation = observation::Observation::new(observation::Product::Omacus, "Local");
    let workspace = cx.new(|cx| Workspace::new(observation, window, cx));
    let desktop = cx.new(|cx| Desktop::new(workspace.clone(), WindowLayout::Sidebar, window, cx));
    let root = cx.new(|cx| Root::new(desktop.clone(), window, cx));
    (Views { workspace, desktop }, root)
}

type Build = fn(&mut Window, &mut App) -> (Views, Entity<Root>);

struct Shell(Entity<Root>);

impl gpui_kit::Render for Shell {
    fn render(
        &mut self,
        _: &mut Window,
        _: &mut gpui_kit::Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        self.0.clone()
    }
}

struct Renderer {
    app: HeadlessAppContext,
    window: AnyWindowHandle,
    views: Views,
}

/// The same window twice, given the same input: one for layout and what
/// assistive technology reads, one for pixels.
struct Rig {
    screen: &'static mut VisualTestContext,
    views: Views,
    renderer: Option<Renderer>,
}

impl Rig {
    fn open(text: Arc<dyn PlatformTextSystem>, width: f32, height: f32, build: Build) -> Self {
        let cx = Box::leak(Box::new(TestAppContext::build_with_text_system(
            TestDispatcher::new(0),
            None,
            text.clone(),
        )));
        cx.update(workspace_ui::initialize);
        let mut views = None;
        let (_, screen) = cx.add_window_view(|w, cx| {
            let (built, root) = build(w, cx);
            views = Some(built);
            Shell(root)
        });
        screen.simulate_accessibility_activation();
        screen.simulate_scale_factor_change(ring::SCALE);
        screen.simulate_resize(size(px(width), px(height)));
        let renderer = ring::available().then(|| {
            let mut app = HeadlessAppContext::with_platform(
                text,
                Arc::new(workspace_ui::assets::Source),
                gpui_kit::platform::current_headless_renderer,
            );
            app.update(workspace_ui::initialize);
            let mut views = None;
            let window = app
                .open_window(size(px(width), px(height)), |w, cx| {
                    let (built, root) = build(w, cx);
                    views = Some(built);
                    root
                })
                .expect("headless window")
                .into();
            app.simulate_window_scale_factor_change(window, ring::SCALE);
            Renderer {
                app,
                window,
                views: views.unwrap(),
            }
        });
        Self {
            screen,
            views: views.unwrap(),
            renderer,
        }
    }

    fn both(&mut self, f: impl Fn(&Views, &mut Window, &mut App)) {
        self.screen.run_until_parked();
        self.screen.update(|w, cx| {
            w.draw(cx).clear(cx);
            f(&self.views, w, cx);
        });
        self.screen.run_until_parked();
        if let Some(r) = &mut self.renderer {
            r.app.run_until_parked();
            r.app
                .update_window(r.window, |_, w, cx| {
                    w.draw(cx).clear(cx);
                    f(&r.views, w, cx);
                })
                .unwrap();
            r.app.run_until_parked();
        }
    }

    fn choose(&mut self, choice: Choice) {
        self.both(|views, w, cx| views.desktop.update(cx, |d, cx| d.choose(choice, w, cx)));
    }

    fn receive(&mut self, update: impl Fn() -> observation::Update) {
        self.both(|views, _, cx| {
            views
                .workspace
                .update(cx, |view, cx| view.receive(update(), cx))
        });
    }

    fn key(&mut self, key: &'static str) {
        let key = Keystroke::parse(key).unwrap();
        self.both(|_, w, cx| {
            w.dispatch_keystroke(key.clone(), cx);
        });
    }

    fn point(&mut self, position: Point<Pixels>) {
        self.both(|_, w, cx| {
            let event = MouseMoveEvent {
                position,
                ..Default::default()
            };
            w.dispatch_event(PlatformInput::MouseMove(event), cx);
        });
    }

    fn click(&mut self, position: Point<Pixels>) {
        self.point(position);
        let button = MouseButton::Left;
        self.both(|_, w, cx| {
            let down = MouseDownEvent {
                button,
                position,
                click_count: 1,
                ..Default::default()
            };
            w.dispatch_event(PlatformInput::MouseDown(down), cx);
            let up = MouseUpEvent {
                button,
                position,
                click_count: 1,
                ..Default::default()
            };
            w.dispatch_event(PlatformInput::MouseUp(up), cx);
        });
    }

    /// The name of the focused control and the pages exposed as open.
    fn exposed(&mut self) -> (Option<String>, Vec<String>) {
        self.screen.run_until_parked();
        let tree = self.screen.update(|w, cx| {
            w.draw(cx).clear(cx);
            w.debug_a11y_tree_json().expect("accessibility tree")
        });
        let tree: serde_json::Value = serde_json::from_str(&tree).unwrap();
        let name = |node: &serde_json::Value| Some(node["aria"]["label"].as_str()?.to_owned());
        let focused = tree["gpui_focus"].as_str().map(|id| &tree["nodes"][id]);
        let mut open = vec![];
        for node in tree["nodes"].as_object().unwrap().values() {
            let page = name(node).filter(|n| PAGES.contains(&n.as_str()));
            if let (Some(page), Some(state)) = (page, node["aria"]["toggled"].as_str()) {
                assert!(["True", "False"].contains(&state));
                if state == "True" {
                    open.push(page);
                }
            }
        }
        (focused.and_then(name), open)
    }

    /// The name of the focused control. The table shares that of its page.
    fn focused(&mut self) -> String {
        let name = self.exposed().0.expect("a focused control");
        match name.as_str() {
            "Instances" => "Instances table".into(),
            // Its access and the day when that ends follow.
            _ if name.starts_with("Claude Code, ") => "Claude Code in the list".into(),
            _ => name,
        }
    }

    fn bounds(&mut self, selector: &'static str) -> Bounds<Pixels> {
        self.screen.debug_bounds(selector).expect(selector)
    }

    /// Where a control is and the ring it must show.
    fn control(&mut self, name: &str, focus: u32) -> (Bounds<Pixels>, Ring) {
        if let Some(i) = OPTIONS.iter().position(|o| *o == name) {
            let mut area = self.bounds("appearance-buttons");
            area.size.width /= 3.;
            area.origin.x += area.size.width * i as f32;
            if i > 0 {
                // The ring covers the border shared with the option before.
                area.origin.x -= px(1.);
                area.size.width += px(1.);
            }
            // The group is round on the outside only.
            let radii = [[8., 0., 0., 8.], [0., 0., 0., 0.], [0., 8., 8., 0.]];
            return (area, own(radii[i]));
        }
        match name {
            // Omacus names its row after the page.
            "Now" if self.screen.debug_bounds("Now").is_some() => {
                (self.bounds("Now"), own([8.; 4]))
            }
            "Now" => (self.bounds("go-now"), own([8.; 4])),
            // The main button of Now has the ring around it.
            "Connect to workloads" if self.screen.debug_bounds("situation").is_some() => (
                self.bounds("connect-workloads").dilate(px(4.)),
                own([12.; 4]),
            ),
            "Connect to workloads" => (self.bounds("connect-workloads"), own([8.; 4])),
            "History" => (self.bounds("go-history"), own([8.; 4])),
            "default" => (self.bounds("project-default"), own([8.; 4])),
            "Connect an agent" => (self.bounds("connect-agent"), own([16.; 4])),
            "sample-web, default, Running" => {
                (self.bounds("row-default/sample-web"), own([10.; 4]))
            }
            "Claude Code in the list" => (self.bounds("row-agent-0"), own([10.; 4])),
            "Instances table" => (self.bounds("instances"), own([8.; 4])),
            "Requests" => (self.bounds("requests"), own([8.; 4])),
            "Filter requests" => (self.focused_border(focus), BORDER),
            "Open sample-web in project default" => (self.bounds("open-instance"), BORDER),
            "Back to default" => (self.bounds("back"), own([16.; 4])),
            "Processes" => (self.bounds("processes"), own([8.; 4])),
            "Show hidden values" => (self.bounds("hidden-values"), BORDER),
            // Its name holds the command line.
            "Command line: sample-web --port 8080 --password hidden value" => {
                (self.bounds("process-command"), own([8.; 4]))
            }
            "Continue" => (self.bounds("continue"), own([8.; 4])),
            "Not Now" => (self.bounds("not-now"), BORDER),
            "Open Macus" | "Done" => (self.bounds("ready-done"), own([8.; 4])),
            "Claude Code" => (self.bounds("agent-0"), own([8.; 4])),
            "Allow changes" => (self.bounds("allow-changes"), own([8.; 4])),
            "Codex" => (self.bounds("agent-1"), own([8.; 4])),
            "Remove Access" => (self.bounds("remove-access"), BORDER),
            "Try Again" if self.screen.debug_bounds("try-again").is_some() => {
                let area = self.bounds("try-again").dilate(px(4.));
                (area, own([12.; 4]))
            }
            "Try Again" => (self.bounds("repeat-access"), BORDER),
            "Copy the command for Claude Code" => (self.bounds("copy-command"), BORDER),
            _ => panic!("{name} is new. Give it a ring here."),
        }
    }

    /// The painted border in the focus color, for a field without a selector.
    fn focused_border(&mut self, focus: u32) -> Bounds<Pixels> {
        self.screen
            .update(|w, _| w.painted_quads())
            .into_iter()
            .filter(|q| {
                let c = Rgba::from(q.border_color);
                let channel = |v: f32| (v * 255.).round() as u32;
                q.border_widths.top.as_f32() > 0.
                    && c.a == 1.
                    && (channel(c.r) << 16 | channel(c.g) << 8 | channel(c.b)) == focus
            })
            .map(|q| q.bounds.map(|v| px(v.as_f32() / ring::SCALE)))
            .reduce(|a, b| a.union(&b))
            .expect("focused field")
    }

    fn frame(&mut self) -> Option<Frame> {
        let r = self.renderer.as_mut()?;
        Some(Frame::capture(&mut r.app, r.window))
    }
}

/// An empty strip at the end of a sidebar row, clear of the ring.
fn blank(row: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds {
        origin: gpui_kit::point(row.right() - px(24.), row.top() + px(4.)),
        size: size(px(16.), row.size.height - px(8.)),
    }
}

/// How much of the row's label is inked, in full pixels.
fn ink(frame: &Frame, row: Bounds<Pixels>, fill: u32, label: u32) -> f64 {
    let icon = px(36.);
    let words = Bounds {
        origin: gpui_kit::point(row.left() + icon, row.top() + px(4.)),
        size: size(row.size.width - icon - px(24.), row.size.height - px(8.)),
    };
    let green = |c: u32| f64::from((c >> 8) & 255);
    frame
        .within(words)
        .map(|c| (green(c) - green(fill)) / (green(label) - green(fill)))
        .sum()
}

/// Tab reaches every control once per round, and each shows a whole ring.
fn every_control_shows_a_whole_ring(rig: &mut Rig, tokens: &Tokens, appearance: &str) {
    let (focus, _) = tokens.color("focus", appearance);
    let bar = "Connect an agent";
    let agent = "Claude Code in the list";
    let now = ["Now", bar, "sample-web, default, Running", agent];
    let connect = ["Now", bar, "Connect to workloads", agent];
    let lost = ["Now", bar, "Try Again", agent];
    let history = ["History", "Filter requests", "Requests"];
    let list = ["default", "Instances table"];
    let selected = [
        "default",
        "Open sample-web in project default",
        "Instances table",
    ];
    let instance = [
        "default",
        "Back to default",
        "Processes",
        "Show hidden values",
        "Command line: sample-web --port 8080 --password hidden value",
    ];
    // The pages of the previous appearance left other agents.
    rig.both(|views, w, cx| {
        views.workspace.update(cx, |view, cx| {
            view.offer_agents(agents::host(agents::Scene::Both), w, cx);
        });
    });
    type Prepare = fn(&mut Rig);
    let pages: [(&str, &[&str], Sample, Prepare); 7] = [
        ("Now", &now, listed, |_| ()),
        ("Now", &connect, unconnected, |_| ()),
        ("Now", &lost, offline, |_| ()),
        ("default", &list, listed, |_| ()),
        ("default", &selected, listed, select_instance),
        ("default", &instance, listed, open_instance),
        ("History", &history, history_update, |_| ()),
    ];
    for (page, controls, update, prepare) in pages {
        // Every page is there with a list.
        rig.receive(listed);
        rig.exposed();
        let row = rig.control(page, focus).0;
        rig.click(row.center());
        rig.receive(update);
        // Move off the row, so nothing is hovered.
        rig.point(gpui_kit::point(px(1.), px(1.)));
        prepare(rig);
        let start = rig.focused();
        let mut seen = BTreeSet::new();
        loop {
            rig.key("tab");
            let open = rig.exposed().1;
            let name = rig.focused();
            assert_eq!(open, [page]);
            assert!(seen.insert(name.clone()), "{appearance} {page}: {name}");
            let (area, ring) = rig.control(&name, focus);
            if let Some(frame) = rig.frame() {
                match frame.measure(area, ring, focus) {
                    Ok(ratio) => println!("{appearance} · {page} · {name}: {ratio:.2}"),
                    Err(wrong) => panic!("{appearance} · {page} · {name}: {wrong}"),
                }
            }
            if name == start {
                break;
            }
        }
        assert_eq!(seen, controls.iter().map(|c| c.to_string()).collect());
    }
}

/// The same for the pages after setup, which take the whole window.
fn connect_and_ready_show_whole_rings(rig: &mut Rig, tokens: &Tokens, appearance: &str) {
    let (focus, _) = tokens.color("focus", appearance);
    let scenes: [(&str, &[&str]); 3] = [
        ("ConnectNotConnected", &["Connect to workloads", "Not Now"]),
        ("ConnectConnected", &["Continue"]),
        (
            "ReadyEarlierToken",
            &[
                "Claude Code",
                "Allow changes",
                "Try Again",
                "Remove Access",
                "Copy the command for Claude Code",
                "Done",
            ],
        ),
    ];
    for (scene, controls) in scenes {
        let index = (0..).map_while(agents::scene).position(|s| s.0 == scene);
        rig.both(|views, w, cx| {
            views.workspace.update(cx, |view, cx| {
                agents::show(index.unwrap(), view, w, cx);
            });
        });
        let mut seen = BTreeSet::new();
        // The page itself has the focus first, so go around until a name repeats.
        loop {
            rig.key("tab");
            let name = rig.focused();
            let short = name
                .split_once(". ")
                .map_or(name.as_str(), |(first, _)| first);
            if !seen.insert(short.to_owned()) {
                break;
            }
            let at = format!("{appearance} · {scene} · {short}");
            if let Some(frame) = rig.frame() {
                let (area, ring) = rig.control(short, focus);
                match frame.measure(area, ring, focus) {
                    Ok(ratio) => println!("{at}: {ratio:.2}"),
                    Err(wrong) => panic!("{at}: {wrong}"),
                }
            }
        }
        let expected = controls.iter().map(|c| c.to_string());
        assert_eq!(seen, expected.collect(), "{appearance} {scene}");
        // Back to the pages.
        let leave: &[&'static str] = match scene {
            "ConnectNotConnected" => &["not-now"],
            "ConnectConnected" => &["continue", "ready-done"],
            _ => &["ready-done"],
        };
        for button in leave.iter().copied() {
            let button = rig.bounds(button);
            rig.click(button.center());
            rig.exposed();
        }
    }
}

/// Tab reaches the choice in the header of Omacus, and each option shows a
/// whole ring.
fn the_choice_of_omacus_shows_whole_rings(rig: &mut Rig, tokens: &Tokens, appearance: &str) {
    let (focus, _) = tokens.color("focus", appearance);
    let mut seen = BTreeSet::new();
    loop {
        rig.key("tab");
        let name = rig.focused();
        if !seen.insert(name.clone()) {
            break;
        }
        let (area, ring) = rig.control(&name, focus);
        if let Some(frame) = rig.frame() {
            match frame.measure(area, ring, focus) {
                Ok(ratio) => println!("{appearance} · Omacus · {name}: {ratio:.2}"),
                Err(wrong) => panic!("{appearance} · Omacus · {name}: {wrong}"),
            }
        }
    }
    let expected = OPTIONS.iter().chain(&["Now"]).map(|c| c.to_string());
    assert_eq!(seen, expected.collect(), "{appearance}");
}

fn shown_on(page: &str) -> Sample {
    match page {
        "History" => history_update,
        _ => listed,
    }
}

/// Only the open page has the fill, the weight and the open state. A click
/// opens a page without a ring, and the next key shows it.
fn opening_a_page_moves_its_mark(rig: &mut Rig, tokens: &Tokens, appearance: &str) {
    let color = |name: &str| tokens.color(name, appearance).0;
    let [panel, focus, text] = ["panel", "focus", "ink"].map(color);
    let full = tokens.page(1., appearance);
    let half = tokens.page(0.5, appearance);
    rig.receive(listed);
    rig.exposed();
    let rows = ROWS.map(|row| rig.bounds(row));
    let away = gpui_kit::point(px(1.), px(1.));
    // Coverage of each label when its page is open and when it is not.
    let mut weight = [[0.; 2]; PAGES.len()];
    for (index, page) in PAGES.into_iter().enumerate() {
        let at = format!("{appearance} · {page}");
        rig.click(rows[index].center());
        rig.receive(shown_on(page));
        let (_, open) = rig.exposed();
        assert_eq!(open, [page], "{at}");

        // The page keeps its fill under the pointer. Another gets half.
        for pointed in [Some(index), Some((index + 1) % PAGES.len()), None] {
            rig.point(pointed.map_or(away, |i| rows[i].center()));
            let Some(frame) = rig.frame() else { continue };
            for (i, row) in rows.into_iter().enumerate() {
                let fill = match pointed {
                    _ if i == index => full,
                    Some(p) if p == i => half,
                    _ => panel,
                };
                for seen in frame.within(blank(row)) {
                    assert!(same(seen, fill), "{at}: {} is {seen:06x}", PAGES[i]);
                }
                // The bar was here. No row has one, or a ring after a click.
                let shown = |c: u32| frame.within(row).filter(|&p| p == c).count();
                assert_eq!(shown(focus), 0, "{at}: ring on {}", PAGES[i]);
                assert_eq!(shown(color("selected")), 0, "{at}: {}", PAGES[i]);
                let edge = Bounds {
                    size: size(px(4.), row.size.height - px(16.)),
                    origin: row.origin + gpui_kit::point(px(0.), px(8.)),
                };
                assert!(frame.within(edge).all(|c| same(c, fill)), "{at}: bar");
                if pointed.is_none() {
                    let covered = ink(&frame, row, fill, text);
                    let slot = &mut weight[i][usize::from(i == index)];
                    assert!(*slot == 0. || (*slot - covered).abs() < 1., "{at}");
                    *slot = covered;
                }
            }
        }
    }
    if rig.renderer.is_some() {
        for (page, [normal, open]) in PAGES.into_iter().zip(weight) {
            assert!(
                open > normal * 1.08,
                "{appearance} {page}: {open:.0} px of ink open, {normal:.0} px otherwise"
            );
            println!("{appearance} · {page}: {normal:.0} px of ink, {open:.0} px when open");
        }
    }

    // The arrows move the ring, and the page stays.
    rig.click(rows[0].center());
    rig.key("down");
    assert_eq!(
        rig.exposed(),
        (Some(PAGES[1].into()), vec![PAGES[0].into()])
    );
    if let Some(frame) = rig.frame() {
        let found = frame.measure(rows[1], own([8.; 4]), focus);
        assert!(found.is_ok(), "{appearance}: {found:?}");
        assert!(frame.within(blank(rows[0])).all(|c| same(c, full)));
        assert!(frame.within(rows[0]).all(|c| c != focus));
    }
    rig.key("up");
}

fn main() {
    // `initialize` registers the bundled fonts, as the launcher does.
    let text = gpui_kit::platform::current_platform(true).text_system();
    let tokens = Tokens::read();
    let mut rig = Rig::open(text.clone(), 1280., 820., build);
    let mut omacus = Rig::open(text, 960., 640., build_omacus);
    for (choice, appearance) in [(Choice::Light, "light"), (Choice::Dark, "dark")] {
        rig.choose(choice);
        opening_a_page_moves_its_mark(&mut rig, &tokens, appearance);
        every_control_shows_a_whole_ring(&mut rig, &tokens, appearance);
        connect_and_ready_show_whole_rings(&mut rig, &tokens, appearance);
        omacus.choose(choice);
        the_choice_of_omacus_shows_whole_rings(&mut omacus, &tokens, appearance);
    }
    println!("open_page_and_focus_rings ... ok");
}
