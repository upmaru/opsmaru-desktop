//! Draws one cell at a time and keeps the shapes. A character that was never
//! drawn takes about 0.1 ms to find, shape and rasterize, so a screen full of
//! new ones would hold up the window. Each update has a limited time for them.
use crate::{
    engine::Cell,
    view::{FONT_SIZE, LINE, shape},
};
use gpui_kit::*;
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

pub const BUDGET: Duration = Duration::from_millis(5);
/// More than any screen shows. Then it starts over.
const KEPT: usize = 8_192;

type Key = (char, Option<Box<[char]>>);

#[derive(Default)]
pub struct Glyphs {
    shapes: HashMap<Key, Arc<LineLayout>>,
}

pub struct Pass {
    spent: Duration,
    /// Cells left for the next update.
    pub left: usize,
}

impl Pass {
    pub fn new() -> Self {
        Self {
            spent: Duration::ZERO,
            left: 0,
        }
    }
}

impl Default for Pass {
    fn default() -> Self {
        Self::new()
    }
}

impl Glyphs {
    pub fn paint(
        &mut self,
        cell: &Cell,
        origin: Point<Pixels>,
        width: Pixels,
        base: Pixels,
        pass: &mut Pass,
        window: &mut Window,
    ) {
        if cell.spacer {
            return;
        }
        let color = rgb(cell.fg).into();
        if cell.c != ' ' || cell.combining.is_some() {
            let key = (cell.c, cell.combining.clone());
            if let Some(shape) = self.shapes.get(&key) {
                draw(shape, origin, base, color, window);
            } else if pass.spent < BUDGET {
                let begin = Instant::now();
                let text: String = std::iter::once(cell.c)
                    .chain(cell.combining.iter().flatten().copied())
                    .collect();
                let shape = shape(text, cell.fg, None, window);
                draw(&shape, origin, base, color, window);
                if self.shapes.len() >= KEPT {
                    self.shapes.clear();
                }
                self.shapes.insert(key, shape);
                pass.spent += begin.elapsed();
            } else {
                pass.left += 1;
            }
        }
        let width = width * (1 + cell.wide as usize) as f32;
        if cell.underline {
            let style = UnderlineStyle {
                thickness: px(1.),
                color: Some(color),
                wavy: false,
            };
            window.paint_underline(origin + point(px(0.), base + px(2.)), width, &style);
        }
        if cell.strikeout {
            let style = StrikethroughStyle {
                thickness: px(1.),
                color: Some(color),
            };
            window.paint_strikethrough(origin + point(px(0.), LINE / 2.), width, &style);
        }
    }

    pub fn len(&self) -> usize {
        self.shapes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty()
    }
}

fn draw(shape: &LineLayout, origin: Point<Pixels>, base: Pixels, color: Hsla, window: &mut Window) {
    for run in &shape.runs {
        for glyph in run.glyphs.iter() {
            let at = origin + point(px(0.), base) + glyph.position;
            let _ = if glyph.is_emoji {
                window.paint_emoji(at, run.font_id, glyph.id, FONT_SIZE)
            } else {
                window.paint_glyph(at, run.font_id, glyph.id, FONT_SIZE, color)
            };
        }
    }
}

/// The same line under the text of every font.
pub fn base(window: &Window) -> Pixels {
    let line = shape("x".into(), 0, None, window);
    (LINE - line.ascent - line.descent) / 2. + line.ascent
}
