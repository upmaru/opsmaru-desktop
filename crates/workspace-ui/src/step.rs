//! What the full-window steps of the first run share.
use crate::{
    scene,
    theme::{self, Palette},
};
use gpui_kit::{
    AnyElement, App, AvailableSpace, Context, Div, Entity, FocusHandle, FontWeight, Pixels, Rgba,
    Role, ScrollHandle, Size, Window,
    assets::IconName,
    base::{Progress, ProgressIndicator, ProgressTrack},
    canvas,
    component::{Icon, live_region::LiveRegion},
    div,
    prelude::*,
    px, relative, rgb, size,
};

/// The root of Connect and Ready, with what a screen reader hears. `id` is for
/// tests.
pub(crate) fn frame(id: &'static str, announcement: String, fill: Rgba, p: Palette) -> Div {
    div()
        .debug_selector(|| id.to_owned())
        .relative()
        .size_full()
        .bg(fill)
        .text_color(rgb(p.text))
        .text_size(px(theme::CONTROL))
        .child(
            LiveRegion::new((id, 0usize), announcement)
                .absolute()
                .size_0()
                .overflow_hidden(),
        )
}

// The page of the approved design: a picture, a heading, a sentence and the
// buttons, in the middle of the window.

/// The height of the approved page. A larger window has space around it.
const STAGE: f32 = 640.;
/// From the top of the page to the picture, which reaches below the title strip.
const ABOVE: f32 = 28.;
/// From the last button to the bottom of the page, with and without a picture.
const BELOW: [f32; 2] = [36., 24.];
/// A smaller picture would show the orb less than 96 px wide.
const SMALLEST: f32 = 196.;
/// The width of a sentence.
const SENTENCE: f32 = 500.;
/// A card on its own.
pub(crate) const CARD: f32 = 560.;
/// The widest that cards get beside each other.
pub(crate) const CARDS: f32 = 720.;

/// Draws a page that needs to know how much room it has.
pub(crate) fn fitted<T: 'static>(
    view: Entity<T>,
    draw: fn(&mut T, Size<Pixels>, &mut Window, &mut Context<T>) -> AnyElement,
) -> impl IntoElement {
    canvas(
        move |bounds, window, cx| {
            let mut page = view.update(cx, |view, cx| draw(view, bounds.size, window, cx));
            page.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
            page
        },
        |_, mut page, window, cx| page.paint(window, cx),
    )
    .size_full()
}

/// The height of something that can still change its place. Draw it again to
/// show it.
fn height(content: impl IntoElement, room: Size<Pixels>, window: &mut Window, cx: &mut App) -> f32 {
    let room = size(
        AvailableSpace::Definite(room.width),
        AvailableSpace::MinContent,
    );
    let mut content = content.into_any_element();
    content.layout_as_root(room, window, cx).height.into()
}

/// What a page shows below its picture.
pub(crate) struct Words {
    pub text: AnyElement,
    pub buttons: Option<AnyElement>,
}

impl Words {
    fn text(text: AnyElement) -> Div {
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .px(px(theme::GUTTER))
            .child(text)
    }

    fn buttons(buttons: Option<AnyElement>) -> Option<Div> {
        buttons.map(|buttons| {
            div()
                .w_full()
                .flex()
                .flex_shrink_0()
                .justify_center()
                .px(px(theme::GUTTER))
                .pt(px(theme::GUTTER))
                .child(buttons)
        })
    }
}

/// The page in a window of this size. The picture takes what the words leave,
/// and goes before they would have to. Words that do not fit scroll, and the
/// buttons stay in view. The words are drawn twice, first to measure them.
pub(crate) fn stage<T: 'static>(
    view: &mut T,
    room: Size<Pixels>,
    picture: Option<scene::Step>,
    scroll: &ScrollHandle,
    window: &mut Window,
    cx: &mut Context<T>,
    words: fn(&mut T, &mut Window, &mut Context<T>) -> Words,
) -> AnyElement {
    let p = theme::palette(cx);
    let first = words(view, window, cx);
    let text = height(Words::text(first.text), room, window, cx);
    let buttons = Words::buttons(first.buttons);
    let buttons = buttons.map_or(0., |buttons| height(buttons, room, window, cx));
    let full = f32::from(room.height);
    let free = full - ABOVE - BELOW[0] - text - buttons;
    let picture = picture.filter(|_| free >= SMALLEST);
    let (above, below) = match picture {
        Some(_) => (ABOVE, BELOW[0]),
        None => (theme::HEADER, BELOW[1]),
    };
    let scrolls = full - above - below < text + buttons;
    let Words { text, buttons } = words(view, window, cx);
    div()
        .size_full()
        .flex()
        .flex_col()
        .justify_center()
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .min_h_0()
                .max_h_full()
                .pt(px(above))
                .pb(px(below))
                .when(picture.is_some(), |page| page.min_h(px(STAGE.min(full))))
                .children(picture.map(|step| illustration(step, free)))
                .when(picture.is_some(), |page| page.child(div().flex_1()))
                .child(
                    div()
                        .id("step-scroll")
                        .w_full()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(scroll)
                        .child(Words::text(text)),
                )
                .children(Words::buttons(buttons).map(|buttons| {
                    buttons.when(scrolls, |buttons| {
                        buttons.border_t_1().border_color(rgb(p.control))
                    })
                })),
        )
        .into_any_element()
}

/// The picture, no higher than this. Its shadow is larger than the picture and
/// needs room below, which other things may cover.
fn illustration(step: scene::Step, height: f32) -> impl IntoElement {
    const SHADOW: f32 = 60.;
    let [width, full] = scene::Setup::SIZE;
    let height = height.min(full);
    // The width decides the size of the drawing.
    let sides = if height < full { 0. } else { SHADOW };
    div()
        .debug_selector(|| "setup-picture".into())
        .relative()
        .flex_shrink_0()
        .w(px(width * height / full))
        .h(px(height))
        .child(
            div()
                .absolute()
                .top(px(-SHADOW))
                .bottom(px(-SHADOW))
                .left(px(-sides))
                .right(px(-sides))
                .child(scene::Setup::new("setup-scene", step)),
        )
}

/// The heading of a page, with the focus when the page opens.
pub(crate) fn headline(
    id: &'static str,
    heading: &'static str,
    focus: &FocusHandle,
) -> impl IntoElement + use<> {
    div()
        .id(id)
        .debug_selector(|| id.to_owned())
        .track_focus(focus)
        .role(Role::Heading)
        .aria_level(1)
        .aria_label(heading)
        .max_w(px(SENTENCE))
        .text_center()
        .text_size(px(26.))
        .line_height(px(31.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(heading)
}

/// A sentence in the middle. It is `ink`, because the page can be translucent.
pub(crate) fn sentence(id: &'static str, text: impl Into<String>) -> impl IntoElement {
    let text = text.into();
    div()
        .id(id)
        .debug_selector(|| id.to_owned())
        .role(Role::Paragraph)
        .aria_label(text.clone())
        .max_w(px(SENTENCE))
        .text_center()
        .whitespace_normal()
        .text_size(px(theme::CONTROL))
        .line_height(px(20.))
        .child(text)
}

/// A short line in the middle, smaller than a sentence.
pub(crate) fn small(id: &'static str, text: impl Into<String>) -> impl IntoElement {
    let text = text.into();
    div()
        .id(id)
        .debug_selector(|| id.to_owned())
        .role(Role::Paragraph)
        .aria_label(text.clone())
        .max_w(px(SENTENCE))
        .text_center()
        .text_size(px(theme::SMALL))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .child(text)
}

/// Solid ground for figures, steps and failures.
pub(crate) fn card(p: Palette) -> Div {
    div()
        .rounded(px(theme::CARD_RADIUS))
        .border_1()
        .border_color(rgb(p.divider))
        .bg(rgb(p.surface))
        .px(px(15.))
        .py(px(7.))
        .text_size(px(theme::CONTROL))
        .line_height(px(20.))
}

/// The icon of a state and the switch of Ready take this much in a card, so
/// that all text in it starts at one line.
const MARK: f32 = 36.;
pub(crate) const MARK_GAP: f32 = 8.;
pub(crate) const INDENT: f32 = MARK + MARK_GAP;

/// A state in a card: its icon, its name as a heading, what it means, and what
/// the owner can do about it at the right.
pub(crate) fn state(
    id: &'static str,
    (icon, color): (IconName, u32),
    title: &'static str,
    body: Option<AnyElement>,
    buttons: Option<AnyElement>,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(theme::GAP))
        .py(px(6.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .id(id)
                        .debug_selector(|| id.to_owned())
                        .role(Role::Heading)
                        .aria_level(2)
                        .aria_label(title)
                        .flex()
                        .items_center()
                        .gap(px(MARK_GAP))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(
                            div()
                                .w(px(MARK))
                                .flex()
                                .justify_center()
                                .child(Icon::new(icon).size(px(16.)).text_color(rgb(color))),
                        )
                        .child(title),
                )
                .children(body.map(|body| div().pl(px(INDENT)).child(body))),
        )
        .children(buttons)
}

/// An explanation in a card. Only there, because it is not `ink`.
pub(crate) fn note(id: &'static str, text: impl Into<String>, p: Palette) -> impl IntoElement {
    let text = text.into();
    div()
        .id(id)
        .debug_selector(|| id.to_owned())
        .role(Role::Paragraph)
        .aria_label(text.clone())
        .text_size(px(theme::RECORD))
        .line_height(px(18.))
        .text_color(rgb(p.secondary))
        .whitespace_normal()
        .child(text)
}

/// What the fill of a bar stands on. With increased contrast the usual color is
/// too close to the fill.
fn track(p: Palette) -> u32 {
    let clear = theme::contrast(p.live.text, p.divider) >= 3.;
    if clear { p.divider } else { p.surface }
}

/// How much is done, in percent. The page says it in words too.
pub(crate) fn progress(
    id: &'static str,
    label: &'static str,
    percent: f32,
    p: Palette,
) -> impl IntoElement {
    let track = track(p);
    Progress::new(id)
        .value(percent)
        .accessibility_label(label)
        .relative()
        .w_full()
        .h(px(6.))
        .child(
            ProgressTrack::new()
                .absolute()
                .size_full()
                .rounded_full()
                .bg(rgb(track))
                .when(track != p.divider, |track| {
                    track.border_1().border_color(rgb(p.divider))
                }),
        )
        .child(
            ProgressIndicator::new()
                .absolute()
                .top_0()
                .left_0()
                .h_full()
                .w(relative(percent / 100.))
                .rounded_full()
                .bg(rgb(p.live.text)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Material;
    use gpui_kit::{
        TestAppContext,
        component::theme::{Theme, ThemeMode},
    };

    #[gpui_kit::test]
    fn the_fill_of_a_bar_stands_out_from_its_track(cx: &mut TestAppContext) {
        cx.update(|cx| {
            for material in [Material::Solid, Material::Frosted, Material::Contrast] {
                cx.set_global(material);
                crate::initialize(cx);
                for mode in [ThemeMode::Light, ThemeMode::Dark] {
                    Theme::change(mode, None, cx);
                    let p = theme::palette(cx);
                    let found = theme::contrast(p.live.text, track(p));
                    assert!(found >= 3., "{material:?} {mode:?}: {found}");
                }
            }
        });
    }
}
