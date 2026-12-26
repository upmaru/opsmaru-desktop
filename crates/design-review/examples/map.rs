//! Opt-in, offline pictures of the map through GPUI's platform renderer. No
//! screen capture. `cargo run -p design-review --example map -- <folder> [width]`
#[path = "../src/map.rs"]
#[allow(dead_code)] // The review names the scenes.
mod map;
#[path = "../src/sample.rs"]
#[allow(dead_code)] // The workspace needs the rest.
mod sample;

use gpui_kit::{
    AnyWindowHandle, Context, Entity, Focusable, HeadlessAppContext, IntoElement, KeyUpEvent,
    Keystroke, PlatformInput, Render, Window, div, prelude::*, px, rgb, size,
};
use map::{Review, SCENES, Scene};
use std::{path::PathBuf, sync::Arc};
use workspace_ui::{Choice, Desktop, WindowLayout, theme};

/// Marks every picture.
struct Preview(Entity<Desktop<Review>>);

impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = div().absolute().left(px(20.)).top(px(18.));
        div().size_full().relative().child(self.0.clone()).child(
            label
                .text_size(px(12.))
                .text_color(rgb(theme::palette(cx).text))
                .child("SAMPLE DATA"),
        )
    }
}

struct Stage {
    app: HeadlessAppContext,
    window: AnyWindowHandle,
    review: Entity<Review>,
    desktop: Entity<Desktop<Review>>,
}

impl Stage {
    fn open(width: f32, height: f32) -> Self {
        let mut app = HeadlessAppContext::with_platform(
            gpui_kit::platform::current_platform(true).text_system(),
            Arc::new(workspace_ui::assets::Source),
            gpui_kit::platform::current_headless_renderer,
        );
        app.update(workspace_ui::initialize);
        let mut views = None;
        let window = app
            .open_window(size(px(width), px(height)), |window, cx| {
                let review = cx.new(|cx| Review::new(px(theme::HEADER), window, cx));
                let layout = WindowLayout::Sidebar;
                let desktop = cx.new(|cx| Desktop::new(review.clone(), layout, window, cx));
                views = Some((review, desktop.clone()));
                let preview = cx.new(|_| Preview(desktop));
                cx.new(|cx| gpui_kit::base::Root::new(preview, window, cx))
            })
            .expect("Headless window")
            .into();
        let (review, desktop) = views.unwrap();
        let mut stage = Self {
            app,
            window,
            review,
            desktop,
        };
        let map = stage.review.clone();
        stage
            .app
            .update_window(window, |_, w, cx| {
                let focus = map.read(cx).map.focus_handle(cx);
                w.focus(&focus, cx);
            })
            .unwrap();
        stage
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

    /// Twice, because an open card is measured first.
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
    let sizes = [(1060., 820.), (960., 640.), (800., 540.)];
    for (width, height) in sizes {
        if only.is_some_and(|only| only != width) {
            continue;
        }
        let mut stage = Stage::open(width, height);
        for (name, scene) in SCENES {
            stage.save(&out, &format!("Map-{name}-{width}"));
            if scene == Scene::Live {
                // To a project, its first instance and the one below.
                stage.press("right right down enter");
                stage.save(&out, &format!("Map-Selected-{width}"));
                stage.press("escape right");
                stage.save(&out, &format!("Map-Moved-{width}"));
                stage.press("home enter");
                stage.save(&out, &format!("Map-Host-{width}"));
                stage.press("escape 0");
            }
            let review = stage.review.clone();
            stage
                .app
                .update(|cx| review.update(cx, |review, cx| review.next(cx)));
        }
    }
}
