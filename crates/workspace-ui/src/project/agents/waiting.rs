//! The containers that agents asked for and that wait for the owner: one dashed
//! outline on an empty place, with their number. They are no instances, so they
//! are neither in the list nor counted there, and cannot be selected or opened.
//!
//! One outline stands for all. Macus says how many wait, and an agent decides
//! that number, so it must not decide how much is drawn. The names are in the
//! sealed previews, and nothing opens those for this page.
use super::*;
use crate::{
    scene::{Kind, State, Tile},
    theme::Pair,
};
use gpui_kit::{
    Div, PathBuilder, Pixels, Point, Stateful, canvas,
    component::{Icon, Theme},
    point,
};
use tiles::{BESIDE, GAP, HEIGHT, NAME, ORIGIN, WIDTH};

/// `ask` and `ask-tint`, in Light and in Dark. The shared palette has none for
/// a question.
pub(super) const ASK: [Pair; 2] = [
    Pair {
        text: 0x8a2fb0,
        fill: 0xf8eafd,
    },
    Pair {
        text: 0xe0a8f7,
        fill: 0x3a1d4b,
    },
];

/// Half the width and depth of a container on the screen, the middle of its
/// base above its foot, and its height.
const HALF: [f32; 2] = [52., 27.6];
const BASE: f32 = -8.;
const TALL: f32 = 60.;

/// The colors of a question, or of an old value if that is only last known.
pub(super) fn tone(past: bool, cx: &App) -> Pair {
    let p = palette(cx);
    match past {
        true => p.stale,
        false => ASK[usize::from(Theme::global(cx).mode.is_dark())],
    }
}

/// The place after so many instances, and the room for it if it begins a row.
pub(super) fn after(
    instances: usize,
    columns: usize,
    count: u64,
    past: bool,
    cx: &App,
) -> (Option<Stateful<Div>>, f32) {
    let Some(tile) = tile(count, past, cx) else {
        return (None, 0.);
    };
    let row = GAP + HEIGHT;
    let left = (instances % columns) as f32 * (WIDTH + BESIDE);
    let top = (instances / columns) as f32 * row + GAP;
    let more = match instances % columns {
        0 => row,
        _ => 0.,
    };
    (Some(tile.absolute().left(px(left)).top(px(top))), more)
}

/// As large as the tile of an instance. None if nothing waits.
pub(super) fn tile(count: u64, past: bool, cx: &App) -> Option<Stateful<Div>> {
    if count == 0 {
        return None;
    }
    let ask = tone(past, cx);
    let place = Tile::new(Kind::Other, State::Running).last_known(past);
    let [left, top] = [0, 1].map(|i| px(ORIGIN[i] - Tile::FOOT[i]));
    let tile = div()
        .id("waiting")
        .debug_selector(|| "waiting".into())
        .role(Role::Group)
        .aria_label(words::waiting(count, past))
        .relative()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .items_center()
        .gap(px(2.))
        .w(px(WIDTH))
        .h(px(HEIGHT))
        .px(px(8.))
        .pt(px(NAME))
        .child(div().absolute().left(left).top(top).child(place))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let at = |[x, y]: [f32; 2]| {
                        bounds.origin + point(px(ORIGIN[0] + x), px(ORIGIN[1] + y))
                    };
                    outline(at, ask, window);
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .child(
            div()
                .max_w_full()
                .truncate()
                .text_size(px(theme::CONTROL))
                .line_height(px(20.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(words::wanted(count)),
        )
        .child(label(ask, past));
    Some(tile)
}

/// The state in words, as large as that of an instance.
pub(super) fn label(ask: Pair, past: bool) -> impl IntoElement {
    let icon = match past {
        true => icons::STALE,
        false => icons::ASK,
    };
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(6.))
        .max_w_full()
        .h(px(22.))
        .px(px(8.))
        .rounded(px(4.))
        .bg(rgb(ask.fill))
        .text_color(rgb(ask.text))
        .text_size(px(theme::SMALL))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .child(Icon::new(icon).size(px(14.)).flex_shrink_0())
        .child(div().min_w_0().truncate().child(words::WAITS))
}

fn outline(at: impl Fn([f32; 2]) -> Point<Pixels>, ask: Pair, window: &mut Window) {
    let [wide, deep] = HALF;
    let corners = [[0., -deep], [wide, 0.], [0., deep], [-wide, 0.]];
    let level = |height: f32| corners.map(|[x, y]| at([x, y + BASE - height]));
    let (base, top) = (level(0.), level(TALL));
    let mut floor = PathBuilder::fill();
    floor.add_polygon(&base, true);
    if let Ok(floor) = floor.build() {
        window.paint_path(floor, rgb(ask.fill));
    }
    let mut dashed = |points: &[Point<Pixels>]| {
        let mut line = PathBuilder::stroke(px(1.6)).dash_array(&[px(5.), px(5.)]);
        line.add_polygon(points, points.len() > 2);
        if let Ok(line) = line.build() {
            window.paint_path(line, rgb(ask.text));
        }
    };
    dashed(&base);
    dashed(&top);
    for (foot, head) in base.into_iter().zip(top) {
        dashed(&[foot, head]);
    }
}
