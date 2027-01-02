use super::*;

const LIMITS: Limits = Limits {
    scrollback_lines: 1_000,
    scrollback_bytes: 8 * 1024 * 1024,
    answers: 1_024,
};

fn terminal(cols: u16, rows: u16) -> Terminal {
    Terminal::new(cols, rows, LIMITS).unwrap()
}

/// The visible text, with a space for an empty cell and nothing for the
/// second half of a wide character.
fn lines(terminal: &mut Terminal) -> Vec<String> {
    let mut lines = Vec::new();
    terminal
        .frame()
        .unwrap()
        .cells(|row, _, cell| {
            lines.resize(usize::from(row) + 1, String::new());
            let line = &mut lines[usize::from(row)];
            match cell.width {
                Width::Tail | Width::Head => assert!(cell.text.is_empty()),
                _ if cell.text.is_empty() => line.push(' '),
                _ => line.extend(cell.text),
            }
        })
        .unwrap();
    lines.iter().map(|line| line.trim_end().into()).collect()
}

fn style(terminal: &mut Terminal, at: u16) -> Style {
    let mut found = None;
    terminal
        .frame()
        .unwrap()
        .cells(|row, col, cell| {
            if (row, col) == (0, at) {
                found = Some(cell.style);
            }
        })
        .unwrap();
    found.unwrap()
}

#[test]
fn text_and_cursor() {
    let mut t = terminal(10, 3);
    assert_eq!((t.cols(), t.rows()), (10, 3));
    // Cut within a sequence and within a character.
    let text = "ab\r\n\x1b[1mé漢c".as_bytes();
    for byte in text {
        t.write(&[*byte]);
    }
    assert_eq!(lines(&mut t), ["ab", "é漢c", ""]);
    let frame = t.frame().unwrap();
    assert_eq!((frame.cols().unwrap(), frame.rows().unwrap()), (10, 3));
    let cursor = frame.cursor().unwrap().unwrap();
    assert_eq!((cursor.row, cursor.col), (1, 4));
    assert_eq!((cursor.shape, cursor.on_tail), (CursorShape::Block, false));
    for (code, shape) in [(4, CursorShape::Underline), (6, CursorShape::Bar)] {
        t.write(format!("\x1b[{code} q").as_bytes());
        let cursor = t.frame().unwrap().cursor().unwrap().unwrap();
        assert_eq!((cursor.shape, cursor.blinking), (shape, false));
    }
    t.write(b"\x1b[?25l");
    assert_eq!(t.frame().unwrap().cursor().unwrap(), None);
}

#[test]
fn widths_and_combining_characters() {
    let mut t = terminal(3, 2);
    // The second wide character does not fit into the first line.
    t.write("漢漢e\u{301}".as_bytes());
    let mut seen = Vec::new();
    let frame = t.frame().unwrap();
    frame
        .cells(|_, _, cell| seen.push((cell.text.to_vec(), cell.width)))
        .unwrap();
    assert_eq!(
        seen,
        [
            (vec!['漢'], Width::Wide),
            (vec![], Width::Tail),
            (vec![], Width::Head),
            (vec!['漢'], Width::Wide),
            (vec![], Width::Tail),
            (vec!['e', '\u{301}'], Width::Narrow),
        ]
    );
    // The library limits a cell, and only the first ones are given on.
    let mut t = terminal(3, 1);
    t.write("a".as_bytes());
    let before = t.memory();
    for _ in 0..1_000 {
        t.write("\u{301}".repeat(1_000).as_bytes());
    }
    let mut most = 0;
    let frame = t.frame().unwrap();
    frame
        .cells(|_, _, cell| most = most.max(cell.text.len()))
        .unwrap();
    assert_eq!(most, SHOWN);
    assert!(t.memory() < before + 1024 * 1024);
}

#[test]
fn styles() {
    let mut t = terminal(20, 2);
    t.write(b"a\x1b[1;2;3;5;7;8;9;53;4:3;31;48;2;1;2;3;58;5;200mb\x1b[0;42m\x1b[K");
    assert_eq!(style(&mut t, 0), Style::default());
    assert_eq!(
        style(&mut t, 1),
        Style {
            foreground: Color::Palette(1),
            background: Color::Rgb(Rgb { r: 1, g: 2, b: 3 }),
            underline_color: Color::Palette(200),
            bold: true,
            italic: true,
            faint: true,
            blink: true,
            inverse: true,
            invisible: true,
            strikethrough: true,
            overline: true,
            underline: Underline::Curly,
        }
    );
    // Erased cells have a background and no text.
    let erased = |background| Style {
        background,
        ..Default::default()
    };
    assert_eq!(style(&mut t, 5), erased(Color::Palette(2)));
    t.write(b"\x1b[48;2;9;8;7m\x1b[K");
    let color = Color::Rgb(Rgb { r: 9, g: 8, b: 7 });
    assert_eq!(style(&mut t, 5), erased(color));
}

#[test]
fn colors_lie_under_those_of_the_program() {
    let mut t = terminal(5, 1);
    let rgb = |r, g, b| Rgb { r, g, b };
    let mut colors = Colors {
        foreground: rgb(1, 1, 1),
        background: rgb(2, 2, 2),
        cursor: Some(rgb(3, 3, 3)),
        palette: std::array::from_fn(|i| rgb(i as u8, 0, 0)),
    };
    t.set_colors(&colors).unwrap();
    t.write(b"\x1b]4;5;#0a0b0c\x07\x1b]11;#0d0e0f\x07");
    let seen = t.frame().unwrap().colors().unwrap();
    assert_eq!(seen.foreground, rgb(1, 1, 1));
    assert_eq!(seen.background, rgb(13, 14, 15));
    assert_eq!(seen.cursor, Some(rgb(3, 3, 3)));
    assert_eq!(seen.palette[4], rgb(4, 0, 0));
    assert_eq!(seen.palette[5], rgb(10, 11, 12));
    // Another theme leaves the program's own.
    colors.foreground = rgb(4, 4, 4);
    colors.cursor = None;
    t.set_colors(&colors).unwrap();
    let seen = t.frame().unwrap().colors().unwrap();
    assert_eq!(seen.foreground, rgb(4, 4, 4));
    assert_eq!(seen.background, rgb(13, 14, 15));
    assert_eq!(seen.cursor, None);
    t.write(b"\x1b]104\x07\x1b]111\x07");
    let seen = t.frame().unwrap().colors().unwrap();
    assert_eq!(seen.background, rgb(2, 2, 2));
    assert_eq!(seen.palette[5], rgb(5, 0, 0));
}

#[test]
fn answers_bell_and_modes() {
    let mut t = terminal(10, 4);
    t.write(b"\r\nab\x1b[6n\x07\x1b[?1h\x1b[4h\x1b[?1$p");
    assert_eq!(t.take_answers(), b"\x1b[2;3R\x1b[?1;1$y");
    assert_eq!(t.take_answers(), b"");
    assert_eq!((t.take_bell(), t.take_bell()), (true, false));
    assert_eq!(t.mode(Mode::Private(1)), Some(true));
    assert_eq!(t.mode(Mode::Ansi(4)), Some(true));
    assert_eq!(t.mode(Mode::Private(2004)), Some(false));
    assert_eq!(t.mode(Mode::Private(31_000)), None);
    // 1 and 4 are on, and these differ from them only in the highest bit.
    assert_eq!(t.mode(Mode::Private(0x8001)), None);
    assert_eq!(t.mode(Mode::Ansi(0x8004)), None);
    // Nobody takes them, so only whole ones up to the limit stay.
    t.write(&b"\x1b[6n".repeat(10_000));
    let answers = t.take_answers();
    assert_eq!(answers, b"\x1b[2;3R".repeat(1_024 / 6));
    t.write(b"\x1b[6n");
    assert_eq!(t.take_answers(), b"\x1b[2;3R");
}

#[test]
fn held_back_drawing() {
    let mut t = terminal(10, 1);
    t.write(b"old\x1b[?2026h\rnew\x1b[6n");
    assert!(t.is_held());
    assert_eq!(lines(&mut t), ["old"]);
    // It reads on and answers.
    assert_eq!(t.take_answers(), b"\x1b[1;4R");
    t.write(b"er\x1b[?2026l!");
    assert!(!t.is_held());
    assert_eq!(lines(&mut t), ["newer!"]);
    t.write(b"\x1b[?2026h\rlater ");
    assert_eq!(lines(&mut t), ["newer!"]);
    t.end_hold().unwrap();
    assert!(!t.is_held());
    assert_eq!(lines(&mut t), ["later"]);
    // A new size ends it too.
    t.write(b"\x1b[?2026h\rlast ");
    t.resize(8, 1).unwrap();
    assert!(!t.is_held());
    assert_eq!(lines(&mut t), ["last"]);
}

#[test]
fn scrolling_and_sizes() {
    let mut t = terminal(10, 3);
    for i in 0..10 {
        t.write(format!("{i}\r\n").as_bytes());
    }
    assert_eq!(t.scrollback(), 8);
    assert_eq!(lines(&mut t), ["8", "9", ""]);
    t.scroll(Scroll::Lines(2)).unwrap();
    assert_eq!(lines(&mut t), ["6", "7", "8"]);
    // It stays there while output arrives, and the cursor is out of view.
    t.write(b"x\r\ny\r\n");
    assert_eq!(lines(&mut t), ["6", "7", "8"]);
    assert_eq!(t.frame().unwrap().cursor().unwrap(), None);
    t.scroll(Scroll::Lines(-1)).unwrap();
    assert_eq!(lines(&mut t), ["7", "8", "9"]);
    t.scroll(Scroll::Lines(i32::MAX)).unwrap();
    assert_eq!(lines(&mut t), ["0", "1", "2"]);
    t.scroll(Scroll::Lines(i32::MIN)).unwrap();
    assert_eq!(lines(&mut t), ["x", "y", ""]);
    t.scroll(Scroll::Top).unwrap();
    assert_eq!(lines(&mut t), ["0", "1", "2"]);
    t.scroll(Scroll::Bottom).unwrap();
    assert_eq!(lines(&mut t), ["x", "y", ""]);
    // Lines are wrapped again. A size of zero becomes one.
    let mut t = terminal(6, 3);
    t.write(b"abcdef");
    t.resize(3, 3).unwrap();
    assert_eq!(lines(&mut t), ["abc", "def", ""]);
    t.resize(6, 3).unwrap();
    assert_eq!(lines(&mut t)[0], "abcdef");
    t.resize(0, 0).unwrap();
    assert_eq!((t.cols(), t.rows()), (1, 1));
    t.resize(u16::MAX, 2).unwrap();
    assert_eq!((t.cols(), t.rows()), (u16::MAX, 2));
}

#[test]
fn scrollback_stays_limited() {
    // A terminal that must keep 5,000 lines of plain text asks for 10,000.
    for cols in [10, 20, 80, 150, 400] {
        let limits = Limits {
            scrollback_lines: 10_000,
            scrollback_bytes: 64 * 1024 * 1024,
            ..LIMITS
        };
        let mut t = Terminal::new(cols, 24, limits).unwrap();
        let mut least = usize::MAX;
        for i in 0..30_000 {
            t.write(b"plain\r\n");
            if i >= 10_100 {
                least = least.min(t.scrollback());
            }
        }
        assert!(least >= 5_000, "{cols} columns: {least}");
        assert!(t.scrollback() <= 10_000);
    }
    // Lines that need the most memory reach the other limit first.
    let mut t = Terminal::new(
        80,
        24,
        Limits {
            scrollback_lines: usize::MAX,
            ..LIMITS
        },
    )
    .unwrap();
    let mut n = 0u32;
    let mut most = 0;
    for _ in 0..200 {
        let mut text = String::new();
        for _ in 0..4_000 {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            text += &format!(
                "\x1b[38;5;{}m{}\u{301}",
                n >> 24,
                (b'a' + (n >> 9 & 15) as u8) as char
            );
        }
        t.write(text.as_bytes());
        most = most.max(t.memory());
    }
    assert!(most < 2 * LIMITS.scrollback_bytes, "{most}");
}

#[test]
fn moves_to_another_thread() {
    let mut t = terminal(10, 1);
    t.write(b"one");
    let mut t = std::thread::spawn(move || {
        t.write(b" two");
        t
    })
    .join()
    .unwrap();
    assert_eq!(lines(&mut t), ["one two"]);
}

#[test]
fn debug_output_has_no_content() {
    let mut t = terminal(20, 1);
    t.write(b"marker-7f3a");
    assert_eq!(format!("{t:?}"), "Terminal");
    assert_eq!(format!("{:?}", t.frame().unwrap()), "Frame");
}

/// Bytes with many control sequences do not break the binding. What the app
/// lets through is the business of its guard.
#[test]
fn random_bytes() {
    let mut n = 7u64;
    let mut next = |end: usize| {
        n = n
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (n >> 33) as usize % end
    };
    let parts: [&[u8]; 14] = [
        b"\x1b[",
        b"\x1b]",
        b"\x1bP",
        b"\x1b_",
        b"\x1b",
        b"?",
        b";",
        b"\x07",
        b"\x1b\\",
        b"\x9b",
        b"\r\n",
        b"2026",
        b"\xe6\xbc\xa2",
        b"\xcc\x81",
    ];
    let mut t = terminal(40, 10);
    let size = if cfg!(debug_assertions) {
        20_000
    } else {
        400_000
    };
    for i in 0..size {
        if next(3) == 0 {
            t.write(parts[next(parts.len())]);
        } else {
            t.write(&[next(256) as u8]);
        }
        if i % 97 == 0 {
            t.resize(1 + next(90) as u16, 1 + next(30) as u16).unwrap();
            let _ = t.scroll(Scroll::Lines(next(9) as i32 - 4));
            lines(&mut t);
            t.take_answers();
        }
    }
    assert!(t.memory() < 4 * LIMITS.scrollback_bytes);
}
