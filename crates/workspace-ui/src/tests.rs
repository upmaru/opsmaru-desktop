//! What the tests of several files share.
use gpui_kit::VisualTestContext;
use observation::{Event, Observation, Product};

pub(super) fn observe(event: Event) -> Observation {
    let mut obs = Observation::new(Product::Macus, "Test installation");
    let generation = obs.begin();
    assert!(obs.apply(&generation, event));
    obs
}

pub(super) fn tree(cx: &mut VisualTestContext) -> String {
    cx.run_until_parked();
    cx.update(|window, app| {
        window.draw(app).clear(app);
        window.debug_a11y_tree_json().expect("accessibility tree")
    })
}

pub(super) fn activate(window: &mut VisualTestContext, key: &str) {
    use gpui_kit::{KeyDownEvent, KeyUpEvent, Keystroke};
    let keystroke =
        window.update(|_, cx| Keystroke::parse_with_os(key, cx.platform_info().os).unwrap());
    window.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    window.simulate_event(KeyUpEvent { keystroke });
    window.run_until_parked();
}

/// A button of the sidebar of Macus, with the projects that the tests use.
pub(super) fn in_sidebar(label: &str) -> bool {
    let places = [
        "Now",
        "Map",
        "History",
        "Find",
        "default",
        "other",
        "macus-containers",
    ];
    places.contains(&label) || label.starts_with(crate::sidebar::this_mac())
}

pub(super) fn nodes(tree: &str) -> Vec<serde_json::Value> {
    let dump: serde_json::Value = serde_json::from_str(tree).unwrap();
    let nodes = dump["nodes"].as_object().unwrap();
    nodes.values().map(|node| node["aria"].clone()).collect()
}

pub(super) fn labels(tree: &str, role: &str) -> Vec<String> {
    let nodes = nodes(tree).into_iter().filter(|node| node["role"] == role);
    nodes
        .map(|node| node["label"].as_str().unwrap_or_default().to_owned())
        .collect()
}

/// What the one live region of the window says.
pub(super) fn announced(tree: &str) -> String {
    let live = labels(tree, "Status");
    assert_eq!(live.len(), 1, "{live:?}");
    live[0].clone()
}

/// The buttons other than the pages. Each one takes a press from assistive
/// technology, which GPUI turns into a click on its center.
pub(super) fn buttons(tree: &str) -> Vec<String> {
    let nodes = nodes(tree).into_iter().filter(|n| n["role"] == "Button");
    assert!(nodes.clone().all(|node| !node["on_action"].is_null()));
    let mut buttons = labels(tree, "Button");
    buttons.retain(|b| !in_sidebar(b));
    buttons
}

pub(super) fn sample_row(
    id: &str,
    method: &str,
    path: &str,
) -> std::sync::Arc<observation::Request> {
    observation::RequestFields {
        id: id.into(),
        method: Some(method.into()),
        path: Some(path.into()),
        ..Default::default()
    }
    .into_shared()
}
