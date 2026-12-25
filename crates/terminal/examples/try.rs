//! A window with an invented shell, for the checks that need a person:
//! `cargo run --release -p terminal --example try`. It starts no program and
//! opens no connection. With `picture <file>` it only writes a picture.
#[path = "../tests/common/mod.rs"]
mod common;
use common::{FONT, Page, Shell};
use gpui_kit::{base::Root, prelude::*, *};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc,
    },
    time::Duration,
};
use terminal::{
    colors::DARK,
    engine::{Engine, Session, Size},
    view::Terminal,
};

const PROMPT: &str = "\x1b[1;32mroot@sample\x1b[0m:\x1b[1;34m~\x1b[0m# ";
const HELP: &str = "This shell is invented. Type anything, or one of:\r\n  \
    keys    show what each key sends, until Control-D\r\n  \
    colors  show the colors\r\n  \
    flood   print until Control-C\r\n  \
    wide    print 21,000 characters\r\n  \
    bell    ring\r\n";

fn colors() -> String {
    let mut out = String::new();
    for i in 0..16 {
        out += &format!("\x1b[38;5;{i}m color {i:2} \x1b[0m\x1b[48;5;{i}m    \x1b[0m");
        out += if i % 4 == 3 { "\r\n" } else { " " };
    }
    out + "\x1b[1mbold\x1b[0m \x1b[2mdim\x1b[0m \x1b[4munderline\x1b[0m \x1b[9mstrike\x1b[0m \x1b[7mreverse\x1b[0m\r\n\
        世界 한국어 e\u{301} a\u{308}\u{301} 👍 != => ->\r\n┌────┬────┐\r\n│ a  │ b  │\r\n└────┴────┘\r\n"
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let mode = arguments.next();
    if mode.as_deref() == Some("picture") {
        return picture(&arguments.next().expect("a file"));
    }
    // Runs the same window without showing it, types into it and ends.
    let hidden = mode.as_deref() == Some("hidden");
    let platform = platform::current_platform(false);
    if hidden {
        platform.set_activation_policy(ActivationPolicy::Accessory);
    }
    Application::with_platform(platform).run(move |cx| {
        common::initialize(cx);
        let bounds = Bounds::centered(None, size(px(900.), px(600.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            show: !hidden,
            focus: !hidden,
            ..Default::default()
        };
        let opening = cx.open_window(options, move |window, cx| {
            let engine = Engine::new(
                Size {
                    columns: 80,
                    rows: 24,
                },
                DARK,
            );
            let (keys, typed) = mpsc::channel::<Vec<u8>>();
            let stop = Arc::new(AtomicBool::new(false));
            let (session, output) = Session::start(engine, |_| {});
            let ended = stop.clone();
            std::thread::spawn(move || shell(&typed, &output, &ended));
            let terminal = cx.new(|cx| {
                let send = move |bytes: &[u8]| {
                    if bytes == b"\x03" {
                        stop.store(true, Relaxed);
                    }
                    let _ = keys.send(bytes.to_vec());
                };
                Terminal::new(session, "sample", DARK, send, cx)
            });
            let focus = terminal.read(cx).focus_handle();
            window.focus(&focus, cx);
            if hidden {
                type_into(&terminal, window, cx);
            }
            let page = cx.new(|_| Page { terminal, backs: 0 });
            let root = cx.new(|cx| Root::new(page, window, cx));
            cx.new(|_| Shell(root))
        });
        opening.detach();
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        if !hidden {
            cx.activate(true);
        }
    });
}

fn type_into(terminal: &Entity<Terminal>, window: &mut Window, cx: &mut App) {
    let terminal = terminal.clone();
    window
        .spawn(cx, async move |cx| {
            for line in ["hello", "colors", "flood", "wide", "keys"] {
                cx.background_executor()
                    .timer(Duration::from_millis(300))
                    .await;
                cx.update(|window, cx| {
                    window.draw(cx).clear(cx);
                    for c in line.chars() {
                        let c = c.to_string();
                        let key = Keystroke {
                            modifiers: Modifiers::default(),
                            key: c.clone(),
                            key_char: Some(c),
                        };
                        window.dispatch_keystroke(key, cx);
                    }
                    window.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
                })
                .unwrap();
                cx.background_executor()
                    .timer(Duration::from_millis(300))
                    .await;
                cx.update(|window, cx| {
                    window.dispatch_keystroke(Keystroke::parse("ctrl-c").unwrap(), cx);
                })
                .unwrap();
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                cx.update(|window, cx| {
                    window.refresh();
                    window.draw(cx).clear(cx);
                    let drawn = terminal.read(cx).drawn.borrow();
                    let rows = &drawn.screen.rows;
                    let shown: Vec<_> = (0..rows.len())
                        .map(|y| drawn.screen.text(y))
                        .filter(|t| !t.is_empty())
                        .collect();
                    println!("{line}: {:?}", &shown[shown.len().saturating_sub(3)..]);
                })
                .unwrap();
            }
            std::process::exit(0);
        })
        .detach();
}

fn shell(typed: &mpsc::Receiver<Vec<u8>>, output: &terminal::engine::Output, stop: &AtomicBool) {
    let say = |text: &str| output.send(text.as_bytes().to_vec()).is_ok();
    say(&format!("{HELP}{PROMPT}"));
    let (mut line, mut show) = (String::new(), false);
    while let Ok(bytes) = typed.recv() {
        if show {
            if bytes == [4] {
                show = false;
                say(PROMPT);
            } else {
                say(&format!(
                    "{:02x?}  {:?}\r\n",
                    bytes,
                    String::from_utf8_lossy(&bytes)
                ));
            }
            continue;
        }
        match bytes.as_slice() {
            b"\r" => {
                say("\r\n");
                stop.store(false, Relaxed);
                match std::mem::take(&mut line).trim() {
                    "" => {}
                    "help" => _ = say(HELP),
                    "colors" => _ = say(&colors()),
                    "bell" => _ = say("\x07"),
                    "keys" => {
                        show = true;
                        say("Press keys. Control-D ends.\r\n");
                        continue;
                    }
                    "wide" => {
                        let all: String = (0x4e00..0x9fa5).filter_map(char::from_u32).collect();
                        say(&(all + "\r\n"));
                    }
                    "flood" => {
                        let mut i = 0u64;
                        while !stop.load(Relaxed) {
                            i += 1;
                            say(&format!("line {i} of output that does not end\r\n").repeat(200));
                        }
                    }
                    other => _ = say(&format!("You typed: {other}\r\n")),
                }
                say(PROMPT);
            }
            [0x7f] => {
                if let Some(c) = line.pop() {
                    say(if c.len_utf8() > 2 {
                        "\x08\x08  \x08\x08"
                    } else {
                        "\x08 \x08"
                    });
                }
            }
            [3] => {
                line.clear();
                say(&format!("^C\r\n{PROMPT}"));
            }
            [0..0x20, ..] => {}
            text => {
                let text = String::from_utf8_lossy(text);
                line += &text;
                say(&text);
            }
        }
    }
}

fn picture(file: &str) {
    let text = platform::current_platform(true).text_system();
    let mut app =
        HeadlessAppContext::with_platform(text, Arc::new(()), platform::current_headless_renderer);
    app.update(|cx| {
        common::initialize(cx);
        cx.text_system().add_fonts(vec![FONT.into()]).unwrap();
    });
    let built = Rc::new(RefCell::new(None));
    let fill = built.clone();
    let window = app
        .open_window(size(px(760.), px(420.)), |window, cx| {
            let b = common::build(window, cx);
            let focus = b.terminal.read(cx).focus_handle();
            window.focus(&focus, cx);
            let root = b.root.clone();
            *fill.borrow_mut() = Some(b);
            cx.new(|_| Shell(root))
        })
        .unwrap()
        .into();
    app.simulate_window_scale_factor_change(window, 2.);
    let built = built.take().unwrap();
    built
        .session
        .engine
        .lock()
        .advance(format!("{HELP}{PROMPT}colors\r\n{}{PROMPT}", colors()).as_bytes());
    for _ in 0..20 {
        app.update_window(window, |_, w, cx| {
            built.terminal.update(cx, |_, cx| cx.notify());
            w.draw(cx).clear(cx)
        })
        .unwrap();
    }
    app.capture_screenshot(window).unwrap().save(file).unwrap();
    std::process::exit(0);
}
