//! Stands between the output of a program and the engine. The engine keeps
//! some of what it is sent without a limit: characters without width in one
//! cell, and unfinished strings such as titles. It also stores titles and links.
use alacritty_terminal::{
    Term,
    event::EventListener,
    index::Column,
    term::cell::Flags,
    vte::ansi::{
        Attr, CharsetIndex, ClearMode, CursorShape, CursorStyle, Handler, Hyperlink, KeyboardModes,
        KeyboardModesApplyBehavior, LineClearMode, Mode, PrivateMode, Rgb, StandardCharset,
        TabulationClearMode,
    },
};
use unicode_width::UnicodeWidthChar;

/// Bytes kept of one string sequence. Nothing we act on needs more.
pub const MAX_STRING: usize = 4096;
/// Characters without width kept in one cell.
pub const MAX_COMBINING: usize = 8;

#[derive(Default)]
enum State {
    #[default]
    Text,
    Escape,
    /// In an operating system command, with the bytes passed on so far.
    Command(usize),
}

/// Cuts operating system commands to [`MAX_STRING`] bytes. The parser buffers
/// only these. It discards other strings as they arrive.
#[derive(Default)]
pub struct Strings(State);

impl Strings {
    pub fn pass(&mut self, bytes: &[u8], mut out: impl FnMut(&[u8])) {
        // Bytes from `start` are not passed on yet.
        let (mut start, mut i) = (0, 0);
        while i < bytes.len() {
            match &mut self.0 {
                State::Text => match memchr::memchr(0x1b, &bytes[i..]) {
                    Some(at) => {
                        i += at + 1;
                        self.0 = State::Escape;
                    }
                    None => i = bytes.len(),
                },
                State::Escape => {
                    match bytes[i] {
                        b']' => self.0 = State::Command(0),
                        // The parser runs these and stays in the escape.
                        0x1b | 0x00..=0x17 | 0x19 | 0x1c..=0x1f | 0x7f..=0xff => {}
                        _ => self.0 = State::Text,
                    }
                    i += 1;
                }
                State::Command(kept) => {
                    let end = bytes[i..]
                        .iter()
                        .position(|b| matches!(b, 0x07 | 0x18 | 0x1a | 0x1b));
                    let len = end.unwrap_or(bytes.len() - i);
                    let keep = len.min(MAX_STRING - *kept);
                    *kept += keep;
                    if keep < len {
                        out(&bytes[start..i + keep]);
                        start = i + len;
                    }
                    i += len;
                    if end.is_some() {
                        self.0 = if bytes[i] == 0x1b {
                            State::Escape
                        } else {
                            State::Text
                        };
                        i += 1;
                    }
                }
            }
        }
        if start < bytes.len() {
            out(&bytes[start..]);
        }
    }
}

/// Passes on what the terminal needs and leaves out titles, links and the
/// clipboard. What is not listed here does nothing, also after an update.
pub struct Guard<'a, L: EventListener>(pub &'a mut Term<L>);

macro_rules! pass {
    ($($name:ident($($arg:ident: $kind:ty),*);)*) => {
        $(fn $name(&mut self, $($arg: $kind),*) { Handler::$name(self.0, $($arg),*) })*
    };
}

impl<L: EventListener> Handler for Guard<'_, L> {
    fn input(&mut self, c: char) {
        if c.width() == Some(0) {
            // The cell the engine would add to.
            let grid = self.0.grid();
            let cursor = &grid.cursor;
            let mut column = cursor.point.column.0;
            if !cursor.input_needs_wrap {
                column = column.saturating_sub(1);
            }
            let row = &grid[cursor.point.line];
            if row[Column(column)].flags.contains(Flags::WIDE_CHAR_SPACER) {
                column = column.saturating_sub(1);
            }
            let has = row[Column(column)].zerowidth().map_or(0, <[char]>::len);
            if has >= MAX_COMBINING {
                return;
            }
        }
        Handler::input(self.0, c);
    }

    pass! {
        set_cursor_style(style: Option<CursorStyle>);
        set_cursor_shape(shape: CursorShape);
        goto(line: i32, col: usize);
        goto_line(line: i32);
        goto_col(col: usize);
        insert_blank(n: usize);
        move_up(n: usize);
        move_down(n: usize);
        identify_terminal(intermediate: Option<char>);
        device_status(n: usize);
        move_forward(n: usize);
        move_backward(n: usize);
        move_down_and_cr(n: usize);
        move_up_and_cr(n: usize);
        put_tab(n: u16);
        backspace();
        carriage_return();
        linefeed();
        bell();
        substitute();
        newline();
        set_horizontal_tabstop();
        scroll_up(n: usize);
        scroll_down(n: usize);
        insert_blank_lines(n: usize);
        delete_lines(n: usize);
        erase_chars(n: usize);
        delete_chars(n: usize);
        move_backward_tabs(n: u16);
        move_forward_tabs(n: u16);
        save_cursor_position();
        restore_cursor_position();
        clear_line(mode: LineClearMode);
        clear_screen(mode: ClearMode);
        clear_tabs(mode: TabulationClearMode);
        set_tabs(interval: u16);
        reset_state();
        reverse_index();
        terminal_attribute(attr: Attr);
        set_mode(mode: Mode);
        unset_mode(mode: Mode);
        report_mode(mode: Mode);
        set_private_mode(mode: PrivateMode);
        unset_private_mode(mode: PrivateMode);
        report_private_mode(mode: PrivateMode);
        set_scrolling_region(top: usize, bottom: Option<usize>);
        set_keypad_application_mode();
        unset_keypad_application_mode();
        set_active_charset(index: CharsetIndex);
        configure_charset(index: CharsetIndex, charset: StandardCharset);
        set_color(index: usize, color: Rgb);
        dynamic_color_sequence(prefix: String, index: usize, terminator: &str);
        reset_color(index: usize);
        decaln();
        text_area_size_chars();
        report_keyboard_mode();
        push_keyboard_mode(mode: KeyboardModes);
        pop_keyboard_modes(n: u16);
        set_keyboard_mode(mode: KeyboardModes, apply: KeyboardModesApplyBehavior);
    }

    // Written out so that leaving them out is a decision.
    fn set_title(&mut self, _: Option<String>) {}
    fn push_title(&mut self) {}
    fn pop_title(&mut self) {}
    fn set_hyperlink(&mut self, _: Option<Hyperlink>) {}
    fn clipboard_store(&mut self, _: u8, _: &[u8]) {}
    fn clipboard_load(&mut self, _: u8, _: &str) {}
}
