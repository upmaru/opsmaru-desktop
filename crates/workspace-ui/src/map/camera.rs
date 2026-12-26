//! Which part of the map is in view, and how large.
use super::layout::CARD;
use gpui_kit::{Bounds, Edges, Pixels, Point, Size, point, px, size};

/// As in the approved design.
pub(super) const ZOOM: std::ops::RangeInclusive<f32> = 0.6..=2.5;
pub(super) const STEP: f32 = 1.2;
/// Fitting never makes the text smaller than this. What does not fit then is
/// reached by moving the map.
const SMALLEST_FIT: f32 = 0.85;
/// Around the map when it is fitted, and around an item that comes into view.
pub(super) const MARGIN: Pixels = px(20.);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Camera {
    /// Where the middle of the host is, from the top left of the view.
    pub pan: Point<Pixels>,
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            pan: Point::default(),
            zoom: 1.,
        }
    }
}

impl Camera {
    pub(super) fn at(self, place: Point<Pixels>) -> Point<Pixels> {
        self.pan + place * self.zoom
    }

    pub(super) fn bounds(self, on_map: Bounds<Pixels>) -> Bounds<Pixels> {
        Bounds::new(self.at(on_map.origin), scaled(on_map.size, self.zoom))
    }

    /// Zoom while the place under `fixed` stays there.
    pub(super) fn zoom_to(&mut self, zoom: f32, fixed: Point<Pixels>) {
        // Not a number would never recover.
        if !zoom.is_finite() {
            return;
        }
        let zoom = zoom.clamp(*ZOOM.start(), *ZOOM.end());
        self.pan = fixed + (self.pan - fixed) * (zoom / self.zoom);
        self.zoom = zoom;
    }

    /// Show everything, or as much as stays readable: then from the left, and
    /// around the host.
    pub(super) fn fit(content: Bounds<Pixels>, view: Bounds<Pixels>) -> Self {
        let room = view.size - size(MARGIN * 2., MARGIN * 2.);
        let across = room.width / content.size.width;
        let down = room.height / content.size.height;
        let zoom = across.min(down).clamp(SMALLEST_FIT, 1.);
        let whole = scaled(content.size, zoom);
        let middle = view.center() - content.center() * zoom;
        let x = match whole.width <= room.width {
            true => middle.x,
            false => view.left() + MARGIN - content.left() * zoom,
        };
        let y = match whole.height <= room.height {
            true => middle.y,
            false => view.center().y,
        };
        Self {
            pan: point(x, y),
            zoom,
        }
    }

    /// Move as little as needed for the card to be in view, and not below
    /// `cover`, which floats over the bottom right.
    pub(super) fn reveal(
        &mut self,
        center: Point<Pixels>,
        view: Bounds<Pixels>,
        cover: Option<Bounds<Pixels>>,
    ) {
        let place = Bounds::centered_at(self.at(center), scaled(CARD, self.zoom)).dilate(MARGIN);
        let by = |low: Pixels, high: Pixels, from: Pixels, to: Pixels| {
            // The start matters most if the card is larger than the view.
            if low < from {
                from - low
            } else if high > to {
                (to - high).max(from - low)
            } else {
                px(0.)
            }
        };
        self.pan.x += by(place.left(), place.right(), view.left(), view.right());
        self.pan.y += by(place.top(), place.bottom(), view.top(), view.bottom());
        let place =
            Bounds::centered_at(self.at(center), scaled(CARD, self.zoom)).dilate(MARGIN / 2.);
        if let Some(cover) = cover.filter(|cover| cover.intersects(&place)) {
            let up = place.bottom() - cover.top();
            let left = place.right() - cover.left();
            if up <= left || place.left() - left < view.left() {
                self.pan.y -= up;
            } else {
                self.pan.x -= left;
            }
        }
    }

    /// Keep some of the map in view, so that it cannot be lost.
    pub(super) fn keep(&mut self, content: Bounds<Pixels>, view: Size<Pixels>) {
        let shown = self.bounds(content);
        let least = CARD.height;
        let by = |low: Pixels, high: Pixels, length: Pixels| {
            if high < least {
                least - high
            } else if low > length - least {
                length - least - low
            } else {
                px(0.)
            }
        };
        self.pan.x += by(shown.left(), shown.right(), view.width);
        self.pan.y += by(shown.top(), shown.bottom(), view.height);
    }
}

fn scaled(length: Size<Pixels>, zoom: f32) -> Size<Pixels> {
    length.map(|length| length * zoom)
}

/// The part of the view that nothing covers.
pub(super) fn inside(view: Size<Pixels>, covered: Edges<Pixels>) -> Bounds<Pixels> {
    let bottom_right = point(view.width - covered.right, view.height - covered.bottom);
    let top_left = point(covered.left, covered.top);
    // A tiny window still has a view.
    Bounds::from_corners(
        top_left,
        bottom_right.max(&(top_left + point(px(1.), px(1.)))),
    )
}
