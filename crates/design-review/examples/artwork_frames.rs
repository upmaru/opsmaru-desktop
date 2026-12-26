//! Opt-in, offline rendering of the artwork through GPUI's platform renderer.
//! No screen capture. Run it with the folder to write to, and optionally the
//! name of one scene. It prints how long the first picture took.
#[path = "../src/artwork.rs"]
#[allow(dead_code)] // The page around the pictures needs the review.
mod artwork;

use artwork::{SCENES, Show};
use gpui_kit::{
    Context, HeadlessAppContext, IntoElement, Render, Window, div, prelude::*, px, rgb, size,
};
use std::{path::PathBuf, sync::Arc, time::Instant};
use workspace_ui::{Choice, Desktop, WindowLayout, theme};

struct Frame(Show);

impl Render for Frame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette(cx);
        div()
            .size_full()
            .bg(rgb(p.canvas))
            .text_color(rgb(p.text))
            .child(artwork::picture(self.0))
    }
}

/// The page beside the sidebar: as wide as in the approved design, and in the
/// default and the smallest window.
const WIDTHS: [f32; 3] = [1060., 736., 576.];

fn main() {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().expect("the folder to write to"));
    let only = args.next();
    std::fs::create_dir_all(&out).unwrap();
    let text = gpui_kit::platform::current_platform(true).text_system();
    let scenes = SCENES
        .iter()
        .filter(|(name, _)| only.as_deref().is_none_or(|o| o == *name));
    for (name, show) in scenes {
        let choices = [Choice::Light, Choice::Dark];
        for (width, choice) in (WIDTHS.iter()).flat_map(|w| choices.iter().map(move |c| (*w, c))) {
            let (width, height) = match show {
                Show::Setup(_) if width == 1060. => (560., 350.),
                Show::Setup(_) => continue,
                // The setup screens and tiles have one size.
                Show::Tiles | Show::TilesLastKnown if width != 736. => continue,
                Show::Tiles | Show::TilesLastKnown => (width, 580.),
                _ if width == 1060. => (width, 590.),
                _ => (
                    width,
                    workspace_ui::scene::Scene::height(width, artwork::agent_count(*show)),
                ),
            };
            let mut app = HeadlessAppContext::with_platform(
                text.clone(),
                Arc::new(workspace_ui::assets::Source),
                gpui_kit::platform::current_headless_renderer,
            );
            app.update(|cx| {
                workspace_ui::initialize(cx);
                cx.set_reduce_motion(true);
            });
            let start = Instant::now();
            let mut desktop = None;
            let window = app
                .open_window(size(px(width), px(height)), |window, cx| {
                    let frame = cx.new(|_| Frame(*show));
                    // Only to choose the appearance. It is not drawn.
                    let layout = WindowLayout::Toolbar;
                    desktop = Some(cx.new(|cx| Desktop::new(frame.clone(), layout, window, cx)));
                    // The app's root, which sets the font.
                    cx.new(|cx| gpui_kit::base::Root::new(frame, window, cx))
                })
                .expect("Headless window")
                .into();
            app.update_window(window, |_, w, cx| {
                let desktop = desktop.as_ref().unwrap();
                desktop.update(cx, |desktop, cx| desktop.choose(*choice, w, cx));
            })
            .unwrap();
            app.run_until_parked();
            app.update_window(window, |_, w, cx| w.draw(cx).clear(cx))
                .unwrap();
            let frame = app.capture_screenshot(window).expect("GPUI renderer");
            let took = start.elapsed();
            let theme = if *choice == Choice::Dark {
                "dark"
            } else {
                "light"
            };
            let file = format!("{name}-{width}-{theme}.png");
            println!("{file}: {} ms to the first picture", took.as_millis());
            frame.save(out.join(file)).expect("Write frame");
        }
    }
}
