//! Opt-in, offline rendering of the pages of projects and the cards that change
//! them, with sample data. No screen capture. Run it with the folder to write
//! to, and with TZ=UTC.
#[path = "../src/agents.rs"]
#[allow(dead_code)] // Only the access of the agents.
mod agents;
#[path = "../src/projects.rs"]
mod projects;
#[path = "../src/sample.rs"]
#[allow(dead_code)] // Only the app around the page.
mod sample;

use gpui_kit::{
    AnyView, Context, Entity, HeadlessAppContext, IntoElement, KeyUpEvent, Keystroke,
    PlatformInput, Render, Window, div, prelude::*, px, rgb, size,
};
use std::{path::PathBuf, sync::Arc};
use workspace_ui::{
    Choice, Desktop, WindowLayout,
    theme::{self, Material},
};

struct Frame(AnyView);

impl Render for Frame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette(cx);
        div()
            .relative()
            .size_full()
            .bg(rgb(p.canvas))
            .child(self.0.clone())
            .child(
                div()
                    .absolute()
                    .top(px(18.))
                    .left(px(96.))
                    .text_size(px(theme::SMALL))
                    .text_color(rgb(p.text))
                    .child("SAMPLE DATA"),
            )
    }
}

/// Those of the plan. Only the first is drawn with increased contrast too.
const SIZES: [(f32, f32); 3] = [(1280., 820.), (960., 640.), (800., 540.)];

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("the folder to write to"));
    let only = std::env::args().nth(2).unwrap_or_default();
    std::fs::create_dir_all(&out).unwrap();
    let text = gpui_kit::platform::current_platform(true).text_system();
    let looks = [
        ("light", Choice::Light, Material::Solid),
        ("dark", Choice::Dark, Material::Solid),
        ("light-contrast", Choice::Light, Material::Contrast),
        ("dark-contrast", Choice::Dark, Material::Contrast),
    ];
    let scenes = (0..).map_while(projects::scene).enumerate();
    for (index, (scene, keys)) in scenes.filter(|(_, (name, _))| name.contains(&only)) {
        for ((width, height), (name, choice, material)) in
            (SIZES.iter()).flat_map(|s| looks.iter().map(move |look| (*s, *look)))
        {
            if material == Material::Contrast && width != SIZES[0].0 {
                continue;
            }
            let mut app = HeadlessAppContext::with_platform(
                text.clone(),
                Arc::new(workspace_ui::assets::Source),
                gpui_kit::platform::current_headless_renderer,
            );
            app.update(|cx| {
                workspace_ui::initialize(cx);
                cx.set_reduce_motion(true);
                cx.set_global(material);
            });
            let mut desktop: Option<Entity<Desktop<Frame>>> = None;
            let window = app
                .open_window(size(px(width), px(height)), |window, cx| {
                    let page = projects::show(index, window, cx);
                    let frame = cx.new(|_| Frame(page));
                    // Only to choose the appearance. It is not drawn.
                    let layout = WindowLayout::Toolbar;
                    desktop = Some(cx.new(|cx| Desktop::new(frame.clone(), layout, window, cx)));
                    cx.new(|cx| gpui_kit::base::Root::new(frame, window, cx))
                })
                .expect("Headless window")
                .into();
            app.update_window(window, |_, w, cx| {
                let desktop = desktop.as_ref().unwrap();
                desktop.update(cx, |desktop, cx| desktop.choose(choice, w, cx));
                // Only an active window hears where the focus goes.
                w.activate_window();
            })
            .unwrap();
            for key in keys.split_whitespace() {
                app.run_until_parked();
                let key = Keystroke::parse(key).unwrap();
                app.update_window(window, |_, w, cx| {
                    w.draw(cx).clear(cx);
                    w.dispatch_keystroke(key.clone(), cx);
                    // Kit presses a button when the key goes up.
                    let up = PlatformInput::KeyUp(KeyUpEvent { keystroke: key });
                    w.dispatch_event(up, cx);
                })
                .unwrap();
            }
            for _ in 0..3 {
                app.run_until_parked();
                app.update_window(window, |_, w, cx| w.draw(cx).clear(cx))
                    .unwrap();
            }
            let frame = app.capture_screenshot(window).expect("GPUI renderer");
            frame
                .save(out.join(format!("{scene}-{width}-{name}.png")))
                .expect("Write frame");
        }
    }
}
