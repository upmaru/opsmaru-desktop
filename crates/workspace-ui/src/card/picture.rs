//! The small picture at the top of a card. The place and the container are
//! drawings of the scene. The outline of what waits for an answer is drawn
//! here, in the color of a question.
use crate::{
    icons,
    scene::{Kind, State, Tile},
    theme::{Pair, Palette},
};
use gpui_kit::{
    IntoElement, PathBuilder, Pixels, Point, Window, canvas, component::Icon, div, point,
    prelude::*, px, rgb,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Picture {
    /// An empty place, for a project.
    Place,
    /// A container that waits for an answer.
    Waiting,
    /// A container that is there.
    Container,
}

/// The width and height.
pub(crate) const SIZE: f32 = 84.;
/// The same in the units of the scene, and where an instance stands in it.
const UNITS: f32 = 124.;
const FOOT: [f32; 2] = [62., 74.];
/// Half the width and depth of a container on the screen, the middle of its
/// base above its foot, and its height.
const HALF: [f32; 2] = [52., 27.6];
const BASE: f32 = -8.;
const HEIGHT: f32 = 60.;
const LINE: f32 = 1.6;
const DASH: f32 = 5.;

/// The words of the card say what it shows, so it has no description.
pub(crate) fn draw(picture: Picture, ask: Pair, p: Palette) -> impl IntoElement {
    let scale = SIZE / UNITS;
    let kind = match picture {
        Picture::Container => Kind::Container,
        // Only the place.
        _ => Kind::Other,
    };
    let [left, top] = [0, 1].map(|i| px((FOOT[i] - Tile::FOOT[i]) * scale));
    let place = div()
        .absolute()
        .left(left)
        .top(top)
        .child(Tile::new(kind, State::Running).scale(scale));
    div()
        .relative()
        .flex_shrink_0()
        .size(px(SIZE))
        .child(place)
        .when(picture == Picture::Container, |s| {
            // An agent works in it. The app shows no logo of another company.
            const MARK: f32 = 24.;
            let middle = FOOT[1] + BASE - HEIGHT / 2.;
            s.child(
                div()
                    .absolute()
                    .left(px((SIZE - MARK) / 2.))
                    .top(px(middle * scale - MARK / 2.))
                    .child(
                        Icon::new(icons::AGENT)
                            .size(px(MARK))
                            .text_color(rgb(p.text)),
                    ),
            )
        })
        .when(picture != Picture::Container, |s| {
            let stands = picture == Picture::Waiting;
            let outline = canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let at = |[x, y]: [f32; 2]| {
                        bounds.origin + point(px((FOOT[0] + x) * scale), px((FOOT[1] + y) * scale))
                    };
                    outline(at, scale, stands, ask, window);
                },
            );
            s.child(outline.absolute().size_full())
        })
}

fn outline(
    at: impl Fn([f32; 2]) -> Point<Pixels>,
    scale: f32,
    stands: bool,
    ask: Pair,
    window: &mut Window,
) {
    let [wide, deep] = HALF;
    let corners = [[0., -deep], [wide, 0.], [0., deep], [-wide, 0.]];
    let level = |height: f32| corners.map(|[x, y]| at([x, y + BASE - height]));
    let (base, top) = (level(0.), level(HEIGHT));
    let mut floor = PathBuilder::fill();
    floor.add_polygon(&base, true);
    if let Ok(floor) = floor.build() {
        window.paint_path(floor, rgb(ask.fill));
    }
    let mut dashed = |points: &[Point<Pixels>]| {
        let dash = px(DASH * scale);
        let mut line = PathBuilder::stroke(px(LINE * scale)).dash_array(&[dash, dash]);
        line.add_polygon(points, points.len() > 2);
        if let Ok(line) = line.build() {
            window.paint_path(line, rgb(ask.text));
        }
    };
    dashed(&base);
    if stands {
        dashed(&top);
        for (foot, head) in base.into_iter().zip(top) {
            dashed(&[foot, head]);
        }
    }
}
