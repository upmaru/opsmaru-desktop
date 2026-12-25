//! What a key sends. Printable keys are not here: they reach the program as
//! text, after the keyboard layout and an input method had their turn.
use crate::content::Content;
use gpui_kit::Keystroke;

#[derive(Debug, PartialEq)]
pub enum Key {
    Send(Content),
    Scroll(Scroll),
    /// Belongs to the app or is text.
    Other,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Scroll {
    PageUp,
    PageDown,
    Top,
    Bottom,
}

pub fn read(k: &Keystroke, application_cursor: bool) -> Key {
    let m = k.modifiers;
    if m.platform {
        return Key::Other;
    }
    let send = |s: &str| Key::Send(Content::new(s));
    let key = k.key.as_str();
    if m.shift && !m.control && !m.alt {
        match key {
            "pageup" => return Key::Scroll(Scroll::PageUp),
            "pagedown" => return Key::Scroll(Scroll::PageDown),
            "home" => return Key::Scroll(Scroll::Top),
            "end" => return Key::Scroll(Scroll::Bottom),
            _ => {}
        }
    }
    if m.alt && !m.control && !m.shift {
        match key {
            "left" => return send("\x1bb"),
            "right" => return send("\x1bf"),
            "backspace" => return send("\x1b\x7f"),
            _ => {}
        }
    }
    let modifiers = 1 + m.shift as u8 + 2 * m.alt as u8 + 4 * m.control as u8;
    let letter = |c: char| {
        if modifiers > 1 {
            send(&format!("\x1b[1;{modifiers}{c}"))
        } else if application_cursor {
            send(&format!("\x1bO{c}"))
        } else {
            send(&format!("\x1b[{c}"))
        }
    };
    let number = |n: u8| {
        if modifiers > 1 {
            send(&format!("\x1b[{n};{modifiers}~"))
        } else {
            send(&format!("\x1b[{n}~"))
        }
    };
    match key {
        "enter" => send("\r"),
        "tab" if m.shift => send("\x1b[Z"),
        "tab" => send("\t"),
        "escape" => send("\x1b"),
        "backspace" => send("\x7f"),
        "up" => letter('A'),
        "down" => letter('B'),
        "right" => letter('C'),
        "left" => letter('D'),
        "home" => letter('H'),
        "end" => letter('F'),
        "insert" => number(2),
        "delete" => number(3),
        "pageup" => number(5),
        "pagedown" => number(6),
        "space" if m.control => send("\0"),
        _ if m.control => match key.as_bytes() {
            [c @ b'a'..=b'z'] => Key::Send(Content::new([c & 0x1f])),
            [c @ b'['..=b'_'] => Key::Send(Content::new([c & 0x1f])),
            b"@" | b"2" => send("\0"),
            b"/" => send("\x1f"),
            _ => Key::Other,
        },
        _ => match key.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
            Some(n @ 1..=4) if modifiers == 1 => send(&format!("\x1bO{}", (b'O' + n) as char)),
            Some(n @ 1..=4) => letter((b'O' + n) as char),
            Some(n @ 5..=12) => number([15, 17, 18, 19, 20, 21, 23, 24][n as usize - 5]),
            _ => Key::Other,
        },
    }
}

/// Keys that Kit or a page could use as shortcuts. In the terminal they are
/// input, so it takes them out of the way.
pub fn taken() -> impl Iterator<Item = String> {
    let named = "tab escape enter backspace delete insert up down left right home end pageup \
        pagedown space f1 f2 f3 f4 f5 f6 f7 f8 f9 f10 f11 f12";
    let named = named.split_whitespace().flat_map(|key| {
        ["", "shift-", "alt-", "ctrl-", "ctrl-shift-", "alt-shift-"].map(|m| format!("{m}{key}"))
    });
    let control = ('a'..='z').chain("[]\\^_@/".chars());
    let control =
        control.flat_map(|key| ["ctrl-", "ctrl-shift-"].map(|modifier| format!("{modifier}{key}")));
    named
        .chain(control)
        .filter(|key| !matches!(key.as_str(), "ctrl-tab" | "ctrl-shift-tab"))
}
