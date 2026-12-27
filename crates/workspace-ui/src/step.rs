//! What the full-window steps of the first run share.
use crate::{
    scene,
    theme::{self, Palette},
};
use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, Context, Div, Entity, FocusHandle, FontWeight,
    KeyDownEvent, Pixels, Role, ScrollHandle, Size, Window,
    base::{Progress, ProgressIndicator, ProgressTrack},
    canvas,
    component::{
        Disableable, FocusableExt,
        button::{Button, ButtonVariants},
        live_region::LiveRegion,
    },
    div, point,
    prelude::*,
    px, relative, rgb, size,
};

/// The width of the text, however wide the window.
pub(crate) const COLUMN: f32 = 600.;
pub(crate) const RING_GAP: f32 = 4.;

/// A step below the strip that moves the window. `id` is for tests.
pub(crate) fn frame(id: &'static str, announcement: String) -> Div {
    div()
        .debug_selector(|| id.to_owned())
        .size_full()
        .flex()
        .flex_col()
        .text_size(px(theme::CONTROL))
        .child(
            LiveRegion::new((id, 0usize), announcement)
                .absolute()
                .size_0()
                .overflow_hidden(),
        )
        .child(div().flex_shrink_0().h(px(theme::HEADER)))
}

/// The part between the title strip and the buttons, which scrolls.
pub(crate) fn page(scroll: &ScrollHandle, content: impl IntoElement) -> impl IntoElement {
    div()
        .id("step-scroll")
        .flex()
        .flex_col()
        .items_center()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(scroll)
        .px(px(theme::GUTTER))
        .pb(px(theme::GUTTER))
        .child(content)
}

/// The buttons, which stay below the page.
pub(crate) fn bar(p: Palette, buttons: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .flex()
        .justify_center()
        .flex_shrink_0()
        .border_t_1()
        .border_color(rgb(p.divider))
        .px(px(theme::GUTTER))
        .py(px(theme::GAP))
        .child(
            div()
                .w_full()
                .max_w(px(COLUMN))
                .flex()
                .items_center()
                .gap_2()
                .children(buttons),
        )
}

pub(crate) fn column() -> Div {
    div()
        .w_full()
        .max_w(px(COLUMN))
        .flex()
        .flex_col()
        .gap(px(theme::GAP))
}

/// Has the focus when a step opens, so that a screen reader starts here.
pub(crate) fn title(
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
        .text_size(px(theme::TITLE))
        .line_height(px(26.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(heading)
}

pub(crate) fn paragraph(id: &'static str, text: impl Into<String>, p: Palette) -> impl IntoElement {
    let text = text.into();
    div()
        .id(id)
        .debug_selector(|| id.to_owned())
        .role(Role::Paragraph)
        .aria_label(text.clone())
        .text_color(rgb(p.secondary))
        .whitespace_normal()
        .child(text)
}

/// The one filled button of a place.
pub(crate) struct Primary {
    pub id: &'static str,
    pub label: &'static str,
    pub loading: bool,
    pub disabled: bool,
}

impl Primary {
    pub fn draw<T: 'static>(
        self,
        focus: &FocusHandle,
        press: fn(&mut T, &mut Window, &mut Context<T>),
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> AnyElement {
        let id = self.id;
        div()
            .debug_selector(|| id.to_owned())
            .relative()
            // The ring goes around the fill, on the page behind it.
            .m(px(-RING_GAP))
            .p(px(RING_GAP))
            .children(theme::focus_ring(focus, window, cx))
            .child(
                Button::new(id)
                    .label(self.label)
                    .primary()
                    .loading(self.loading)
                    .disabled(self.disabled)
                    .track_focus(focus)
                    // A filled button has no border for Kit's ring to color.
                    .focus_ring(false)
                    .on_click(cx.listener(move |this, _, w, cx| press(this, w, cx))),
            )
            .into_any_element()
    }
}

/// Fills the positioned element around it, and scrolls the page until that
/// element is whole. The room for the focus ring counts too.
pub(crate) fn bring_into_view(scroll: &ScrollHandle) -> impl IntoElement + use<> {
    let scroll = scroll.clone();
    let measure = move |element: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
        let page = scroll.bounds();
        let room = px(theme::GAP);
        let below = element.bottom() + room - page.bottom();
        let above = page.top() + room - element.top();
        let by = match () {
            _ if above > px(0.) => above,
            _ if below > px(0.) => -below,
            _ => return,
        };
        let y = (scroll.offset().y + by).clamp(-scroll.max_offset().y, px(0.));
        // This runs while the window draws. Draw it again afterwards.
        window.defer(cx, move |window, _| {
            scroll.set_offset(point(px(0.), y));
            window.refresh();
        });
    };
    canvas(measure, |_, _, _, _| {})
        .absolute()
        .top_0()
        .left_0()
        .size_full()
}

/// Whether the key moved the page.
pub(crate) fn scroll_by_key(scroll: &ScrollHandle, event: &KeyDownEvent) -> bool {
    let offset = scroll.offset();
    let height = scroll.bounds().size.height;
    let bottom = -scroll.max_offset().y;
    let y = match event.keystroke.key.as_str() {
        "pageup" => offset.y + height,
        "pagedown" => offset.y - height,
        "home" => px(0.),
        "end" => bottom,
        _ => return false,
    };
    scroll.set_offset(point(px(0.), y.clamp(bottom, px(0.))));
    true
}

// The page of the approved design: a picture, a heading, a sentence and the
// buttons, in the middle of the window. Welcome, the review and Setting up use
// it. Connect and Ready still have the page above.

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
/// The widest that cards get.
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
    words: fn(&mut T, &mut Context<T>) -> Words,
) -> AnyElement {
    let p = theme::palette(cx);
    let first = words(view, cx);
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
    let Words { text, buttons } = words(view, cx);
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
