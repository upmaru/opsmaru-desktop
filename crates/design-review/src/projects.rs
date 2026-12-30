//! A project's page with its agents, limits and buttons, and the cards that change
//! them, with invented facts.
//! Nothing is drawn yet. The first scene is the app as it is today.
use gpui_kit::{AnyView, App, Window};

/// Each scene and the keys that reach it.
const SCENES: [(&str, &str); 1] = [("ProjectNow", "")];

pub fn scene(index: usize) -> Option<(&'static str, &'static str)> {
    SCENES.get(index).copied()
}

pub fn show(_: usize, window: &mut Window, cx: &mut App) -> AnyView {
    crate::sample::app(window, cx).into()
}
