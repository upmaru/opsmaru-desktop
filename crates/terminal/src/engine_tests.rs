//! Hostile output, with every allocation counted.
use super::*;
use crate::guard::{MAX_COMBINING, MAX_STRING};
use alacritty_terminal::event::VoidListener;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    sync::mpsc::channel,
    time::Duration,
};

/// Counts what each thread holds, because other tests run at the same time.
struct Counting;

thread_local! {
    static LIVE: Cell<usize> = const { Cell::new(0) };
    static PEAK: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let live = LIVE.get().wrapping_add(layout.size());
        LIVE.set(live);
        // Below zero is what another thread allocated.
        if live as isize > PEAK.get() as isize {
            PEAK.set(live);
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        LIVE.set(LIVE.get().wrapping_sub(layout.size()));
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const SIZE: Size = Size {
    columns: 90,
    rows: 24,
};
const MB: usize = 1024 * 1024;

/// The most memory `f` had at once, on top of what was there.
fn peak<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let before = LIVE.get();
    PEAK.set(before);
    let result = f();
    (result, PEAK.get().wrapping_sub(before))
}

fn engine() -> Engine {
    let mut engine = Engine::new(SIZE);
    engine.set_colors(crate::colors::DARK);
    engine
}

#[test]
fn combining_characters_stay_limited() {
    let flood = "\u{301}".repeat(2_000_000);
    // The engine alone keeps all of them.
    let ((kept, _), raw) = peak(|| {
        let mut term = Term::new(Config::default(), &SIZE, VoidListener);
        let mut parser: Processor = Processor::new();
        parser.advance(&mut term, b"a");
        parser.advance(&mut term, flood.as_bytes());
        let kept = term.grid()[Line(0)][Column(0)].zerowidth().unwrap().len();
        (kept, term)
    });
    assert_eq!(kept, 2_000_000);
    let (mut engine, guarded) = peak(|| {
        let mut engine = engine();
        engine.advance(b"a");
        engine.advance(flood.as_bytes());
        engine
    });
    let kept = engine.screen().rows[0][0].combining.as_ref().unwrap().len();
    assert_eq!(kept, MAX_COMBINING);
    println!(
        "4 MB of combining characters: engine {} MB, guarded {} MB",
        raw / MB,
        guarded / MB
    );
    assert!(guarded < 8 * MB, "{guarded}");
    // Also at the end of a line, on a wide character and by repetition.
    engine.advance(format!("\x1b[2J\x1b[H{}{}", "x".repeat(90), &flood[..200]).as_bytes());
    engine.advance(format!("\x1b[2;1H世{}", &flood[..200]).as_bytes());
    engine.advance("\x1b[3;1Hb\u{301}\x1b[60000b".as_bytes());
    let screen = engine.screen();
    for (x, y) in [(89, 0), (0, 1), (0, 2)] {
        let kept = screen.rows[y][x].combining.as_ref().map_or(0, |c| c.len());
        assert!((1..=MAX_COMBINING).contains(&kept), "{kept} at {x}, {y}");
    }
}

#[test]
fn unfinished_strings_stay_limited() {
    let part = &vec![b'x'; MB];
    let feed = |take: &mut dyn FnMut(&[u8]), start: &[u8]| {
        peak(move || {
            take(start);
            for _ in 0..20 {
                take(part);
            }
        })
        .1
    };
    let mut term = Term::new(Config::default(), &SIZE, VoidListener);
    let mut parser: Processor = Processor::new();
    let raw = feed(&mut |b| parser.advance(&mut term, b), b"\x1b]0;");
    let mut guarded = 0;
    // Title, link, clipboard, device control, application command, privacy
    // message, and a control character inside the introducer.
    for start in [
        "\x1b]0;",
        "\x1b]8;;http://",
        "\x1b]52;c;",
        "\x1bP",
        "\x1b_",
        "\x1b^",
        "\x1b\n]0;",
        "\x1b\x1b]2;",
    ] {
        let mut engine = engine();
        guarded = guarded.max(feed(&mut |b| engine.advance(b), start.as_bytes()));
    }
    println!(
        "20 MB in an unfinished string: engine {} MB, guarded {} KB",
        raw / MB,
        guarded / 1024
    );
    assert!(raw >= 20 * MB);
    assert!(guarded < 64 * 1024, "{guarded}");
}

/// The filter changes nothing that is within the limit, however it is cut.
#[test]
fn strings_pass_unchanged() {
    let long = "y".repeat(MAX_STRING + 500);
    let cases = [
        (
            "a\x1b]0;t\x07b\x1b[31mc\x1b]8;;u\x1b\\d\x18e".to_owned(),
            None,
        ),
        (
            format!("a\x1b]{long}\x07b"),
            Some(format!("a\x1b]{}\x07b", &long[..MAX_STRING])),
        ),
        (
            format!("a\x1b]{long}\x1b]{long}\x18b"),
            Some(format!("a\x1b]{0}\x1b]{0}\x18b", &long[..MAX_STRING])),
        ),
    ];
    for (given, expected) in cases {
        let expected = expected.unwrap_or_else(|| given.clone());
        for step in [1, 2, 3, 7, 4095, 4097, usize::MAX] {
            let (mut strings, mut out) = (Strings::default(), vec![]);
            for part in given.as_bytes().chunks(step.min(given.len())) {
                strings.pass(part, |b| out.extend_from_slice(b));
            }
            assert!(out == expected.as_bytes(), "step {step}");
        }
    }
}

/// The worst a program can do to 5,000 lines at a large window size.
#[test]
fn a_full_scrollback_stays_limited() {
    let cell = format!(
        "\x1b[4;58;2;1;2;3m\x1b]8;;http://sample/{}\x07x{}",
        "p".repeat(3000),
        "\u{301}".repeat(100)
    );
    let line = cell.repeat(200) + "\r\n";
    let plain = "x".repeat(200) + "\r\n";
    for (name, line) in [("plain", plain), ("worst", line)] {
        let (engine, used) = peak(|| {
            let mut engine = Engine::new(Size {
                columns: 200,
                rows: 60,
            });
            for _ in 0..SCROLLBACK + 100 {
                engine.advance(line.as_bytes());
            }
            engine
        });
        assert_eq!(engine.history(), SCROLLBACK);
        println!("5,000 lines of 200 {name} cells: {} MB", used / MB);
        assert!(used < 300 * MB, "{used}");
    }
}

#[test]
fn clipboard_titles_and_links_do_nothing() {
    let mut engine = engine();
    engine.advance(b"\x1b]52;c;c2FtcGxl\x07\x1b]52;c;?\x07\x1b]52;p;?\x1b\\");
    engine.advance(b"\x1b]0;sample title\x07\x1b[22t\x1b[23t\x1b[21t\x1b[14t");
    engine.advance(b"\x1b]9;sample note\x07\x1b]777;notify;a;b\x07\x1b]1337;File=:c2FtcGxl\x07");
    engine.advance(b"\x1b]8;;http://sample.invalid\x07link\x1b]8;;\x07");
    assert_eq!(engine.take_answers(), b"");
    assert_eq!(engine.screen().text(0), "link");
    assert_eq!(format!("{engine:?}"), "Engine(..)");
}

/// Every question the engine answers, and the whole answer.
#[test]
fn answers_are_fixed() {
    let mut engine = engine();
    engine.advance(b"\x1b[3;5H");
    // The program first chooses colors that would spell something.
    engine.advance(b"\x1b]4;1;rgb:6c/73/0a\x07\x1b]11;rgb:6c/73/0a\x07");
    for (ask, answer) in [
        ("\x1b[c", "\x1b[?6c"),
        ("\x1b[>c", "\x1b[>0;2600;1c"),
        ("\x1b[5n", "\x1b[0n"),
        ("\x1b[6n", "\x1b[3;5R"),
        ("\x1b[18t", "\x1b[8;24;90t"),
        ("\x1b[?2004$p", "\x1b[?2004;2$y"),
        ("\x1b[?54321$p", "\x1b[?54321;0$y"),
        ("\x1b[4$p", "\x1b[4;2$y"),
        ("\x1b]4;1;?\x07", "\x1b]4;1;rgb:f8f8/7171/7171\x07"),
        ("\x1b]11;?\x1b\\", "\x1b]11;rgb:0e0e/1313/1f1f\x1b\\"),
        ("\x1b[?u", ""),
        ("\x1b[>4;2m\x1b[?4m", ""),
        ("\x05", ""),
        ("\x1bP$qm\x1b\\", ""),
        ("\x1bP+q544e\x1b\\", ""),
    ] {
        engine.advance(ask.as_bytes());
        assert_eq!(
            String::from_utf8(engine.take_answers()).unwrap(),
            answer,
            "{ask:?}"
        );
    }
    // Asking without end keeps at most 64 KB.
    engine.advance("\x1b[c".repeat(1_000_000).as_bytes());
    assert!(engine.take_answers().len() <= 64 * 1024);
}

/// Repeatable without a random number crate.
struct Dice(u64);
impl Dice {
    fn next(&mut self) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize
    }
}

/// An answer with each number as `#`, and `theme` for a color of the theme.
fn form(answer: &str) -> String {
    let mut out = String::new();
    let mut rest = answer;
    while let Some(c) = rest.chars().next() {
        if let Some(color) = rest.strip_prefix("rgb:") {
            let (color, after) = color.split_at(14);
            let known = (0..259).filter_map(|i| crate::colors::DARK.theme(i));
            let known = known.map(|c| {
                let pair = |v: u8| format!("{v:02x}{v:02x}");
                format!("{}/{}/{}", pair(c.r), pair(c.g), pair(c.b))
            });
            assert!(known.into_iter().any(|k| k == color), "{color}");
            out.push_str("theme");
            rest = after;
        } else if c.is_ascii_digit() {
            out.push('#');
            rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

#[test]
fn random_bytes_do_no_harm() {
    let forms = [
        "\x1b[?#c",
        "\x1b[>#;#;#c",
        "\x1b[#n",
        "\x1b[#;#R",
        "\x1b[#;#;#t",
        "\x1b[?#;#$y",
        "\x1b[#;#$y",
        "\x1b]#;theme\x07",
        "\x1b]#;#;theme\x07",
        "\x1b]#;theme",
        "\x1b]#;#;theme",
        "\x1b\\",
    ];
    let mut asked = std::collections::BTreeSet::new();
    let mut dice = Dice(0x5eed_1234_5678_9abc);
    let parts: Vec<&[u8]> = vec![
        b"\x1b[",
        b"\x1b[c",
        b"\x1b[>c",
        b"\x1b[5n",
        b"\x1b[?2004$p",
        b"\x1b[6n",
        b"\x1b[18t",
        b"\x1b]10;?",
        b"\x1b]4;1;?",
        b"$p",
        b"n",
        b"c",
        b"\x1b]",
        b"\x1bP",
        b"\x1b_",
        b";",
        b"9999999999",
        b"65535",
        b"4294967295",
        b"-1",
        b"?",
        b"$",
        b">",
        b" ",
        b"h",
        b"l",
        b"m",
        b"r",
        b"H",
        b"J",
        b"K",
        b"L",
        b"M",
        b"P",
        b"@",
        b"X",
        b"S",
        b"T",
        b"b",
        b"I",
        b"Z",
        b"g",
        b"u",
        b"t",
        b"\x07",
        b"\x1b\\",
        b"\r",
        b"\n",
        b"\t",
        b"\x08",
        b"\x0e",
        b"\x0f",
        b"\x1bc",
        b"\x1b7",
        b"\x1b8",
        b"\x1bM",
        b"\x1b#8",
        b"\x1b(0",
        b"?1049h",
        b"?1049l",
        b"?2026h",
        b"?2026l",
        b"?6h",
        b"?7l",
        b"?3h",
        b"4h",
        b"?25l",
        "世".as_bytes(),
        "\u{301}".as_bytes(),
        "\u{200d}".as_bytes(),
        "\u{202e}".as_bytes(),
        "👩\u{200d}🚀".as_bytes(),
        b"\xff\xfe",
        b"\xe4\xb8",
        b"sample text",
    ];
    let mut fed = 0;
    let (_, used) = peak(|| {
        for round in 0..40 {
            let mut engine = engine();
            for _ in 0..200 {
                let mut bytes = vec![];
                for _ in 0..60 {
                    if dice.next().is_multiple_of(3) {
                        bytes.extend((0..dice.next() % 12).map(|_| dice.next() as u8));
                    } else {
                        bytes.extend_from_slice(parts[dice.next() % parts.len()]);
                    }
                }
                fed += bytes.len();
                engine.advance(&bytes);
                if dice.next().is_multiple_of(9) {
                    engine.resize(Size {
                        columns: 2 + dice.next() % 120,
                        rows: 2 + dice.next() % 50,
                    });
                }
                engine.scroll(dice.next() as i32 % 60 - 30);
                let size = engine.size();
                let (column, row) = (dice.next() % size.columns, dice.next() % size.rows);
                let spot = at(column, row, dice.next().is_multiple_of(2));
                match dice.next() % 6 {
                    0 => engine.select(spot, Unit::Character),
                    1 => engine.select(spot, Unit::Word),
                    2 => engine.select(spot, Unit::Line),
                    3 => engine.select_all(),
                    _ => engine.extend(spot),
                }
                engine.selected();
                let answers = String::from_utf8(engine.take_answers()).unwrap();
                for answer in answers.split('\x1b').skip(1) {
                    let answer = format!("\x1b{answer}");
                    let form = form(&answer);
                    assert!(forms.contains(&form.as_str()), "{answer:?}");
                    asked.insert(form);
                }
                let screen = engine.screen();
                assert_eq!(screen.rows.len(), engine.size().rows, "round {round}");
                assert!(screen.rows.iter().all(|r| r.len() == engine.size().columns));
            }
        }
    });
    assert_eq!(asked.len(), forms.len(), "never asked: {asked:?}");
    println!(
        "{} KB of random sequences: at most {} MB",
        fed / 1024,
        used / MB
    );
}

#[test]
fn programs_draw_as_expected() {
    let mut engine = engine();
    // Wrapping, and rewrapping on resize.
    engine.advance("ab".repeat(60).as_bytes());
    assert_eq!(
        (engine.screen().text(0).len(), engine.screen().text(1).len()),
        (90, 30)
    );
    engine.resize(Size {
        columns: 60,
        rows: 24,
    });
    assert_eq!(
        (engine.screen().text(0).len(), engine.screen().text(1).len()),
        (60, 60)
    );
    engine.resize(SIZE);
    assert_eq!(engine.screen().text(1).len(), 30);
    // The alternate screen comes and goes without touching the text.
    engine.advance(b"\x1b[?1049h\x1b[Hfull screen");
    assert_eq!(engine.screen().text(0), "full screen");
    engine.advance(b"\x1b[?1049l");
    assert_eq!(engine.screen().text(0).len(), 90);
    // Wide and combined characters keep their cells.
    engine.advance("\x1b[2J\x1b[H世界e\u{301}|".as_bytes());
    let row = &engine.screen().rows[0];
    assert!(row[0].wide && row[1].spacer && row[2].wide && row[4].c == 'e' && row[5].c == '|');
    assert_eq!(engine.screen().text(0), "世界e\u{301}|");
    // New output does not move the view while it is scrolled up.
    for i in 0..100 {
        engine.advance(format!("\r\nline {i}").as_bytes());
    }
    engine.scroll(50);
    let before = engine.screen().text(3);
    engine.advance("\r\nmore".repeat(30).as_bytes());
    assert_eq!(engine.screen().text(3), before);
}

fn at(column: usize, row: usize, right: bool) -> Spot {
    Spot { column, row, right }
}

#[test]
fn a_selection_is_copied_as_it_reads() {
    let mut engine = engine();
    engine.advance("one two-three  \r\n世界 four\r\n\r\nfive".as_bytes());
    let mut take = |from: Spot, unit, to: Option<Spot>| {
        engine.select(from, unit);
        to.into_iter().for_each(|to| engine.extend(to));
        engine.selected()
    };
    let some = |text: &str| Some(text.to_owned());
    use Unit::*;
    // A click alone selects nothing.
    assert_eq!(take(at(1, 0, false), Character, None), None);
    let word = take(at(4, 0, false), Character, Some(at(6, 0, true)));
    assert_eq!(word, some("two"));
    // Backward, over a line's empty end, and from half of a wide character.
    let back = take(at(1, 1, false), Character, Some(at(8, 0, false)));
    assert_eq!(back, some("three\n世"));
    assert_eq!(take(at(5, 0, false), Word, None), some("two-three"));
    let words = take(at(5, 0, false), Word, Some(at(6, 1, false)));
    assert_eq!(words, some("two-three\n世界 four"));
    // A line without its break, so that pasting it does not run it.
    assert_eq!(take(at(5, 1, false), Line, None), some("世界 four"));
    let lines = take(at(5, 1, false), Line, Some(at(0, 3, false)));
    assert_eq!(lines, some("世界 four\n\nfive"));
    engine.select_all();
    let all = "one two-three\n世界 four\n\nfive";
    assert_eq!(engine.selected().as_deref(), Some(all));
    engine.clear_selection();
    assert_eq!(engine.selected(), None);
}

#[test]
fn a_selection_stays_with_its_text() {
    let mut engine = engine();
    for i in 0..60 {
        engine.advance(format!("line {i}\r\n").as_bytes());
    }
    engine.scroll(10);
    let text = engine.screen().text(3);
    engine.select(at(0, 3, false), Unit::Line);
    engine.advance(b"more\r\nmore\r\n");
    assert_eq!(engine.selected().as_ref(), Some(&text));
    let screen = engine.screen();
    assert_eq!(screen.text(3), text);
    let drawn = |row: usize| screen.rows[row][0].bg == Some(crate::colors::DARK.selection);
    assert!(drawn(3) && !drawn(2) && !drawn(4));
    // A line that wraps is one line, and it is copied without a break.
    engine.advance(b"\x1b[2J\x1b[H");
    engine.advance("ab".repeat(60).as_bytes());
    engine.scroll_to_end();
    engine.select(at(3, 1, false), Unit::Line);
    assert_eq!(engine.selected(), Some("ab".repeat(60)));
}

/// In the engine alone this reads the line above the first one.
#[test]
fn a_wide_character_that_does_not_fit_can_be_selected() {
    let mut engine = engine();
    engine.advance(format!("{}世", "x".repeat(89)).as_bytes());
    engine.select(at(85, 0, false), Unit::Character);
    engine.extend(at(89, 0, true));
    assert_eq!(engine.selected().as_deref(), Some("xxxx"));
    engine.select(at(89, 0, false), Unit::Character);
    engine.extend(at(89, 0, true));
    assert_eq!(engine.selected(), None);
}

#[test]
fn the_scrollback_can_be_cleared() {
    let mut engine = engine();
    for i in 0..60 {
        engine.advance(format!("\r\nline {i}").as_bytes());
    }
    engine.scroll_to_start();
    engine.select_all();
    engine.clear_scrollback();
    assert_eq!(engine.history(), 0);
    assert_eq!(engine.screen().text(23), "line 59");
    assert_eq!(engine.selected(), None);
}

#[test]
fn cells_have_their_style() {
    let mut engine = engine();
    engine.advance(
        b"\x1b[31ma\x1b[44mb\x1b[0;7mc\x1b[0;8md\x1b[0;4;9me\x1b[0;38;2;1;2;3mf\x1b[0;2mg",
    );
    let row = &engine.screen().rows[0];
    let theme = crate::colors::DARK;
    assert_eq!((row[0].fg, row[0].bg), (theme.ansi[1], None));
    assert_eq!((row[1].fg, row[1].bg), (theme.ansi[1], Some(theme.ansi[4])));
    let inverse = (theme.background, Some(theme.foreground));
    assert_eq!((row[2].fg, row[2].bg), inverse);
    // Hidden text has the color of what is behind it.
    assert_eq!((row[3].fg, row[3].bg), (theme.background, None));
    assert!(row[4].underline && row[4].strikeout && !row[5].underline);
    assert_eq!(row[5].fg, 0x010203);
    assert!(row[6].fg < theme.foreground && row[6].fg > theme.background);
}

#[test]
fn the_cursor_has_a_shape() {
    let mut engine = engine();
    let mut cursor = |bytes: &[u8]| {
        engine.advance(bytes);
        engine.screen().cursor.map(|c| (c.column, c.row, c.shape))
    };
    assert_eq!(cursor(b"ab"), Some((2, 0, Shape::Block)));
    assert_eq!(cursor(b"\x1b[4 q"), Some((2, 0, Shape::Line)));
    assert_eq!(cursor(b"\x1b[6 q"), Some((2, 0, Shape::Bar)));
    assert_eq!(cursor(b"\x1b[?25l"), None);
}

/// A program may hold back its drawing, but not for long and not without limit.
#[test]
fn held_back_output_is_shown() {
    let shown = |engine: &Engine| !engine.screen().text(0).is_empty();
    let mut engine = engine();
    engine.advance(b"\x1b[?2026h\x1b[Hsample");
    assert!(!shown(&engine));
    engine.advance(b"\x1b[?2026l");
    assert!(shown(&engine));
    engine.advance(b"\x1b[2J\x1b[?2026h\x1b[H");
    engine.advance(&b"sample ".repeat(MAX_HELD / 7 + SLICE));
    assert!(shown(&engine));

    let (session, output) = Session::start(self::engine(), |_| {});
    output.send(Content::new("\x1b[?2026hsample")).unwrap();
    let begin = Instant::now();
    while session.with(|engine| !shown(engine)) {
        assert!(begin.elapsed() < Duration::from_secs(10), "never shown");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(begin.elapsed() >= Duration::from_millis(100));
}

#[test]
fn the_reader_answers_and_ends_with_the_view() {
    let (tell, answers) = channel();
    let (session, output) = Session::start(engine(), move |answer| tell.send(answer).unwrap());
    output.send(Content::new("\x1b[6n\x07")).unwrap();
    let answer = answers.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(answer.bytes(), b"\x1b[1;1R");
    assert!(session.take_bell() && !session.take_bell());
    // The connection is still there. The text is not.
    let text = Arc::downgrade(&session.shared);
    drop(session);
    let begin = Instant::now();
    while text.upgrade().is_some() {
        assert!(begin.elapsed() < Duration::from_secs(10), "kept");
    }
    while output.send(Content::new("sample")).is_ok() {}
    assert_eq!(output.send(Content::new("sample")), Err(Closed));
}

/// A program that waits for an answer sends nothing more by itself.
#[test]
fn a_question_in_held_output_is_answered() {
    let (tell, answers) = channel();
    let (session, output) = Session::start(engine(), move |answer| tell.send(answer).unwrap());
    output.send(Content::new("\x1b[?2026h\x07\x1b[6n")).unwrap();
    let answer = answers.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(answer.bytes(), b"\x1b[1;1R");
    assert!(session.take_bell());
}

/// The connection can end before a program shows what it held back.
#[test]
fn the_last_output_is_shown_when_the_connection_ends() {
    let shown = |session: &Session| session.with(|engine| engine.screen().text(0));
    for round in 0..200 {
        let (session, output) = Session::start(engine(), |_| {});
        let copy = output.clone();
        for text in ["\x1b[?2026h", "sam", "ple"] {
            output.send(Content::new(text)).unwrap();
        }
        drop(output);
        copy.send(Content::new("!")).unwrap();
        drop(copy);
        // The last message of the channel, then its end.
        while session.changed.recv_blocking().is_ok() {
            session.seen();
        }
        assert_eq!(shown(&session), "sample!", "round {round}");
    }
    let session = Session::written(engine());
    session.show(b"\x1b[?2026hsample");
    assert_eq!(shown(&session), "sample");
}

/// A quiet connection must not keep the thread, or what `answer` holds.
#[test]
fn a_closed_terminal_ends_its_reader() {
    for round in 0..200 {
        let held = Arc::new(());
        let kept = held.clone();
        let (session, output) = Session::start(engine(), move |_| {
            let _ = &kept;
        });
        if round % 2 == 0 {
            output.send(Content::new("sample")).unwrap();
        }
        drop(session);
        let begin = Instant::now();
        while Arc::strong_count(&held) > 1 {
            assert!(begin.elapsed() < Duration::from_secs(10), "still reads");
            std::thread::yield_now();
        }
        while output.send(Content::new("sample")).is_ok() {
            assert!(begin.elapsed() < Duration::from_secs(10), "still open");
        }
    }
}
