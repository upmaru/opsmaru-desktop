//! Lays out History with the platform's real text system and the
//! bundled record font, as the launcher does, and measures the Time column.
//! The default test platform does not shape text, and macOS creates the real
//! text system only on the main thread, so this test has its own `main`.
use gpui_kit::{
    AppContext, Bounds, Font, Pixels, PlatformTextSystem, TestAppContext, TestDispatcher,
    VisualTestContext, font, px, size,
};
use observation::{
    Access, AccessSource, Event, Observation, Product, RequestFields, Requests, Update,
};
use std::sync::Arc;
use workspace_ui::{
    Desktop, WindowLayout, Workspace,
    fonts::{BUNDLED, INTERFACE, RECORDS},
};

/// The form the Macus gateway writes: UTC with milliseconds.
const GATEWAY: &str = "2026-11-23T10:15:02.412Z";
/// An older or unexpected record, longer than the gateway writes.
const LONGER: &str = "2026-11-23T10:15:02.412345678+00:00";
const LOSS: &str = "Records lost before this request";
const ROWS: usize = 50_000;

struct Row {
    time: &'static str,
    dropped: Option<u64>,
    gap: Option<u64>,
}

/// The first rows, which every window size shows. The rest repeat row 0.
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
        time: LONGER,
        dropped: Some(1),
        gap: Some(1),
    },
];

fn rows() -> Requests {
    (0..ROWS)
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

/// The shaped width of a record value, as the history table draws it.
fn natural(w: &mut VisualTestContext, value: &'static str) -> f32 {
    let mut record = font(RECORDS);
    record.features = gpui_kit::FontFeatures::disable_ligatures();
    shaped(w, record, 13., value)
}

fn shaped(w: &mut VisualTestContext, font: Font, size: f32, value: &'static str) -> f32 {
    w.update(|window, _| {
        let text = window.text_system();
        let id = text.resolve_font(&font);
        let run = gpui_kit::TextRun {
            len: value.len(),
            font,
            color: Default::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = text.shape_line(value.into(), px(size), &[run], None);
        assert!(
            line.runs.iter().all(|r| r.font_id == id),
            "{value} fell back to another font"
        );
        line.width / px(1.)
    })
}

/// The other columns, and the longest value of each in the first rows.
const COLUMNS: [(&str, f32, &str); 8] = [
    ("Time", 224., GATEWAY),
    ("Protocol", 96., "incus"),
    ("Method", 88., "GET"),
    ("Path", 258., "/1.0/instances/3"),
    ("Status", 76., "200"),
    ("Outcome", 122., "ok"),
    ("Admitted as", 156., "sample owner"),
    ("Loss", 284., "3 dropped before · Sequence gap: 2"),
];

/// Every column shows its heading and row 3's values in full.
fn columns(w: &mut VisualTestContext, width: f32) {
    let mut seen = 0;
    for (col, (heading, column, value)) in COLUMNS.into_iter().enumerate() {
        // Kit pads each cell by 8 px and draws headings in the interface font
        // at 0.875 of its text size.
        let title = shaped(w, font(INTERFACE), 14. * 0.875, heading);
        assert!(title <= column - 16., "{heading} needs {title} px");
        if col == 0 {
            continue;
        }
        let Some(cell) = bounds(w, format!("history-cell-3-{col}")) else {
            continue;
        };
        seen += 1;
        assert_eq!(x(cell.size.width), column - 16., "{heading}");
        let needs = natural(w, value);
        assert!(
            needs <= x(cell.size.width),
            "{heading}: {value} needs {needs} px of {}",
            x(cell.size.width)
        );
    }
    println!("{seen} of 7 other columns laid out in {width} px");
    // The table scrolls sideways, so narrow windows need not lay out them all.
    assert!(seen == 7 || (width < 1600. && seen >= 3), "{seen} columns");
}

/// The width of `chars` characters in the bundled file, at 13 px.
fn bundled_width(chars: usize) -> f32 {
    let file = BUNDLED.iter().find(|f| f.family == RECORDS).unwrap();
    let face = ttf_parser::Face::parse(file.bytes, 0).unwrap();
    let advance = face.glyph_hor_advance(face.glyph_index('0').unwrap());
    chars as f32 * advance.unwrap() as f32 * 13. / face.units_per_em() as f32
}

fn bounds(w: &mut VisualTestContext, selector: String) -> Option<Bounds<Pixels>> {
    w.debug_bounds(Box::leak(selector.into_boxed_str()))
}

fn x(p: Pixels) -> f32 {
    p / px(1.)
}

const EPSILON: f32 = 0.01;

fn check(text: Arc<dyn PlatformTextSystem>, width: f32, height: f32, scale: f32) {
    let w = open(text, width, height, scale);
    let labels = tree(w);
    assert!(labels.contains("50000 requests"), "{width} × {height}");
    let gateway = natural(w, GATEWAY);
    let longer = natural(w, LONGER);
    // The platform shapes the gateway time in the bundled face.
    assert!(
        (gateway - bundled_width(GATEWAY.len())).abs() < 0.05,
        "{gateway} px is not the bundled record font"
    );
    let mut lines = Vec::new();
    for (i, row) in FIRST.iter().enumerate() {
        let cell = bounds(w, format!("history-time-{i}")).expect("visible time cell");
        let time = bounds(w, format!("history-time-text-{i}")).unwrap();
        let marker = bounds(w, format!("history-loss-{i}"));
        let loss = row.dropped.is_some() || row.gap.is_some();
        assert_eq!(marker.is_some(), loss, "row {i}");
        let shaped = if row.time == GATEWAY { gateway } else { longer };
        // Taffy gives the time its shaped width when it fits, and GPUI
        // truncates only text wider than its box.
        let complete = x(time.size.width) + EPSILON >= shaped;
        assert_eq!(
            complete,
            row.time == GATEWAY,
            "row {i} at {width} × {height}, scale {scale}: {} of {shaped} px",
            x(time.size.width)
        );
        assert!(
            time.right() <= cell.right() + px(EPSILON),
            "row {i} overflows"
        );
        match marker {
            Some(marker) => {
                assert_eq!(marker.left(), cell.left(), "row {i}");
                assert!(time.left() > marker.right(), "row {i} overlaps its marker");
                // One line: the marker sits within the time's line box.
                assert!(
                    marker.top() >= time.top() - px(EPSILON)
                        && marker.bottom() <= time.bottom() + px(EPSILON),
                    "row {i}: marker {marker:?} is not on the line {time:?}"
                );
            }
            // Times without a marker keep the cell's left edge.
            None => assert_eq!(time.left(), cell.left(), "row {i}"),
        }
        lines.push(format!(
            "row {i}: cell {:.2} px, marker {}, time {:.2} of {shaped:.2} px",
            x(cell.size.width),
            marker.map_or("none".into(), |m| format!("{:.2} px", x(m.size.width))),
            x(time.size.width),
        ));
    }
    columns(w, width);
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
    assert_eq!(count(LONGER, "Cell"), 2);
    assert!(count(GATEWAY, "Cell") >= 4);
    println!("{width} × {height} at scale {scale}:");
    for line in lines {
        println!("  {line}");
    }
}

fn main() {
    // `initialize` registers the bundled fonts, as the launcher does.
    let text = gpui_kit::platform::current_platform(true).text_system();
    // Wide enough for every column, then the default and the smallest window.
    for (width, height) in [(1600., 640.), (960., 640.), (800., 540.)] {
        for scale in [1., 2.] {
            check(text.clone(), width, height, scale);
        }
    }
    println!("gateway_and_longer_times_fit_their_column ... ok");
}
