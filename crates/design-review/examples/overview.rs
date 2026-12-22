//! Opt-in, offline rendering through GPUI's platform renderer. No screen capture.
#[path = "../src/sample.rs"]
mod sample;

use gpui_kit::{
    Context, Entity, HeadlessAppContext, IntoElement, Render, Window, div, prelude::*, px, rgb,
    size,
};
use std::{path::PathBuf, sync::Arc};
use workspace_ui::{Choice, Desktop, WindowLayout, Workspace, theme};

struct Preview(Entity<Desktop<Workspace>>);

impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette(cx);
        div().size_full().relative().child(self.0.clone()).child(
            div()
                .absolute()
                .left(px(20.))
                .top(px(12.))
                .text_size(px(12.))
                .text_color(rgb(p.text))
                .child("SAMPLE DATA"),
        )
    }
}

fn connecting() -> observation::Update {
    let mut observation =
        observation::Observation::new(observation::Product::Macus, "Sample installation");
    observation.begin();
    observation::Update {
        observation,
        detail: String::new(),
        access: None,
    }
}

fn main() {
    let out = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("Pass a new directory for the synthetic PNGs"),
    );
    std::fs::create_dir(&out).expect("Output directory must be new");
    let text = gpui_kit::platform::current_platform(true).text_system();
    // No review scenario waits for its first response, so add that state.
    let states = sample::SCENARIOS
        .map(|(name, scenario)| (name, Some(scenario)))
        .into_iter()
        .chain([("Connecting", None)]);
    for (name, scenario) in states {
        for (width, height) in [(800, 540), (960, 640)] {
            let mut app = HeadlessAppContext::with_platform(
                text.clone(),
                Arc::new(workspace_ui::assets::Source),
                gpui_kit::platform::current_headless_renderer,
            );
            app.update(workspace_ui::initialize);
            let mut selected = None;
            let handle = app
                .open_window(size(px(width as f32), px(height as f32)), |window, cx| {
                    let workspace = cx.new(|cx| {
                        let update = scenario.map_or_else(connecting, sample::sample);
                        let mut view = Workspace::new(update.observation.clone(), window, cx);
                        view.receive(update, cx);
                        view.bind(window, cx, |_, _| {});
                        view
                    });
                    let desktop =
                        cx.new(|cx| Desktop::new(workspace, WindowLayout::Sidebar, window, cx));
                    selected = Some(desktop.clone());
                    let preview = cx.new(|_| Preview(desktop));
                    cx.new(|cx| gpui_kit::base::Root::new(preview, window, cx))
                })
                .expect("Headless window");
            let desktop = selected.unwrap();
            for (label, choice) in [("light", Choice::Light), ("dark", Choice::Dark)] {
                app.update_window(handle.into(), |_, w, cx| {
                    desktop.update(cx, |d, cx| d.choose(choice, w, cx))
                })
                .unwrap();
                app.run_until_parked();
                app.update_window(handle.into(), |_, w, cx| w.draw(cx).clear(cx))
                    .unwrap();
                let image = app
                    .capture_screenshot(handle.into())
                    .expect("GPUI renderer");
                image
                    .save(out.join(format!("{name}-{width}-{label}.png")))
                    .expect("Write synthetic frame");
            }
        }
    }
}
