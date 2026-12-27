//! Opt-in, offline pictures of the page Map, and of Find over the page Now, in
//! the window of Macus through GPUI's platform renderer. No screen capture.
//! `cargo run -p design-review --example map -- <folder> [width]`
#[path = "../src/agents.rs"]
#[allow(dead_code)] // The review names the scenes.
mod agents;
#[path = "../src/map.rs"]
#[allow(dead_code)] // These too.
mod map;
#[path = "../src/sample.rs"]
#[allow(dead_code)] // The workspace needs the rest.
mod sample;

use gpui_kit::{
    AnyWindowHandle, Context, Entity, HeadlessAppContext, IntoElement, KeyBinding, KeyUpEvent,
    Keystroke, PlatformInput, Render, Window, div, prelude::*, px, rgb, size,
};
use map::{SCENES, Scene};
use observation::Update;
use sample::Scenario;
use std::{path::PathBuf, sync::Arc};
use workspace_ui::{
    Choice, Desktop, WindowLayout, Workspace,
    settings::{OpenSettings, ShowHistory, ShowHome, ShowMap},
    theme,
    titlebar::Find,
};

/// Marks every picture.
struct Preview(Entity<Desktop<Workspace>>);

impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Beside the place of the window buttons, which are not drawn here.
        let label = div().absolute().left(px(96.)).top(px(18.));
        div().size_full().relative().child(self.0.clone()).child(
            label
                .text_size(px(12.))
                .text_color(rgb(theme::palette(cx).text))
                .child("SAMPLE DATA"),
        )
    }
}

/// What the app would get in this scene of the map.
fn update(scene: Scene) -> Update {
    let facts = map::facts(scene);
    Update {
        observation: facts.observation,
        instances: facts.instances,
        ..sample::sample(Scenario::Healthy)
    }
}

struct Stage {
    app: HeadlessAppContext,
    window: AnyWindowHandle,
    desktop: Entity<Desktop<Workspace>>,
    workspace: Entity<Workspace>,
}

impl Stage {
    /// The app on Map, with the focus on the map.
    fn open(width: f32, height: f32, first: Update) -> Self {
        let mut stage = Self::on_now(width, height, first);
        // Past Find in the bar.
        stage.press("down enter tab tab");
        stage
    }

    /// The app after launch.
    fn on_now(width: f32, height: f32, first: Update) -> Self {
        let mut app = HeadlessAppContext::with_platform(
            gpui_kit::platform::current_platform(true).text_system(),
            Arc::new(workspace_ui::assets::Source),
            gpui_kit::platform::current_headless_renderer,
        );
        app.update(|cx| {
            workspace_ui::initialize(cx);
            // As the app does, so that Find shows them.
            cx.bind_keys([
                KeyBinding::new("cmd-k", Find, None),
                KeyBinding::new("cmd-1", ShowHome, None),
                KeyBinding::new("cmd-2", ShowMap, None),
                KeyBinding::new("cmd-3", ShowHistory, None),
                KeyBinding::new("cmd-,", OpenSettings, None),
            ]);
        });
        let (mut desktop, mut workspace) = (None, None);
        let window = app
            .open_window(size(px(width), px(height)), |window, cx| {
                let view = cx.new(|cx| {
                    // The access of agents is read once Macus is ready.
                    let healthy = sample::sample(Scenario::Healthy);
                    let mut view = Workspace::new(healthy.observation.clone(), window, cx);
                    view.bind(window, cx, |_, _| {});
                    view.offer_instances(|| {}, |_| {}, cx);
                    view.offer_settings(|_| {}, cx);
                    view.offer_agents(agents::host(agents::Scene::Both), window, cx);
                    view.use_clock(sample::clock);
                    view.receive(healthy, cx);
                    view
                });
                workspace = Some(view.clone());
                let layout = WindowLayout::Sidebar;
                let inner = cx.new(|cx| Desktop::new(view, layout, window, cx));
                desktop = Some(inner.clone());
                let preview = cx.new(|_| Preview(inner));
                cx.new(|cx| gpui_kit::base::Root::new(preview, window, cx))
            })
            .expect("Headless window")
            .into();
        let mut stage = Self {
            app,
            window,
            desktop: desktop.unwrap(),
            workspace: workspace.unwrap(),
        };
        stage.draw();
        stage.receive(first);
        stage
    }

    fn receive(&mut self, update: Update) {
        let workspace = self.workspace.clone();
        self.app
            .update(|cx| workspace.update(cx, |view, cx| view.receive(update, cx)));
        self.draw();
    }

    fn press(&mut self, keys: &'static str) {
        for key in keys.split_whitespace() {
            self.draw();
            let keystroke = Keystroke::parse(key).expect("Known key");
            self.app
                .update_window(self.window, |_, w, cx| {
                    w.dispatch_keystroke(keystroke.clone(), cx);
                    w.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
                })
                .unwrap();
        }
    }

    /// More than once, because an open card is measured first.
    fn draw(&mut self) {
        for _ in 0..3 {
            self.app.run_until_parked();
            self.app
                .update_window(self.window, |_, w, cx| {
                    w.refresh();
                    w.draw(cx).clear(cx);
                })
                .unwrap();
        }
    }

    fn save(&mut self, out: &std::path::Path, name: &str) {
        for (label, choice) in [("light", Choice::Light), ("dark", Choice::Dark)] {
            let desktop = self.desktop.clone();
            self.app
                .update_window(self.window, |_, w, cx| {
                    desktop.update(cx, |d, cx| d.choose(choice, w, cx))
                })
                .unwrap();
            self.draw();
            self.app
                .capture_screenshot(self.window)
                .expect("GPUI renderer")
                .save(out.join(format!("{name}-{label}.png")))
                .expect("Write synthetic frame");
        }
    }
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("An output folder"));
    std::fs::create_dir_all(&out).expect("Output folder");
    // One width alone is quicker, and several can run side by side.
    let only = std::env::args()
        .nth(2)
        .map(|w| w.parse::<f32>().expect("A width"));
    let sizes = [(1280., 820.), (960., 640.), (800., 540.)];
    for (width, height) in sizes {
        if only.is_some_and(|only| only != width) {
            continue;
        }
        // Agents inside an instance are not on the map of the app.
        let scenes = SCENES.iter().filter(|(_, scene)| *scene != Scene::Inside);
        for (name, scene) in scenes {
            let mut stage = Stage::open(width, height, update(*scene));
            stage.save(&out, &format!("Map-{name}-{width}"));
            if *scene != Scene::Live {
                continue;
            }
            // To a project, its first instance and the one below.
            stage.press("right right down enter");
            stage.save(&out, &format!("Map-Selected-{width}"));
            stage.press("escape right");
            stage.save(&out, &format!("Map-Moved-{width}"));
            stage.press("home enter");
            stage.save(&out, &format!("Map-Agent-{width}"));
        }
        for (name, scenario) in [
            ("Starting", Scenario::Starting),
            ("Waiting", Scenario::Pending),
            ("SixtyProjects", Scenario::Many),
        ] {
            let mut stage = Stage::open(width, height, sample::sample(scenario));
            stage.save(&out, &format!("Map-{name}-{width}"));
        }
        for (name, scenario, text) in [
            ("Open", Scenario::Healthy, ""),
            ("Results", Scenario::Healthy, "w e b"),
            ("Command", Scenario::Healthy, "a g e n t"),
            ("Nothing", Scenario::Healthy, "z e b r a"),
            ("Many", Scenario::Many, "s a m p l e"),
            ("LastKnown", Scenario::Closed, "w e b"),
            ("NoAccess", Scenario::Unenrolled, ""),
        ] {
            let mut stage = Stage::on_now(width, height, sample::sample(scenario));
            stage.press("cmd-k");
            stage.press(text);
            stage.save(&out, &format!("Find-{name}-{width}"));
            if name == "Results" {
                // The chosen instance goes away before Return.
                stage.receive(sample::sample(Scenario::Empty));
                stage.save(&out, &format!("Find-Gone-{width}"));
            }
        }
    }
}
