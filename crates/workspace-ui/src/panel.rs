use super::*;
use gpui_kit::{
    StyleRefinement,
    assets::IconName,
    component::{
        Icon, Sizable,
        alert::Alert,
        button::Button,
        description_list::DescriptionList,
        group_box::{GroupBox, GroupBoxVariants},
        tag::Tag,
    },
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
    freshness: &'static str,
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
        let freshness = match obs.freshness() {
            Freshness::Current => "Current",
            Freshness::Stale => "Stale",
            Freshness::Unavailable => "Unavailable",
        };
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
            freshness,
            tone,
            icon,
        }
    }

    fn badge(&self) -> impl IntoElement + use<> {
        let tag = Tag::custom(
            rgb(self.tone.fill).into(),
            rgb(self.tone.text).into(),
            rgb(self.tone.border).into(),
        )
        .rounded_full()
        .gap_1()
        .text_size(px(12.))
        .child(
            div()
                .debug_selector(|| "badge-icon".into())
                .child(Icon::new(self.icon).small()),
        )
        .child(self.connection);
        div()
            .debug_selector(|| "connection-badge".into())
            .flex_shrink_0()
            .child(tag)
    }

    fn readings(&self, p: Palette) -> impl IntoElement + use<> {
        let reading = |label: &'static str, value: &'static str, icon: Icon, color: u32| {
            div()
                .id(label)
                .role(Role::Group)
                .aria_label(format!("{label}: {value}"))
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_color(rgb(p.secondary))
                        .child(icon.small())
                        .child(div().text_size(px(theme::SMALL)).child(label)),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(theme::HEADING))
                        .text_color(rgb(color))
                        .child(value),
                )
        };
        let rule = || div().w_px().bg(rgb(p.divider));
        div()
            .debug_selector(|| "summary".into())
            .flex()
            .gap_3()
            .child(reading(
                self.health_label,
                self.health,
                Icon::new(IconName::LayoutDashboard),
                p.text,
            ))
            .child(rule())
            .child(reading(
                "Connection",
                self.connection,
                Icon::new(IconName::Globe),
                p.text,
            ))
            .child(rule())
            .child(reading(
                "Freshness",
                self.freshness,
                Icon::new(IconName::RefreshCw).text_color(rgb(self.tone.text)),
                self.tone.text,
            ))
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

pub(super) fn fact(field: &'static str, value: &str) -> gpui_kit::AnyElement {
    div()
        .id(field)
        .role(Role::Group)
        .aria_label(format!("{field}: {value}"))
        .debug_selector(|| field.to_owned())
        .min_w_0()
        .whitespace_normal()
        .child(value.to_owned())
        .into_any_element()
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
            Page::Instances => "Instances are",
            Page::History => "History is",
            _ => &format!("{} is", label(page)),
        };
        let shown = label(home(self.observation.product()));
        Some(format!(
            "{place} unavailable for this installation. Showing {shown}."
        ))
    }

    fn inspect(&self, cx: &Context<Self>, p: Palette) -> impl IntoElement + use<> {
        let card = |index: usize,
                    page: Page,
                    icon: IconName,
                    description: &'static str,
                    action: &'static str| {
            let button = Button::new(action)
                .label(action)
                .small()
                .outline()
                .track_focus(&self.inspect[index - 1])
                .on_click(cx.listener(move |this, _, w, cx| this.select(page, w, cx)));
            div()
                .debug_selector(|| format!("card-{index}"))
                .flex_1()
                .min_w(px(280.))
                .child(
                    group(action, p).child(
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(Icon::new(icon).text_color(rgb(p.text)))
                                    .child(
                                        div().font_weight(FontWeight::SEMIBOLD).child(label(page)),
                                    ),
                            )
                            .child(div().text_color(rgb(p.secondary)).child(description))
                            .child(div().debug_selector(|| action.to_owned()).child(button)),
                    ),
                )
        };
        div()
            .flex()
            .flex_shrink_0()
            .flex_wrap()
            .gap(px(theme::GAP))
            .child(card(
                1,
                Page::Connection,
                IconName::Globe,
                "Check the local service and its access scope.",
                "View connection",
            ))
            .when(self.pages().contains(&Page::History), |row| {
                row.child(card(
                    2,
                    Page::History,
                    IconName::RotateCcwClock,
                    "Review requests recorded on this Mac.",
                    "View history",
                ))
            })
    }

    /// What the workspace's live region says on Overview and Connection.
    pub(super) fn announcement(&self, status: &Status) -> String {
        let text = format!(
            "{}. {}: {}. Freshness: {}. {} {}",
            status.connection,
            status.health_label,
            status.health,
            status.freshness,
            status.message,
            self.detail
        );
        text.trim().to_owned()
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

    pub(super) fn panel(
        &self,
        status: &Status,
        p: Palette,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let obs = &self.observation;
        let scope = self.scope();
        let explanation = match self.page {
            Page::Overview => self.explanation(status),
            _ => status.message,
        };
        let message = div()
            .flex()
            .flex_col()
            .gap_1()
            .text_color(rgb(p.secondary))
            .child(explanation)
            .when(!self.detail.is_empty(), |s| {
                s.child(div().text_color(rgb(p.text)).child(self.detail.clone()))
            });
        let mut facts = DescriptionList::horizontal()
            .columns(1)
            .bordered(false)
            .label_width(px(150.))
            .item("Installation", fact("Installation", obs.installation()), 1)
            .item("Target", fact("Target", &status.target), 1);
        if self.page == Page::Connection {
            facts = facts
                .item(
                    status.health_label,
                    fact(status.health_label, status.health),
                    1,
                )
                .item("Freshness", fact("Freshness", status.freshness), 1);
        }
        let facts = facts.item("Last verified scope", fact("Last verified scope", scope), 1);
        let page = div()
            .id("workspace-panel")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .p(px(theme::GUTTER))
            .gap(px(theme::GAP));
        if self.page == Page::Connection {
            return page
                .child(
                    group("health", p)
                        .child(
                            div()
                                .debug_selector(|| "summary".into())
                                .flex()
                                .items_center()
                                .child(status.badge()),
                        )
                        .child(message),
                )
                .child(group("identity", p).child(facts));
        }
        page.child(
            div()
                .flex()
                .flex_shrink_0()
                .items_start()
                .gap(px(theme::GAP))
                .child(message.flex_1().min_w_0())
                .child(status.badge()),
        )
        .children(self.location_warning())
        .when_some(self.removal(), |s, message| {
            s.child(Alert::info("removed", message).small())
        })
        .child(group("health", p).child(status.readings(p)))
        .child(section("Workspace"))
        .child(group("identity", p).child(facts))
        .child(section("Inspect"))
        .child(self.inspect(cx, p))
        .children(self.installation_section(p, cx))
    }
}

#[cfg(test)]
#[path = "panel_tests.rs"]
mod tests;
