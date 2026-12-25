//! 100 MB of output while the view draws and takes keys. Run it in release:
//! `cargo test --release -p terminal --test speed`. A debug build only runs a
//! small amount, without limits on time.
mod common;
use common::Shell;
use gpui_kit::{AnyWindowHandle, Focusable, HeadlessAppContext, Keystroke, prelude::*, px, size};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};
use terminal::Content;

struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size(), Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const MB: usize = 1024 * 1024;
const FULL: bool = !cfg!(debug_assertions);
/// `TERMINAL_MB` sets another amount.
fn total() -> usize {
    let own = std::env::var("TERMINAL_MB")
        .ok()
        .and_then(|v| v.parse::<usize>().ok());
    own.unwrap_or(if FULL { 100 } else { 2 }) * MB
}
const FRAME: Duration = Duration::from_nanos(16_666_667);

fn resident() -> usize {
    let pid = std::process::id().to_string();
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &pid])
        .output()
        .unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .trim()
        .parse::<usize>()
        .unwrap()
        / 1024
}

/// Plain lines, as from a long log.
fn log() -> Vec<u8> {
    let mut out = String::new();
    for i in 0..20_000 {
        out += &format!(
            "2026-01-01 00:00:00 sample[{i}]: worker {} finished in {} ms\r\n",
            i % 7,
            i % 977
        );
    }
    out.into_bytes()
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
            out += &format!(
                "\x1b[38;2;{a};{b};{c};48;2;{c};{a};{b}m{}",
                (b'!' + (n >> 9 & 63) as u8) as char
            );
        }
    }
    out.into_bytes()
}

/// About 21,000 different wide characters.
fn wide() -> Vec<u8> {
    (0x4e00..0x9fa5)
        .filter_map(char::from_u32)
        .collect::<String>()
        .into_bytes()
}

struct Times(Vec<Duration>);

impl Times {
    fn at(&mut self, part: f64) -> f64 {
        self.0.sort();
        self.0[((self.0.len() - 1) as f64 * part) as usize].as_secs_f64() * 1e3
    }
}

fn run(name: &str, chunk: Vec<u8>, app: &mut HeadlessAppContext, pixels: bool) {
    let mut built = None;
    let window: AnyWindowHandle = app
        .open_window(size(px(1200.), px(800.)), |window, cx| {
            let b = common::build(window, cx);
            let focus = b.terminal.focus_handle(cx);
            window.focus(&focus, cx);
            let root = b.root.clone();
            built = Some(b);
            cx.new(|_| Shell(root))
        })
        .unwrap()
        .into();
    app.simulate_window_scale_factor_change(window, 2.);
    app.run_until_parked();
    let built = built.unwrap();
    app.update_window(window, |_, w, cx| w.draw(cx).clear(cx))
        .unwrap();
    let grid = built.session.with(|engine| engine.size());
    let output = built.output.clone();
    let done = Arc::new(AtomicBool::new(false));
    let end = done.clone();
    let written = Arc::new(AtomicUsize::new(0));
    let count = written.clone();
    let start = Instant::now();
    let writer = std::thread::spawn(move || {
        // As much at once as one message of the connection may hold.
        for part in chunk.chunks(64 * 1024).cycle() {
            output.send(Content::new(part)).unwrap();
            if count.fetch_add(part.len(), Relaxed) >= total() {
                break;
            }
        }
        end.store(true, Relaxed);
        start.elapsed()
    });
    let (mut frames, mut keys, mut gpu) = (Times(vec![]), Times(vec![]), Times(vec![]));
    let mut memory = vec![];
    let mut next = Instant::now();
    while !done.load(Relaxed) || frames.0.len() < 30 {
        next += FRAME;
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
        let begin = Instant::now();
        app.update_window(window, |_, w, cx| {
            built.terminal.update(cx, |_, cx| cx.notify());
            w.draw(cx).clear(cx);
        })
        .unwrap();
        frames.0.push(begin.elapsed());
        if pixels && frames.0.len() % 10 == 0 {
            let begin = Instant::now();
            app.capture_screenshot(window).unwrap();
            gpu.0.push(begin.elapsed());
        }
        let begin = Instant::now();
        built.sent();
        app.update_window(window, |_, w, cx| {
            w.dispatch_keystroke(Keystroke::parse("ctrl-c").unwrap(), cx);
        })
        .unwrap();
        keys.0.push(begin.elapsed());
        assert_eq!(built.sent(), "\x03");
        memory.push((written.load(Relaxed), LIVE.load(Relaxed)));
    }
    let took = writer.join().unwrap();
    let near = |part: f64| {
        let at = (total() as f64 * part) as usize;
        memory
            .iter()
            .find(|m| m.0 >= at)
            .unwrap_or(memory.last().unwrap())
            .1
            / MB
    };
    let megabytes = total() / MB;
    println!(
        "{name}: {megabytes} MB in {:.2} s, {} x {} cells",
        took.as_secs_f64(),
        grid.columns,
        grid.rows
    );
    println!(
        "  update (ms): middle {:.2}, 99% {:.2}, longest {:.2}, of {}",
        frames.at(0.5),
        frames.at(0.99),
        frames.at(1.),
        frames.0.len()
    );
    println!(
        "  Control-C (ms): middle {:.3}, longest {:.3}",
        keys.at(0.5),
        keys.at(1.)
    );
    if !gpu.0.is_empty() {
        println!(
            "  drawing and reading back the picture (ms): middle {:.2}, longest {:.2}",
            gpu.at(0.5),
            gpu.at(1.)
        );
    }
    println!(
        "  heap (MB) after 25/50/75/100%: {} {} {} {}; process {} MB",
        near(0.25),
        near(0.5),
        near(0.75),
        near(1.),
        resident()
    );
    if FULL {
        assert!(
            frames.at(1.) < 16.,
            "an update took {:.1} ms",
            frames.at(1.)
        );
        assert!(keys.at(1.) < 16., "Control-C took {:.1} ms", keys.at(1.));
        assert!(near(1.) <= near(0.5) + 2, "memory still grows");
    }
}

fn main() {
    let text = gpui_kit::platform::current_platform(true).text_system();
    let mut app = HeadlessAppContext::with_platform(
        text,
        Arc::new(()),
        // CI on Linux has no graphics device. Layout and text still run there.
        || {
            if cfg!(target_os = "macos") {
                gpui_kit::platform::current_headless_renderer()
            } else {
                Ok(None)
            }
        },
    );
    app.update(common::initialize);
    let pixels = cfg!(target_os = "macos");
    run("log", log(), &mut app, pixels);
    run("colors", colors(), &mut app, pixels);
    run("wide", wide(), &mut app, pixels);
    println!("speed ... ok");
    // The invented connections are still open.
    std::process::exit(0);
}
