//! What the full-window steps of the first run share.
use crate::theme::{self, Palette};
use gpui_kit::{
    AnyElement, App, Bounds, Context, Div, FocusHandle, FontWeight, KeyDownEvent, Pixels, Role,
    ScrollHandle, Window, canvas,
    component::{
        Disableable, FocusableExt,
        button::{Button, ButtonVariants},
        live_region::LiveRegion,
    },
    div, point,
    prelude::*,
    px, rgb,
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
