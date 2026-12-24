//! Lays out the workspace with the platform's real text system and the
//! bundled fonts, and checks sizes, the header, long names and the Inspect
//! cards. The header's pixels need GPUI's headless renderer, so a machine
//! without a GPU says that it skips them. macOS creates the text system only on
//! the main thread, so this test has its own `main`.
use gpui_kit::{
    AppContext, Bounds, HeadlessAppContext, Pixels, PlatformTextSystem, TestAppContext,
    TestDispatcher, VisualTestContext, font, px, size,
};
use observation::{
    Access, AccessSource, Event, Health, Observation, PROTOCOL, Product, Snapshot, Update,
};
use std::{cell::RefCell, future::ready, rc::Rc, sync::Arc};
use workspace_ui::{
    Choice, Desktop, Installation, Location, Registration, WindowLayout, Workspace,
    fonts::INTERFACE, theme,
};

fn tree(w: &mut VisualTestContext) -> String {
    w.run_until_parked();
    w.update(|window, app| {
        window.draw(app).clear(app);
        window.debug_a11y_tree_json().expect("accessibility tree")
    })
}

fn shaped(w: &mut VisualTestContext, size: f32, value: &str) -> f32 {
    w.update(|window, _| {
        let run = gpui_kit::TextRun {
            len: value.len(),
            font: font(INTERFACE),
            color: Default::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let value = value.to_owned().into();
        window
            .text_system()
            .shape_line(value, px(size), &[run], None)
            .width
            / px(1.)
    })
}

fn bounds(w: &mut VisualTestContext, id: &'static str) -> Bounds<Pixels> {
    w.debug_bounds(id).unwrap_or_else(|| panic!("no {id}"))
}

/// The corner radii of the fills painted exactly over `area`.
fn radii(w: &mut VisualTestContext, area: Bounds<Pixels>) -> Vec<f32> {
    w.update(|window, _| {
        let scale = window.scale_factor();
        let area = area.scale(scale);
        let near = |a: gpui_kit::ScaledPixels, b: gpui_kit::ScaledPixels| {
            (a.as_f32() - b.as_f32()).abs() <= 1.
        };
        window
            .painted_quads()
            .iter()
            .filter(|q| {
                near(q.bounds.left(), area.left())
                    && near(q.bounds.top(), area.top())
                    && near(q.bounds.right(), area.right())
                    && near(q.bounds.bottom(), area.bottom())
            })
            .map(|q| q.corner_radii.top_left.as_f32() / scale)
            .collect()
    })
}

fn observe(installation: &str, target: &str, lost: bool) -> Observation {
    let mut obs = Observation::new(Product::Macus, installation);
    let generation = obs.begin();
    obs.apply(
        &generation,
        Event::Authenticated(Snapshot {
            principal: "owner".into(),
            target: target.into(),
            protocol: PROTOCOL,
            health: Health::Ready,
            access_history: true,
        }),
    );
    if lost {
        obs.apply(&generation, Event::Offline);
    }
    obs
}

/// Where the header's parts are, in the window laid out by `check`.
struct Header {
    title: Bounds<Pixels>,
    subtitle: Bounds<Pixels>,
    selector: Bounds<Pixels>,
}

/// The title and selector are whole, and `target` is shortened between them
/// only if it is `long`.
fn header(w: &mut VisualTestContext, width: f32, target: &str, long: bool, at: &str) -> Header {
    let area = bounds(w, "context");
    let title = bounds(w, "page");
    let subtitle = bounds(w, "subtitle");
    let selector = bounds(w, "appearance-buttons");
    assert_eq!(
        (area.left(), area.top(), area.right(), area.bottom()),
        (px(theme::SIDEBAR), px(0.), px(width), px(52.)),
        "{at}"
    );
    let left = px(theme::SIDEBAR + 16.);
    assert_eq!((title.left(), subtitle.left()), (left, left), "{at}");
    assert_eq!(selector.right(), px(width - 16.), "{at}");
    assert!(title.top() >= area.top(), "{at}: {title:?}");
    assert!(title.bottom() <= subtitle.top(), "{at}: {title:?}");
    assert!(subtitle.bottom() <= area.bottom(), "{at}: {subtitle:?}");
    for part in [title, subtitle] {
        let gap = selector.left() - part.right();
        assert!(gap >= px(12.), "{at}: {gap} before the selector");
    }
    let needs = shaped(w, 12., &format!("Local workspace · {target}"));
    let shown = subtitle.size.width / px(1.);
    assert_eq!(shown < needs, long, "{at}: {shown} of {needs} px");
    // Even then the context before the target and a part of it show.
    let context = shaped(w, 12., "Local workspace · Last known · sample-");
    assert!(shown >= context, "{at}: {shown} of {context} px");
    Header {
        title,
        subtitle,
        selector,
    }
}

/// Renders the header with a long target and checks that it ends in an
/// ellipsis and that no text leaves its box, which bounds alone do not show.
fn pixels(
    text: Arc<dyn PlatformTextSystem>,
    width: f32,
    height: f32,
    scale: f32,
    target: &str,
    parts: &Header,
) -> bool {
    let renderer = gpui_kit::platform::current_headless_renderer;
    if !matches!(renderer(), Ok(Some(_))) {
        return false;
    }
    let mut app =
        HeadlessAppContext::with_platform(text, Arc::new(workspace_ui::assets::Source), renderer);
    app.update(workspace_ui::initialize);
    let mut desktop = None;
    let obs = observe("Sample installation", target, true);
    let window = app
        .open_window(size(px(width), px(height)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(obs, w, cx));
            let built = cx.new(|cx| Desktop::new(view, WindowLayout::Sidebar, w, cx));
            desktop = Some(built.clone());
            cx.new(|cx| gpui_kit::base::Root::new(built, w, cx))
        })
        .expect("headless window");
    app.simulate_window_scale_factor_change(window.into(), scale);
    let desktop = desktop.unwrap();
    for choice in [Choice::Light, Choice::Dark] {
        let at = format!("{width} × {height} at scale {scale}, {choice:?}");
        let mut page = 0;
        app.update_window(window.into(), |_, w, cx| {
            desktop.update(cx, |d, cx| d.choose(choice, w, cx));
            page = theme::palette(cx).canvas;
        })
        .unwrap();
        app.run_until_parked();
        app.update_window(window.into(), |_, w, cx| w.draw(cx).clear(cx))
            .unwrap();
        let image = app.capture_screenshot(window.into()).expect("frame");
        let device = |v: Pixels| (v / px(1.) * scale).round() as u32;
        // Every pixel of an area of the header that has text or another mark.
        let marks = |left: Pixels, right: Pixels, top: Pixels, bottom: Pixels| {
            let mut found = 0;
            for y in device(top)..device(bottom) {
                for x in device(left)..device(right) {
                    let c = image.get_pixel(x, y);
                    found += u32::from(u32::from_be_bytes([0, c[0], c[1], c[2]]) != page);
                }
            }
            found
        };
        let Header {
            title,
            subtitle,
            selector,
        } = parts;
        let (start, end) = (px(theme::SIDEBAR + 1.), px(width));
        for part in [title, subtitle] {
            assert!(marks(part.left(), part.right(), part.top(), part.bottom()) > 50);
        }
        for (what, count) in [
            (
                "before the selector",
                marks(subtitle.right(), selector.left(), px(0.), px(52.)),
            ),
            ("at the top edge", marks(start, end, px(0.), px(2.))),
            ("at the bottom edge", marks(start, end, px(50.), px(54.))),
            (
                "beside the title",
                marks(
                    title.right() + px(1.),
                    selector.left(),
                    px(0.),
                    title.bottom(),
                ),
            ),
        ] {
            assert_eq!(count, 0, "{at}: {count} marked pixels {what}");
        }
        // An ellipsis marks only the baseline. A letter or hyphen cut at the
        // box's edge reaches higher.
        let column = px(1. / scale);
        let mut end = subtitle.right();
        while marks(end - column, end, subtitle.top(), subtitle.bottom()) == 0 {
            end -= column;
        }
        let high = marks(end - px(3.), end, subtitle.top(), subtitle.top() + px(9.));
        assert_eq!(high, 0, "{at}: the target does not end in an ellipsis");
    }
    true
}

fn check(text: Arc<dyn PlatformTextSystem>, width: f32, height: f32, scale: f32) {
    let at = format!("{width} × {height} at scale {scale}");
    let cx = Box::leak(Box::new(TestAppContext::build_with_text_system(
        TestDispatcher::new(0),
        None,
        text.clone(),
    )));
    cx.update(workspace_ui::initialize);
    let installation = "Sample installation for the second floor ".repeat(8);
    let target = "sample-host-with-a-long-name-".repeat(12);
    let program = format!(
        "/Applications/{}/Macus.app/Contents/MacOS/macus",
        "A folder with a long name ".repeat(6)
    );
    let obs = observe(&installation, &target, false);
    let observed = obs.clone();
    let answer = program.clone();
    let opened = Rc::new(RefCell::new(None));
    let (_, w) = cx.add_window_view(|w, cx| {
        let view = cx.new(|cx| {
            let mut view = Workspace::new(obs, w, cx);
            view.bind(w, cx, |_, _| {});
            view.present(
                Installation {
                    location: Location::OutsideApplications,
                    inspect: Some(Rc::new(move || {
                        Box::pin(ready(Registration::Other(answer.clone())))
                    })),
                },
                cx,
            );
            view
        });
        let desktop = cx.new(|cx| Desktop::new(view.clone(), WindowLayout::Sidebar, w, cx));
        *opened.borrow_mut() = Some((view, desktop.clone()));
        // `Root` sets the size Kit's relative text sizes start from.
        gpui_kit::base::Root::new(desktop, w, cx)
    });
    let (workspace, desktop) = opened.take().unwrap();
    w.simulate_accessibility_activation();
    w.simulate_scale_factor_change(scale);
    w.simulate_resize(size(px(width), px(height)));
    tree(w);
    w.simulate_keystrokes("end");
    tree(w);
    let button = bounds(w, "check-installation");
    w.simulate_click(button.center(), Default::default());
    for choice in [Choice::Light, Choice::Dark] {
        w.update(|w, cx| desktop.update(cx, |d, cx| d.choose(choice, w, cx)));
        w.simulate_keystrokes("home");
        let labels = tree(w);
        // The page title takes its shaped width at 20 px. Every Host Grotesk
        // weight has the same advances, so this says nothing about weight.
        let title = bounds(w, "page").size.width / px(1.);
        let expected = shaped(w, 20., "Runtime overview");
        assert!((title - expected).abs() <= 1., "{at}: {title} {expected}");
        assert_eq!(bounds(w, "Overview").size.height, px(32.), "{at}");
        let row = bounds(w, "Overview");
        let found = radii(w, row);
        assert!(found.contains(&8.), "{at}: sidebar row {found:?}");

        // Long names wrap in full, and nothing covers its neighbor.
        let order = [
            "context",
            "connection-badge",
            "location-warning",
            "summary",
            "Workspace",
            "Installation",
            "Target",
            "Last verified scope",
            "Inspect",
            "card-1",
            "card-2",
            "App installation",
            "Location",
            "Registration",
            "Registered executable",
            "check-installation",
        ];
        let left = px(theme::SIDEBAR + 16.);
        let right = px(width - 16.);
        for id in order {
            let b = bounds(w, id);
            if id != "context" {
                assert!(b.left() >= left && b.right() <= right, "{at}: {id} {b:?}");
            }
        }
        for pair in order.windows(2) {
            if pair == ["card-1", "card-2"] {
                continue;
            }
            let (above, below) = (bounds(w, pair[0]), bounds(w, pair[1]));
            assert!(above.bottom() <= below.top(), "{at}: {pair:?}");
        }
        for (id, value) in [
            ("Installation", &installation),
            ("Target", &target),
            ("Registered executable", &program),
        ] {
            assert!(labels.contains(&format!("{id}: {value}")), "{at}: {id}");
            let b = bounds(w, id);
            let line = bounds(w, "Last verified scope").size.height;
            let lines = (b.size.height / line).round();
            let needs = shaped(w, 14., value);
            assert!(
                lines >= 2. && lines * (b.size.width / px(1.)) >= needs,
                "{at}: {id} shows {lines} lines for {needs} px"
            );
        }
        // The header shortens the target, and its label keeps it whole.
        assert!(labels.contains(&format!("Local workspace, Overview, {target}")));
        header(w, width, &target, true, &at);

        let (first, last) = (bounds(w, "card-1"), bounds(w, "card-2"));
        assert_eq!((first.left(), last.right()), (left, right), "{at}");
        if width == 960. {
            assert_eq!(first.top(), last.top(), "{at}");
            assert_eq!(last.left() - first.right(), px(12.), "{at}");
        } else {
            assert_eq!((first.left(), first.right()), (last.left(), last.right()));
            assert_eq!(last.top() - first.bottom(), px(12.), "{at}");
        }
        w.simulate_keystrokes("end");
        tree(w);
        let area = bounds(w, "card-2");
        let found = radii(w, area);
        assert!(found.contains(&12.), "{at}: card {found:?}");
        let button = bounds(w, "check-installation");
        assert!(button.bottom() <= px(height), "{at}: {button:?}");
    }
    // A retained target too. One of ordinary length shows in full.
    let mut parts = None;
    for (name, long) in [("sample-host-7", false), (target.as_str(), true)] {
        let retained = format!("Last known · {name}");
        workspace.update(w, |view, cx| {
            view.replace(observe(&installation, name, true), cx)
        });
        let labels = tree(w);
        assert!(labels.contains(&format!("Local workspace, Overview, {retained}")));
        assert!(labels.contains(&format!("Target: {retained}")));
        parts = Some(header(w, width, &retained, long, &at));
    }
    if !pixels(text, width, height, scale, &target, &parts.unwrap()) {
        println!("no headless renderer: the header's pixels were not checked");
    }
    // No text is smaller than 12 px. Kit's key labels are 10.5 px unless told.
    let tab = bounds(w, "Access history");
    w.simulate_click(tab.center(), Default::default());
    tree(w);
    workspace.update(w, |view, cx| {
        view.receive(
            Update {
                observation: observed,
                detail: String::new(),
                access: Some(Access {
                    source: AccessSource::Saved,
                    ..Default::default()
                }),
                instances: None,
                opened: None,
            },
            cx,
        )
    });
    tree(w);
    for key in ["key-↑ ↓", "key-Esc"] {
        // Kit adds an eighth of the root text size above and below one line.
        let text = bounds(w, key).size.height / px(1.) - 2. * 14. / 8.;
        // Heights round to device pixels.
        assert!((text - 12.).abs() <= 0.5, "{at}: {key} is {text} px");
    }
    println!("{at} ... ok");
}

fn main() {
    // `initialize` registers the bundled fonts, as the launcher does.
    let text = gpui_kit::platform::current_platform(true).text_system();
    for (width, height) in [(960., 640.), (800., 540.)] {
        for scale in [1., 2.] {
            check(text.clone(), width, height, scale);
        }
    }
    println!("sizes_long_names_and_cards ... ok");
}
