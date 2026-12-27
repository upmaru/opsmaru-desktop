//! What every page that scrolls needs: to bring the control with the focus into
//! view, and to move by the keys.
use crate::theme;
use gpui_kit::{
    App, Bounds, IntoElement, KeyDownEvent, Pixels, ScrollHandle, Window, canvas, point,
    prelude::*, px,
};

/// The room that a focus ring needs around a control in a part that clips.
pub(crate) const RING_GAP: f32 = 4.;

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
