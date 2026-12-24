//! Replays the design review's ten connection scenarios, then the first
//! connection, in both appearances. Checks the text, icon and colors of each
//! state, that the wording is the one the workspace had before the Upmaru
//! colors, and that each change is announced once.
//!
//! Colors come from `tokens.json` rather than the palette. Painted quads are
//! checked on every platform. Text and icon pixels need GPUI's headless
//! renderer, so a machine without a GPU says that it skips them. macOS creates
//! the text system only on the main thread, so this test has its own `main`.
#[allow(dead_code)] // The history samples are for the review and its example.
#[path = "../../design-review/src/sample.rs"]
mod sample;

use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Entity, HeadlessAppContext, Hsla, Keystroke, Pixels,
    PlatformTextSystem, Rgba, TestAppContext, TestDispatcher, VisualTestContext, Window,
    component::set_icon_resolver, px, size,
};
use observation::{Observation, Product, Update};
use std::{cell::RefCell, collections::BTreeSet, rc::Rc, sync::Arc};
use workspace_ui::{Choice, Desktop, WindowLayout, Workspace};

const OK: Tone = Tone("ok", "ok-tint", "ok-tint");
const LIVE: Tone = Tone("live", "live-tint", "live-tint");
const WARN: Tone = Tone("warn", "warn-tint", "warn-tint");
const DANGER: Tone = Tone("danger", "danger-tint", "danger-tint");
const NEUTRAL: Tone = Tone("muted", "panel", "line");

const SUCCESS: &str = "icons/circle-check.svg";
const INFO: &str = "icons/info.svg";
const STALE: &str = "icons/clock-alert.svg";
const FAILED: &str = "icons/circle-x.svg";
/// Every icon that could stand for a connection state.
const STATUS_ICONS: [&str; 5] = [SUCCESS, INFO, STALE, FAILED, "icons/triangle-alert.svg"];

const READY: &str = "Connected. Service health: Ready. Freshness: Current. Receiving authenticated observations from the selected installation.";

/// The tokens of a badge's text and icon, fill and border.
#[derive(Clone, Copy)]
struct Tone(&'static str, &'static str, &'static str);

struct State {
    scenario: &'static str,
    label: &'static str,
    freshness: &'static str,
    /// The whole announcement, as it read at `e0e7434`.
    announcement: &'static str,
    tone: Tone,
    icon: &'static str,
}

const fn state(
    scenario: &'static str,
    label: &'static str,
    freshness: &'static str,
    announcement: &'static str,
    tone: Tone,
    icon: &'static str,
) -> State {
    State {
        scenario,
        label,
        freshness,
        announcement,
        tone,
        icon,
    }
}

/// The review's connection scenarios in order, then the state none of them
/// shows.
const STATES: [State; 12] = [
    state("Healthy", "Connected", "Current", READY, OK, SUCCESS),
    state(
        "Starting",
        "Connected",
        "Current",
        "Connected. Service health: Starting. Freshness: Current. Receiving authenticated observations from the selected installation.",
        OK,
        SUCCESS,
    ),
    state(
        "Interrupted",
        "Connection lost",
        "Stale",
        "Connection lost. Last known health: Ready. Freshness: Stale. The service disconnected. Last known health is stale until a new verified response arrives.",
        WARN,
        STALE,
    ),
    state("Recovered", "Connected", "Current", READY, OK, SUCCESS),
    state(
        "Missing",
        "Setup required",
        "Unavailable",
        "Setup required. Service health: Unknown. Freshness: Unavailable. No service is configured for this installation. Complete setup in the host product.",
        NEUTRAL,
        INFO,
    ),
    state(
        "Offline",
        "Offline",
        "Unavailable",
        "Offline. Service health: Unknown. Freshness: Unavailable. The local service is unreachable. Check its status on this machine.",
        DANGER,
        FAILED,
    ),
    state(
        "Unavailable",
        "Adapter unavailable",
        "Unavailable",
        "Adapter unavailable. Service health: Unknown. Freshness: Unavailable. This build has no live adapter. The local installation has not been checked.",
        NEUTRAL,
        INFO,
    ),
    state(
        "Incompatible",
        "Incompatible version",
        "Unavailable",
        "Incompatible version. Service health: Unknown. Freshness: Unavailable. This client cannot read the service version. Check the installed versions.",
        DANGER,
        FAILED,
    ),
    state(
        "Outdated",
        "Update required",
        "Unavailable",
        "Update required. Service health: Unknown. Freshness: Unavailable. The service is running, but its version does not offer live status.",
        DANGER,
        FAILED,
    ),
    state(
        "Denied",
        "Access denied",
        "Unavailable",
        "Access denied. Service health: Unknown. Freshness: Unavailable. The service refused access. Check your permissions for this installation.",
        DANGER,
        FAILED,
    ),
    state(
        "Upgrading",
        "Connected",
        "Current",
        "Connected. Service health: Ready. Freshness: Current. Receiving authenticated observations from the selected installation. Upgrade · verifying · Instance access closed · Resources unavailable",
        OK,
        SUCCESS,
    ),
    state(
        "Connecting",
        "Connecting",
        "Unavailable",
        "Connecting. Service health: Unknown. Freshness: Unavailable. Waiting for a verified response from the selected installation.",
        LIVE,
        INFO,
    ),
];

const APPEARANCES: [(Choice, &str); 2] = [(Choice::Light, "light"), (Choice::Dark, "dark")];
const WIDTH: f32 = 960.;
const HEIGHT: f32 = 640.;
const SCALE: f32 = 2.;

/// The product data of a state, from the review's own samples.
fn update(state: &State) -> Update {
    if let Some((_, scenario)) = sample::SCENARIOS.iter().find(|s| s.0 == state.scenario) {
        return sample::sample(*scenario);
    }
    assert_eq!(state.scenario, "Connecting");
    let mut observation = Observation::new(Product::Macus, "Sample installation");
    observation.begin();
    Update {
        observation,
        detail: String::new(),
        access: None,
        instances: None,
        opened: None,
    }
}

struct Tokens(serde_json::Value);

impl Tokens {
    fn read() -> Self {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/tokens.json");
        Self(serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap())
    }

    fn color(&self, name: &str, appearance: &str) -> u32 {
        let tokens = self.0["color"]["tokens"].as_array().unwrap();
        let token = tokens.iter().find(|t| t["name"] == name).expect(name);
        let hex = token["value"][appearance].as_str().unwrap();
        u32::from_str_radix(&hex[1..], 16).unwrap()
    }
}

fn hex(color: Hsla) -> u32 {
    let c = Rgba::from(color);
    let channel = |v: f32| (v * 255.).round() as u32;
    (channel(c.r) << 16) | (channel(c.g) << 8) | channel(c.b)
}

type Views = (Entity<Workspace>, Entity<Desktop<Workspace>>);

fn build(window: &mut Window, cx: &mut gpui_kit::App) -> Views {
    let workspace = cx.new(|cx| {
        let mut view = Workspace::new(update(&STATES[0]).observation, window, cx);
        view.bind(window, cx, |_, _| {});
        view.offer_instances(|| {}, |_| {}, cx);
        view
    });
    let desktop = cx.new(|cx| Desktop::new(workspace.clone(), WindowLayout::Sidebar, window, cx));
    (workspace, desktop)
}

/// A rendered frame at `SCALE`.
struct Frame {
    width: usize,
    pixels: Vec<u32>,
}

impl Frame {
    fn within(&self, area: Bounds<Pixels>) -> impl Iterator<Item = u32> + '_ {
        let device = |v: Pixels| (v / px(1.) * SCALE).round() as usize;
        let columns = device(area.left())..device(area.right());
        (device(area.top())..device(area.bottom())).flat_map(move |y| {
            columns
                .clone()
                .map(move |x| self.pixels[y * self.width + x])
        })
    }

    fn count(&self, area: Bounds<Pixels>, color: u32) -> usize {
        self.within(area).filter(|&c| c == color).count()
    }
}

/// The same window drawn by GPUI's headless renderer.
struct Renderer {
    app: HeadlessAppContext,
    window: AnyWindowHandle,
    views: Views,
}

impl Renderer {
    fn open(text: Arc<dyn PlatformTextSystem>) -> Option<Self> {
        match gpui_kit::platform::current_headless_renderer() {
            Ok(Some(_)) => {}
            Ok(None) => return None,
            Err(error) => {
                println!("headless renderer: {error:#}");
                return None;
            }
        }
        let mut app = HeadlessAppContext::with_platform(
            text,
            Arc::new(workspace_ui::assets::Source),
            gpui_kit::platform::current_headless_renderer,
        );
        app.update(workspace_ui::initialize);
        let mut views = None;
        let window = app
            .open_window(size(px(WIDTH), px(HEIGHT)), |window, cx| {
                let built = build(window, cx);
                views = Some(built.clone());
                built.1
            })
            .expect("headless window")
            .into();
        app.simulate_window_scale_factor_change(window, SCALE);
        Some(Self {
            app,
            window,
            views: views.unwrap(),
        })
    }

    fn window(&mut self, f: impl FnOnce(&Views, &mut Window, &mut gpui_kit::App)) {
        let views = self.views.clone();
        self.app
            .update_window(self.window, |_, w, cx| f(&views, w, cx))
            .unwrap();
        self.app.run_until_parked();
    }

    fn frame(&mut self) -> Frame {
        self.window(|_, w, cx| w.draw(cx).clear(cx));
        let image = self.app.capture_screenshot(self.window).expect("frame");
        assert_eq!(image.width(), (WIDTH * SCALE) as u32);
        Frame {
            width: image.width() as usize,
            pixels: image
                .pixels()
                .map(|p| u32::from_be_bytes([0, p[0], p[1], p[2]]))
                .collect(),
        }
    }
}

/// The interactive window: layout, painted quads, drawn icons and what
/// assistive technology reads.
struct Screen {
    w: &'static mut VisualTestContext,
    views: Views,
    drawn: Rc<RefCell<Vec<String>>>,
    /// The live region's node, and every distinct text it took in turn.
    live: Option<String>,
    announced: Vec<String>,
}

impl Screen {
    fn open(text: Arc<dyn PlatformTextSystem>) -> Self {
        let cx = Box::leak(Box::new(TestAppContext::build_with_text_system(
            TestDispatcher::new(0),
            None,
            text,
        )));
        cx.update(workspace_ui::initialize);
        let drawn = Rc::new(RefCell::new(vec![]));
        let record = drawn.clone();
        cx.update(|cx| {
            set_icon_resolver(cx, move |path, _| {
                record.borrow_mut().push(path.to_owned());
                None
            })
        });
        let mut views = None;
        let (_, w) = cx.add_window_view(|w, cx| {
            let built = build(w, cx);
            views = Some(built.clone());
            Root(built.1)
        });
        w.simulate_accessibility_activation();
        w.simulate_scale_factor_change(SCALE);
        w.simulate_resize(size(px(WIDTH), px(HEIGHT)));
        Self {
            w,
            views: views.unwrap(),
            drawn,
            live: None,
            announced: vec![],
        }
    }

    /// Draws one frame. Returns the labels it exposes and the icons it draws.
    fn draw(&mut self) -> (BTreeSet<String>, Vec<String>) {
        self.w.run_until_parked();
        let drawn = self.drawn.clone();
        let tree = self.w.update(|w, cx| {
            w.refresh();
            drawn.borrow_mut().clear();
            w.draw(cx).clear(cx);
            w.debug_a11y_tree_json().expect("accessibility tree")
        });
        let dump: serde_json::Value = serde_json::from_str(&tree).unwrap();
        let nodes: Vec<_> = dump["nodes"].as_object().unwrap().values().collect();
        let live: Vec<_> = nodes
            .iter()
            .filter(|n| n["aria"]["role"] == "Status" || n["aria"]["role"] == "Alert")
            .collect();
        assert_eq!(live.len(), 1, "one live region: {live:?}");
        // A new node would be announced again, even with the same text.
        let id = live[0]["accesskit_id"].to_string();
        assert_eq!(self.live.get_or_insert_with(|| id.clone()), &id);
        let text = live[0]["aria"]["label"].as_str().unwrap().to_owned();
        assert_eq!(live[0]["aria"]["value"], text.as_str());
        if self.announced.last() != Some(&text) {
            self.announced.push(text);
        }
        let labels = nodes
            .iter()
            .filter_map(|n| n["aria"]["label"].as_str().map(str::to_owned))
            .collect();
        (labels, self.drawn.borrow().clone())
    }

    fn receive(&mut self, state: &State) {
        self.views
            .0
            .update(self.w, |view, cx| view.receive(update(state), cx));
    }

    fn bounds(&mut self, selector: &'static str) -> Bounds<Pixels> {
        self.w.debug_bounds(selector).expect(selector)
    }
}

struct Root(Entity<Desktop<Workspace>>);

impl gpui_kit::Render for Root {
    fn render(
        &mut self,
        _: &mut Window,
        _: &mut gpui_kit::Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        self.0.clone()
    }
}

struct Check<'a> {
    tokens: &'a Tokens,
    state: &'a State,
    page: &'static str,
    appearance: &'static str,
}

impl Check<'_> {
    fn token(&self, name: &str) -> u32 {
        self.tokens.color(name, self.appearance)
    }

    fn at(&self) -> String {
        format!(
            "{} · {} · {}",
            self.state.scenario, self.page, self.appearance
        )
    }

    /// Text, icons and the badge's painted fill and border.
    fn screen(&self, screen: &mut Screen) {
        let at = self.at();
        let (labels, icons) = screen.draw();
        let state = self.state;
        let (device, device_icon) = if cfg!(target_os = "macos") {
            ("This Mac", "icons/laptop.svg")
        } else {
            ("This device", "icons/monitor.svg")
        };
        let mut texts = vec![
            format!("{device} · {}", state.label),
            format!("Freshness: {}", state.freshness),
        ];
        if self.page == "Overview" {
            texts.push(format!("Connection: {}", state.label));
        }
        for text in texts {
            assert!(labels.contains(&text), "{at}: no {text:?} in {labels:?}");
        }

        let count = |path: &str| icons.iter().filter(|p| *p == path).count();
        for path in STATUS_ICONS {
            // Once in the badge and once beside the device.
            let expected = if path == state.icon { 2 } else { 0 };
            assert_eq!(count(path), expected, "{at}: {path} in {icons:?}");
        }
        assert_eq!(count(device_icon), 1, "{at}: {icons:?}");
        // The page in the sidebar, and its card on Overview.
        let history = if self.page == "Overview" { 2 } else { 1 };
        assert_eq!(count("icons/rotate-ccw-clock.svg"), history, "{at}");
        assert_eq!(count("icons/boxes.svg"), 1, "{at}: {icons:?}");

        // GPUI slices one rounded quad into several, each filling or bordering.
        let badge = screen.bounds("connection-badge");
        let scaled = |v: Pixels| (v / px(1.) * SCALE).round();
        let (mut fills, mut borders) = (BTreeSet::new(), BTreeSet::new());
        for quad in screen.w.update(|w, _| w.painted_quads()) {
            let origin = quad.bounds.origin.map(|v| v.as_f32().round());
            if (origin.x, origin.y) != (scaled(badge.left()), scaled(badge.top())) {
                continue;
            }
            let fill = quad.background.as_solid().expect("solid fill");
            if fill.a > 0. {
                fills.insert(format!("{:06x}", hex(fill)));
            }
            if quad.border_widths.top.as_f32() > 0. && quad.border_color.a > 0. {
                borders.insert(format!("{:06x}", hex(quad.border_color)));
            }
        }
        for (what, painted, token) in [
            ("fill", fills, state.tone.1),
            ("border", borders, state.tone.2),
        ] {
            let expected = BTreeSet::from([format!("{:06x}", self.token(token))]);
            assert_eq!(painted, expected, "{at}: badge {what} is not {token}");
        }
    }

    /// The rendered pixels of the badge and of the icon beside the device.
    fn pixels(&self, screen: &mut Screen, frame: &Frame) {
        let at = self.at();
        let badge = screen.bounds("connection-badge");
        let icon = screen.bounds("badge-icon");
        let device = screen.bounds("device-status-icon");
        let Tone(text, fill, border) = self.state.tone;
        let [text, fill, border] = [text, fill, border].map(|t| self.token(t));
        let mut words = badge;
        words.origin.x = icon.right();
        words.size.width = badge.right() - icon.right();
        for (what, area) in [
            ("badge icon", icon),
            ("badge text", words),
            ("device status icon", device),
        ] {
            let solid = frame.count(area, text);
            assert!(solid >= 20, "{at}: {solid} px of {text:06x} in the {what}");
            for other in ["ok", "live", "warn", "danger", "ask"] {
                let color = self.token(other);
                if color != text {
                    assert_eq!(frame.count(area, color), 0, "{at}: {other} in the {what}");
                }
            }
        }
        // Freshness repeats the state's color on Overview.
        let summary = screen.bounds("summary");
        for other in ["ok", "live", "warn", "danger"] {
            let color = self.token(other);
            let shown = frame.count(summary, color) >= 20;
            assert_eq!(shown, color == text, "{at}: {other} in the readings");
        }
        // The fill lies between the badge's edge and its icon, and the border
        // runs along the top.
        let patch = |x: Pixels, y: Pixels, width: f32| Bounds {
            origin: gpui_kit::point(x, y),
            size: size(px(width), px(1.)),
        };
        for (what, area, color) in [
            (
                "fill",
                patch(badge.left() + px(4.), badge.center().y, 4.),
                fill,
            ),
            ("border", patch(badge.center().x, badge.top(), 4.), border),
        ] {
            let seen: BTreeSet<_> = frame.within(area).map(|c| format!("{c:06x}")).collect();
            let expected = BTreeSet::from([format!("{color:06x}")]);
            assert_eq!(seen, expected, "{at}: rendered badge {what}");
        }
        // Nothing here waits for a person.
        for reserved in ["ask", "ask-tint"] {
            let color = self.token(reserved);
            assert!(!frame.pixels.contains(&color), "{at}: {reserved} in use");
        }
    }
}

fn main() {
    let names: Vec<_> = STATES.iter().map(|s| s.scenario).collect();
    let review: Vec<_> = sample::SCENARIOS.iter().map(|s| s.0).collect();
    assert_eq!(names[..11], review[..11], "every connection, in order");
    // The other scenarios repeat Healthy on these pages.
    let healthy = sample::sample(sample::Scenario::Healthy);
    for (name, scenario) in &sample::SCENARIOS[11..] {
        let update = sample::sample(*scenario);
        let same = format!("{:?}", update.observation) == format!("{:?}", healthy.observation);
        assert!(same && update.detail == healthy.detail, "{name}");
    }

    // `initialize` registers the bundled fonts, as the launcher does.
    let text = gpui_kit::platform::current_platform(true).text_system();
    let tokens = Tokens::read();
    let mut renderer = Renderer::open(text.clone());
    let mut frames = 0;
    for page in ["Overview", "Connection"] {
        let mut screen = Screen::open(text.clone());
        if page == "Connection" {
            // Past Instances.
            screen.w.simulate_keystrokes("down down");
            if let Some(r) = &mut renderer {
                r.window(|_, w, cx| {
                    for _ in 0..2 {
                        w.dispatch_keystroke(Keystroke::parse("down").unwrap(), cx);
                    }
                });
            }
        }
        // The review opens on Healthy, steps through the rest and returns.
        for (step, state) in STATES.iter().chain([&STATES[0]]).enumerate() {
            screen.receive(state);
            if let Some(r) = &mut renderer {
                r.window(|(view, _), _, cx| view.update(cx, |v, cx| v.receive(update(state), cx)));
            }
            for (choice, appearance) in APPEARANCES {
                let check = Check {
                    tokens: &tokens,
                    state,
                    page,
                    appearance,
                };
                let desktop = screen.views.1.clone();
                screen.w.update(|w, cx| {
                    desktop.update(cx, |d, cx| d.choose(choice, w, cx));
                });
                check.screen(&mut screen);
                if let Some(r) = &mut renderer {
                    r.window(|(_, desktop), w, cx| {
                        desktop.update(cx, |d, cx| d.choose(choice, w, cx))
                    });
                    let frame = r.frame();
                    check.pixels(&mut screen, &frame);
                    frames += 1;
                }
            }
            // A poll that reports the same state says nothing new.
            screen.receive(state);
            screen.draw();
            assert_eq!(
                screen.announced.len(),
                step + 1,
                "{} · {page}: {:?}",
                state.scenario,
                screen.announced
            );
            assert_eq!(screen.announced[step], state.announcement);
        }
    }
    match renderer {
        Some(_) => println!("{frames} rendered frames checked"),
        None => println!("no headless renderer: text and icon pixels were not checked"),
    }
    println!("each_state_shows_its_text_icon_and_color_once ... ok");
}
