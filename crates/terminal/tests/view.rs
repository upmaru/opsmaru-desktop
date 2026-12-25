//! Keys, focus and what assistive technology is given, in a headless window.
mod common;
use common::{Built, Shell};
use gpui_kit::{
    Keystroke, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px, size,
};
use serde_json::Value;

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
        let mut rig = Self {
            cx,
            built: built.unwrap(),
        };
        rig.focus();
        rig
    }

    fn focus(&mut self) {
        let terminal = self.built.terminal.clone();
        self.cx.update(|window, cx| {
            let focus = terminal.read(cx).focus_handle();
            window.focus(&focus, cx);
        });
        self.cx.run_until_parked();
    }

    fn output(&mut self, bytes: &[u8]) {
        self.built.session.engine.lock().advance(bytes);
        self.built.terminal.update(self.cx, |_, cx| cx.notify());
        self.cx.run_until_parked();
    }

    fn sent(&mut self) -> String {
        String::from_utf8(self.built.sent.take()).unwrap()
    }

    fn focused(&mut self) -> bool {
        let terminal = self.built.terminal.clone();
        self.cx
            .update(|w, cx| terminal.read(cx).focus_handle().is_focused(w))
    }

    fn tree(&mut self) -> Value {
        self.cx.run_until_parked();
        let tree = self.cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            w.debug_a11y_tree_json().expect("accessibility tree")
        });
        serde_json::from_str(&tree).unwrap()
    }
}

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
        ("up", "\x1b[A"),
        ("down", "\x1b[B"),
        ("left", "\x1b[D"),
        ("right", "\x1b[C"),
        ("ctrl-right", "\x1b[1;5C"),
        ("home", "\x1b[H"),
        ("end", "\x1b[F"),
        ("pageup", "\x1b[5~"),
        ("pagedown", "\x1b[6~"),
        ("alt-left", "\x1bb"),
        ("alt-right", "\x1bf"),
        ("f1", "\x1bOP"),
        ("f5", "\x1b[15~"),
        ("f12", "\x1b[24~"),
        ("ctrl-space", "\0"),
        ("ctrl-[", "\x1b"),
        ("ctrl-\\", "\x1c"),
    ] {
        rig.cx.simulate_keystrokes(key);
        assert_eq!(rig.sent(), bytes, "{key}");
        assert!(rig.focused(), "{key} moved focus");
    }
    for letter in b'a'..=b'z' {
        rig.cx
            .simulate_keystrokes(&format!("ctrl-{}", letter as char));
        assert_eq!(rig.sent().as_bytes(), [letter & 0x1f]);
    }
    rig.output(b"\x1b[?1h");
    rig.cx.simulate_keystrokes("up");
    assert_eq!(rig.sent(), "\x1bOA");
    let page = rig.built.page.clone();
    assert_eq!(
        page.read_with(rig.cx, |p, _| p.backs),
        0,
        "Escape left the page"
    );
}

#[gpui_kit::test]
fn text_arrives_as_the_layout_makes_it(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    rig.cx.simulate_input("ls -l");
    assert_eq!(rig.sent(), "ls -l");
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
    for key in [
        "cmd-c",
        "cmd-v",
        "cmd-a",
        "cmd-k",
        "cmd-[",
        "cmd-left",
        "cmd-enter",
        "cmd-tab",
        "cmd-ctrl-c",
        "cmd-escape",
    ] {
        rig.cx.simulate_keystrokes(key);
        assert_eq!(rig.sent(), "", "{key}");
    }
    let copies = rig.built.terminal.read_with(rig.cx, |t, _| t.copies);
    assert_eq!(copies, 1, "Kit's own Command-C came first");
}

#[gpui_kit::test]
fn control_tab_leaves_in_both_directions(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    let named = |tree: &Value| {
        let id = tree["gpui_focus"].as_str().unwrap().to_owned();
        tree["nodes"][&id]["aria"]["label"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    for (key, control) in [("ctrl-tab", "After"), ("ctrl-shift-tab", "Before")] {
        rig.focus();
        rig.cx.simulate_keystrokes(key);
        assert!(!rig.focused());
        assert_eq!(named(&rig.tree()), control);
        assert_eq!(rig.sent(), "");
    }
    // Tab from the control before it comes back in. Escape works there.
    rig.cx.simulate_keystrokes("escape");
    let page = rig.built.page.clone();
    assert_eq!(page.read_with(rig.cx, |p, _| p.backs), 1);
    rig.cx.simulate_keystrokes("tab");
    assert!(rig.focused());
}

#[gpui_kit::test]
fn scrolling_keeps_its_place_until_a_key(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    for i in 0..200 {
        rig.output(format!("line {i}\r\n").as_bytes());
    }
    let first = |rig: &mut Rig| {
        rig.tree();
        let view = rig.built.terminal.clone();
        view.read_with(rig.cx, |t, _| t.drawn.borrow().screen.text(0))
    };
    let end = first(&mut rig);
    rig.cx.simulate_keystrokes("shift-pageup");
    let up = first(&mut rig);
    assert_ne!(up, end);
    rig.output(b"more\r\nmore\r\n");
    assert_eq!(first(&mut rig), up);
    assert_eq!(rig.sent(), "");
    rig.cx.simulate_keystrokes("shift-home");
    assert_eq!(first(&mut rig), "line 0");
    rig.cx.simulate_input("x");
    assert_ne!(first(&mut rig), "line 0");
}

#[gpui_kit::test]
fn assistive_technology_reads_the_screen(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    rig.output("sample $ echo 世界 e\u{301}\r\n世界 e\u{301}\r\nsample $ ".as_bytes());
    let tree = rig.tree();
    let nodes = tree["nodes"].as_object().unwrap();
    let id = tree["gpui_focus"].as_str().unwrap();
    let node = &nodes[id];
    println!("{node:#}");
    assert_eq!(node["aria"]["role"], "Terminal");
    assert_eq!(node["aria"]["label"], "Terminal, web, shell open as root");
    let text = tree.to_string();
    for line in ["sample $ echo 世界 e\u{301}\\n", "\"世界 e\u{301}\\n\""] {
        assert!(text.contains(line), "{line} missing");
    }
}

#[gpui_kit::test]
fn the_size_follows_the_window(cx: &mut TestAppContext) {
    let mut rig = Rig::open(cx);
    let measure = |rig: &mut Rig, w: f32, h: f32| {
        rig.cx.simulate_resize(size(px(w), px(h)));
        rig.tree();
        rig.built.session.engine.lock().size()
    };
    let narrow = measure(&mut rig, 560., 400.);
    let wide = measure(&mut rig, 720., 500.);
    println!("{narrow:?} {wide:?}");
    assert!(wide.columns > narrow.columns && wide.rows > narrow.rows);
    // A click brings focus back.
    rig.cx.simulate_keystrokes("ctrl-tab");
    let at = rig.cx.debug_bounds("terminal").unwrap().center();
    rig.cx
        .simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    rig.cx.simulate_mouse_up(
        at + point(px(0.), px(0.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert!(rig.focused());
}
