//! The dots and the lines, below the cards.
use super::{camera::Camera, graph::Line};
use crate::theme::Palette;
use gpui_kit::{
    Bounds, Hsla, PathBuilder, Pixels, Point, Rgba, Window, fill, point, px, rgb, size,
};

const DOTS: f32 = 20.;
/// Dots closer than this on the screen are drawn for every second place.
const CLOSEST: f32 = 14.;

/// A line from the right edge of one card to the left edge of another. Places
/// are in the window.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Curve {
    pub from: Point<Pixels>,
    pub to: Point<Pixels>,
    /// Goes along here, between two rows of a frame, instead of straight
    /// behind the other cards.
    pub lane: Option<Lane>,
    pub line: Line,
    /// An end of it is selected.
    pub on: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lane {
    pub y: Pixels,
    pub from: Pixels,
    pub to: Pixels,
}

impl Curve {
    pub(super) fn bounds(&self) -> Bounds<Pixels> {
        let mut top = self.from.y.min(self.to.y);
        let mut bottom = self.from.y.max(self.to.y);
        if let Some(lane) = self.lane {
            top = top.min(lane.y);
            bottom = bottom.max(lane.y);
        }
        let left = self.from.x.min(self.to.x);
        let right = self.from.x.max(self.to.x);
        Bounds::from_corners(point(left, top), point(right, bottom)).dilate(px(6.))
    }
}

pub(super) fn dots(view: Bounds<Pixels>, camera: Camera, p: Palette, window: &mut Window) {
    let mut step = DOTS * camera.zoom;
    if step < CLOSEST {
        step *= 2.;
    }
    // At least a whole pixel each, or they flicker while the map moves.
    let side = px((2. * camera.zoom).max(1.5));
    let mut color = Hsla::from(rgb(p.secondary));
    color.a = 0.3;
    let first = |pan: Pixels| pan.as_f32().rem_euclid(step);
    let (left, top) = (first(camera.pan.x), first(camera.pan.y));
    let across = (view.size.width.as_f32() / step) as usize + 1;
    let down = (view.size.height.as_f32() / step) as usize + 1;
    window.paint_layer(|window| {
        for row in 0..=down {
            for column in 0..=across {
                let x = px(left + column as f32 * step);
                let y = px(top + row as f32 * step);
                let center = view.origin + point(x, y);
                let dot = Bounds::centered_at(center, size(side, side));
                window.paint_quad(fill(dot, color).corner_radii(side / 2.));
            }
        }
    });
}

/// `strong` is a line of the selected item. All are, with more contrast.
pub(super) fn shade(line: Line, strong: bool, contrast: bool, p: Palette) -> Rgba {
    // The gray of `Contains` would be too faint to see.
    let strong = strong || contrast || matches!(line, Line::Making | Line::Contains);
    Rgba {
        a: if strong { 1. } else { 0.75 },
        ..rgb(line.color(p))
    }
}

pub(super) fn line(curve: &Curve, zoom: f32, solid: bool, p: Palette, window: &mut Window) {
    let width = match (curve.on, curve.line) {
        (true, _) => 2.75,
        (_, Line::Making) => 2.5,
        _ => 1.75,
    };
    let color = shade(curve.line, curve.on, solid, p);
    let scaled = |length: f32| px(length * zoom);
    let mut path = PathBuilder::stroke(scaled(width));
    if curve.line.dashed() {
        path = path.dash_array(&[scaled(5.), scaled(6.)]);
    }
    let end = curve.to - point(scaled(6.), px(0.));
    let bend = |path: &mut PathBuilder, from: Point<Pixels>, to: Point<Pixels>| {
        let middle = (from.x + to.x) / 2.;
        path.cubic_bezier_to(to, point(middle, from.y), point(middle, to.y));
    };
    path.move_to(curve.from);
    match curve.lane {
        Some(lane) => {
            let (start, stop) = (point(lane.from, lane.y), point(lane.to, lane.y));
            bend(&mut path, curve.from, start);
            path.line_to(stop);
            bend(&mut path, stop, end);
        }
        None => bend(&mut path, curve.from, end),
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
    let mut arrow = PathBuilder::fill();
    let back = curve.to.x - scaled(9.);
    arrow.move_to(curve.to);
    arrow.line_to(point(back, curve.to.y - scaled(5.)));
    arrow.line_to(point(back, curve.to.y + scaled(5.)));
    arrow.close();
    if let Ok(arrow) = arrow.build() {
        window.paint_path(arrow, color);
    }
}
