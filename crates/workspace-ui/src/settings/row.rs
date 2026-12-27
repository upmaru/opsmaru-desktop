//! The rounded groups of Settings, and their rows.
use crate::theme::{self, Palette};
use gpui_kit::{
    AnyElement, FontWeight, IntoElement, Role, SharedString, assets::IconName, component::Icon,
    div, prelude::*, px, rgb,
};

/// A line in a group: what it is about, what there is to say about it, and a
/// value or a control at the right.
pub(super) struct Row {
    id: &'static str,
    title: SharedString,
    icon: Option<(IconName, u32)>,
    /// Below the title, and whether it is as strong as the title.
    notes: Vec<(SharedString, bool)>,
    value: Option<SharedString>,
    /// The value is said, because the side shows it.
    beside: bool,
    side: Option<AnyElement>,
}

impl Row {
    pub(super) fn new(id: &'static str, title: impl Into<SharedString>) -> Self {
        Self {
            id,
            title: title.into(),
            icon: None,
            notes: Vec::new(),
            value: None,
            beside: false,
            side: None,
        }
    }

    /// The icon and its color repeat what the title says.
    pub(super) fn icon(mut self, icon: IconName, color: u32) -> Self {
        self.icon = Some((icon, color));
        self
    }

    pub(super) fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.notes.push((note.into(), false));
        self
    }

    /// News that the owner should not miss.
    pub(super) fn strong(mut self, note: impl Into<SharedString>) -> Self {
        self.notes.push((note.into(), true));
        self
    }

    pub(super) fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// A value that the control at the right shows.
    pub(super) fn beside(mut self, value: &'static str) -> Self {
        self.beside = true;
        self.value(value)
    }

    pub(super) fn side(mut self, side: impl IntoElement) -> Self {
        self.side = Some(side.into_any_element());
        self
    }

    fn words(&self) -> String {
        let value = self.value.iter();
        let notes = self.notes.iter().map(|(note, _)| note);
        let said: Vec<_> = value.chain(notes).map(|text| text.to_string()).collect();
        format!("{}: {}", self.title, said.join(". ").replace(".. ", ". "))
    }

    fn draw(self, first: bool, p: Palette) -> impl IntoElement {
        let id = self.id;
        let words = self.words();
        div()
            .debug_selector(|| id.into())
            .flex()
            .items_center()
            .gap(px(12.))
            .min_h(px(44.))
            .py(px(6.))
            .pl(px(14.))
            .pr(px(8.))
            .when(!first, |s| s.border_t_1().border_color(rgb(p.divider)))
            .children(self.icon.map(|(icon, color)| {
                Icon::new(icon)
                    .size(px(16.))
                    .flex_shrink_0()
                    .text_color(rgb(color))
            }))
            .child(
                div()
                    .id(id)
                    .role(Role::Group)
                    .aria_label(words)
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(12.))
                    .child(div().flex_1().min_w_0().child(self.title).children(
                        self.notes.into_iter().map(|(note, strong)| {
                            div()
                                .text_size(px(theme::RECORD))
                                .line_height(px(18.))
                                .when(!strong, |s| s.text_color(rgb(p.secondary)))
                                .child(note)
                        }),
                    ))
                    .children(
                        self.value
                            .filter(|_| !self.beside)
                            .map(|value| div().flex_shrink_0().pr(px(6.)).child(value)),
                    ),
            )
            .children(self.side)
    }
}

pub(super) fn group(
    title: &'static str,
    rows: impl IntoIterator<Item = Row>,
    p: Palette,
) -> AnyElement {
    let rows = rows.into_iter().enumerate();
    div()
        .flex_shrink_0()
        .child(
            div()
                .id(title)
                .debug_selector(|| title.into())
                .role(Role::Heading)
                .aria_level(2)
                .aria_label(title)
                .ml(px(4.))
                .mb(px(6.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .debug_selector(|| format!("group-{title}"))
                .rounded(px(theme::CARD_RADIUS))
                .border_1()
                .border_color(rgb(p.divider))
                .bg(rgb(p.sidebar))
                .overflow_hidden()
                .children(rows.map(|(i, row)| row.draw(i == 0, p))),
        )
        .into_any_element()
}

/// What holds for the group above.
pub(super) fn footnote(id: &'static str, text: &'static str, p: Palette) -> AnyElement {
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::Paragraph)
        .aria_label(text)
        .flex_shrink_0()
        .px(px(4.))
        .text_color(rgb(p.secondary))
        .child(text)
        .into_any_element()
}
