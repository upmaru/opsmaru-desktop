//! Types, pastes, composes and prints marked text in a process of its own,
//! then looks for it in everything that process wrote.
mod common;
use common::Shell;
use gpui_kit::{
    AnyWindowHandle, ClipboardItem, Focusable, HeadlessAppContext, Keystroke, NoopTextSystem,
    prelude::*, px, size,
};
use std::{path::Path, process::Command, sync::Arc, time::Duration};
use terminal::{Closed, Content, Event, State};

const MARK: &str = "marked-sample";

fn main() {
    if std::env::var_os("TERMINAL_CHILD").is_some() {
        return child();
    }
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("private");
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let out = Command::new(std::env::current_exe().unwrap())
        .env("TERMINAL_CHILD", "1")
        .env("HOME", &home)
        .env("TMPDIR", &home)
        .env("RUST_LOG", "trace")
        .env("RUST_BACKTRACE", "full")
        .current_dir(&home)
        .output()
        .unwrap();
    let written = [out.stdout, out.stderr].concat();
    let text = String::from_utf8_lossy(&written);
    assert!(out.status.success(), "{text}");
    // It ran, and printed every type that can hold content.
    assert!(text.contains("child ... ok"), "{text}");
    assert!(!holds(&written), "{text}");
    files(&home);
    println!("no marked text in output, errors or files ... ok");
}

fn holds(bytes: &[u8]) -> bool {
    // Also as a list of numbers.
    let numbers: Vec<_> = MARK.bytes().take(4).map(|b| b.to_string()).collect();
    let numbers = numbers.join(", ");
    [MARK, &numbers]
        .iter()
        .any(|m| memchr::memmem::find(bytes, m.as_bytes()).is_some())
}

fn files(at: &Path) {
    for entry in std::fs::read_dir(at).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path);
        } else if path.is_file() {
            assert!(!holds(&std::fs::read(&path).unwrap()), "{path:?}");
        }
    }
}

fn child() {
    let mut app =
        HeadlessAppContext::with_platform(Arc::new(NoopTextSystem), Arc::new(()), || Ok(None));
    app.update(common::initialize);
    let mut built = None;
    let window: AnyWindowHandle = app
        .open_window(size(px(800.), px(540.)), |window, cx| {
            let b = common::build(window, cx);
            let focus = b.terminal.focus_handle(cx);
            window.focus(&focus, cx);
            let root = b.root.clone();
            built = Some(b);
            cx.new(|_| Shell(root))
        })
        .unwrap()
        .into();
    let built = built.unwrap();
    let draw = |app: &mut HeadlessAppContext| {
        app.run_until_parked();
        app.update_window(window, |_, w, cx| w.draw(cx).clear(cx))
            .unwrap();
    };
    let press = |app: &mut HeadlessAppContext, key: &'static str| {
        draw(app);
        app.update_window(window, |_, w, cx| {
            w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
        })
        .unwrap();
        draw(app);
    };
    // Printed, also in places that the terminal leaves out or cannot read.
    let output = format!(
        "{MARK}\r\n\x1b]0;{MARK}\x07\x1b]52;c;{MARK}\x07\x1b]8;;{MARK}\x07{MARK}\x1b]8;;\x07\
         \x1b]777;{MARK}\x07\x1bP{MARK}\x1b\\\x1b_{MARK}\x1b\\\x1b[{MARK}\x1b]4;{MARK}\x07\u{fffd}"
    );
    built.output.send(Content::new(output.clone())).unwrap();
    while !built.session.with(|e| format!("{e:?}") == "Engine(..)") {}
    std::thread::sleep(Duration::from_millis(100));
    draw(&mut app);
    for c in MARK.chars() {
        let key = Keystroke {
            modifiers: Default::default(),
            key: c.to_string(),
            key_char: Some(c.to_string()),
        };
        app.update_window(window, |_, w, cx| w.dispatch_keystroke(key, cx))
            .unwrap();
    }
    assert_eq!(built.sent(), MARK);
    let lines = format!("{MARK}\n{MARK}");
    for text in [MARK, &lines, &MARK.repeat(100_000)] {
        let item = ClipboardItem::new_string(text.to_owned());
        app.update(|cx| cx.write_to_clipboard(item));
        press(&mut app, "cmd-v");
        press(&mut app, "escape");
    }
    assert!(built.sent().contains(MARK));
    press(&mut app, "cmd-a");
    press(&mut app, "cmd-c");
    let copied = app.update(|cx| cx.read_from_clipboard()).unwrap();
    assert!(copied.text().unwrap().contains(MARK));
    app.update_window(window, |_, w, cx| {
        built.terminal.update(cx, |view, cx| {
            view.set_state(State::Ended, "Terminal, web, shell ended", w, cx);
            println!("{:?} {:?}", view.state(), view.caret().is_some());
        });
    })
    .unwrap();
    let content = Content::new(output);
    println!("{:?} {content:?}", Event::Input(content.clone()));
    println!("{:?} {:?}", built.session, built.output);
    println!("{Closed} {Closed:?}");
    println!("child ... ok");
    std::process::exit(0);
}
