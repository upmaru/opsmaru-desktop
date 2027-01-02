//! The part of the C interface of libghostty-vt 1.1.0 that this crate uses.
//! `layout_tests.rs` compares it with the library's own list of types.
use std::ffi::{c_char, c_int, c_void};

pub type Handle = *mut c_void;
/// The bits have no fixed places, so ask [`ghostty_cell_get`].
pub type Cell = u64;

pub const SUCCESS: c_int = 0;
pub const OUT_OF_MEMORY: c_int = -1;
pub const OUT_OF_SPACE: c_int = -3;

/// `GhosttyTerminalOption`
pub mod option {
    use super::c_int;
    pub const USERDATA: c_int = 1;
    pub const WRITE_PTY: c_int = 2;
    pub const BELL: c_int = 3;
    pub const COLOR_FOREGROUND: c_int = 12;
    pub const COLOR_BACKGROUND: c_int = 13;
    pub const COLOR_CURSOR: c_int = 14;
    pub const COLOR_PALETTE: c_int = 15;
    pub const SCROLLBACK_MAX_BYTES: c_int = 28;
    pub const SCROLLBACK_MAX_LINES: c_int = 29;
    pub const MODE: c_int = 35;
    pub const RENDER_HOLD: c_int = 42;
}

/// `GhosttyTerminalData`
pub mod data {
    use super::c_int;
    pub const COLS: c_int = 1;
    pub const ROWS: c_int = 2;
    pub const SCROLLBACK_ROWS: c_int = 15;
    pub const MODE: c_int = 37;
    pub const MEMORY_USAGE: c_int = 42;
}

/// `GhosttyRenderStateData`
pub mod frame {
    use super::c_int;
    pub const COLS: c_int = 1;
    pub const ROWS: c_int = 2;
    pub const ROW_ITERATOR: c_int = 4;
    pub const CURSOR: c_int = 18;
    pub const COLORS: c_int = 19;
}

/// `GhosttyRenderStateRowData`
pub mod row {
    use super::c_int;
    pub const CELLS: c_int = 3;
}

/// `GhosttyRenderStateRowCellsData`
pub mod cells {
    use super::c_int;
    pub const RAW: c_int = 1;
    pub const STYLE: c_int = 2;
    pub const GRAPHEMES_BUF: c_int = 4;
}

/// `GhosttyCellData`
pub mod cell {
    use super::c_int;
    pub const CODEPOINT: c_int = 1;
    pub const CONTENT_TAG: c_int = 2;
    pub const WIDE: c_int = 3;
    pub const HAS_STYLING: c_int = 5;
    pub const COLOR_PALETTE: c_int = 10;
    pub const COLOR_RGB: c_int = 11;
}

/// `GhosttyCellContentTag`
pub mod content {
    use super::c_int;
    pub const CODEPOINT: c_int = 0;
    pub const CODEPOINT_GRAPHEME: c_int = 1;
    pub const BG_COLOR_PALETTE: c_int = 2;
    pub const BG_COLOR_RGB: c_int = 3;
}

/// `GhosttyBuildInfo`
#[cfg(test)]
pub mod info {
    use super::c_int;
    pub const KITTY_GRAPHICS: c_int = 2;
    pub const OPTIMIZE: c_int = 4;
    pub const SNAPSHOT: c_int = 11;
    pub const FORMATTER: c_int = 12;
    pub const SELECTION: c_int = 13;
    pub const SEARCH: c_int = 14;
    pub const RENDER_STATE: c_int = 15;
    pub const INPUT_ENCODE: c_int = 16;
    pub const GLYPH_PROTOCOL: c_int = 19;
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// `GhosttyTerminalModeConfig`
#[repr(C)]
pub struct Mode {
    pub mode: u16,
    pub value: bool,
}

/// `GhosttyTerminalScrollViewport`, whose value is a union of 16 bytes.
#[repr(C)]
pub struct Scroll {
    pub tag: c_int,
    pub value: [i64; 2],
}

/// `GhosttyTerminalScrollViewportTag`
pub mod scroll {
    use super::c_int;
    pub const TOP: c_int = 0;
    pub const BOTTOM: c_int = 1;
    pub const DELTA: c_int = 2;
}

/// `GhosttyTerminalMemoryUsage`
#[repr(C)]
#[derive(Default)]
pub struct Memory {
    pub size: usize,
    pub compression_supported: bool,
    pub primary_pages: usize,
    pub primary_virtual_bytes: usize,
    pub primary_resident_bytes: usize,
    pub primary_compressed_pages: usize,
    pub primary_compressed_bytes: usize,
    pub primary_image_bytes: usize,
    pub alternate_pages: usize,
    pub alternate_virtual_bytes: usize,
    pub alternate_resident_bytes: usize,
    pub alternate_compressed_pages: usize,
    pub alternate_compressed_bytes: usize,
    pub alternate_image_bytes: usize,
}

/// `GhosttyRenderStateColors`
#[repr(C)]
pub struct Colors {
    pub size: usize,
    pub background: Rgb,
    pub foreground: Rgb,
    pub cursor: Rgb,
    pub cursor_has_value: bool,
    pub palette: [Rgb; 256],
}

/// `GhosttyRenderStateCursor`
#[repr(C)]
#[derive(Default)]
pub struct Cursor {
    pub size: usize,
    pub viewport_has_value: bool,
    pub viewport_x: u16,
    pub viewport_y: u16,
    pub wide_tail: bool,
    pub visible: bool,
    pub blinking: bool,
    pub password_input: bool,
    pub visual_style: c_int,
}

/// `GhosttyStyleColor`. The value is the palette's index or a color.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct StyleColor {
    pub tag: u8,
    pub value: [u8; 3],
}

/// `GhosttyStyle`
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Style {
    pub fg_color: StyleColor,
    pub bg_color: StyleColor,
    pub underline_color: StyleColor,
    pub flags: u16,
    pub reserved: u16,
}

/// `GhosttyCodepointBuffer`
#[repr(C)]
pub struct Codepoints {
    pub ptr: *mut u32,
    pub cap: usize,
    pub len: usize,
}

pub type WritePty = unsafe extern "C" fn(Handle, *mut c_void, *const u8, usize);
pub type Bell = unsafe extern "C" fn(Handle, *mut c_void);
pub type RenderHold = unsafe extern "C" fn(Handle, *mut c_void, bool);

unsafe extern "C" {
    pub fn ghostty_version() -> *const c_char;
    #[cfg(test)]
    pub fn ghostty_build_info(data: c_int, out: *mut c_void) -> c_int;
    #[cfg(test)]
    pub fn ghostty_type_json() -> *const c_char;

    pub fn ghostty_terminal_new(
        allocator: *const c_void,
        terminal: *mut Handle,
        cols: u16,
        rows: u16,
    ) -> c_int;
    pub fn ghostty_terminal_free(terminal: Handle);
    pub fn ghostty_terminal_set(terminal: Handle, option: c_int, value: *const c_void) -> c_int;
    pub fn ghostty_terminal_get(terminal: Handle, data: c_int, out: *mut c_void) -> c_int;
    pub fn ghostty_terminal_resize(
        terminal: Handle,
        cols: u16,
        rows: u16,
        cell_width: u32,
        cell_height: u32,
    ) -> c_int;
    pub fn ghostty_terminal_vt_write(terminal: Handle, data: *const u8, len: usize);
    pub fn ghostty_terminal_scroll_viewport(terminal: Handle, behavior: Scroll) -> c_int;

    pub fn ghostty_render_state_new(allocator: *const c_void, state: *mut Handle) -> c_int;
    pub fn ghostty_render_state_free(state: Handle);
    pub fn ghostty_render_state_update(state: Handle, terminal: Handle) -> c_int;
    pub fn ghostty_render_state_get(state: Handle, data: c_int, out: *mut c_void) -> c_int;
    pub fn ghostty_render_state_row_iterator_new(
        allocator: *const c_void,
        iterator: *mut Handle,
    ) -> c_int;
    pub fn ghostty_render_state_row_iterator_free(iterator: Handle);
    pub fn ghostty_render_state_row_iterator_next(iterator: Handle) -> bool;
    pub fn ghostty_render_state_row_get(iterator: Handle, data: c_int, out: *mut c_void) -> c_int;
    pub fn ghostty_render_state_row_cells_new(
        allocator: *const c_void,
        cells: *mut Handle,
    ) -> c_int;
    pub fn ghostty_render_state_row_cells_free(cells: Handle);
    pub fn ghostty_render_state_row_cells_next(cells: Handle) -> bool;
    pub fn ghostty_render_state_row_cells_get(
        cells: Handle,
        data: c_int,
        out: *mut c_void,
    ) -> c_int;
    pub fn ghostty_cell_get(cell: Cell, data: c_int, out: *mut c_void) -> c_int;
}
