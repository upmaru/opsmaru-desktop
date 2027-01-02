//! Compares every declared type and number with the list of types that the
//! linked library holds. A wrong one would damage memory.
use crate::sys;
use serde_json::Value;
use std::{ffi::CStr, mem::offset_of};

fn types() -> Value {
    let text = unsafe { CStr::from_ptr(sys::ghostty_type_json()) };
    let mut all: Value = serde_json::from_slice(text.to_bytes()).unwrap();
    assert_eq!(all["schema"], 1);
    assert_eq!(all["abi"]["pointer_size"], size_of::<usize>());
    assert_eq!(all["abi"]["endian"], "little");
    all["types"].take()
}

/// All fields, so that one that the library has and we do not is found too.
macro_rules! same {
    ($types:ident, $name:literal, $ours:ty { $($field:ident),* }) => {{
        let theirs = &$types[$name];
        assert_eq!(theirs["size"], size_of::<$ours>(), "size of {}", $name);
        assert_eq!(theirs["align"], align_of::<$ours>(), "alignment of {}", $name);
        let fields = theirs["fields"].as_object().unwrap();
        let ours = [$((stringify!($field), offset_of!($ours, $field), {
            fn size<T, F>(_: impl Fn(&T) -> &F) -> usize {
                size_of::<F>()
            }
            size(|all: &$ours| &all.$field)
        })),*];
        assert_eq!(fields.len(), ours.len(), "fields of {}", $name);
        for (field, offset, size) in ours {
            assert_eq!(fields[field]["offset"], offset, "place of {}.{field}", $name);
            assert_eq!(fields[field]["size"], size, "size of {}.{field}", $name);
        }
    }};
}

#[test]
fn structs() {
    let types = types();
    same!(types, "GhosttyColorRgb", sys::Rgb { r, g, b });
    same!(
        types,
        "GhosttyTerminalModeConfig",
        sys::Mode { mode, value }
    );
    same!(
        types,
        "GhosttyTerminalScrollViewport",
        sys::Scroll { tag, value }
    );
    same!(
        types,
        "GhosttyTerminalMemoryUsage",
        sys::Memory {
            size,
            compression_supported,
            primary_pages,
            primary_virtual_bytes,
            primary_resident_bytes,
            primary_compressed_pages,
            primary_compressed_bytes,
            primary_image_bytes,
            alternate_pages,
            alternate_virtual_bytes,
            alternate_resident_bytes,
            alternate_compressed_pages,
            alternate_compressed_bytes,
            alternate_image_bytes
        }
    );
    same!(
        types,
        "GhosttyRenderStateColors",
        sys::Colors {
            size,
            background,
            foreground,
            cursor,
            cursor_has_value,
            palette
        }
    );
    same!(
        types,
        "GhosttyRenderStateCursor",
        sys::Cursor {
            size,
            viewport_has_value,
            viewport_x,
            viewport_y,
            wide_tail,
            visible,
            blinking,
            password_input,
            visual_style
        }
    );
    same!(types, "GhosttyStyleColor", sys::StyleColor { tag, value });
    same!(
        types,
        "GhosttyStyle",
        sys::Style {
            fg_color,
            bg_color,
            underline_color,
            flags,
            reserved
        }
    );
    same!(
        types,
        "GhosttyCodepointBuffer",
        sys::Codepoints { ptr, cap, len }
    );
    // The union in the scroll request starts with the lines to move by.
    let delta = &types["GhosttyTerminalScrollViewportValue"]["fields"]["delta"];
    assert_eq!(
        (&delta["offset"], &delta["type"]),
        (&0.into(), &"i64".into())
    );
    let value = &types["GhosttyStyleColorValue"]["fields"];
    assert_eq!(value["palette"]["offset"], 0);
    assert_eq!(value["rgb"]["offset"], 0);
    assert_eq!(types["GhosttyCell"]["size"], size_of::<sys::Cell>());
}

#[test]
fn numbers() {
    let types = types();
    let check = |name: &str, ours: &[(&str, i32)]| {
        assert_eq!(types[name]["underlying"], "i32", "{name}");
        for (value, number) in ours {
            assert_eq!(types[name]["values"][value], *number, "{name}.{value}");
        }
    };
    check(
        "GhosttyResult",
        &[
            ("SUCCESS", sys::SUCCESS),
            ("OUT_OF_MEMORY", sys::OUT_OF_MEMORY),
            ("OUT_OF_SPACE", sys::OUT_OF_SPACE),
        ],
    );
    check(
        "GhosttyTerminalOption",
        &[
            ("USERDATA", sys::option::USERDATA),
            ("WRITE_PTY", sys::option::WRITE_PTY),
            ("BELL", sys::option::BELL),
            ("COLOR_FOREGROUND", sys::option::COLOR_FOREGROUND),
            ("COLOR_BACKGROUND", sys::option::COLOR_BACKGROUND),
            ("COLOR_CURSOR", sys::option::COLOR_CURSOR),
            ("COLOR_PALETTE", sys::option::COLOR_PALETTE),
            ("SCROLLBACK_MAX_BYTES", sys::option::SCROLLBACK_MAX_BYTES),
            ("SCROLLBACK_MAX_LINES", sys::option::SCROLLBACK_MAX_LINES),
            ("MODE", sys::option::MODE),
            ("RENDER_HOLD", sys::option::RENDER_HOLD),
        ],
    );
    check(
        "GhosttyTerminalData",
        &[
            ("COLS", sys::data::COLS),
            ("ROWS", sys::data::ROWS),
            ("SCROLLBACK_ROWS", sys::data::SCROLLBACK_ROWS),
            ("MODE", sys::data::MODE),
            ("MEMORY_USAGE", sys::data::MEMORY_USAGE),
        ],
    );
    check(
        "GhosttyRenderStateData",
        &[
            ("COLS", sys::frame::COLS),
            ("ROWS", sys::frame::ROWS),
            ("ROW_ITERATOR", sys::frame::ROW_ITERATOR),
            ("CURSOR", sys::frame::CURSOR),
            ("COLORS", sys::frame::COLORS),
        ],
    );
    check("GhosttyRenderStateRowData", &[("CELLS", sys::row::CELLS)]);
    check(
        "GhosttyRenderStateRowCellsData",
        &[
            ("RAW", sys::cells::RAW),
            ("STYLE", sys::cells::STYLE),
            ("GRAPHEMES_BUF", sys::cells::GRAPHEMES_BUF),
        ],
    );
    check(
        "GhosttyCellData",
        &[
            ("CODEPOINT", sys::cell::CODEPOINT),
            ("CONTENT_TAG", sys::cell::CONTENT_TAG),
            ("WIDE", sys::cell::WIDE),
            ("HAS_STYLING", sys::cell::HAS_STYLING),
            ("COLOR_PALETTE", sys::cell::COLOR_PALETTE),
            ("COLOR_RGB", sys::cell::COLOR_RGB),
        ],
    );
    check(
        "GhosttyCellContentTag",
        &[
            ("CODEPOINT", sys::content::CODEPOINT),
            ("CODEPOINT_GRAPHEME", sys::content::CODEPOINT_GRAPHEME),
            ("BG_COLOR_PALETTE", sys::content::BG_COLOR_PALETTE),
            ("BG_COLOR_RGB", sys::content::BG_COLOR_RGB),
        ],
    );
    check(
        "GhosttyTerminalScrollViewportTag",
        &[
            ("TOP", sys::scroll::TOP),
            ("BOTTOM", sys::scroll::BOTTOM),
            ("DELTA", sys::scroll::DELTA),
        ],
    );
    // Written as plain numbers in `lib.rs`.
    check(
        "GhosttyCellWide",
        &[
            ("NARROW", 0),
            ("WIDE", 1),
            ("SPACER_TAIL", 2),
            ("SPACER_HEAD", 3),
        ],
    );
    check(
        "GhosttyCursorStyle",
        &[
            ("BAR", 0),
            ("BLOCK", 1),
            ("UNDERLINE", 2),
            ("BLOCK_HOLLOW", 3),
        ],
    );
    check(
        "GhosttyStyleColorTag",
        &[("NONE", 0), ("PALETTE", 1), ("RGB", 2)],
    );
    check(
        "GhosttySgrUnderline",
        &[
            ("NONE", 0),
            ("SINGLE", 1),
            ("DOUBLE", 2),
            ("CURLY", 3),
            ("DOTTED", 4),
            ("DASHED", 5),
        ],
    );
    let flags = &types["GhosttyStyleFlags"]["bits"];
    let bits = [
        "bold",
        "italic",
        "faint",
        "blink",
        "inverse",
        "invisible",
        "strikethrough",
        "overline",
        "underline",
    ];
    for (bit, name) in bits.into_iter().enumerate() {
        assert_eq!(flags[name]["lsb"], bit, "{name}");
    }
    assert_eq!(flags["underline"]["width"], 3);
}

/// What each number is read or written as.
#[test]
fn kinds() {
    let types = types();
    for (name, key, kind) in [
        ("GhosttyTerminalOption", "SCROLLBACK_MAX_BYTES", "u64"),
        ("GhosttyTerminalOption", "SCROLLBACK_MAX_LINES", "u64"),
        ("GhosttyTerminalOption", "MODE", "GhosttyTerminalModeConfig"),
        (
            "GhosttyTerminalOption",
            "COLOR_FOREGROUND",
            "GhosttyColorRgb",
        ),
        (
            "GhosttyTerminalOption",
            "COLOR_BACKGROUND",
            "GhosttyColorRgb",
        ),
        ("GhosttyTerminalOption", "COLOR_CURSOR", "GhosttyColorRgb"),
        ("GhosttyTerminalData", "COLS", "u16"),
        ("GhosttyTerminalData", "ROWS", "u16"),
        ("GhosttyTerminalData", "SCROLLBACK_ROWS", "u64"),
        ("GhosttyTerminalData", "MODE", "GhosttyTerminalModeConfig"),
        (
            "GhosttyTerminalData",
            "MEMORY_USAGE",
            "GhosttyTerminalMemoryUsage",
        ),
        ("GhosttyRenderStateData", "COLS", "u16"),
        ("GhosttyRenderStateData", "ROWS", "u16"),
        (
            "GhosttyRenderStateData",
            "CURSOR",
            "GhosttyRenderStateCursor",
        ),
        (
            "GhosttyRenderStateData",
            "COLORS",
            "GhosttyRenderStateColors",
        ),
        ("GhosttyRenderStateRowCellsData", "RAW", "GhosttyCell"),
        ("GhosttyRenderStateRowCellsData", "STYLE", "GhosttyStyle"),
        (
            "GhosttyRenderStateRowCellsData",
            "GRAPHEMES_BUF",
            "GhosttyCodepointBuffer",
        ),
        ("GhosttyCellData", "CODEPOINT", "u32"),
        ("GhosttyCellData", "CONTENT_TAG", "GhosttyCellContentTag"),
        ("GhosttyCellData", "WIDE", "GhosttyCellWide"),
        ("GhosttyCellData", "HAS_STYLING", "bool"),
        (
            "GhosttyCellData",
            "COLOR_PALETTE",
            "GhosttyColorPaletteIndex",
        ),
        ("GhosttyCellData", "COLOR_RGB", "GhosttyColorRgb"),
    ] {
        assert_eq!(types[name]["keys"][key]["type"], kind, "{name}.{key}");
    }
    assert_eq!(types["GhosttyColorPaletteIndex"]["type"], "u8");
    let palette = &types["GhosttyTerminalOption"]["keys"]["COLOR_PALETTE"];
    assert_eq!(
        (&palette["elem"], &palette["count"]),
        (&"GhosttyColorRgb".into(), &256.into())
    );
    for (name, rest) in [
        ("GhosttyTerminalWritePtyFn", &["pointer", "u64"][..]),
        ("GhosttyTerminalBellFn", &[]),
        ("GhosttyTerminalRenderHoldFn", &["bool"]),
    ] {
        let params = types[name]["params"].as_array().unwrap();
        let kinds: Vec<_> = params.iter().map(|p| p["type"].as_str().unwrap()).collect();
        assert_eq!(
            kinds,
            [&["GhosttyTerminal", "pointer"], rest].concat(),
            "{name}"
        );
        assert_eq!(types[name]["return"]["type"], "void", "{name}");
    }
}

/// The options of the build. Images and the rest are not in the library.
#[test]
fn build() {
    assert_eq!(crate::version(), "1.1.0");
    let has = |data| {
        let mut out = false;
        let result = unsafe { sys::ghostty_build_info(data, (&raw mut out).cast()) };
        assert_eq!(result, sys::SUCCESS);
        out
    };
    use sys::info;
    assert!([info::FORMATTER, info::SELECTION, info::RENDER_STATE].map(has) == [true; 3]);
    let absent = [
        info::KITTY_GRAPHICS,
        info::SNAPSHOT,
        info::SEARCH,
        info::INPUT_ENCODE,
        info::GLYPH_PROTOCOL,
    ];
    assert!(absent.map(has) == [false; 5]);
    let mut mode = -1i32;
    let result = unsafe { sys::ghostty_build_info(info::OPTIMIZE, (&raw mut mode).cast()) };
    // GHOSTTY_OPTIMIZE_RELEASE_SAFE
    assert_eq!((result, mode), (sys::SUCCESS, 1));
}
