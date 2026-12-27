//! Lays out the window of Macus with the platform's real text system and the
//! bundled fonts, and checks sizes, the title bar, long names and what stands
//! below what on Now. The pixels of the title bar need GPUI's headless
//! renderer, so a machine without a GPU says that it skips them. macOS creates the text system only on
//! the main thread, so this test has its own `main`.
use gpui_kit::{
    App, AppContext, Bounds, Entity, HeadlessAppContext, MouseButton, MouseDownEvent, MouseUpEvent,
    Pixels, PlatformInput, PlatformTextSystem, TestAppContext, TestDispatcher, VisualTestContext,
    Window, base::Root, font, px, size,
};
use observation::{
    Access, AccessSource, Event, Health, Instance, Observation, PROTOCOL, Product, Roster,
    Snapshot, Update,
};
use std::sync::Arc;
use workspace_ui::{
    Choice, Desktop, Installation, Location, WindowLayout, Workspace, fonts::INTERFACE, theme,
};

const SIDEBAR: f32 = 220.;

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

/// A project with as many letters as Incus allows.
fn long_name() -> String {
    format!("sample-project-{}", "wm".repeat(24))[..63].to_owned()
}

fn update() -> Update {
    let mut observation = Observation::new(Product::Macus, "Sample installation");
    let generation = observation.begin();
    observation.apply(
        &generation,
        Event::Authenticated(Snapshot {
            principal: "owner".into(),
            target: "sample-host".into(),
            protocol: PROTOCOL,
            health: Health::Ready,
            access_history: true,
        }),
    );
    let instance = |project: &str, name: &str| Instance {
        project: project.into(),
        name: name.into(),
        kind: "container".into(),
        status: "Running".into(),
        image: None,
    };
    let mut roster = Roster::default();
    let long = long_name();
    roster.complete(vec![
        instance("default", "sample-web"),
        instance(&long, &long),
    ]);
    Update {
        observation,
        detail: String::new(),
        restricted: false,
        access: Some(Access {
            source: AccessSource::Saved,
            ..Default::default()
        }),
        instances: Some(roster.snapshot()),
        opened: None,
    }
}

type Built = (Entity<Workspace>, Entity<Desktop<Workspace>>, Entity<Root>);

fn build(w: &mut Window, cx: &mut App) -> Built {
    let view = cx.new(|cx| {
        let mut view = Workspace::new(update().observation, w, cx);
        view.bind(w, cx, |_, _| {});
        view.offer_instances(|| {}, |_| {}, cx);
        let installation = Installation {
            location: Location::OutsideApplications,
            inspect: None,
        };
        view.present(installation, cx);
        view.receive(update(), cx);
        view
    });
    let desktop = cx.new(|cx| Desktop::new(view.clone(), WindowLayout::Sidebar, w, cx));
    // `Root` sets the size Kit's relative text sizes start from.
    let root = cx.new(|cx| Root::new(desktop.clone(), w, cx));
    (view, desktop, root)
}

struct Shell(Entity<Root>);

impl gpui_kit::Render for Shell {
    fn render(
        &mut self,
        _: &mut Window,
        _: &mut gpui_kit::Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        self.0.clone()
    }
}

/// Renders the title bar of the project and checks that no text leaves its
/// box, and that a shortened title ends in an ellipsis. Bounds alone do not
/// show that.
fn pixels(
    text: Arc<dyn PlatformTextSystem>,
    width: f32,
    height: f32,
    scale: f32,
    row: Bounds<Pixels>,
    [title, subtitle]: [Bounds<Pixels>; 2],
    long: bool,
) -> bool {
    let renderer = gpui_kit::platform::current_headless_renderer;
    if !matches!(renderer(), Ok(Some(_))) {
        return false;
    }
    let mut app =
        HeadlessAppContext::with_platform(text, Arc::new(workspace_ui::assets::Source), renderer);
    app.update(workspace_ui::initialize);
    let mut desktop = None;
    let window = app
        .open_window(size(px(width), px(height)), |w, cx| {
            let built = build(w, cx);
            desktop = Some(built.1);
            built.2
        })
        .expect("headless window");
    app.simulate_window_scale_factor_change(window.into(), scale);
    app.run_until_parked();
    app.update_window(window.into(), |_, w, cx| {
        w.draw(cx).clear(cx);
        let (button, position) = (MouseButton::Left, row.center());
        let down = MouseDownEvent {
            button,
            position,
            click_count: 1,
            ..Default::default()
        };
        w.dispatch_event(PlatformInput::MouseDown(down), cx);
        let up = MouseUpEvent {
            button,
            position,
            click_count: 1,
            ..Default::default()
        };
        w.dispatch_event(PlatformInput::MouseUp(up), cx);
    })
    .unwrap();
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
        // Every pixel of an area of the bar that has text or another mark.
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
        let (start, end) = (px(SIDEBAR + 1.), px(width));
        for part in [title, subtitle] {
            assert!(marks(part.left(), part.right(), part.top(), part.bottom()) > 50);
        }
        for (what, count) in [
            ("at the top edge", marks(start, end, px(0.), px(2.))),
            ("at the bottom edge", marks(start, end, px(50.), px(54.))),
            (
                "beside the title",
                // The shape of Find and its shadow follow.
                marks(
                    title.right() + px(1.),
                    title.right() + px(3.),
                    px(0.),
                    title.bottom(),
                ),
            ),
        ] {
            assert_eq!(count, 0, "{at}: {count} marked pixels {what}");
        }
        if !long {
            continue;
        }
        // An ellipsis marks only the baseline. A letter or hyphen cut at the
        // box's edge reaches higher.
        let column = px(1. / scale);
        let mut end = title.right();
        while marks(end - column, end, title.top(), title.bottom()) == 0 {
            end -= column;
        }
        let high = marks(end - px(3.), end, title.top(), title.top() + px(10.));
        assert_eq!(high, 0, "{at}: the title does not end in an ellipsis");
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
    let mut built = None;
    let (_, w) = cx.add_window_view(|w, cx| {
        let views = build(w, cx);
        built = Some(views.clone());
        Shell(views.2)
    });
    let (workspace, desktop, _) = built.unwrap();
    w.simulate_accessibility_activation();
    w.simulate_scale_factor_change(scale);
    w.simulate_resize(size(px(width), px(height)));
    let name = long_name();
    let project: &'static str = Box::leak(format!("project-{name}").into_boxed_str());
    for choice in [Choice::Light, Choice::Dark] {
        w.update(|w, cx| desktop.update(cx, |d, cx| d.choose(choice, w, cx)));
        tree(w);
        // Every Host Grotesk weight has the same advances, so this says
        // nothing about weight.
        let title = bounds(w, "situation").size.width / px(1.);
        let expected = shaped(w, 26., "Macus is ready");
        assert!((title - expected).abs() <= 1., "{at}: {title} {expected}");
        let row = bounds(w, "go-now");
        assert_eq!(row.size.height, px(32.), "{at}");
        let found = radii(w, row);
        assert!(found.contains(&8.), "{at}: sidebar row {found:?}");

        // Nothing covers its neighbor, and nothing leaves the page.
        let order = [
            "title-bar",
            "situation",
            "situation-sentence",
            "location-warning",
            "instances-title",
            "row-default/sample-web",
        ];
        for id in order {
            let b = bounds(w, id);
            let inside = b.left() >= px(SIDEBAR) && b.right() <= px(width);
            assert!(inside, "{at}: {id} {b:?}");
        }
        for pair in order.windows(2) {
            let (above, below) = (bounds(w, pair[0]), bounds(w, pair[1]));
            assert!(above.bottom() <= below.top(), "{at}: {pair:?}");
        }
        for id in [project, "go-history", "this-mac"] {
            assert!(bounds(w, id).right() <= px(SIDEBAR - 10.), "{at}: {id}");
        }
    }

    let row = bounds(w, project);
    w.simulate_click(row.center(), Default::default());
    // Assistive technology has the whole name.
    assert!(tree(w).contains(&name));
    let area = bounds(w, "title-bar");
    let parts = [bounds(w, "page-title"), bounds(w, "page-subtitle")];
    assert_eq!(
        (area.left(), area.top(), area.right(), area.bottom()),
        (px(SIDEBAR), px(0.), px(width), px(52.)),
        "{at}"
    );
    let [title, subtitle] = parts;
    assert_eq!(title.left(), subtitle.left(), "{at}");
    assert!(title.top() >= area.top() && title.bottom() <= subtitle.top());
    assert!(subtitle.bottom() <= area.bottom(), "{at}: {subtitle:?}");
    for part in parts {
        assert!(part.right() <= px(width - 14.), "{at}: {part:?}");
    }
    let needs = shaped(w, 15., &name);
    let long = title.size.width / px(1.) < needs - 1.;
    println!("{at}: {} of {needs} px", title.size.width / px(1.));
    if !pixels(text, width, height, scale, row, parts, long) {
        println!("no headless renderer: the pixels of the bar were not checked");
    }
    // No text is smaller than 12 px. Kit's key labels are 10.5 px unless told.
    let tab = bounds(w, "go-history");
    w.simulate_click(tab.center(), Default::default());
    tree(w);
    workspace.update(w, |view, cx| view.receive(update(), cx));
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
    for (width, height) in [(1280., 820.), (960., 640.), (800., 540.)] {
        for scale in [1., 2.] {
            check(text.clone(), width, height, scale);
        }
    }
    println!("sizes_and_long_names ... ok");
}
