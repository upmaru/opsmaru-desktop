//! The ring and fill of sidebar pages on the solid and the frosted sidebar.
//! `tests/focus.rs` covers the other controls and the weight of the label,
//! with real text.
#[path = "../tests/ring/mod.rs"]
mod ring;

use super::*;
use crate::{Choice, WindowLayout, theme::Material};
use gpui_kit::{
    Entity, HeadlessAppContext, Hsla, Keystroke, NoopTextSystem, Pixels, Rgba, TestAppContext,
    VisualTestContext,
};
use ring::{Frame, Ring, SCALE};
use std::sync::Arc;

const PAGE: Ring = Ring {
    width: 2.,
    radii: [theme::CONTROL_RADIUS; 4],
    band: 0.,
};

/// The workspace in front of what the blurred window would show.
struct Backdrop {
    color: u32,
    desktop: Entity<Desktop<Workspace>>,
}

impl Render for Backdrop {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let color = rgb(self.color);
        div().size_full().bg(color).child(self.desktop.clone())
    }
}

fn workspace(window: &mut Window, cx: &mut App) -> Entity<Workspace> {
    cx.new(|cx| {
        let mut view = Workspace::new(Observation::new(Product::Macus, "Local"), window, cx);
        view.bind(window, cx, |_, _| {});
        view
    })
}

fn row(w: &mut VisualTestContext, page: &'static str) -> Bounds<Pixels> {
    w.debug_bounds(page).expect(page)
}

/// Where the window shows a 2 px ring in the focus color, less any part that
/// is clipped.
fn shown_ring(w: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    w.run_until_parked();
    w.update(|w, cx| {
        w.draw(cx).clear(cx);
        let focus = Hsla::from(rgb(palette(cx).focus));
        let scale = w.scale_factor();
        // GPUI draws one rounded quad in several masked slices.
        w.painted_quads()
            .into_iter()
            .filter(|q| q.border_color == focus && q.border_widths.top.as_f32() == 2. * scale)
            .map(|q| {
                let widths = q.border_widths;
                for side in [widths.right, widths.bottom, widths.left] {
                    assert_eq!(side, widths.top);
                }
                q.content_mask.bounds.intersect(&q.bounds)
            })
            .reduce(|a, b| a.union(&b))
            .map(|b| b.map(|v| px(v.as_f32() / scale)))
    })
}

const PAGES: [Page; 4] = [
    Page::Overview,
    Page::Instances,
    Page::Connection,
    Page::History,
];

#[gpui_kit::test]
fn only_keyboard_focus_draws_a_ring_on_a_page(cx: &mut TestAppContext) {
    cx.update(crate::initialize);
    let (view, w) = cx.add_window_view(|w, cx| {
        let mut view = Workspace::new(Observation::new(Product::Macus, "Local"), w, cx);
        view.bind(w, cx, |_, _| {});
        view.offer_instances(|| {}, |_| {}, cx);
        view
    });
    // The first page has focus from the start, before any key.
    assert_eq!(shown_ring(w), None);
    for page in PAGES {
        let area = row(w, label(page));
        w.simulate_click(area.center(), Default::default());
        assert_eq!(shown_ring(w), None, "{page:?} clicked");
        w.update(|w, cx| {
            assert_eq!(view.read(cx).page, page);
            assert!(view.read(cx).focus(page).is_focused(w));
        });
    }
    // The next key reveals focus and moves it, with the page or without.
    w.simulate_keystrokes("escape");
    let area = row(w, "Overview");
    assert_eq!(shown_ring(w), Some(area));
    w.simulate_keystrokes("down down");
    let area = row(w, "Connection");
    assert_eq!(shown_ring(w), Some(area), "open page");
    w.update(|w, cx| w.focus_next(cx));
    let area = row(w, "Access history");
    assert_eq!(shown_ring(w), Some(area), "page that is not open");
    w.update(|_, cx| assert_eq!(view.read(cx).page, Page::Connection));
}

#[gpui_kit::test]
fn only_the_open_page_is_exposed_as_open(cx: &mut TestAppContext) {
    cx.update(crate::initialize);
    let (_, w) = cx.add_window_view(|w, cx| {
        let mut view = Workspace::new(Observation::new(Product::Macus, "Local"), w, cx);
        view.bind(w, cx, |_, _| {});
        view.offer_instances(|| {}, |_| {}, cx);
        view
    });
    w.simulate_accessibility_activation();
    for page in PAGES.map(label) {
        let area = row(w, page);
        w.simulate_click(area.center(), Default::default());
        let tree: serde_json::Value = serde_json::from_str(&crate::tests::tree(w)).unwrap();
        let mut states: Vec<_> = tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .map(|n| &n["aria"])
            .filter(|a| a["role"] == "Button" && !a["toggled"].is_null())
            .map(|a| (a["label"].as_str().unwrap(), a["toggled"] == "True"))
            .collect();
        let order = PAGES.map(label);
        states.sort_by_key(|(label, _)| order.iter().position(|t| t == label));
        assert_eq!(states, order.map(|t| (t, t == page)));
    }
}

/// The ring and the fill as pixels, on every sidebar the product can draw.
#[test]
fn rings_and_fills_stand_out_on_solid_and_frosted_sidebars() {
    if !ring::available() {
        return;
    }
    for material in [Material::Solid, Material::Frosted, Material::Contrast] {
        for backdrop in [0x000000, 0xffffff] {
            let mut app = HeadlessAppContext::with_platform(
                Arc::new(NoopTextSystem),
                Arc::new(crate::assets::Source),
                gpui_kit::platform::current_headless_renderer,
            );
            app.update(|cx| cx.set_global(material));
            app.update(crate::initialize);
            let mut views = None;
            let window = app
                .open_window(size(px(960.), px(640.)), |w, cx| {
                    let view = workspace(w, cx);
                    let desktop =
                        cx.new(|cx| Desktop::new(view.clone(), WindowLayout::Sidebar, w, cx));
                    views = Some((view, desktop.clone()));
                    cx.new(|_| Backdrop {
                        color: backdrop,
                        desktop,
                    })
                })
                .expect("headless window")
                .into();
            app.simulate_window_scale_factor_change(window, SCALE);
            let (view, desktop) = views.unwrap();
            for choice in [Choice::Light, Choice::Dark] {
                app.update_window(window, |_, w, cx| {
                    desktop.update(cx, |d, cx| d.choose(choice, w, cx));
                    w.draw(cx).clear(cx);
                    // Open Connection with the keyboard, then return to it.
                    while view.read(cx).page != Page::Connection {
                        w.dispatch_keystroke(Keystroke::parse("down").unwrap(), cx);
                    }
                })
                .unwrap();
                for focused in [Page::Connection, Page::History] {
                    app.update_window(window, |_, w, cx| {
                        let handle = view.read(cx).focus(focused).clone();
                        w.focus(&handle, cx);
                    })
                    .unwrap();
                    let frame = Frame::capture(&mut app, window);
                    let (p, bar) = app.update(|cx| (palette(cx), theme::sidebar(cx)));
                    let at = format!("{choice:?} {material:?} over {backdrop:06x}");

                    // Rows are one gap apart, and the open one has a fill.
                    let (open, gap) = app
                        .update_window(window, |_, w, _| {
                            let open = w
                                .painted_quads()
                                .into_iter()
                                .filter(|q| q.background.as_solid() == Some(bar.open.into()))
                                .map(|q| q.bounds.map(|v| px(v.as_f32() / SCALE)))
                                .reduce(|a, b| a.union(&b))
                                .expect("the open page's fill");
                            (open, w.rem_size() / 4.)
                        })
                        .unwrap();
                    assert_eq!(open.size.height, px(theme::ROW));
                    let mut area = open;
                    if focused == Page::History {
                        area.origin.y += px(theme::ROW) + gap;
                    }
                    let ratio = frame
                        .measure(area, PAGE, p.focus)
                        .unwrap_or_else(|wrong| panic!("{at}, page {focused:?}: {wrong}"));

                    // The fill and the bare sidebar are what the contrast
                    // tests in `theme` assume, up to rounding.
                    let behind = |fill: Rgba| {
                        let tint = theme::over(bar.fill, backdrop);
                        theme::over(fill, tint)
                    };
                    let expected = if focused == Page::Connection {
                        behind(bar.open)
                    } else {
                        behind(Rgba { a: 0., ..bar.open })
                    };
                    let middle = Bounds {
                        origin: area.center(),
                        size: size(px(80.), px(1.)),
                    };
                    for seen in frame.within(middle) {
                        let close = [16, 8, 0].iter().all(|shift| {
                            let part = |c: u32| (c >> shift) & 255;
                            part(seen).abs_diff(part(expected)) <= 1
                        });
                        assert!(close, "{at}: {seen:06x}, not {expected:06x}");
                    }
                    let state = if focused == Page::Connection {
                        "open"
                    } else {
                        "other"
                    };
                    println!("{at}, {state} page: ring {ratio:.2}");
                }
            }
        }
    }
}

/// Omacus folds only on Linux in practice, where the sidebar is solid. The
/// outline marks the open page, and the ring comes on top without touching it.
#[test]
fn the_outline_of_a_folded_page_stands_beside_the_ring() {
    if !ring::available() {
        return;
    }
    let mut app = HeadlessAppContext::with_platform(
        Arc::new(NoopTextSystem),
        Arc::new(crate::assets::Source),
        gpui_kit::platform::current_headless_renderer,
    );
    app.update(crate::initialize);
    let mut desktop = None;
    let window = app
        .open_window(size(px(480.), px(320.)), |w, cx| {
            let obs = Observation::new(Product::Omacus, "Default");
            let view = cx.new(|cx| Workspace::new(obs, w, cx));
            let view = cx.new(|cx| Desktop::new(view, WindowLayout::Sidebar, w, cx));
            desktop = Some(view.clone());
            view
        })
        .expect("headless window")
        .into();
    app.simulate_window_scale_factor_change(window, SCALE);
    let desktop = desktop.unwrap();
    for choice in [Choice::Light, Choice::Dark] {
        app.update_window(window, |_, w, cx| {
            desktop.update(cx, |d, cx| d.choose(choice, w, cx));
            w.draw(cx).clear(cx);
        })
        .unwrap();
        for focused in [false, true] {
            app.update_window(window, |_, w, cx| {
                // The arrows move nothing here, but reveal the focus.
                let handle = desktop.read(cx).focus[0].clone();
                if focused {
                    w.focus_prev(cx);
                } else {
                    w.focus(&handle, cx);
                }
                w.dispatch_keystroke(Keystroke::parse("down").unwrap(), cx);
            })
            .unwrap();
            let frame = Frame::capture(&mut app, window);
            let (p, bar) = app.update(|cx| (palette(cx), theme::sidebar(cx)));
            let open = app
                .update_window(window, |_, w, _| {
                    w.painted_quads()
                        .into_iter()
                        .filter(|q| q.background.as_solid() == Some(bar.open.into()))
                        .map(|q| q.bounds.map(|v| px(v.as_f32() / SCALE)))
                        .reduce(|a, b| a.union(&b))
                        .expect("the open page's fill")
                })
                .unwrap();
            assert_eq!(open.size, size(px(theme::ROW), px(theme::ROW)));
            let outline = Ring { width: 1., ..PAGE };
            let marked = frame.measure(open, outline, bar.label);
            let marked = marked.unwrap_or_else(|wrong| panic!("{choice:?} outline: {wrong}"));
            let around = open.dilate(px(RING));
            let seen = frame.measure(around, PAGE, p.focus);
            assert_eq!(seen.is_ok(), focused, "{choice:?} ring: {seen:?}");
            println!("{choice:?}, focused {focused}: outline {marked:.2}, ring {seen:?}");
        }
    }
}
