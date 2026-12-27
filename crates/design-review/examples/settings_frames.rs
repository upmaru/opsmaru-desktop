//! Opt-in, offline rendering of Settings with sample data. No screen capture.
//! Run it with the folder to write to.
#[path = "../src/sample.rs"]
#[allow(dead_code)] // Only the updates of Settings.
mod sample;
#[path = "../src/settings.rs"]
mod settings;

use gpui_kit::{
    Context, Entity, HeadlessAppContext, IntoElement, KeyUpEvent, Keystroke, PlatformInput, Render,
    Window, div, prelude::*, px, rgb, size,
};
use std::{path::PathBuf, sync::Arc};
use workspace_ui::{
    Choice, Desktop, WindowLayout,
    theme::{self, Material},
};

struct Frame(settings::Scene);

impl Render for Frame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette(cx);
        // Where AppKit draws its buttons, which are not in this picture.
        let buttons = [0xff5f57, 0xfebc2e, 0x28c840].into_iter().enumerate();
        let buttons = buttons.map(|(i, color)| {
            div()
                .absolute()
                .top(px(17.))
                .left(px(17. + 23. * i as f32))
                .size(px(14.))
                .rounded_full()
                .bg(rgb(color))
        });
        div()
            .relative()
            .size_full()
            .bg(rgb(p.canvas))
            .child(self.0.view.clone())
            .children(buttons)
            .child(
                div()
                    .absolute()
                    .top(px(14.))
                    .right(px(16.))
                    .text_size(px(theme::SMALL))
                    .text_color(rgb(p.secondary))
                    .child("SAMPLE DATA"),
            )
    }
}

/// As it opens, and at its smallest.
const SIZES: [(f32, f32); 2] = [(720., 640.), (600., 480.)];

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("the folder to write to"));
    std::fs::create_dir_all(&out).unwrap();
    let text = gpui_kit::platform::current_platform(true).text_system();
    let looks = [
        ("light", Choice::Light, Material::Solid),
        ("dark", Choice::Dark, Material::Solid),
        ("light-contrast", Choice::Light, Material::Contrast),
        ("dark-contrast", Choice::Dark, Material::Contrast),
    ];
    let scenes = (0..).map_while(settings::scene).enumerate();
    for (index, (scene, keys)) in scenes {
        for ((width, height), (name, choice, material)) in
            (SIZES.iter()).flat_map(|s| looks.iter().map(move |look| (*s, *look)))
        {
            // The end of a page that does not fit gets a picture too.
            for end in [false, true] {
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
                        let frame = cx.new(|cx| Frame(settings::Scene::new(index, window, cx)));
                        // Only to choose the appearance. It is not drawn.
                        let layout = WindowLayout::Toolbar;
                        desktop =
                            Some(cx.new(|cx| Desktop::new(frame.clone(), layout, window, cx)));
                        cx.new(|cx| gpui_kit::base::Root::new(frame, window, cx))
                    })
                    .expect("Headless window")
                    .into();
                app.update_window(window, |_, w, cx| {
                    let desktop = desktop.as_ref().unwrap();
                    desktop.update(cx, |desktop, cx| desktop.choose(choice, w, cx));
                })
                .unwrap();
                let end = end.then_some("end");
                for key in keys.split_whitespace().chain(end) {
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
                for _ in 0..2 {
                    app.run_until_parked();
                    app.update_window(window, |_, w, cx| w.draw(cx).clear(cx))
                        .unwrap();
                }
                let frame = app.capture_screenshot(window).expect("GPUI renderer");
                let end = end.map_or("", |_| "-end");
                frame
                    .save(out.join(format!("{scene}{end}-{width}-{name}.png")))
                    .expect("Write frame");
            }
        }
    }
}
