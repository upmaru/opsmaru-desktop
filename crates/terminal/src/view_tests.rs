//! Keys, the pointer, paste and what assistive technology is given, in a
//! headless window.
use super::*;
use common::{Built, NAME, Shell};
use gpui_kit::component::{Theme, ThemeMode};
use serde_json::Value;
// GPUI has its own `test`, which expands to this one.
use std::prelude::v1::test;

#[path = "../tests/common/mod.rs"]
mod common;

struct Rig {
    cx: &'static mut VisualTestContext,
    built: Built,
}

impl Rig {
    fn open(cx: &mut TestAppContext) -> Self {
        cx.update(common::initialize);
        let mut built = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let b = common::build(window, cx);
            let root = b.root.clone();
            built = Some(b);
            Shell(root)
        });
        // The context lives as long as the test process.
        let cx: &'static mut VisualTestContext = unsafe { std::mem::transmute(cx) };
        cx.simulate_accessibility_activation();
        cx.simulate_resize(size(px(800.), px(540.)));
        cx.update(|window, _| window.activate_window());
        let mut rig = Self {
            cx,
            built: built.unwrap(),
        };
        rig.focus();
        rig
    }

    fn focus(&mut self) {
        self.act(|view, window, cx| window.focus(&view.focus, cx));
    }

    fn act<T>(
        &mut self,
        f: impl FnOnce(&mut Terminal, &mut Window, &mut Context<Terminal>) -> T,
    ) -> T {
        let terminal = self.built.terminal.clone();
        let result = self
            .cx
            .update(|window, cx| terminal.update(cx, |view, cx| f(view, window, cx)));
        self.draw();
        result
    }

    fn draw(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|w, cx| w.draw(cx).clear(cx));
        self.cx.run_until_parked();
    }

    fn output(&mut self, bytes: &[u8]) {
        self.built.session.with(|engine| engine.advance(bytes));
        self.act(|_, _, cx| cx.notify());
    }

    fn press(&mut self, keys: &str) {
        for key in keys.split(' ') {
            self.cx.simulate_keystrokes(key);
            self.draw();
            // A button acts when the key is released.
            let os = self.cx.update(|_, cx| cx.platform_info().os);
            let keystroke = Keystroke::parse_with_os(key, os).unwrap();
            self.cx.simulate_event(KeyUpEvent { keystroke });
            self.draw();
        }
    }

    fn sent(&mut self) -> String {
        self.cx.run_until_parked();
        self.built.sent()
    }

    fn backs(&mut self) -> usize {
        self.built.page.read_with(self.cx, |page, _| page.backs)
    }

    fn focused(&mut self) -> bool {
        self.act(|view, window, _| view.focus.is_focused(window))
    }

    fn row(&mut self, row: usize) -> String {
        self.act(|view, _, _| view.drawn.borrow().screen.text(row))
    }

    fn tree(&mut self) -> Value {
        self.draw();
        let tree = self
            .cx
            .update(|w, _| w.debug_a11y_tree_json().expect("accessibility tree"));
        serde_json::from_str(&tree).unwrap()
    }

    fn focused_name(&mut self) -> String {
        let tree = self.tree();
        let id = tree["gpui_focus"].as_str().unwrap();
        let label = &tree["nodes"][id]["aria"]["label"];
        label.as_str().unwrap_or_default().to_owned()
    }

    fn copy(&mut self) -> Option<String> {
        self.press("cmd-c");
        let item = self.cx.update(|_, cx| cx.read_from_clipboard());
        item.and_then(|item| item.text())
    }

    fn paste(&mut self, text: &str) {
        let item = ClipboardItem::new_string(text.to_owned());
        self.cx.update(|_, cx| cx.write_to_clipboard(item));
        self.press("cmd-v");
    }

    fn compose(&mut self, text: &str) {
        self.input(|input, window, cx| {
            input.replace_and_mark_text_in_range(None, text, None, window, cx);
        });
    }

    fn input(&mut self, f: impl FnOnce(&mut Input, &mut Window, &mut App)) {
        let mut input = Input(self.built.terminal.clone());
        self.cx.update(|window, cx| f(&mut input, window, cx));
        self.draw();
    }

    /// The middle of the left or right half of a cell.
    fn spot(&mut self, column: usize, row: usize, right: bool) -> Point<Pixels> {
        self.act(|view, _, _| {
            let drawn = view.drawn.borrow();
            let part = if right { 0.75 } else { 0.25 };
            let inside = point(drawn.cell.width * part, drawn.cell.height / 2.);
            place(drawn.bounds, drawn.cell, column, row) + inside
        })
    }

    fn click(&mut self, at: Point<Pixels>, count: usize) {
        self.cx.simulate_event(MouseDownEvent {
            position: at,
            button: MouseButton::Left,
            click_count: count,
            ..Default::default()
        });
        self.release(at);
    }

    fn release(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        self.draw();
    }

    fn wheel(&mut self, y: f32) {
        let position = self.spot(3, 3, false);
        self.cx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.), px(y))),
            ..Default::default()
        });
        self.draw();
    }
}

/// Row 3 of decision 12, and every shortcut of Kit and of the page.
#[gpui_kit::test]
fn every_key_reaches_the_program(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    for (key, bytes) in [
        ("tab", "\t"),
        ("shift-tab", "\x1b[Z"),
        ("escape", "\x1b"),
        ("enter", "\r"),
        ("backspace", "\x7f"),
        ("delete", "\x1b[3~"),
        ("insert", "\x1b[2~"),
        ("up", "\x1b[A"),
        ("down", "\x1b[B"),
        ("left", "\x1b[D"),
        ("right", "\x1b[C"),
        ("ctrl-right", "\x1b[1;5C"),
        ("shift-up", "\x1b[1;2A"),
        ("home", "\x1b[H"),
        ("end", "\x1b[F"),
        ("pageup", "\x1b[5~"),
        ("pagedown", "\x1b[6~"),
        ("ctrl-pageup", "\x1b[5;5~"),
        // By a word.
        ("alt-left", "\x1bb"),
        ("alt-right", "\x1bf"),
        ("alt-backspace", "\x1b\x7f"),
        ("f1", "\x1bOP"),
        ("shift-f1", "\x1b[1;2P"),
        ("f5", "\x1b[15~"),
        ("f12", "\x1b[24~"),
        ("ctrl-f1", "\x1b[1;5P"),
        ("ctrl-f5", "\x1b[15;5~"),
        ("ctrl-shift-f12", "\x1b[24;6~"),
        ("ctrl-space", "\0"),
        ("ctrl-[", "\x1b"),
        ("ctrl-\\", "\x1c"),
        ("ctrl-/", "\x1f"),
    ] {
        rig.press(key);
        assert_eq!(rig.sent(), bytes, "{key}");
        assert!(rig.focused(), "{key} moved focus");
    }
    for letter in b'a'..=b'z' {
        for key in ["ctrl-", "ctrl-shift-"] {
            rig.press(&format!("{key}{}", letter as char));
            assert_eq!(rig.sent().as_bytes(), [letter & 0x1f]);
        }
    }
    rig.output(b"\x1b[?1h");
    rig.press("up");
    assert_eq!(rig.sent(), "\x1bOA");
    assert_eq!(rig.backs(), 0, "a key left the page");
    assert!(rig.act(|view, _, _| view.used()));
}

/// No binding of the window, now or later, may come before a key's own bytes.
#[gpui_kit::test]
fn no_shortcut_comes_first(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    rig.cx.update(|_, cx| {
        let page = Rc::new(KeyBindingContextPredicate::parse("Page").unwrap());
        let keys: Vec<_> = keys::taken()
            .map(|key| {
                let back = Box::new(common::Back {});
                KeyBinding::load(&key, back, Some(page.clone()), false, None, cx).unwrap()
            })
            .collect();
        cx.bind_keys(keys);
    });
    let mut silent = vec![];
    for key in keys::taken() {
        rig.press(&key);
        assert_eq!(rig.backs(), 0, "{key}");
        if rig.sent().is_empty() {
            silent.push(key);
        }
    }
    // What is taken from the page reaches the program, but for scrolling and
    // Option with Space, whose text comes from the layout.
    silent.sort();
    let known = "alt-shift-space alt-space shift-end shift-home shift-pagedown shift-pageup";
    assert_eq!(silent.join(" "), known);
}

#[gpui_kit::test]
fn text_arrives_as_the_layout_makes_it(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    assert!(!rig.act(|view, _, _| view.used()));
    rig.cx.simulate_input("ls -l");
    assert_eq!(rig.sent(), "ls -l");
    assert!(rig.act(|view, _, _| view.used()));
    // Option with a letter gives what the layout prints, not an escape.
    let key = Keystroke {
        modifiers: Modifiers {
            alt: true,
            ..Default::default()
        },
        key: "l".into(),
        key_char: Some("@".into()),
    };
    rig.cx.update(|w, cx| w.dispatch_keystroke(key, cx));
    assert_eq!(rig.sent(), "@");
}

#[gpui_kit::test]
fn command_belongs_to_the_app(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    let letters = ('a'..='z').chain('0'..='9').filter(|c| *c != 'v');
    let keys = letters.map(|c| c.to_string()).chain(
        "left right up down enter tab escape backspace delete home end space f5"
            .split(' ')
            .map(str::to_owned),
    );
    for key in keys {
        for modifiers in ["cmd-", "cmd-shift-", "cmd-alt-", "cmd-ctrl-"] {
            // As macOS reports it, with the character of the key.
            let mut stroke = {
                let name = format!("{modifiers}{key}");
                let load = rig
                    .cx
                    .update(|_, cx| Keystroke::parse_with_os(&name, cx.platform_info().os));
                load.unwrap()
            };
            stroke.key_char = (key.len() == 1).then(|| key.clone());
            rig.cx.update(|w, cx| w.dispatch_keystroke(stroke, cx));
            assert_eq!(rig.sent(), "", "{modifiers}{key}");
        }
    }
    // Goes back, on the page's own binding.
    assert_eq!(rig.backs(), 0);
    rig.press("cmd-[");
    assert_eq!((rig.backs(), rig.sent().as_str()), (1, ""));
    assert!(!rig.act(|view, _, _| view.used()));
}

#[gpui_kit::test]
fn control_tab_leaves_in_both_directions(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    for (key, control) in [("ctrl-tab", "After"), ("ctrl-shift-tab", "Before")] {
        rig.focus();
        rig.press(key);
        assert_eq!(rig.focused_name(), control);
        assert_eq!(rig.sent(), "");
    }
    // Tab from the control before it comes back in. Escape works there.
    rig.press("escape");
    assert_eq!(rig.backs(), 1);
    rig.press("tab");
    assert!(rig.focused());
}

#[gpui_kit::test]
fn scrolling_keeps_its_place_until_a_key(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    for i in 0..200 {
        rig.built
            .session
            .with(|e| e.advance(format!("line {i}\r\n").as_bytes()));
    }
    rig.draw();
    let end = rig.row(0);
    let rows = rig.act(|view, _, _| view.size.unwrap().rows);
    rig.press("shift-pageup");
    let up = rig.row(0);
    assert_ne!(up, end);
    // One line of the page before stays in view.
    assert_eq!(rig.row(rows - 1), end);
    rig.output(b"more\r\nmore\r\n");
    assert_eq!(rig.row(0), up);
    rig.press("shift-pagedown");
    assert_ne!(rig.row(0), up);
    rig.press("shift-home");
    assert_eq!(rig.row(0), "line 0");
    rig.press("shift-end");
    let end = rig.row(0);
    rig.press("shift-home");
    assert_eq!(rig.sent(), "");
    rig.cx.simulate_input("x");
    assert_eq!(rig.row(0), end);
    rig.press("shift-home cmd-k");
    assert_eq!(rig.row(0), end);
    assert_eq!(rig.sent(), "x");
}

#[gpui_kit::test]
fn the_wheel_scrolls_or_moves_in_the_program(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    for i in 0..200 {
        rig.built
            .session
            .with(|e| e.advance(format!("line {i}\r\n").as_bytes()));
    }
    rig.draw();
    let number = |rig: &mut Rig| {
        let row = rig.row(0);
        row.strip_prefix("line ").unwrap().parse::<i32>().unwrap()
    };
    let end = number(&mut rig);
    // Small movements add up.
    rig.wheel(10.);
    assert_eq!(number(&mut rig), end);
    rig.wheel(10.);
    assert_eq!(number(&mut rig), end - 1);
    rig.wheel(18. * 5.);
    assert_eq!(number(&mut rig), end - 6);
    rig.wheel(-18. * 100.);
    assert_eq!(number(&mut rig), end);
    assert_eq!(rig.sent(), "");
    // A program that uses the whole screen gets arrows.
    rig.output(b"\x1b[?1049h");
    rig.wheel(36.);
    assert_eq!(rig.sent(), "\x1b[A\x1b[A");
    rig.output(b"\x1b[?1h");
    rig.wheel(-36.);
    assert_eq!(rig.sent(), "\x1bOB\x1bOB");
    // Asking for the pointer changes nothing.
    rig.output(b"\x1b[?1000h\x1b[?1003h\x1b[?1006h");
    let at = rig.spot(2, 2, false);
    rig.click(at, 1);
    assert_eq!(rig.sent(), "");
    assert!(!rig.act(|view, _, _| view.used()), "nothing was typed");
}

#[gpui_kit::test]
fn the_pointer_selects_and_command_c_copies(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    rig.output("one two-three\r\n世界 four\r\n".as_bytes());
    // Without a selection the clipboard stays as it was.
    let before = ClipboardItem::new_string("before".into());
    rig.cx.update(|_, cx| cx.write_to_clipboard(before));
    assert_eq!(rig.copy().as_deref(), Some("before"));
    let (from, to) = (rig.spot(4, 0, false), rig.spot(6, 0, true));
    let drag = |rig: &mut Rig, from, to| {
        rig.cx
            .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        rig.cx
            .simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
        rig.release(to);
    };
    drag(&mut rig, from, to);
    assert_eq!(rig.copy().as_deref(), Some("two"));
    // Moving without the button changes nothing.
    rig.cx.simulate_mouse_move(from, None, Modifiers::default());
    assert_eq!(rig.copy().as_deref(), Some("two"));
    // Out of the terminal and up.
    let out = point(px(0.), px(0.));
    drag(&mut rig, to, out);
    assert_eq!(rig.copy().as_deref(), Some("one two"));
    let word = rig.spot(6, 0, false);
    rig.click(word, 2);
    assert_eq!(rig.copy().as_deref(), Some("two-three"));
    let line = rig.spot(1, 1, false);
    rig.click(line, 3);
    assert_eq!(rig.copy().as_deref(), Some("世界 four"));
    rig.press("cmd-a");
    assert_eq!(rig.copy().as_deref(), Some("one two-three\n世界 four"));
    assert_eq!(rig.sent(), "");
    // Typing ends the selection.
    rig.cx.simulate_input("x");
    assert!(rig.act(|view, _, _| view.session.with(|e| e.selected()).is_none()));
}

/// Dragging past the edge shows more lines.
#[gpui_kit::test]
fn a_drag_past_the_edge_scrolls(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    for i in 0..60 {
        rig.output(format!("line {i}\r\n").as_bytes());
    }
    let (top, from) = (rig.row(0), rig.spot(2, 2, false));
    rig.cx
        .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    for x in 0..3 {
        let above = point(px(100. + x as f32), px(0.));
        rig.cx
            .simulate_mouse_move(above, MouseButton::Left, Modifiers::default());
    }
    rig.release(point(px(100.), px(0.)));
    assert_ne!(rig.row(0), top);
    assert_eq!(rig.copy().unwrap().lines().count(), 3 + 3);
}

#[gpui_kit::test]
fn a_paste_with_lines_asks_first(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    rig.paste("one\ttwo\x1b[31m\x07");
    assert_eq!(rig.sent(), "one\ttwo[31m");
    let text = "one\r\ntwo\nthree";
    // Escape and Cancel paste nothing, and the terminal has focus again.
    for close in ["escape", "enter", "space"] {
        rig.paste(text);
        assert_eq!(rig.focused_name(), "Cancel");
        let tree = rig.tree().to_string();
        for shown in ["Paste 3 lines?", "\"two\"", "\"three\""] {
            assert!(tree.contains(shown), "{shown}");
        }
        rig.press(close);
        assert_eq!(rig.sent(), "", "{close}");
        assert!(rig.focused(), "{close}: {}", rig.focused_name());
        assert!(!rig.tree().to_string().contains("Paste 3 lines?"));
    }
    // Tab stays in the question.
    rig.paste(text);
    rig.press("tab");
    assert_eq!(rig.focused_name(), "Paste");
    rig.press("tab");
    assert_eq!(rig.focused_name(), "Cancel");
    // Nothing reaches the shell behind it.
    rig.cx.simulate_input("x");
    rig.press("cmd-v ctrl-c");
    assert_eq!(rig.sent(), "");
    rig.press("shift-tab enter");
    assert_eq!(rig.sent(), "one\rtwo\rthree");
    assert!(rig.focused());
    // One line that would run.
    rig.paste("one\n");
    assert!(rig.tree().to_string().contains("Paste 1 line?"));
    let paste = rig.cx.debug_bounds("paste-question").unwrap();
    assert!(paste.size.width > px(0.));
    rig.press("escape");
    // The program takes it as one block, so nothing runs.
    rig.output(b"\x1b[?2004h");
    rig.paste("one\ntwo\x1b[201~\nthree");
    assert_eq!(rig.sent(), "\x1b[200~one\rtwo\rthree\x1b[201~");
    assert_eq!(rig.backs(), 0);
}

#[gpui_kit::test]
fn a_paste_above_the_limit_is_refused(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    rig.output(b"\x1b[?2004h");
    rig.paste(&"x".repeat(1024 * 1024 + 1));
    assert!(rig.tree().to_string().contains("Too much to paste"));
    assert_eq!(rig.focused_name(), "Close");
    rig.press("enter");
    assert_eq!(rig.sent(), "");
    assert!(!rig.act(|view, _, _| view.used()));
    rig.paste(&"x".repeat(1024 * 1024));
    assert_eq!(rig.sent().len(), 1024 * 1024 + 12);
}

#[gpui_kit::test]
fn composed_text_is_sent_once_accepted(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    rig.output(b"\x1b[5;11H");
    let caret = rig.act(|view, _, _| view.caret().unwrap());
    rig.compose("に");
    rig.compose("にほん");
    // Keys belong to the input method meanwhile.
    rig.press("enter left");
    assert_eq!(rig.sent(), "");
    // The candidates go to the cursor, also from the middle of the text.
    let mut places = vec![];
    rig.input(|input, window, cx| {
        assert_eq!(input.marked_text_range(window, cx), Some(0..3));
        for start in [0, 1] {
            places.push(input.bounds_for_range(start..start + 1, window, cx));
        }
        let text = input.text_for_range(1..3, &mut None, window, cx);
        assert_eq!(text.as_deref(), Some("ほん"));
        assert!(!input.apple_press_and_hold_enabled());
    });
    assert_eq!(places[0], Some(caret));
    assert!(places[1].unwrap().origin.x > caret.origin.x);
    rig.input(|input, window, cx| input.replace_text_in_range(None, "日本", window, cx));
    assert_eq!(rig.sent(), "日本");
    // Given up: emptied, unmarked, or left behind.
    type Cancel = fn(&mut Rig);
    let ways: [Cancel; 3] = [
        |rig| rig.compose(""),
        |rig| rig.input(|input, window, cx| input.unmark_text(window, cx)),
        |rig| rig.press("ctrl-tab"),
    ];
    for cancel in ways {
        rig.focus();
        rig.compose("か");
        assert!(rig.act(|view, _, _| view.composed.is_some()));
        cancel(&mut rig);
        assert!(rig.act(|view, _, _| view.composed.is_none()));
        assert_eq!(rig.sent(), "", "cancelled text was sent");
    }
}

#[gpui_kit::test]
fn a_paused_or_ended_shell_takes_nothing(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    rig.output(b"sample output");
    rig.paste("one\ntwo");
    let set = |rig: &mut Rig, state, name: &'static str| {
        rig.act(|view, window, cx| view.set_state(state, name, window, cx));
        assert_eq!(rig.focused_name(), name);
    };
    set(&mut rig, State::Paused, "Terminal, web, paused");
    let tree = rig.tree().to_string();
    assert!(!tree.contains("Paste 2 lines?"), "the question stayed");
    let everything = |rig: &mut Rig| {
        rig.press("a enter ctrl-c up");
        rig.cx.simulate_input("x");
        rig.compose("か");
        rig.input(|input, window, cx| input.replace_text_in_range(None, "y", window, cx));
        rig.paste("one");
        rig.output(b"\x1b[?1049h");
        rig.wheel(36.);
        rig.output(b"\x1b[?1049l");
        assert_eq!(rig.sent(), "");
        // It can still be read and copied.
        rig.press("cmd-a");
        assert_eq!(rig.copy().as_deref(), Some("sample output"));
    };
    everything(&mut rig);
    rig.press("escape tab");
    assert!(rig.focused() && rig.backs() == 0);
    // Nothing of it arrives later.
    set(&mut rig, State::Open, NAME);
    assert_eq!(rig.sent(), "");
    rig.cx.simulate_input("z");
    assert_eq!(rig.sent(), "z");
    // In an ended one the page's keys work, and nobody is held.
    set(&mut rig, State::Ended, "Terminal, web, shell ended");
    rig.press("cmd-a");
    assert_eq!(rig.copy().as_deref(), Some("sample output"));
    rig.press("escape");
    assert_eq!((rig.backs(), rig.sent().as_str()), (1, ""));
    rig.press("tab");
    assert_eq!(rig.focused_name(), "After");
    rig.press("shift-tab");
    assert!(rig.focused());
    everything(&mut rig);
}

#[gpui_kit::test]
fn the_bell_rings_at_most_once_a_second(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    let ring = |rig: &mut Rig| {
        rig.act(|view, _, cx| view.show(b"\x07\x1b[c", cx));
        rig.built.asked.borrow().bells
    };
    assert_eq!(ring(&mut rig), 1);
    assert_eq!(ring(&mut rig), 1);
    rig.cx.executor().advance_clock(Duration::from_millis(1100));
    assert_eq!(ring(&mut rig), 2);
}

#[gpui_kit::test]
fn assistive_technology_reads_the_screen(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    rig.output("sample $ echo 世界 e\u{301}\r\n世界 e\u{301}\r\nsample $ ".as_bytes());
    let tree = rig.tree();
    let id = tree["gpui_focus"].as_str().unwrap();
    let aria = &tree["nodes"][id]["aria"];
    assert_eq!(aria["role"], "Terminal");
    assert_eq!(aria["label"], NAME);
    assert!(
        tree.to_string()
            .contains("Press Control-Tab to leave the terminal")
    );
    let text = tree.to_string();
    for line in ["sample $ echo 世界 e\u{301}\\n", "\"世界 e\u{301}\\n\""] {
        assert!(text.contains(line), "{line} missing");
    }
    // Output is there to read, and never announced.
    assert!(!text.contains("live"), "{text}");
}

#[gpui_kit::test]
fn the_size_follows_the_window(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    rig.output("ab".repeat(100).as_bytes());
    let mut last = Size {
        columns: 0,
        rows: 0,
    };
    for (w, h) in [(560., 400.), (800., 540.), (960., 640.)] {
        rig.cx.simulate_resize(size(px(w), px(h)));
        rig.draw();
        let now = rig.built.session.with(|engine| engine.size());
        assert_eq!(rig.built.asked.borrow().sizes.last(), Some(&now));
        assert!(now.columns > last.columns && now.rows > last.rows);
        assert_eq!(rig.row(0).len(), now.columns.min(200), "rewrapped");
        last = now;
    }
    // Drawing again tells the program nothing.
    let told = rig.built.asked.borrow().sizes.len();
    rig.draw();
    assert_eq!(rig.built.asked.borrow().sizes.len(), told);
    // A click brings focus back.
    rig.press("ctrl-tab");
    let at = rig.spot(5, 5, false);
    rig.click(at, 1);
    assert!(rig.focused());
}

#[gpui_kit::test]
fn the_theme_changes_an_open_shell(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    rig.output(b"\x1b[31mred\x1b[38;2;1;2;3mown");
    for (mode, colors) in [
        (ThemeMode::Dark, DARK),
        (ThemeMode::Light, LIGHT),
        (ThemeMode::Dark, DARK),
    ] {
        rig.cx.update(|w, cx| Theme::change(mode, Some(w), cx));
        rig.draw();
        let (red, own) = rig.act(|view, _, _| {
            let row = &view.drawn.borrow().screen.rows[0];
            (row[0].fg, row[3].fg)
        });
        assert_eq!((red, own), (colors.ansi[1], 0x010203));
        assert_eq!(rig.row(0), "redown");
    }
}
