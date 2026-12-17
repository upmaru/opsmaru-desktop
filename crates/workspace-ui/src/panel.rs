use super::*;
use gpui_kit::{
    StyleRefinement,
    component::{
        Icon, IconName, Sizable,
        alert::Alert,
        description_list::DescriptionList,
        group_box::{GroupBox, GroupBoxVariants},
        live_region::LiveRegion,
        tag::Tag,
    },
};
use theme::Pair;

struct Status {
    connection: &'static str,
    message: &'static str,
    health: &'static str,
    freshness: &'static str,
    tone: Pair,
    icon: IconName,
}

impl Status {
    fn new(obs: &Observation, p: Palette) -> Self {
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
            Connection::Live => (p.current, IconName::CircleCheck),
            Connection::Denied | Connection::Incompatible => (p.denied, IconName::CircleX),
            Connection::Stale | Connection::Offline => (p.stale, IconName::TriangleAlert),
            _ => (
                Pair {
                    text: p.action,
                    fill: p.selection,
                },
                IconName::Info,
            ),
        };
        Self {
            connection,
            message,
            health,
            freshness,
            tone,
            icon,
        }
    }
}

fn fact(field: &'static str, value: &str) -> gpui_kit::AnyElement {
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
    pub(super) fn panel(&self, p: Palette) -> impl IntoElement + use<> {
        let obs = &self.observation;
        let status = Status::new(obs, p);
        let target = obs.snapshot().map_or("Unverified", |s| s.target.as_str());
        let scope = match obs.snapshot() {
            None => "Unavailable",
            Some(s) if s.access_history => "Status and access history",
            Some(_) => "Status only",
        };
        let health_label = if obs.freshness() == Freshness::Stale {
            "Last known health"
        } else {
            "Service health"
        };
        let announcement = format!(
            "{}. {health_label}: {}. Freshness: {}. {} {}",
            status.connection, status.health, status.freshness, status.message, self.detail
        );
        let tag = Tag::custom(
            rgb(status.tone.fill).into(),
            rgb(status.tone.text).into(),
            rgb(status.tone.fill).into(),
        )
        .rounded_full()
        .gap_1()
        .text_size(px(12.))
        .child(Icon::new(status.icon).small())
        .child(status.connection);
        let metric = |label, value: gpui_kit::AnyElement| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .items_start()
                .flex_1()
                .child(div().text_sm().text_color(rgb(p.secondary)).child(label))
                .child(value)
        };
        let summary = div()
            .debug_selector(|| "summary".into())
            .flex()
            .flex_col()
            .gap_3()
            .child(
                LiveRegion::new("workspace-status", announcement.trim().to_owned())
                    .absolute()
                    .size_0()
                    .overflow_hidden(),
            )
            .child(if self.page == 0 {
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .child(metric(
                        health_label,
                        div()
                            .text_size(px(theme::HEADING))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(status.health)
                            .into_any_element(),
                    ))
                    .child(metric("Connection", tag.into_any_element()))
                    .child(metric(
                        "Freshness",
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(status.tone.text))
                            .child(status.freshness)
                            .into_any_element(),
                    ))
            } else {
                div().flex().items_center().child(tag)
            })
            .child(div().text_color(rgb(p.secondary)).child(status.message))
            .when(!self.detail.is_empty(), |s| {
                s.child(div().child(self.detail.clone()))
            });
        let mut facts = DescriptionList::horizontal()
            .columns(1)
            .bordered(false)
            .label_width(px(150.))
            .item("Installation", fact("Installation", obs.installation()), 1)
            .item("Target", fact("Target", target), 1);
        if self.page == 1 {
            facts = facts
                .item(health_label, fact(health_label, status.health), 1)
                .item("Freshness", fact("Freshness", status.freshness), 1);
        }
        let facts = facts.item("Last verified scope", fact("Last verified scope", scope), 1);
        let group = |id| {
            GroupBox::new().id(id).fill().flex_shrink_0().content_style(
                StyleRefinement::default()
                    .rounded(px(theme::CARD_RADIUS))
                    .border_1()
                    .border_color(rgb(p.divider)),
            )
        };
        div()
            .id("workspace-panel")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .p(px(theme::GUTTER))
            .gap(px(theme::GAP))
            .child(
                div()
                    .id("page")
                    .role(Role::Heading)
                    .aria_label(TABS[self.page])
                    .aria_level(1)
                    .flex_shrink_0()
                    .text_size(px(theme::TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(TABS[self.page]),
            )
            .when(self.removed, |s| {
                s.child(
                    Alert::info(
                        "removed",
                        "History is unavailable for this installation. Showing Overview.",
                    )
                    .small(),
                )
            })
            .child(group("health").child(summary))
            .child(group("identity").child(facts))
    }
}
