//! The 16 colors of each theme and what a cell resolves to.
use crate::engine::{Color, NamedColor, Rgb};
use alacritty_terminal::term::{cell::Flags, color::Colors as Chosen};

/// The page's background, text and selection, and the 16 colors that programs
/// choose by number.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Colors {
    pub background: u32,
    pub foreground: u32,
    pub cursor: u32,
    pub selection: u32,
    pub ansi: [u32; 16],
}

pub const DARK: Colors = Colors {
    background: 0x0e131f,
    foreground: 0xf3f6fc,
    cursor: 0xf3f6fc,
    selection: 0x20345c,
    ansi: [
        0x374151, 0xf87171, 0x4ade80, 0xfacc15, 0x60a5fa, 0xc084fc, 0x22d3ee, 0xd1d5db, 0x9ca3af,
        0xfca5a5, 0x86efac, 0xfde047, 0x93c5fd, 0xd8b4fe, 0x67e8f9, 0xffffff,
    ],
};

pub const LIGHT: Colors = Colors {
    background: 0xffffff,
    foreground: 0x0f1630,
    cursor: 0x0f1630,
    selection: 0xdfe8ff,
    ansi: [
        0x111827, 0xb91c1c, 0x15803d, 0xa16207, 0x1d4ed8, 0xa21caf, 0x0e7490, 0xd1d5db, 0x4b5563,
        0xdc2626, 0x166534, 0x854d0e, 0x2563eb, 0xc026d3, 0x155e75, 0x6b7280,
    ],
};

impl Default for Colors {
    fn default() -> Self {
        DARK
    }
}

fn pack(c: Rgb) -> u32 {
    u32::from_be_bytes([0, c.r, c.g, c.b])
}

impl Colors {
    fn at(&self, index: usize) -> Option<u32> {
        let level = |v: usize| if v == 0 { 0 } else { v * 40 + 55 };
        Some(match index {
            0..16 => self.ansi[index],
            16..232 => {
                let i = index - 16;
                (level(i / 36) << 16 | level(i / 6 % 6) << 8 | level(i % 6)) as u32
            }
            232..256 => ((index - 232) * 10 + 8) as u32 * 0x010101,
            _ if index == NamedColor::Foreground as usize => self.foreground,
            _ if index == NamedColor::Background as usize => self.background,
            _ if index == NamedColor::Cursor as usize => self.cursor,
            _ => return None,
        })
    }

    /// The theme's own color, for programs that ask.
    pub(crate) fn theme(&self, index: usize) -> Option<Rgb> {
        let [_, r, g, b] = self.at(index)?.to_be_bytes();
        Some(Rgb { r, g, b })
    }

    pub(crate) fn resolve(&self, color: Color, flags: Flags, chosen: &Chosen) -> u32 {
        let indexed = |i: usize| chosen[i].map(pack).or_else(|| self.at(i));
        let bold = flags.contains(Flags::BOLD);
        let color = match color {
            Color::Spec(rgb) => Some(pack(rgb)),
            Color::Indexed(i) => indexed(i.into()),
            // Only the regular font is bundled, so bold is a brighter color.
            Color::Named(n) if bold && (n as usize) < 8 => indexed(n as usize + 8),
            Color::Named(n) => indexed(n as usize),
        };
        let color = color.unwrap_or(self.foreground);
        if flags.contains(Flags::DIM) {
            // Halfway to the background.
            ((color & 0xfefefe) >> 1) + ((self.background & 0xfefefe) >> 1)
        } else {
            color
        }
    }
}

#[cfg(test)]
#[path = "colors_tests.rs"]
mod tests;
