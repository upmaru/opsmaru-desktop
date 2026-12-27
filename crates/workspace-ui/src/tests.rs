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
    let places = ["Now", "History", "default", "other", "macus-containers"];
    places.contains(&label) || label.starts_with(crate::sidebar::this_mac())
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
