//! Lays out History with the platform's real text system and the bundled
//! fonts, as the launcher does, and measures its rows.
//! The default test platform does not shape text, and macOS creates the real
//! text system only on the main thread, so this test has its own `main`.
use gpui_kit::{
    AppContext, Bounds, FontFeatures, FontWeight, Pixels, PlatformTextSystem, TestAppContext,
    TestDispatcher, VisualTestContext, font, px, size,
};
use observation::{
    Access, AccessSource, Event, Observation, Product, RequestFields, Requests, Update,
};
use std::sync::Arc;
use workspace_ui::{Desktop, WindowLayout, Workspace, fonts::INTERFACE};

/// The form the Macus gateway writes: UTC with milliseconds.
const GATEWAY: &str = "2026-11-23T10:15:02.412Z";
/// An older or unexpected record, longer than the gateway writes.
const LONGER: &str = "2026-11-23T10:15:02.412345678+00:00";
/// Neither has a time to show.
const UNREADABLE: &str = "at a quarter past ten";
const LOSS: &str = "Records lost before this was recorded";
const ROWS: usize = 50_000;

struct Row {
    time: &'static str,
    dropped: Option<u64>,
    gap: Option<u64>,
}

/// The newest rows, which every window size shows first. The rest repeat row 0.
const FIRST: [Row; 6] = [
    Row {
        time: GATEWAY,
        dropped: None,
        gap: None,
    },
    Row {
        time: GATEWAY,
        dropped: Some(3),
        gap: None,
    },
    Row {
        time: GATEWAY,
        dropped: None,
        gap: Some(2),
    },
    Row {
        time: GATEWAY,
        dropped: Some(3),
        gap: Some(2),
    },
    Row {
        time: LONGER,
        dropped: None,
        gap: None,
    },
    Row {
        time: UNREADABLE,
        dropped: Some(1),
        gap: Some(1),
    },
];

fn rows() -> Requests {
    // The record has the oldest first.
    (0..ROWS)
        .rev()
        .map(|i| {
            let row = FIRST.get(i).unwrap_or(&FIRST[0]);
            RequestFields {
                id: i.to_string(),
                time: Some(row.time.into()),
                protocol: Some("incus".into()),
                method: Some("GET".into()),
                path: Some(format!("/1.0/instances/{i}")),
                status: Some(200),
                outcome: Some("ok".into()),
                admitted_as: Some("sample owner".into()),
                dropped_before: row.dropped,
                sequence_gap: row.gap,
            }
            .into_shared()
        })
        .collect()
}

fn observe() -> Observation {
    let mut obs = Observation::new(Product::Macus, "Test installation");
    let generation = obs.begin();
    assert!(obs.apply(&generation, Event::Offline));
    obs
}

fn tree(w: &mut VisualTestContext) -> String {
    w.run_until_parked();
    w.update(|window, app| {
        window.draw(app).clear(app);
        window.debug_a11y_tree_json().expect("accessibility tree")
    })
}

/// Opens History in a desktop window with the given rows.
fn open(
    text: Arc<dyn PlatformTextSystem>,
    width: f32,
    height: f32,
    scale: f32,
) -> &'static mut VisualTestContext {
    // Each window size gets its own app, as a fresh launch would.
    let cx = Box::leak(Box::new(TestAppContext::build_with_text_system(
        TestDispatcher::new(0),
        None,
        text,
    )));
    cx.update(workspace_ui::initialize);
    let mut workspace = None;
    let (_, w) = cx.add_window_view(|w, cx| {
        let view = cx.new(|cx| {
            let mut view = Workspace::new(observe(), w, cx);
            view.bind(w, cx, |_, _| {});
            view
        });
        workspace = Some(view.clone());
        let desktop = cx.new(|cx| Desktop::new(view, WindowLayout::Sidebar, w, cx));
        gpui_kit::base::Root::new(desktop, w, cx)
    });
    w.simulate_accessibility_activation();
    w.simulate_scale_factor_change(scale);
    w.simulate_resize(size(px(width), px(height)));
    tree(w);
    let tab = w.debug_bounds("go-history").expect("history");
    w.simulate_click(tab.center(), Default::default());
    tree(w);
    let view = workspace.unwrap();
    view.update(w, |v, cx| {
        v.receive(
            Update {
                observation: observe(),
                detail: String::new(),
                restricted: false,
                access: Some(Access {
                    source: AccessSource::Saved,
                    rows: rows(),
                    ..Default::default()
                }),
                instances: None,
                opened: None,
            },
            cx,
        )
    });
    w
}

/// The shaped width of a time or a status, at 12 px as a row draws them.
fn shaped(w: &mut VisualTestContext, value: &str, features: FontFeatures) -> f32 {
    let mut face = font(INTERFACE);
    face.weight = FontWeight::MEDIUM;
    face.features = features;
    w.update(|window, _| {
        let text = window.text_system();
        let run = gpui_kit::TextRun {
            len: value.len(),
            font: face,
            color: Default::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        x(text
            .shape_line(value.to_owned().into(), px(12.), &[run], None)
            .width)
    })
}

fn bounds(w: &mut VisualTestContext, selector: String) -> Option<Bounds<Pixels>> {
    w.debug_bounds(Box::leak(selector.into_boxed_str()))
}

fn x(p: Pixels) -> f32 {
    p / px(1.)
}

const EPSILON: f32 = 0.01;

fn check(text: Arc<dyn PlatformTextSystem>, width: f32, height: f32, scale: f32) {
    let at = format!("{width} × {height}, scale {scale}");
    let w = open(text, width, height, scale);
    let labels = tree(w);
    assert!(labels.contains("50000 requests"), "{at}");
    // Any time of a day fits, and all are as wide.
    let digits = FontFeatures(Arc::new(vec![("tnum".into(), 1)]));
    let widest = shaped(w, "20:08:08", digits.clone());
    for time in ["10:11:11", "23:59:59", "14:47:04"] {
        let width = shaped(w, time, digits.clone());
        assert!(
            (width - widest).abs() < 0.05,
            "{time}: {width} px, not {widest}"
        );
    }
    rows_are_whole(w, &at, widest);
    // No text is below 12 px. The status has the smallest size of the page,
    // beside its icon of 14 px, a gap of 6 px and 8 px at both ends.
    let status = shaped(w, "200", FontFeatures::default());
    let label = bounds(w, "state-200".into()).unwrap();
    assert!(
        x(label.size.width) + EPSILON >= status + 14. + 6. + 16.,
        "{at}"
    );
    // The details take their part of the width.
    let row = bounds(w, "history-row-0".into()).unwrap();
    w.simulate_click(row.center(), Default::default());
    tree(w);
    let panel = bounds(w, "details-panel".into()).expect("details");
    assert!(x(panel.right()) <= width + EPSILON, "{at}");
    let list = bounds(w, "requests".into()).unwrap();
    assert!(list.right() <= panel.left() + px(EPSILON), "{at}");
    let title = rows_are_whole(w, &at, widest);
    println!("{at}: times {widest:.2} px, titles beside the details {title:.0} px");
    // Rows far below the window are never laid out.
    for i in [100, ROWS - 1] {
        assert!(bounds(w, format!("history-time-{i}")).is_none(), "row {i}");
    }
    assert!(!labels.contains("/1.0/instances/49999"));
    // Assistive technology reads each whole time and each marker.
    let dump: serde_json::Value = serde_json::from_str(&labels).unwrap();
    let nodes = dump["nodes"].as_object().unwrap();
    let count = |label: &str, role: &str| {
        nodes
            .values()
            .filter(|n| n["aria"]["label"] == label && n["aria"]["role"] == role)
            .count()
    };
    let lost = FIRST
        .iter()
        .filter(|r| r.dropped.is_some() || r.gap.is_some())
        .count();
    assert_eq!(count(LOSS, "Image"), lost, "{width} × {height}");
    // Each row reads its whole time, with everything else.
    let read = |time: &str| {
        let starts = |n: &&serde_json::Value| {
            n["aria"]["label"]
                .as_str()
                .is_some_and(|l| l.starts_with(time))
        };
        let options = nodes
            .values()
            .filter(|n| n["aria"]["role"] == "ListBoxOption");
        options.filter(starts).count()
    };
    assert_eq!((read(LONGER), read(UNREADABLE)), (1, 1));
    assert!(read(GATEWAY) >= 4);
}

/// Nothing in the first rows overlaps, and the times are complete. Returns the
/// width of a title.
fn rows_are_whole(w: &mut VisualTestContext, at: &str, widest: f32) -> f32 {
    let list = bounds(w, "requests".into()).unwrap();
    let mut width = 0.;
    for (i, row) in FIRST.iter().enumerate() {
        let mut part = |name: &str| bounds(w, format!("history-{name}-{i}"));
        let (whole, time) = (part("row").unwrap(), part("time").unwrap());
        let (title, marker) = (part("title").unwrap(), part("loss"));
        assert!(
            whole.left() >= list.left() && whole.right() <= list.right(),
            "row {i} at {at}"
        );
        assert!(x(time.size.width) + EPSILON >= widest, "row {i} at {at}");
        assert!(time.right() <= title.left(), "row {i} at {at}");
        assert!(title.right() < whole.right(), "row {i} at {at}");
        let loss = row.dropped.is_some() || row.gap.is_some();
        assert_eq!(marker.is_some(), loss, "row {i} at {at}");
        if let Some(marker) = marker {
            // Below the title, where the text about the loss follows it.
            assert_eq!(marker.left(), title.left(), "row {i} at {at}");
            assert!(marker.top() >= title.bottom(), "row {i} at {at}");
            assert!(marker.bottom() <= whole.bottom(), "row {i} at {at}");
        }
        width = x(title.size.width);
    }
    width
}

fn main() {
    // `initialize` registers the bundled fonts, as the launcher does.
    let text = gpui_kit::platform::current_platform(true).text_system();
    for (width, height) in [(1280., 820.), (960., 640.), (800., 540.)] {
        for scale in [1., 2.] {
            check(text.clone(), width, height, scale);
        }
    }
    println!("times_and_loss_markers_fit_their_rows ... ok");
}
