//! What the cards over the window look like: the one with the request of an
//! agent, and the one that changes a project. Each has its own words, controls
//! and rules, and only their measures and plain parts are here.
use crate::{
    parts::shadow,
    theme::{self, Pair, Palette},
};
use gpui_kit::{
    App, Context, Div, FontWeight, IntoElement, Role, ScrollHandle, SharedString, Stateful,
    assets::IconName,
    canvas,
    component::{Icon, Theme},
    div,
    prelude::*,
    px, rgb, rgba,
};

pub(crate) mod picture;

pub(crate) const WIDTH: f32 = 540.;
/// Beside what the card shows.
pub(crate) const SIDE: f32 = 24.;
/// Between the picture and the question.
pub(crate) const BESIDE: f32 = 16.;
const RADIUS: f32 = 24.;
/// Around the card in the window.
const AROUND: f32 = 20.;
/// Behind the card.
const VEIL: u32 = 0x0b122440;
/// A box and a point have their icon here, and their text after it.
pub(crate) const ICON: f32 = 16.;
/// The line and the space above what never scrolls, while the middle does.
const ABOVE: f32 = 12.;

/// `ask` and `ask-tint`, in Light and in Dark. Only the cards need them.
pub(crate) const ASK: [Pair; 2] = [
    Pair {
        text: 0x8a2fb0,
        fill: 0xf8eafd,
    },
    Pair {
        text: 0xe0a8f7,
        fill: 0x3a1d4b,
    },
];

pub(crate) fn ask(cx: &App) -> Pair {
    ASK[usize::from(Theme::global(cx).mode.is_dark())]
}

/// The card itself, without what it holds.
pub(crate) fn sheet(id: &'static str, width: f32, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::Dialog)
        .relative()
        .flex()
        .flex_col()
        .w(px(width))
        .max_w_full()
        .max_h_full()
        .min_h_0()
        .overflow_hidden()
        .rounded(px(RADIUS))
        .border_1()
        .border_color(rgb(p.divider))
        .bg(rgb(p.surface))
        // GPUI blurs twice as far as the design's number says.
        .shadow(vec![shadow(24., 40., 0x0b122452)])
        .text_color(rgb(p.text))
        .text_size(px(theme::CONTROL))
        .line_height(px(20.))
        .occlude()
}

/// The place of a card. Over the window it takes all of it, and a press beside
/// the card does nothing.
pub(crate) fn place(id: &'static str, over_window: bool) -> Stateful<Div> {
    let place = div()
        .id(id)
        .debug_selector(|| id.into())
        .flex()
        .flex_col()
        .items_center()
        .justify_center();
    match over_window {
        true => place
            .absolute()
            .inset_0()
            .p(px(AROUND))
            .bg(rgba(VEIL))
            .occlude(),
        false => place.max_h_full().min_h_0(),
    }
}

/// Everything between the top of the card and its buttons.
pub(crate) fn middle(id: &'static str, side: f32, scroll: &ScrollHandle) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(|| id.into())
        .flex()
        .flex_col()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(scroll)
        .px(px(side))
        .pt(px(30.))
        .pb(px(16.))
        .gap(px(14.))
}

/// A part below the middle. It has a line above it while the middle scrolls.
pub(crate) fn fixed(part: Div, side: f32, scrolls: bool, p: Palette) -> Div {
    part.flex_shrink_0().px(px(side)).when(scrolls, |s| {
        s.pt(px(ABOVE)).border_t_1().border_color(rgb(p.divider))
    })
}

/// Tells the card once its middle begins or ends to scroll. The line and the
/// space that this adds make the middle lower, and must not change the result.
pub(crate) fn measure<T: 'static>(
    scroll: &ScrollHandle,
    scrolls: bool,
    set: fn(&mut T, bool),
    cx: &mut Context<T>,
) -> impl IntoElement + use<T> {
    let (scroll, card) = (scroll.clone(), cx.entity().downgrade());
    canvas(
        move |_, window, cx| {
            let added = if scrolls { ABOVE + 1. } else { 0. };
            let now = f32::from(scroll.max_offset().y) > added + 0.5;
            if now != scrolls {
                window.defer(cx, move |_, cx| {
                    _ = card.update(cx, |card, cx| {
                        set(card, now);
                        cx.notify();
                    });
                });
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_0()
}

/// The picture, and the question with one line about it.
pub(crate) fn head(
    picture: impl IntoElement,
    question: impl IntoElement,
    about: Option<impl IntoElement>,
) -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(BESIDE))
        .child(picture)
        .child(div().flex_1().min_w_0().child(question).children(about))
}

/// The question at the top.
pub(crate) fn question(id: &'static str, said: String) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(said)
        .text_size(px(theme::TITLE))
        .line_height(px(25.))
        .font_weight(FontWeight::SEMIBOLD)
        // All of a long name is somewhere else: in the exact request, or on
        // the page behind the card.
        .line_clamp(3)
        .text_ellipsis()
}

pub(crate) fn paragraph(id: &'static str, text: String) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::Paragraph)
        .aria_label(text.clone())
        .flex_shrink_0()
        .child(text)
}

/// Above a part of the card.
pub(crate) fn title(id: &'static str, text: impl Into<SharedString>) -> impl IntoElement {
    let text = text.into();
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::Heading)
        .aria_level(3)
        .aria_label(text.clone())
        .mb(px(6.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

pub(crate) fn small(text: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .text_size(px(theme::RECORD))
        .line_height(px(18.))
        .text_color(rgb(p.secondary))
        .child(text.into())
}

/// An icon in the middle of the first line.
pub(crate) fn mark(icon: IconName, color: u32) -> Div {
    div()
        .flex_shrink_0()
        .h(px(20.))
        .flex()
        .items_center()
        .child(
            Icon::new(icon)
                .size(px(ICON))
                .flex_shrink_0()
                .text_color(rgb(color)),
        )
}

/// A box with what the owner has to know first. With `edges` a line marks it
/// too, because a fill alone does not with more contrast.
pub(crate) fn note(
    id: &'static str,
    said: String,
    tone: Pair,
    edges: bool,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::Group)
        .aria_label(said)
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(10.))
        .px(px(14.))
        .py(px(12.))
        .rounded(px(theme::CARD_RADIUS))
        .bg(rgb(tone.fill))
        .when(edges, |s| s.border_1().border_color(rgb(p.control)))
}

/// One thing in the box.
pub(crate) fn item(icon: IconName, title: String, text: String, tone: Pair) -> Div {
    div()
        .child(
            div()
                .flex()
                .gap(px(8.))
                .text_color(rgb(tone.text))
                .font_weight(FontWeight::SEMIBOLD)
                .child(mark(icon, tone.text))
                .child(div().flex_1().min_w_0().child(title)),
        )
        .when(!text.is_empty(), |s| {
            s.child(div().mt(px(2.)).pl(px(24.)).child(text))
        })
}

/// What a yes means, one line with an icon for each. `said` is for assistive
/// technology.
pub(crate) struct Point {
    pub icon: IconName,
    pub title: String,
    pub text: String,
    pub said: String,
}

/// `ids` are those of the list and of each point in it.
pub(crate) fn points(
    ids: [&'static str; 2],
    points: impl Iterator<Item = Point>,
    p: Palette,
) -> Stateful<Div> {
    let [list, one] = ids;
    div()
        .id(list)
        .role(Role::List)
        .aria_label("What this means")
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(10.))
        .children(points.enumerate().map(move |(i, point)| {
            let icon = Icon::new(point.icon).size(px(18.)).text_color(rgb(p.text));
            div()
                .id((one, i))
                .debug_selector(move || format!("{one}-{i}"))
                .role(Role::ListItem)
                .aria_label(point.said)
                .flex()
                .gap(px(12.))
                .child(div().flex_shrink_0().pt(px(2.)).child(icon))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(point.title))
                        .child(small(point.text, p)),
                )
        }))
}
