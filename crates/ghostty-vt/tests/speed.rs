//! 100 MB of output while another thread copies the screen 60 times a second,
//! as a view does. Nothing is drawn. Run it in release:
//! `cargo test --release -p ghostty-vt --test speed`. A debug build only runs a
//! small amount, without limits on time.
use ghostty_vt::{Limits, Style, Terminal, Width};
use std::{
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

const MB: usize = 1024 * 1024;
const FULL: bool = !cfg!(debug_assertions);
const FRAME: Duration = Duration::from_nanos(16_666_667);
/// Read at once while the terminal is locked, as in `crates/terminal`.
const SLICE: usize = 16 * 1024;
const SCROLLBACK: usize = 64 * MB;

/// `TERMINAL_MB` sets another amount.
fn total() -> usize {
    let own = std::env::var("TERMINAL_MB").ok();
    let own = own.and_then(|v| v.parse::<usize>().ok());
    own.unwrap_or(if FULL { 100 } else { 2 }) * MB
}

/// Plain lines, as from a long log.
fn log() -> Vec<u8> {
    let line = |i| {
        let (worker, ms) = (i % 7, i % 977);
        format!("2026-01-01 00:00:00 sample[{i}]: worker {worker} finished in {ms} ms\r\n")
    };
    (0..20_000).map(line).collect::<String>().into_bytes()
}

/// Every cell with its own colors, drawn over and over from the top.
fn colors() -> Vec<u8> {
    let mut out = String::new();
    let mut n = 1u32;
    for _ in 0..60 {
        out += "\x1b[H";
        for _ in 0..4_000 {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let (a, b, c) = (n >> 24, n >> 16 & 255, n >> 8 & 255);
            let text = (b'!' + (n >> 9 & 63) as u8) as char;
            out += &format!("\x1b[38;2;{a};{b};{c};48;2;{c};{a};{b}m{text}");
        }
    }
    out.into_bytes()
}

/// About 21,000 different wide characters.
fn wide() -> Vec<u8> {
    let all = (0x4e00..0x9fa5).filter_map(char::from_u32);
    all.collect::<String>().into_bytes()
}

/// Combining characters on every cell, in lines that go to the scrollback.
fn combining() -> Vec<u8> {
    "e\u{301}\u{302}\u{303}".repeat(50_000).into_bytes()
}

/// A program that begins and ends holding back drawing without a pause.
fn holds() -> Vec<u8> {
    b"\x1b[?2026hx\x1b[?2026l".repeat(20_000)
}

/// A lock that lets the other thread have its turn, like that of the terminal.
struct Fair {
    next: Mutex<()>,
    terminal: Mutex<Terminal>,
}

impl Fair {
    fn lock(&self) -> MutexGuard<'_, Terminal> {
        let _next = self.next.lock().unwrap();
        self.terminal.lock().unwrap()
    }
}

struct Times(Vec<Duration>);

impl Times {
    fn at(&mut self, part: f64) -> f64 {
        self.0.sort();
        self.0[((self.0.len() - 1) as f64 * part) as usize].as_secs_f64() * 1e3
    }
}

type Seen = Vec<(Option<char>, Option<Box<[char]>>, Width, Style)>;

fn run(name: &str, chunk: &[u8], total: usize) {
    let limits = Limits {
        // Whole pages are removed, so this keeps at least 5,000.
        scrollback_lines: 10_000,
        scrollback_bytes: SCROLLBACK,
        answers: 64 * 1024,
    };
    let terminal = Fair {
        next: Mutex::new(()),
        terminal: Mutex::new(Terminal::new(150, 40, limits).unwrap()),
    };
    let done = AtomicBool::new(false);
    let (mut frames, mut waits) = (Times(vec![]), Times(vec![]));
    let mut memory = vec![];
    let mut slowest = Duration::ZERO;
    let took = std::thread::scope(|scope| {
        let writer = scope.spawn(|| {
            let (mut written, mut slowest) = (0, Duration::ZERO);
            let start = Instant::now();
            for slice in chunk.chunks(SLICE).cycle() {
                let mut terminal = terminal.lock();
                let begin = Instant::now();
                terminal.write(slice);
                slowest = slowest.max(begin.elapsed());
                drop(terminal);
                written += slice.len();
                if written >= total {
                    break;
                }
            }
            done.store(true, Relaxed);
            (start.elapsed(), slowest)
        });
        let mut next = Instant::now();
        while !done.load(Relaxed) || frames.0.len() < 5 {
            next += FRAME;
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
            let begin = Instant::now();
            let mut terminal = terminal.lock();
            waits.0.push(begin.elapsed());
            let mut seen: Seen = Vec::with_capacity(6_000);
            let frame = terminal.frame().unwrap();
            frame
                .cells(|_, _, cell| {
                    let rest = cell.text.get(1..).filter(|rest| !rest.is_empty());
                    seen.push((
                        cell.text.first().copied(),
                        rest.map(Into::into),
                        cell.width,
                        cell.style,
                    ));
                })
                .unwrap();
            frames.0.push(begin.elapsed());
            assert_eq!(seen.len(), 6_000);
            memory.push(terminal.memory());
        }
        let (took, longest) = writer.join().unwrap();
        slowest = longest;
        took
    });
    println!(
        "{name}: {} MB in {:.2} s, {} lines above the screen",
        total / MB,
        took.as_secs_f64(),
        terminal.lock().scrollback()
    );
    println!(
        "  wait for the lock and copy of the screen (ms): middle {:.2}, longest {:.2}, of {}",
        frames.at(0.5),
        frames.at(1.),
        frames.0.len()
    );
    println!(
        "  wait alone (ms): longest {:.2}; one slice: longest {:.2}",
        waits.at(1.),
        slowest.as_secs_f64() * 1e3
    );
    let most = memory.iter().max().unwrap();
    println!("  text memory: at most {:.1} MB", *most as f64 / MB as f64);
    assert!(*most < 2 * SCROLLBACK, "the scrollback is not limited");
    if FULL {
        assert!(frames.at(1.) < 16., "a copy took {:.1} ms", frames.at(1.));
    }
}

fn main() {
    let total = total();
    run("log", &log(), total);
    run("colors", &colors(), total);
    run("wide", &wide(), total);
    run("combining", &combining(), total);
    // Each hold copies the screen once more, so this is much slower.
    run("holds", &holds(), total / 50);
    println!("speed ... ok");
}
