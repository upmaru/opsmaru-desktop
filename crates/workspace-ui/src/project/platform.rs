//! The platform on the ground under the picture of an instance. It shows that
//! the instance is selected, under the pointer or has the focus.
use crate::theme::Palette;
use gpui_kit::{
    App, Bounds, IntoElement, PathBuilder, Pixels, Point, Styled, Window, canvas, point, px, rgb,
};

/// The outline of a plinth from its middle. A straight edge goes from the front
/// corner to the corner at the side. The other three edges mirror it.
const FRONT: [f32; 2] = [13.9, 31.3];
const SIDE: [f32; 2] = [58.9, 7.4];
/// Where the straight edges would meet at the side and in front.
const TIP: [f32; 2] = [72.8, 38.7];
/// Its middle, from the origin of the picture.
const MIDDLE: f32 = -2.;

/// One outline, that many times as large as the plinth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Platform {
    size: f32,
    pub(super) fill: Option<u32>,
    /// The width and color of its line.
    pub(super) line: Option<(f32, u32)>,
}

impl Platform {
    const SIZE: f32 = 1.3;

    /// The owner selected the instance. The line says so without the color of
    /// the area.
    pub(super) fn selected(p: Palette) -> Self {
        Self {
            size: Self::SIZE,
            fill: Some(p.selection),
            line: Some((1.6, p.focus)),
        }
    }

    pub(super) fn hovered(contrast: bool, p: Palette) -> Self {
        Self {
            size: Self::SIZE,
            fill: Some(p.hover),
            line: contrast.then_some((1., p.divider)),
        }
    }

    /// Only increased contrast shows it under every instance.
    pub(super) fn resting(contrast: bool, p: Palette) -> Option<Self> {
        contrast.then_some(Self {
            size: Self::SIZE,
            fill: None,
            line: Some((1., p.divider)),
        })
    }

    /// Around the others, also if the instance is not selected.
    pub(super) fn focus(p: Palette) -> Self {
        Self {
            size: 1.4,
            fill: None,
            line: Some((2.4, p.focus)),
        }
    }

    /// How far it reaches from the origin of the picture: left and right, up,
    /// and down.
    #[cfg(test)]
    pub(super) fn reach(&self) -> [f32; 3] {
        let line = self.line.map_or(0., |(width, _)| width / 2.);
        // A bend passes halfway between its corners and its tip.
        let side = (SIDE[0] + TIP[0]) / 2. * self.size + line;
        let front = (FRONT[1] + TIP[1]) / 2. * self.size + line;
        [side, front - MIDDLE, front + MIDDLE]
    }

    fn outline(&self, mut path: PathBuilder, origin: Point<Pixels>) -> PathBuilder {
        let at = |x: f32, y: f32| origin + point(px(x * self.size), px(y * self.size + MIDDLE));
        let ([a, b], [c, d], [x, y]) = (FRONT, SIDE, TIP);
        path.move_to(at(a, b));
        path.curve_to(at(-a, b), at(0., y));
        path.line_to(at(-c, d));
        path.curve_to(at(-c, -d), at(-x, 0.));
        path.line_to(at(-a, -b));
        path.curve_to(at(a, -b), at(0., -y));
        path.line_to(at(c, -d));
        path.curve_to(at(c, d), at(x, 0.));
        path.close();
        path
    }

    /// Fills its parent. `origin` is that of the picture in there.
    pub(super) fn draw(self, origin: [f32; 2]) -> impl IntoElement {
        let paint = move |bounds: Bounds<Pixels>, _, window: &mut Window, _: &mut App| {
            let origin = bounds.origin + point(px(origin[0]), px(origin[1]));
            let area = self.fill.map(|color| (PathBuilder::fill(), color));
            let line = self
                .line
                .map(|(width, color)| (PathBuilder::stroke(px(width)), color));
            for (path, color) in area.into_iter().chain(line) {
                if let Ok(path) = self.outline(path, origin).build() {
                    window.paint_path(path, rgb(color));
                }
            }
        };
        canvas(|_, _, _| {}, paint).absolute().inset_0()
    }
}
