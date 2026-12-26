//! What a paste may contain, and when to ask first.
use crate::content::Content;
use std::fmt;

/// The most bytes of one paste. More is refused as a whole.
pub const LIMIT: usize = 1024 * 1024;
/// Lines and characters of a line that the question shows.
const SHOWN: usize = 5;
const WIDTH: usize = 80;

/// Text without control characters other than tabs and line breaks. Its lines
/// end with `\n`.
pub struct Paste(String);

/// More than [`LIMIT`].
#[derive(Debug, PartialEq)]
pub struct TooLong;

/// Marks that change the order of text or cannot be seen. A line must look like
/// what would run. These are Unicode's `Default_Ignorable_Code_Point`, both
/// separators and the marks of an annotation.
fn hidden(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}'..='\u{1160}'
        | '\u{17b4}'..='\u{17b5}' | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}'
        | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}'
        | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}'
        | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}')
}

/// The symbols beyond ASCII that are plain text until a mark gives them color:
/// Unicode's `Emoji` without `Emoji_Presentation`.
const COLORED: &str = "\
    ©®‼⁉™ℹ↔↕↖↗↘↙↩↪⌨⏏⏭⏮⏯⏱⏲⏸⏹⏺Ⓜ▪▫▶◀◻◼☀☁☂☃☄☎☑☘☝☠☢\
    ☣☦☪☮☯☸☹☺♀♂♟♠♣♥♦♨♻♾⚒⚔⚕⚖⚗⚙⚛⚜⚠⚧⚰⚱⛈⛏⛑⛓⛩⛰⛱⛴⛷⛸⛹✂\
    ✈✉✌✍✏✒✔✖✝✡✳✴❄❇❣❤➡⤴⤵⬅⬆⬇〰〽㊗㊙🅰🅱🅾🅿🈂🈷🌡🌤🌥🌦🌧🌨🌩🌪🌫🌬\
    🌶🍽🎖🎗🎙🎚🎛🎞🎟🏋🏌🏍🏎🏔🏕🏖🏗🏘🏙🏚🏛🏜🏝🏞🏟🏳🏵🏷🐿👁📽🕉🕊🕯🕰🕳🕴🕵🕶🕷🕸🕹\
    🖇🖊🖋🖌🖍🖐🖥🖨🖱🖲🖼🗂🗃🗄🗑🗒🗓🗜🗝🗞🗡🗣🗨🗯🗳🗺🛋🛍🛎🛏🛠🛡🛢🛣🛤🛥🛩🛰🛳\
    ";

/// Whether `c` gives the symbol before it its color, which can be seen. After
/// anything else, also after another one, it is as hidden as the rest. So is
/// the mark for plain text, which these symbols are without it.
fn gives_color(before: Option<char>, c: char, after: Option<char>) -> bool {
    // A digit in a key, such as 1️⃣.
    let key = |c| matches!(c, '0'..='9' | '#' | '*') && after == Some('\u{20e3}');
    let symbol = |c| COLORED.contains(c) || key(c);
    c == '\u{fe0f}' && before.is_some_and(symbol)
}

impl fmt::Debug for Paste {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Paste(..)")
    }
}

impl Paste {
    pub fn new(text: &str) -> Result<Self, TooLong> {
        if text.len() > LIMIT {
            return Err(TooLong);
        }
        // Without this the end of a bracketed paste would leave `[201~`. Both
        // forms of its first character are controls, so none survives below,
        // also not one that appears by taking another out.
        let text = text
            .replace("\x1b[201~", "")
            .replace("\u{9b}201~", "")
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        let kept = |c: &char| matches!(c, '\t' | '\n') || !c.is_control();
        Ok(Self(text.chars().filter(kept).collect()))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// A line can run as soon as it arrives.
    pub fn has_break(&self) -> bool {
        self.0.contains('\n')
    }

    pub fn lines(&self) -> usize {
        self.0.lines().count()
    }

    /// The first lines, shortened, and how many more there are.
    pub fn first(&self) -> (Vec<String>, usize) {
        let short = |line: &str| {
            let chars: Vec<_> = line.chars().take(WIDTH + 1).collect();
            let shown = |(at, &c): (usize, &char)| {
                let before = at.checked_sub(1).map(|at| chars[at]);
                match c {
                    '\t' => ' ',
                    c if gives_color(before, c, chars.get(at + 1).copied()) => c,
                    c if hidden(c) => char::REPLACEMENT_CHARACTER,
                    c => c,
                }
            };
            let mut out: String = chars.iter().enumerate().take(WIDTH).map(shown).collect();
            if chars.len() > WIDTH {
                out.push('…');
            }
            out
        };
        let shown: Vec<_> = self.0.lines().take(SHOWN).map(short).collect();
        let more = self.lines() - shown.len();
        (shown, more)
    }

    /// As a keyboard would send it, or as one block if the program takes that.
    pub fn content(self, one_block: bool) -> Content {
        let text = self.0.replace('\n', "\r");
        Content::new(if one_block {
            format!("\x1b[200~{text}\x1b[201~")
        } else {
            text
        })
    }
}

#[cfg(test)]
#[path = "paste_tests.rs"]
mod tests;
