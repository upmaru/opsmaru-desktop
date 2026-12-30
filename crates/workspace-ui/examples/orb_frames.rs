//! How long one drawing of the orb takes at 1× and 2×, at the size it has in
//! the picture of Now, without a window on the screen. Each time includes the
//! graphics processor and reading the pixels back, which the app does not do.
//! Run it in a release build. Pass a folder for a picture of each.
#[path = "../src/scene/parts.rs"]
#[allow(dead_code)] // Only the orb is drawn here.
mod parts;

use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Context, Corners, HeadlessAppContext, Image, ImageFormat,
    IntoElement, Render, RenderImage, Window, canvas, point, prelude::*, px, rgb, size,
};
use parts::{Part, Pose, Sheet};
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

const TIMES: usize = 100;
/// Points for each unit of the picture, which never grows beyond this.
const SCALE: f32 = 1.;

struct Orb(Option<Arc<RenderImage>>);

impl Render for Orb {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let image = self.0.clone();
        // As `paint_part` in `scene/view.rs` does it.
        let draw = move |bounds: Bounds<_>, _, window: &mut Window, _: &mut _| {
            let Some(image) = image else { return };
            let part = Part::Orb(Pose::Awake);
            let (places, file) = Sheet::Orb.layout();
            let (_, [x, y]) = places.iter().find(|(p, _)| *p == part).unwrap();
            let [_, _, width, height] = part.area().map(|v| px(v as f32 * SCALE));
            let pixel = SCALE / part.density();
            let [x, y, w, h] = [*x, *y, file[0], file[1]].map(|v| px(v as f32 * pixel));
            let bounds = Bounds::new(bounds.origin, size(width, height));
            let whole = Bounds::new(bounds.origin - point(x, y), size(w, h));
            window
                .paint_image(bounds, whole, Corners::default(), image, 0, false)
                .expect("Room for the orb");
        };
        gpui_kit::div()
            .size_full()
            .bg(rgb(0xffffff))
            .child(canvas(|_, _, _| {}, draw).size_full())
    }
}

fn report(what: &str, mut times: Vec<Duration>) {
    times.sort();
    let ms = |at: usize| times[at].as_secs_f64() * 1_000.;
    let last = times.len() - 1;
    println!(
        "{what}: median {:.2} ms, longest {:.2} ms",
        ms(last / 2),
        ms(last)
    );
}

fn main() {
    let out = std::env::args().nth(1).map(PathBuf::from);
    if let Some(out) = &out {
        std::fs::create_dir_all(out).unwrap();
    }
    let mut app = HeadlessAppContext::with_platform(
        gpui_kit::platform::current_platform(true).text_system(),
        Arc::new(()),
        gpui_kit::platform::current_headless_renderer,
    );
    app.update(gpui_kit::init);
    let bytes = include_bytes!("../assets/pictures/orb.png");
    let renderer = app.update(|cx| cx.svg_renderer());
    let decode = || {
        let image = Image::from_bytes(ImageFormat::Png, bytes.to_vec());
        image.to_image_data(renderer.clone()).expect("The orb")
    };
    let times = (0..TIMES).map(|_| {
        let start = Instant::now();
        decode();
        start.elapsed()
    });
    report("Decode the file, away from the UI thread", times.collect());

    let [_, _, width, height] = Part::Orb(Pose::Awake).area().map(|v| px(v as f32 * SCALE));
    println!("The orb with its glow: {width} × {height}");
    for scale in [1., 2.] {
        let mut orb = None;
        let window: AnyWindowHandle = app
            .open_window(size(width, height), |_, cx| {
                orb.insert(cx.new(|_| Orb(None))).clone()
            })
            .expect("Headless window")
            .into();
        let orb = orb.unwrap();
        app.simulate_window_scale_factor_change(window, scale);
        let draw = |app: &mut HeadlessAppContext, image: Option<Arc<RenderImage>>| {
            app.update(|cx| orb.update(cx, |orb, _| orb.0 = image));
            let start = Instant::now();
            app.update_window(window, |_, w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
            })
            .unwrap();
            let frame = app.capture_screenshot(window).expect("GPUI renderer");
            (start.elapsed(), frame)
        };
        draw(&mut app, None);
        let empty = (0..TIMES).map(|_| draw(&mut app, None).0).collect();
        report(&format!("{scale}×, without the orb"), empty);
        // A new image goes to the graphics processor first.
        let first = (0..TIMES).map(|_| {
            let image = decode();
            let (time, _) = draw(&mut app, Some(image.clone()));
            app.update(|cx| cx.drop_image(image, None));
            time
        });
        report(&format!("{scale}×, first drawing"), first.collect());
        let image = decode();
        let (_, frame) = draw(&mut app, Some(image.clone()));
        println!("{scale}×: {} × {} pixels", frame.width(), frame.height());
        if let Some(out) = &out {
            frame
                .save(out.join(format!("orb-{scale}x.png")))
                .expect("Write frame");
        }
        let again = (0..TIMES).map(|_| draw(&mut app, Some(image.clone())).0);
        report(&format!("{scale}×, each later drawing"), again.collect());
    }
}
