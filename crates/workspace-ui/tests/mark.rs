//! The mark beside the product name, for both products in both appearances.
//! Checks its rendered colors against the committed SVG and that assistive
//! technology reads the product name once.
//!
//! Pixels need GPUI's headless renderer, so a machine without a GPU says that
//! it skips them. macOS creates the text system only on the main thread, so
//! this test has its own `main`.
use gpui_kit::{
    AppContext, AssetSource, Bounds, DevicePixels, HeadlessAppContext, Pixels, PlatformTextSystem,
    SvgRenderer, SvgSize, TestAppContext, TestDispatcher, px, size,
};
use observation::{Observation, Product};
use std::{cell::RefCell, rc::Rc, sync::Arc};
use workspace_ui::{Choice, Desktop, WindowLayout, Workspace, assets};

const PRODUCTS: [(Product, &str); 2] = [(Product::Macus, "Macus"), (Product::Omacus, "Omacus")];
const APPEARANCES: [(Choice, &str); 2] = [(Choice::Light, "light"), (Choice::Dark, "dark")];
const WIDTH: f32 = 960.;
/// Omacus shows only the mark here.
const NARROW: f32 = 480.;
const HEIGHT: f32 = 640.;
const SIZE: f32 = 28.;

fn asset(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/assets/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// The sidebar's solid fill.
fn panel(appearance: &str) -> [u8; 3] {
    let tokens: serde_json::Value = serde_json::from_slice(&asset("tokens.json")).unwrap();
    let list = tokens["color"]["tokens"].as_array().unwrap();
    let panel = list.iter().find(|t| t["name"] == "panel").unwrap();
    let hex = panel["value"][appearance].as_str().unwrap();
    let value = u32::from_str_radix(&hex[1..], 16).unwrap();
    [(value >> 16) as u8, (value >> 8) as u8, value as u8]
}

fn near(a: [u8; 3], b: [u8; 3], tolerance: u8) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= tolerance)
}

/// Where the mark is laid out, after checking what assistive technology reads.
fn read(
    text: Arc<dyn PlatformTextSystem>,
    product: Product,
    name: &str,
    width: f32,
) -> Bounds<Pixels> {
    let cx = Box::leak(Box::new(TestAppContext::build_with_text_system(
        TestDispatcher::new(0),
        None,
        text,
    )));
    cx.update(workspace_ui::initialize);
    let (_, w) = cx.add_window_view(|w, cx| {
        let view = cx.new(|cx| Workspace::new(Observation::new(product, "Installation"), w, cx));
        Desktop::new(view, WindowLayout::Sidebar, w, cx)
    });
    w.simulate_accessibility_activation();
    w.simulate_resize(size(px(width), px(HEIGHT)));
    w.run_until_parked();
    let tree = w.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.debug_a11y_tree_json().expect("accessibility tree")
    });
    let dump: serde_json::Value = serde_json::from_str(&tree).unwrap();
    let nodes: Vec<_> = dump["nodes"].as_object().unwrap().values().collect();
    let named: Vec<_> = nodes
        .iter()
        .filter(|n| {
            // The heading of Now is a sentence that starts with the name.
            ["label", "value", "description"].iter().any(|key| {
                let text = n["aria"][key].as_str().unwrap_or_default();
                text == name || product == Product::Macus && text.contains(name)
            })
        })
        .collect();
    assert_eq!(named.len(), 1, "{name} is read once: {named:?}");
    assert_eq!(named[0]["aria"]["role"], "Heading");
    assert_eq!(named[0]["aria"]["label"], name);
    assert!(nodes.iter().all(|n| n["aria"]["role"] != "Image"), "{tree}");
    assert!(!tree.contains("Upmaru"), "the mark is decorative: {tree}");

    let mark = w.debug_bounds("mark").expect("mark");
    assert_eq!(mark.size, size(px(SIZE), px(SIZE)));
    mark
}

/// The committed file drawn over `under`, at `side` device pixels.
fn expected(side: i32, under: [u8; 3]) -> Vec<[u8; 3]> {
    let renderer = SvgRenderer::new(Arc::new(assets::Source));
    let svg = renderer.parse_svg(&asset("mark.svg")).unwrap();
    let side = DevicePixels(side);
    let image = renderer
        .render_parsed(&svg, SvgSize::ExactSize(size(side, side)))
        .unwrap();
    let (pixels, _) = image.as_bytes(0).unwrap().as_chunks::<4>();
    pixels
        .iter()
        .map(|&[b, g, r, a]| {
            let mix = |over: u8, under: u8| {
                let a = f32::from(a) / 255.;
                (f32::from(over) * a + f32::from(under) * (1. - a)).round() as u8
            };
            [mix(r, under[0]), mix(g, under[1]), mix(b, under[2])]
        })
        .collect()
}

/// Renders both appearances. False without a headless renderer.
fn render(
    text: Arc<dyn PlatformTextSystem>,
    product: Product,
    width: f32,
    at: Bounds<Pixels>,
    scale: f32,
) -> bool {
    match gpui_kit::platform::current_headless_renderer() {
        Ok(Some(_)) => {}
        Ok(None) => return false,
        Err(error) => {
            println!("headless renderer: {error:#}");
            return false;
        }
    }
    let mut app = HeadlessAppContext::with_platform(
        text,
        Arc::new(assets::Source),
        gpui_kit::platform::current_headless_renderer,
    );
    app.update(workspace_ui::initialize);
    let desktop = Rc::new(RefCell::new(None));
    let slot = desktop.clone();
    let window = app
        .open_window(size(px(width), px(HEIGHT)), move |window, cx| {
            let observation = Observation::new(product, "Installation");
            let view = cx.new(|cx| Workspace::new(observation, window, cx));
            let view = cx.new(|cx| Desktop::new(view, WindowLayout::Sidebar, window, cx));
            *slot.borrow_mut() = Some(view.clone());
            view
        })
        .expect("headless window")
        .into();
    app.simulate_window_scale_factor_change(window, scale);
    let desktop = desktop.borrow().clone().unwrap();
    for (choice, appearance) in APPEARANCES {
        // One frame lays out, the next draws. Nothing loads in between.
        app.update_window(window, |_, w, cx| {
            desktop.update(cx, |d, cx| d.choose(choice, w, cx));
        })
        .unwrap();
        app.run_until_parked();
        app.update_window(window, |_, w, cx| w.draw(cx).clear(cx))
            .unwrap();
        let image = app.capture_screenshot(window).expect("frame");
        let device = |v: Pixels| (v / px(1.) * scale).round() as u32;
        let side = device(px(SIZE));
        let under = panel(appearance);
        let shown = |x: u32, y: u32| {
            let pixel = image.get_pixel(device(at.left()) + x, device(at.top()) + y);
            [pixel[0], pixel[1], pixel[2]]
        };
        let place = format!("{product:?} · {appearance} · {width} px at scale {scale}");
        for (index, want) in expected(side as i32, under).into_iter().enumerate() {
            let (x, y) = (index as u32 % side, index as u32 / side);
            assert!(
                near(shown(x, y), want, 2),
                "{place}: {:?} at {x}, {y} is not {want:?}",
                shown(x, y)
            );
        }
        // No box behind it.
        for (x, y) in [(0, 0), (side - 1, 0), (0, side - 1), (side - 1, side - 1)] {
            assert_eq!(shown(x, y), under, "{place}: corner {x}, {y}");
        }
        // Colors worked out from the file's gradients: the disc between the
        // eyes, the middle of each eye, the cyan arc at its upper left and
        // the orchid arc at its lower right.
        if scale == 2. {
            for (x, y, want) in [
                (114.5, 114.5, [12, 18, 38]),
                (73.5, 114.5, [53, 190, 255]),
                (155.5, 114.5, [220, 123, 247]),
                (39.5, 39.5, [65, 150, 255]),
                (189.5, 189.5, [222, 109, 247]),
            ] {
                let pixel = |v: f32| (v / 229. * side as f32) as u32;
                let seen = shown(pixel(x), pixel(y));
                assert!(near(seen, want, 6), "{place}: {seen:?} is not {want:?}");
            }
        }
    }
    true
}

fn main() {
    assert_eq!(
        assets::Source.load(assets::MARK).unwrap().unwrap(),
        asset("mark.svg")
    );
    // `initialize` registers the bundled fonts, as the launcher does.
    let text = gpui_kit::platform::current_platform(true).text_system();
    let mut frames = 0;
    for (product, name) in PRODUCTS {
        let widths: &[f32] = match product {
            Product::Macus => &[WIDTH],
            Product::Omacus => &[WIDTH, NARROW],
        };
        for (&width, scale) in widths.iter().flat_map(|w| [(w, 1.), (w, 2.)]) {
            let at = read(text.clone(), product, name, width);
            if render(text.clone(), product, width, at, scale) {
                frames += APPEARANCES.len();
            }
        }
    }
    match frames {
        0 => println!("no headless renderer: the mark's pixels were not checked"),
        _ => println!("{frames} rendered frames checked"),
    }
    println!("the_mark_keeps_its_colors_and_the_name_is_read_once ... ok");
}
