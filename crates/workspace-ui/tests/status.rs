//! Replays the design review's ten connection scenarios, then the first
//! connection, in both appearances. Checks the words, the icon and the color of
//! each state of Macus, and that each change is announced once.
//!
//! Colors come from `tokens.json` rather than the palette. The pixels of the
//! icon need GPUI's headless renderer, so a machine without a GPU says that it skips them. macOS creates
//! the text system only on the main thread, so this test has its own `main`.
#[allow(dead_code)] // The history samples are for the review and its example.
#[path = "../../design-review/src/sample.rs"]
mod sample;

use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Entity, HeadlessAppContext, MouseButton, MouseDownEvent,
    MouseUpEvent, Pixels, PlatformInput, PlatformTextSystem, TestAppContext, TestDispatcher,
    VisualTestContext, Window, base::Root, component::set_icon_resolver, px, size,
};
use observation::{Observation, Product, Update};
use std::{cell::RefCell, collections::BTreeSet, rc::Rc, sync::Arc};
use workspace_ui::{Choice, Desktop, WindowLayout, Workspace};

const OK: Tone = Tone("ok");
const LIVE: Tone = Tone("live");
const WARN: Tone = Tone("warn");
const DANGER: Tone = Tone("danger");
const NEUTRAL: Tone = Tone("muted");

const DONE: &str = "icons/check.svg";
const PROGRESS: &str = "icons/loader.svg";
const STALE: &str = "icons/clock-alert.svg";
const FAILED: &str = "icons/circle-x.svg";
const NONE: &str = "icons/circle-dashed.svg";
/// Every icon that stands for a state.
const STATUS_ICONS: [&str; 5] = [DONE, PROGRESS, STALE, FAILED, NONE];

/// The token of the icon beside the state.
#[derive(Clone, Copy)]
struct Tone(&'static str);

struct State {
    scenario: &'static str,
    /// Below This Mac.
    word: &'static str,
    /// Of Now.
    heading: &'static str,
    /// How the announcement goes on after the heading.
    announcement: &'static str,
    tone: Tone,
    icon: &'static str,
}

const fn state(
    scenario: &'static str,
    word: &'static str,
    heading: &'static str,
    announcement: &'static str,
    tone: Tone,
    icon: &'static str,
) -> State {
    State {
        scenario,
        word,
        heading,
        announcement,
        tone,
        icon,
    }
}

/// The review's connection scenarios in order, then the state none of them
/// shows.
const STATES: [State; 12] = [
    state("Healthy", "Ready", "Macus is ready", "", OK, DONE),
    state(
        "Starting",
        "Starting",
        "Macus is starting",
        "Receiving authenticated observations from the selected installation.",
        LIVE,
        PROGRESS,
    ),
    state(
        "Interrupted",
        "Not answering",
        "Macus isn’t answering",
        "This is what it looked like",
        WARN,
        STALE,
    ),
    state("Recovered", "Ready", "Macus is ready", "", OK, DONE),
    state(
        "Missing",
        "Not set up",
        "Macus isn’t set up here",
        "No service is configured for this installation. Complete setup in the host product.",
        NEUTRAL,
        NONE,
    ),
    state(
        "Offline",
        "Not answering",
        "Macus isn’t answering",
        "The local service is unreachable. Check its status on this machine.",
        DANGER,
        FAILED,
    ),
    state(
        "Unavailable",
        "Not available",
        "This build can’t look for Macus",
        "This build has no live adapter. The local installation has not been checked.",
        NEUTRAL,
        NONE,
    ),
    state(
        "Incompatible",
        "Wrong version",
        "This app can’t read this version of Macus",
        "This client cannot read the service version. Check the installed versions.",
        DANGER,
        FAILED,
    ),
    state(
        "Outdated",
        "Update needed",
        "Macus needs an update",
        "The service is running, but its version does not offer live status.",
        DANGER,
        FAILED,
    ),
    state(
        "Denied",
        "No access",
        "Macus refused access",
        "The service refused access. Check your permissions for this installation.",
        DANGER,
        FAILED,
    ),
    state(
        "Upgrading",
        "Ready",
        "Macus is ready",
        "Incus is closed to clients, for example during an upgrade. Not everything works right now. Upgrade · verifying · Instance access closed · Resources unavailable.",
        OK,
        DONE,
    ),
    state(
        "Connecting",
        "Connecting",
        "Looking for Macus",
        "Waiting for a verified response from the selected installation.",
        LIVE,
        PROGRESS,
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
        restricted: false,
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

type Views = (Entity<Workspace>, Entity<Desktop<Workspace>>, Entity<Root>);

fn build(window: &mut Window, cx: &mut gpui_kit::App) -> Views {
    let workspace = cx.new(|cx| {
        let mut view = Workspace::new(update(&STATES[0]).observation, window, cx);
        view.bind(window, cx, |_, _| {});
        view.offer_instances(|| {}, |_| {}, cx);
        view
    });
    let desktop = cx.new(|cx| Desktop::new(workspace.clone(), WindowLayout::Sidebar, window, cx));
    let root = cx.new(|cx| Root::new(desktop.clone(), window, cx));
    (workspace, desktop, root)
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
                built.2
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
            Shell(built.2)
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

    /// The words and the icons.
    fn screen(&self, screen: &mut Screen) {
        let at = self.at();
        let (labels, icons) = screen.draw();
        let state = self.state;
        let device_icon = "icons/laptop.svg";
        let device = match cfg!(target_os = "macos") {
            true => "This Mac",
            false => "This device",
        };
        let device = format!("{device}, {}", state.word);
        assert!(labels.contains(&device), "{at}: {labels:?}");
        let now = self.page == "Now";
        assert_eq!(labels.contains(state.heading), now, "{at}: {labels:?}");
        let count = |path: &str| icons.iter().filter(|p| *p == path).count();
        assert_eq!(count(device_icon), 1, "{at}: {icons:?}");
        // The rows of Now have the same icons.
        if !now {
            for path in STATUS_ICONS {
                let expected = usize::from(path == state.icon);
                assert_eq!(count(path), expected, "{at}: {path} in {icons:?}");
            }
        }
        assert!(count(state.icon) > 0, "{at}: {icons:?}");
    }

    /// The rendered pixels of the icon beside the state.
    fn pixels(&self, screen: &mut Screen, frame: &Frame) {
        let at = self.at();
        let icon = screen.bounds("this-mac-icon");
        let own = self.token(self.state.tone.0);
        // The icons are 12 px, and some are mostly gaps.
        let solid = frame.count(icon, own);
        assert!(solid >= 8, "{at}: {solid} px of {own:06x}");
        for other in ["ok", "live", "warn", "danger", "ask"] {
            let color = self.token(other);
            if color != own {
                assert_eq!(frame.count(icon, color), 0, "{at}: {other}");
            }
        }
        // Nothing here waits for a person. The ring has every color of the
        // brand, so what is in the picture does not count.
        let window = Bounds::new(Default::default(), size(px(WIDTH), px(HEIGHT)));
        let picture = (self.page == "Now").then(|| screen.bounds("picture").intersect(&window));
        for reserved in ["ask", "ask-tint"] {
            let color = self.token(reserved);
            let all = frame.pixels.iter().filter(|&&c| c == color).count();
            let drawn = picture.map_or(0, |picture| frame.count(picture, color));
            assert_eq!(all, drawn, "{at}: {reserved} in use");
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
    for page in ["Now", "History"] {
        let mut screen = Screen::open(text.clone());
        if page == "History" {
            screen.draw();
            let row = screen.bounds("go-history").center();
            screen.w.simulate_click(row, Default::default());
            screen.draw();
            screen.announced.clear();
            if let Some(r) = &mut renderer {
                r.window(|_, w, cx| {
                    for (down, position) in [(true, row), (false, row)] {
                        let button = MouseButton::Left;
                        let click_count = 1;
                        let event = match down {
                            true => PlatformInput::MouseDown(MouseDownEvent {
                                button,
                                position,
                                click_count,
                                ..Default::default()
                            }),
                            false => PlatformInput::MouseUp(MouseUpEvent {
                                button,
                                position,
                                click_count,
                                ..Default::default()
                            }),
                        };
                        w.dispatch_event(event, cx);
                    }
                });
            }
        }
        // The review opens on Healthy, steps through the rest and returns.
        for (step, state) in STATES.iter().chain([&STATES[0]]).enumerate() {
            screen.receive(state);
            if let Some(r) = &mut renderer {
                r.window(|(view, ..), _, cx| view.update(cx, |v, cx| v.receive(update(state), cx)));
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
                    r.window(|(_, desktop, _), w, cx| {
                        desktop.update(cx, |d, cx| d.choose(choice, w, cx))
                    });
                    let frame = r.frame();
                    check.pixels(&mut screen, &frame);
                    frames += 1;
                }
            }
            // A poll that reports the same state says nothing new.
            let said = screen.announced.len();
            screen.receive(state);
            screen.draw();
            assert_eq!(screen.announced.len(), said, "{} · {page}", state.scenario);
            if page == "Now" {
                assert_eq!(said, step + 1, "{:?}", screen.announced);
                let words = match state.announcement {
                    "" => state.heading.to_owned(),
                    more => format!("{}. {more}", state.heading),
                };
                let said = &screen.announced[step];
                // The time of a loss follows, which depends on the time zone.
                let same =
                    said == &words || state.word == "Not answering" && said.starts_with(&words);
                assert!(same, "{said:?} is not {words:?}");
            }
        }
    }
    match renderer {
        Some(_) => println!("{frames} rendered frames checked"),
        None => println!("no headless renderer: the pixels of the icon were not checked"),
    }
    println!("each_state_shows_its_text_icon_and_color_once ... ok");
}
