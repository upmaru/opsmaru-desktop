//! A small safe layer over the C library libghostty-vt, a terminal engine.
//! `scripts/ghostty-vt.py` builds the library.
//!
//! It turns bytes into a screen. It opens nothing, starts no thread and knows
//! no clock. **It is not a filter.** The library answers more questions of a
//! program than the app allows, so whoever uses it decides which bytes it gets.
//! Nothing is set up here for the clipboard, titles, links or notifications,
//! and the library's log stays off.
use std::{
    ffi::{CStr, c_int, c_void},
    fmt, mem, ptr,
};

#[cfg(test)]
mod layout_tests;
mod sys;
#[cfg(test)]
mod tests;

pub use sys::Rgb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Memory,
    /// A result of the library that a correct call does not have.
    Failed(i32),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Memory => f.write_str("the terminal engine is out of memory"),
            Error::Failed(code) => write!(f, "the terminal engine failed with {code}"),
        }
    }
}

impl std::error::Error for Error {}

fn check(result: c_int) -> Result<(), Error> {
    match result {
        sys::SUCCESS => Ok(()),
        sys::OUT_OF_MEMORY => Err(Error::Memory),
        code => Err(Error::Failed(code)),
    }
}

/// The version of the linked library.
pub fn version() -> &'static str {
    // A constant text of the library.
    let text = unsafe { CStr::from_ptr(sys::ghostty_version()) };
    text.to_str().unwrap_or_default()
}

/// What a terminal may keep. The library removes whole pages of a few hundred
/// kilobytes, so both limits for the scrollback are approximate.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// The most lines. When there is one more, a whole page goes, which holds
    /// several hundred lines, and more in a narrow terminal. So set it higher
    /// than what must be kept.
    pub scrollback_lines: usize,
    pub scrollback_bytes: usize,
    /// Answers that nobody has taken yet. A longer one is dropped whole.
    pub answers: usize,
}

/// The colors that a program finds and can change for itself.
#[derive(Clone)]
pub struct Colors {
    pub foreground: Rgb,
    pub background: Rgb,
    pub cursor: Option<Rgb>,
    pub palette: [Rgb; 256],
}

/// A mode of the terminal by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Ansi(u16),
    Private(u16),
}

impl Mode {
    /// The library keeps the number in 15 bits. It knows no larger one.
    fn bits(self) -> Option<u16> {
        let (Mode::Ansi(number) | Mode::Private(number)) = self;
        let ansi = matches!(self, Mode::Ansi(_));
        (number < 0x8000).then_some(number | u16::from(ansi) << 15)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scroll {
    /// Up into the scrollback if positive.
    Lines(i32),
    Top,
    Bottom,
}

/// What the library's functions of ours write to while it reads output.
struct Inbox {
    answers: Vec<u8>,
    limit: usize,
    bell: bool,
    /// The program asked to hold back drawing. The frame is from before that.
    held: bool,
    frame: Frame,
    error: Option<Error>,
}

/// One terminal. It may move to another thread, but only one call at a time
/// may use it, which `&mut self` ensures.
pub struct Terminal {
    raw: sys::Handle,
    /// Owned. A raw pointer, because the library has it too.
    inbox: *mut Inbox,
}

// The library has no threads of its own, and a handle may be used from any
// thread as long as calls do not overlap. The inbox holds no thread-bound data.
unsafe impl Send for Terminal {}

unsafe extern "C" fn answer(_: sys::Handle, inbox: *mut c_void, data: *const u8, len: usize) {
    let inbox = unsafe { &mut *inbox.cast::<Inbox>() };
    if len > 0 && len <= inbox.limit.saturating_sub(inbox.answers.len()) {
        inbox
            .answers
            .extend_from_slice(unsafe { std::slice::from_raw_parts(data, len) });
    }
}

unsafe extern "C" fn bell(_: sys::Handle, inbox: *mut c_void) {
    unsafe { (*inbox.cast::<Inbox>()).bell = true };
}

unsafe extern "C" fn hold(terminal: sys::Handle, inbox: *mut c_void, held: bool) {
    let inbox = unsafe { &mut *inbox.cast::<Inbox>() };
    if held && let Err(error) = inbox.frame.update(terminal) {
        inbox.error = Some(error);
    }
    inbox.held = held;
}

impl Terminal {
    pub fn new(cols: u16, rows: u16, limits: Limits) -> Result<Self, Error> {
        let inbox = Box::new(Inbox {
            answers: Vec::new(),
            limit: limits.answers,
            bell: false,
            held: false,
            frame: Frame::new()?,
            error: None,
        });
        let mut raw = ptr::null_mut();
        check(unsafe {
            sys::ghostty_terminal_new(ptr::null(), &mut raw, cols.max(1), rows.max(1))
        })?;
        // From here on dropping it frees both.
        let new = Self {
            raw,
            inbox: Box::into_raw(inbox),
        };
        new.set(
            sys::option::SCROLLBACK_MAX_BYTES,
            (&raw const limits.scrollback_bytes).cast(),
        )?;
        new.set(
            sys::option::SCROLLBACK_MAX_LINES,
            (&raw const limits.scrollback_lines).cast(),
        )?;
        new.set(sys::option::USERDATA, new.inbox.cast())?;
        new.set(
            sys::option::WRITE_PTY,
            answer as sys::WritePty as *const c_void,
        )?;
        new.set(sys::option::BELL, bell as sys::Bell as *const c_void)?;
        new.set(
            sys::option::RENDER_HOLD,
            hold as sys::RenderHold as *const c_void,
        )?;
        Ok(new)
    }

    fn set(&self, option: c_int, value: *const c_void) -> Result<(), Error> {
        check(unsafe { sys::ghostty_terminal_set(self.raw, option, value) })
    }

    fn get<T: Default>(&self, data: c_int) -> T {
        let mut out = T::default();
        let result = unsafe { sys::ghostty_terminal_get(self.raw, data, (&raw mut out).cast()) };
        debug_assert_eq!(result, sys::SUCCESS);
        out
    }

    fn inbox(&mut self) -> &mut Inbox {
        // Only a call of the library uses it otherwise, and none is running.
        unsafe { &mut *self.inbox }
    }

    /// Read output of a program. It can end anywhere.
    pub fn write(&mut self, bytes: &[u8]) {
        unsafe { sys::ghostty_terminal_vt_write(self.raw, bytes.as_ptr(), bytes.len()) }
    }

    /// Take what the library answered to the program.
    pub fn take_answers(&mut self) -> Vec<u8> {
        mem::take(&mut self.inbox().answers)
    }

    /// Whether the bell rang since the last call.
    pub fn take_bell(&mut self) -> bool {
        mem::take(&mut self.inbox().bell)
    }

    /// Whether the program holds back drawing. The library sets no time limit.
    pub fn is_held(&self) -> bool {
        unsafe { (*self.inbox).held }
    }

    /// Show the current screen, although the program still holds it back.
    pub fn end_hold(&mut self) -> Result<(), Error> {
        let config = sys::Mode {
            mode: 2026,
            value: false,
        };
        self.set(sys::option::MODE, (&raw const config).cast())?;
        // The library calls `hold` only for what the program does.
        self.inbox().held = false;
        Ok(())
    }

    pub fn cols(&self) -> u16 {
        self.get(sys::data::COLS)
    }

    pub fn rows(&self) -> u16 {
        self.get(sys::data::ROWS)
    }

    /// Lines above the screen.
    pub fn scrollback(&self) -> usize {
        self.get(sys::data::SCROLLBACK_ROWS)
    }

    /// Bytes that the library holds for text. It takes them from the system
    /// and not from Rust's allocator. This looks at every page.
    pub fn memory(&self) -> usize {
        let mut memory = sys::Memory {
            size: size_of::<sys::Memory>(),
            ..Default::default()
        };
        let result = unsafe {
            sys::ghostty_terminal_get(self.raw, sys::data::MEMORY_USAGE, (&raw mut memory).cast())
        };
        debug_assert_eq!(result, sys::SUCCESS);
        memory.primary_virtual_bytes + memory.alternate_virtual_bytes
    }

    /// Whether a mode is on, or nothing if the library does not know it.
    pub fn mode(&self, mode: Mode) -> Option<bool> {
        let mut config = sys::Mode {
            mode: mode.bits()?,
            value: false,
        };
        let result = unsafe {
            sys::ghostty_terminal_get(self.raw, sys::data::MODE, (&raw mut config).cast())
        };
        (result == sys::SUCCESS).then_some(config.value)
    }

    pub fn resize(&mut self, cols: u16, rows: u16) -> Result<(), Error> {
        check(unsafe { sys::ghostty_terminal_resize(self.raw, cols.max(1), rows.max(1), 0, 0) })
    }

    pub fn scroll(&mut self, scroll: Scroll) -> Result<(), Error> {
        let (tag, by) = match scroll {
            Scroll::Lines(lines) => (sys::scroll::DELTA, -i64::from(lines)),
            Scroll::Top => (sys::scroll::TOP, 0),
            Scroll::Bottom => (sys::scroll::BOTTOM, 0),
        };
        let behavior = sys::Scroll {
            tag,
            value: [by, 0],
        };
        check(unsafe { sys::ghostty_terminal_scroll_viewport(self.raw, behavior) })
    }

    /// The colors under those that the program chose.
    pub fn set_colors(&mut self, colors: &Colors) -> Result<(), Error> {
        let cursor = colors
            .cursor
            .as_ref()
            .map_or(ptr::null(), |cursor| ptr::from_ref(cursor).cast());
        self.set(
            sys::option::COLOR_FOREGROUND,
            (&raw const colors.foreground).cast(),
        )?;
        self.set(
            sys::option::COLOR_BACKGROUND,
            (&raw const colors.background).cast(),
        )?;
        self.set(sys::option::COLOR_CURSOR, cursor)?;
        self.set(
            sys::option::COLOR_PALETTE,
            (&raw const colors.palette).cast(),
        )
    }

    /// The visible lines. While the program holds back drawing, they are those
    /// from before it began to.
    pub fn frame(&mut self) -> Result<&mut Frame, Error> {
        let raw = self.raw;
        let inbox = self.inbox();
        if let Some(error) = inbox.error.take() {
            return Err(error);
        }
        if !inbox.held {
            inbox.frame.update(raw)?;
        }
        Ok(&mut inbox.frame)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        // The terminal first, because it knows the inbox.
        unsafe {
            sys::ghostty_terminal_free(self.raw);
            drop(Box::from_raw(self.inbox));
        }
    }
}

// Neither shows text of the program.
impl fmt::Debug for Terminal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Terminal")
    }
}

impl fmt::Debug for Frame {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Frame")
    }
}

/// A copy of the visible lines, with what is needed to draw them.
pub struct Frame {
    state: sys::Handle,
    rows: sys::Handle,
    cells: sys::Handle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorShape {
    Bar,
    Block,
    Underline,
    HollowBlock,
}

/// A cursor that is on the visible lines and not hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub row: u16,
    pub col: u16,
    /// On the second half of a wide character.
    pub on_tail: bool,
    pub blinking: bool,
    pub shape: CursorShape,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Color {
    #[default]
    Default,
    Palette(u8),
    Rgb(Rgb),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Underline {
    #[default]
    None,
    Single,
    Double,
    Curly,
    Dotted,
    Dashed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub foreground: Color,
    pub background: Color,
    pub underline_color: Color,
    pub bold: bool,
    pub italic: bool,
    pub faint: bool,
    pub blink: bool,
    pub inverse: bool,
    pub invisible: bool,
    pub strikethrough: bool,
    pub overline: bool,
    pub underline: Underline,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Width {
    #[default]
    Narrow,
    Wide,
    /// The second half of a wide character.
    Tail,
    /// Left empty at the end of a line, because a wide character did not fit.
    Head,
}

/// What one cell shows. It has no debug text, because that could end in a log.
pub struct Cell<'a> {
    /// The character and what combines with it. Empty if there is none.
    pub text: &'a [char],
    pub width: Width,
    pub style: Style,
}

/// The first this many characters of a cell are given to the caller. The
/// library keeps up to 64 more than the first one.
pub const SHOWN: usize = 9;

impl From<sys::StyleColor> for Color {
    fn from(color: sys::StyleColor) -> Self {
        let [r, g, b] = color.value;
        match color.tag {
            1 => Color::Palette(r),
            2 => Color::Rgb(Rgb { r, g, b }),
            _ => Color::Default,
        }
    }
}

impl From<sys::Style> for Style {
    fn from(style: sys::Style) -> Self {
        let has = |bit: u16| style.flags & 1 << bit != 0;
        Style {
            foreground: style.fg_color.into(),
            background: style.bg_color.into(),
            underline_color: style.underline_color.into(),
            bold: has(0),
            italic: has(1),
            faint: has(2),
            blink: has(3),
            inverse: has(4),
            invisible: has(5),
            strikethrough: has(6),
            overline: has(7),
            underline: match style.flags >> 8 & 7 {
                0 => Underline::None,
                2 => Underline::Double,
                3 => Underline::Curly,
                4 => Underline::Dotted,
                5 => Underline::Dashed,
                _ => Underline::Single,
            },
        }
    }
}

impl Frame {
    fn new() -> Result<Self, Error> {
        let mut new = Self {
            state: ptr::null_mut(),
            rows: ptr::null_mut(),
            cells: ptr::null_mut(),
        };
        // If one fails, dropping frees the others. Freeing null does nothing.
        unsafe {
            check(sys::ghostty_render_state_new(ptr::null(), &mut new.state))?;
            check(sys::ghostty_render_state_row_iterator_new(
                ptr::null(),
                &mut new.rows,
            ))?;
            check(sys::ghostty_render_state_row_cells_new(
                ptr::null(),
                &mut new.cells,
            ))?;
        }
        Ok(new)
    }

    fn update(&mut self, terminal: sys::Handle) -> Result<(), Error> {
        check(unsafe { sys::ghostty_render_state_update(self.state, terminal) })
    }

    fn get<T>(&self, data: c_int, out: &mut T) -> Result<(), Error> {
        check(unsafe { sys::ghostty_render_state_get(self.state, data, ptr::from_mut(out).cast()) })
    }

    pub fn cols(&self) -> Result<u16, Error> {
        let mut cols = 0u16;
        self.get(sys::frame::COLS, &mut cols).map(|()| cols)
    }

    pub fn rows(&self) -> Result<u16, Error> {
        let mut rows = 0u16;
        self.get(sys::frame::ROWS, &mut rows).map(|()| rows)
    }

    /// The colors with what the program changed.
    pub fn colors(&self) -> Result<Colors, Error> {
        let mut colors = sys::Colors {
            size: size_of::<sys::Colors>(),
            background: Rgb::default(),
            foreground: Rgb::default(),
            cursor: Rgb::default(),
            cursor_has_value: false,
            palette: [Rgb::default(); 256],
        };
        self.get(sys::frame::COLORS, &mut colors)?;
        Ok(Colors {
            foreground: colors.foreground,
            background: colors.background,
            cursor: colors.cursor_has_value.then_some(colors.cursor),
            palette: colors.palette,
        })
    }

    /// The cursor, or nothing if it is hidden or scrolled away.
    pub fn cursor(&self) -> Result<Option<Cursor>, Error> {
        let mut cursor = sys::Cursor {
            size: size_of::<sys::Cursor>(),
            ..Default::default()
        };
        self.get(sys::frame::CURSOR, &mut cursor)?;
        let shown = cursor.visible && cursor.viewport_has_value;
        Ok(shown.then_some(Cursor {
            row: cursor.viewport_y,
            col: cursor.viewport_x,
            on_tail: cursor.wide_tail,
            blinking: cursor.blinking,
            shape: match cursor.visual_style {
                0 => CursorShape::Bar,
                2 => CursorShape::Underline,
                3 => CursorShape::HollowBlock,
                _ => CursorShape::Block,
            },
        }))
    }

    /// Give every cell with its row and column to `each`, line by line.
    pub fn cells(&mut self, mut each: impl FnMut(u16, u16, Cell)) -> Result<(), Error> {
        let mut rows = self.rows;
        self.get(sys::frame::ROW_ITERATOR, &mut rows)?;
        let mut row = 0;
        while unsafe { sys::ghostty_render_state_row_iterator_next(self.rows) } {
            let mut cells = self.cells;
            check(unsafe {
                sys::ghostty_render_state_row_get(
                    self.rows,
                    sys::row::CELLS,
                    (&raw mut cells).cast(),
                )
            })?;
            let mut col = 0;
            while unsafe { sys::ghostty_render_state_row_cells_next(self.cells) } {
                let mut text = ['\0'; SHOWN];
                let (len, width, style) = self.cell(&mut text)?;
                let text = &text[..len];
                each(row, col, Cell { text, width, style });
                col += 1;
            }
            row += 1;
        }
        Ok(())
    }

    /// The cell that the iterator is at.
    fn cell(&self, text: &mut [char; SHOWN]) -> Result<(usize, Width, Style), Error> {
        let mut raw: sys::Cell = 0;
        self.of_cell(sys::cells::RAW, &mut raw)?;
        let of = |data| -> Result<c_int, Error> {
            let mut out: c_int = 0;
            of_raw(raw, data, &mut out).map(|()| out)
        };
        let width = match of(sys::cell::WIDE)? {
            1 => Width::Wide,
            2 => Width::Tail,
            3 => Width::Head,
            _ => Width::Narrow,
        };
        let mut style = Style::default();
        let mut styled = false;
        of_raw(raw, sys::cell::HAS_STYLING, &mut styled)?;
        if styled {
            let mut out = sys::Style::default();
            self.of_cell(sys::cells::STYLE, &mut out)?;
            style = out.into();
        }
        let mut len = 0;
        match of(sys::cell::CONTENT_TAG)? {
            sys::content::CODEPOINT => {
                let mut code = 0u32;
                of_raw(raw, sys::cell::CODEPOINT, &mut code)?;
                if code != 0 {
                    text[0] = char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER);
                    len = 1;
                }
            }
            sys::content::CODEPOINT_GRAPHEME => {
                let mut codes = [0u32; SHOWN];
                let mut out = sys::Codepoints {
                    ptr: codes.as_mut_ptr(),
                    cap: SHOWN,
                    len: 0,
                };
                match self.of_cell(sys::cells::GRAPHEMES_BUF, &mut out) {
                    // There are more than we show. The first ones are there.
                    Ok(()) | Err(Error::Failed(sys::OUT_OF_SPACE)) => {}
                    Err(error) => return Err(error),
                }
                len = out.len.min(SHOWN);
                for (to, code) in text.iter_mut().zip(&codes[..len]) {
                    *to = char::from_u32(*code).unwrap_or(char::REPLACEMENT_CHARACTER);
                }
            }
            // An empty cell that was erased with a background color.
            sys::content::BG_COLOR_PALETTE => {
                let mut index = 0u8;
                of_raw(raw, sys::cell::COLOR_PALETTE, &mut index)?;
                style.background = Color::Palette(index);
            }
            sys::content::BG_COLOR_RGB => {
                let mut color = Rgb::default();
                of_raw(raw, sys::cell::COLOR_RGB, &mut color)?;
                style.background = Color::Rgb(color);
            }
            _ => {}
        }
        Ok((len, width, style))
    }

    fn of_cell<T>(&self, data: c_int, out: &mut T) -> Result<(), Error> {
        check(unsafe {
            sys::ghostty_render_state_row_cells_get(self.cells, data, ptr::from_mut(out).cast())
        })
    }
}

fn of_raw<T>(cell: sys::Cell, data: c_int, out: &mut T) -> Result<(), Error> {
    check(unsafe { sys::ghostty_cell_get(cell, data, ptr::from_mut(out).cast()) })
}

impl Drop for Frame {
    fn drop(&mut self) {
        unsafe {
            sys::ghostty_render_state_row_cells_free(self.cells);
            sys::ghostty_render_state_row_iterator_free(self.rows);
            sys::ghostty_render_state_free(self.state);
        }
    }
}
