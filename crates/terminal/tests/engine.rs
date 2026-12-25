//! Hostile output, with every allocation counted.
use alacritty_terminal::{
    Term,
    event::VoidListener,
    index::{Column, Line},
    term::Config,
    vte::ansi::Processor,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
};
use terminal::{
    colors::DARK,
    engine::{Engine, SCROLLBACK, Size},
    guard::{MAX_COMBINING, MAX_STRING, Strings},
};

struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
        PEAK.fetch_max(live, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;
/// One test at a time, so that the counts belong to it.
static ALONE: Mutex<()> = Mutex::new(());

const SIZE: Size = Size {
    columns: 90,
    rows: 24,
};
const MB: usize = 1024 * 1024;

fn alone() -> std::sync::MutexGuard<'static, ()> {
    ALONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The most memory `f` had at once, on top of what was there.
fn peak<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let before = LIVE.load(Relaxed);
    PEAK.store(before, Relaxed);
    let result = f();
    (result, PEAK.load(Relaxed) - before)
}

fn engine() -> Engine {
    Engine::new(SIZE, DARK)
}

#[test]
fn combining_characters_stay_limited() {
    let _alone = alone();
    let flood = "\u{301}".repeat(10_000_000);
    // The engine alone keeps all of them.
    let ((kept, _), raw) = peak(|| {
        let mut term = Term::new(Config::default(), &SIZE, VoidListener);
        let mut parser: Processor = Processor::new();
        parser.advance(&mut term, b"a");
        parser.advance(&mut term, flood.as_bytes());
        let kept = term.grid()[Line(0)][Column(0)].zerowidth().unwrap().len();
        (kept, term)
    });
    assert_eq!(kept, 10_000_000);
    let (mut engine, guarded) = peak(|| {
        let mut engine = engine();
        engine.advance(b"a");
        engine.advance(flood.as_bytes());
        engine
    });
    let kept = engine.screen().rows[0][0].combining.as_ref().unwrap().len();
    assert_eq!(kept, MAX_COMBINING);
    println!(
        "20 MB of combining characters: engine {} MB, guarded {} MB",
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
    let _alone = alone();
    let part = &vec![b'x'; MB];
    let feed = |take: &mut dyn FnMut(&[u8]), start: &[u8]| {
        peak(move || {
            take(start);
            for _ in 0..100 {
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
        "100 MB in an unfinished string: engine {} MB, guarded {} KB",
        raw / MB,
        guarded / 1024
    );
    assert!(raw >= 100 * MB);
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
    let _alone = alone();
    let cell = format!(
        "\x1b[4;58;2;1;2;3m\x1b]8;;http://sample/{}\x07x{}",
        "p".repeat(3000),
        "\u{301}".repeat(100)
    );
    let line = cell.repeat(200) + "\r\n";
    let plain = "x".repeat(200) + "\r\n";
    for (name, line) in [("plain", plain), ("worst", line)] {
        let (engine, used) = peak(|| {
            let mut engine = Engine::new(
                Size {
                    columns: 200,
                    rows: 60,
                },
                DARK,
            );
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
    assert_eq!(engine.refused(), 0, "an event asked for something");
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

#[test]
fn random_bytes_do_no_harm() {
    let _alone = alone();
    let mut dice = Dice(0x5eed_1234_5678_9abc);
    let parts: Vec<&[u8]> = vec![
        b"\x1b[",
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
                let screen = engine.screen();
                assert_eq!(screen.rows.len(), engine.size().rows, "round {round}");
                assert!(screen.rows.iter().all(|r| r.len() == engine.size().columns));
            }
        }
    });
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
