//! Small parts that several pages share.
use crate::{
    panel::Tone,
    theme::{self, Palette},
};
use gpui_kit::{FontWeight, Role, assets::IconName, component::Icon, div, prelude::*, px, rgb};

/// A state in words. The icon and color repeat it.
pub(super) struct Notice {
    pub(super) tone: Tone,
    pub(super) icon: IconName,
    title: &'static str,
    pub(super) body: String,
}

impl Notice {
    /// For the live region.
    pub(super) fn words(&self) -> String {
        format!("{}. {}", self.title, self.body).trim().to_owned()
    }
}

pub(super) fn notice(tone: Tone, icon: IconName, title: &'static str, body: &str) -> Notice {
    let body = body.to_owned();
    Notice {
        tone,
        icon,
        title,
        body,
    }
}

pub(super) fn heading(notice: &Notice) -> impl IntoElement + use<> {
    div()
        .id("instances-title")
        .debug_selector(|| "instances-title".into())
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(notice.title)
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_2()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(theme::HEADING))
        .child(
            div()
                .debug_selector(|| "instances-icon".into())
                .child(Icon::new(notice.icon).text_color(rgb(notice.tone.text))),
        )
        .child(notice.title)
}

pub(super) fn text(id: &'static str, text: &str, p: Palette) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::Group)
        .aria_label(text.to_owned())
        .min_w_0()
        .text_color(rgb(p.secondary))
        .child(text.to_owned())
}
