//! Opt-in, offline rendering of the parts that the pages of Macus share. No
//! screen capture. Run it with the folder to write to.
#[path = "../src/parts.rs"]
mod parts;

use gpui_kit::{
    Context, Entity, HeadlessAppContext, IntoElement, Render, Window, div, prelude::*, px, rgb,
    size,
};
use std::{path::PathBuf, sync::Arc};
use workspace_ui::{
    Choice, Desktop, WindowLayout,
    theme::{self, Material},
};

struct Frame(Entity<parts::Parts>);

impl Render for Frame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette(cx);
        div()
            .size_full()
            .bg(rgb(p.canvas))
            .text_color(rgb(p.text))
            .child(self.0.clone())
    }
}

/// The page beside the sidebar: as wide as in the approved design, and in the
/// default and the smallest window.
const WIDTHS: [f32; 3] = [1060., 736., 576.];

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
    for (width, (name, choice, material)) in
        (WIDTHS.iter()).flat_map(|w| looks.iter().map(move |look| (*w, *look)))
    {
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
        let mut desktop = None;
        let window = app
            .open_window(size(px(width), px(1400.)), |window, cx| {
                let parts = cx.new(|cx| parts::Parts::new(window, cx));
                let frame = cx.new(|_| Frame(parts));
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
            desktop.update(cx, |desktop, cx| desktop.choose(choice, w, cx));
        })
        .unwrap();
        app.run_until_parked();
        app.update_window(window, |_, w, cx| w.draw(cx).clear(cx))
            .unwrap();
        let frame = app.capture_screenshot(window).expect("GPUI renderer");
        frame
            .save(out.join(format!("Parts-{width}-{name}.png")))
            .expect("Write frame");
    }
}
