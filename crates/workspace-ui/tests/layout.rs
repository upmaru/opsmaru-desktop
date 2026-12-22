//! Lays out the workspace with the platform's real text system and the
//! bundled fonts, and checks sizes, long names and the Inspect cards. macOS
//! creates that text system only on the main thread, so this test has its own
//! `main`.
use gpui_kit::{
    AppContext, Bounds, Pixels, PlatformTextSystem, TestAppContext, TestDispatcher,
    VisualTestContext, font, px, size,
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

fn check(text: Arc<dyn PlatformTextSystem>, width: f32, height: f32, scale: f32) {
    let at = format!("{width} × {height} at scale {scale}");
    let cx = Box::leak(Box::new(TestAppContext::build_with_text_system(
        TestDispatcher::new(0),
        None,
        text,
    )));
    cx.update(workspace_ui::initialize);
    let installation = "Sample installation for the second floor ".repeat(8);
    let target = "sample-host-with-a-long-name-".repeat(12);
    let program = format!(
        "/Applications/{}/Macus.app/Contents/MacOS/macus",
        "A folder with a long name ".repeat(6)
    );
    let mut obs = Observation::new(Product::Macus, &installation);
    let generation = obs.begin();
    obs.apply(
        &generation,
        Event::Authenticated(Snapshot {
            principal: "owner".into(),
            target: target.clone(),
            protocol: PROTOCOL,
            health: Health::Ready,
            access_history: true,
        }),
    );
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
            "page",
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
