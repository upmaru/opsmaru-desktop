use super::*;
use gpui_kit::{
    StyleRefinement,
    assets::IconName,
    component::group_box::{GroupBox, GroupBoxVariants},
};
use theme::Pair;

/// The one color a connection state shows, on its badge and its icons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tone {
    pub(super) text: u32,
    pub(super) fill: u32,
    pub(super) border: u32,
}

impl Tone {
    /// A state that is neither progress nor failure.
    pub(super) fn neutral(p: Palette) -> Self {
        Self {
            text: p.secondary,
            fill: p.sidebar,
            border: p.divider,
        }
    }

    /// The color of the icon beside the device. Only a status color is legible
    /// on glass, so a neutral icon follows its label, which is ink there.
    pub(super) fn on_sidebar(self, p: Palette, sidebar: &theme::Sidebar) -> u32 {
        if self == Self::neutral(p) {
            sidebar.label
        } else {
            self.text
        }
    }
}

impl From<Pair> for Tone {
    fn from(pair: Pair) -> Self {
        Self {
            text: pair.text,
            fill: pair.fill,
            border: pair.fill,
        }
    }
}

pub(super) struct Status {
    pub(super) target: String,
    pub(super) health_label: &'static str,
    pub(super) connection: &'static str,
    pub(super) message: &'static str,
    pub(super) health: &'static str,
    pub(super) tone: Tone,
    pub(super) icon: IconName,
}

impl Status {
    pub(super) fn new(obs: &Observation, p: Palette) -> Self {
        let (connection, message) = diagnostic(obs.connection());
        let health = obs.snapshot().map_or("Unknown", |s| match s.health {
            Health::Ready => "Ready",
            Health::Starting => "Starting",
            Health::Stopped => "Stopped",
            Health::Failed => "Failed",
        });
        let (tone, icon) = match obs.connection() {
            Connection::Live => (p.current.into(), IconName::CircleCheck),
            Connection::Connecting => (p.live.into(), IconName::Info),
            // Retained facts are still shown, so this is stale, not failed.
            Connection::Stale => (p.stale.into(), IconName::ClockAlert),
            Connection::Offline
            | Connection::Denied
            | Connection::Incompatible
            | Connection::Outdated => (p.denied.into(), IconName::CircleX),
            Connection::Missing | Connection::Unsupported => (Tone::neutral(p), IconName::Info),
        };
        let stale = obs.freshness() == Freshness::Stale;
        let target = match obs.snapshot() {
            Some(s) if stale => format!("Last known · {}", s.target),
            Some(s) => s.target.clone(),
            None => "Unverified".into(),
        };
        Self {
            health_label: if stale {
                "Last known health"
            } else {
                "Service health"
            },
            target,
            connection,
            message,
            health,
            tone,
            icon,
        }
    }
}

pub(super) fn group(id: &'static str, p: Palette) -> GroupBox {
    GroupBox::new().id(id).fill().flex_shrink_0().content_style(
        StyleRefinement::default()
            .rounded(px(theme::CARD_RADIUS))
            .border_1()
            .border_color(rgb(p.divider)),
    )
}

pub(super) fn section(name: &'static str) -> impl IntoElement {
    div()
        .id(name)
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(name)
        .debug_selector(|| name.to_owned())
        .flex_shrink_0()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(theme::HEADING))
        .child(name)
}

impl Workspace {
    /// Whether the pages have the choice of appearance. On Macus it is in
    /// Settings.
    pub(crate) fn offers_appearance(&self) -> bool {
        self.observation.product() != Product::Macus
    }

    /// The title and context of the open page, on the page's own surface. It
    /// stays outside the scrolled content. On Omacus, `Desktop` places the
    /// appearance selector in the space kept at its right.
    pub(super) fn header(&self, status: &Status, p: Palette, cx: &App) -> gpui_kit::AnyElement {
        // Now shows its heading with its content, which has the full width.
        if self.page == Page::Now {
            return div()
                .debug_selector(|| "context".into())
                .flex_shrink_0()
                .h(px(theme::HEADER))
                .into_any_element();
        }
        let title = self.title(cx);
        let selector = if self.embedded || !self.offers_appearance() {
            0.
        } else {
            theme::GAP + appearance::SELECTOR
        };
        div()
            .id("context")
            .debug_selector(|| "context".into())
            .role(Role::Group)
            .aria_label(format!(
                "Local workspace, {}, {}",
                label(self.page),
                status.target
            ))
            .flex()
            .flex_col()
            .flex_shrink_0()
            .justify_center()
            .h(px(theme::HEADER))
            .pl(px(theme::GUTTER))
            .pr(px(theme::GUTTER + selector))
            .child(
                // A row, so that the heading is as wide as its text. The label
                // keeps a shortened instance name whole.
                div().flex().child(
                    div()
                        .id("page")
                        .debug_selector(|| "page".into())
                        .role(Role::Heading)
                        .aria_label(title.clone())
                        .aria_level(1)
                        .min_w_0()
                        .truncate()
                        .text_size(px(theme::TITLE))
                        .line_height(px(26.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                ),
            )
            .child(
                // Workspace and the label above keep a shortened target whole.
                div()
                    .debug_selector(|| "subtitle".into())
                    .text_size(px(theme::SMALL))
                    .line_height(px(16.))
                    .text_color(rgb(p.secondary))
                    .truncate()
                    .child(format!("Local workspace · {}", status.target)),
            )
            .into_any_element()
    }

    /// Why the page that was open, or had focus, is no longer there.
    pub(super) fn removal(&self) -> Option<String> {
        let page = self.removed?;
        let place = match page {
            Page::Now => return None,
            Page::Map => "Map is",
            Page::Instances => "Instances are",
            Page::History => "History is",
        };
        Some(format!(
            "{place} unavailable for this installation. Showing Now."
        ))
    }

    /// The last verified scope.
    pub(super) fn scope(&self) -> &'static str {
        match self.observation.snapshot() {
            None => "Unavailable",
            Some(s) if s.access_history => "Status and access history",
            Some(_) => "Status only",
        }
    }

    /// What the state means, in a sentence.
    pub(super) fn explanation(&self, status: &Status) -> &'static str {
        let health = self.observation.snapshot().map(|s| s.health);
        match (self.observation.connection(), health) {
            (Connection::Live, Some(Health::Ready)) if self.detail.is_empty() => {
                if cfg!(target_os = "macos") {
                    "The local service is ready on this Mac."
                } else {
                    "The local service is ready on this device."
                }
            }
            _ => status.message,
        }
    }
}

#[cfg(test)]
#[path = "panel_tests.rs"]
mod tests;
