//! Drives a real AppKit window that is never shown, from the same calls that
//! the keyboard, an input method and VoiceOver make. It changes no setting and
//! does not turn VoiceOver on.
#[cfg(target_os = "macos")]
mod common;

#[cfg(not(target_os = "macos"))]
fn main() {
    println!("native: only on macOS");
}

#[cfg(target_os = "macos")]
fn main() {
    mac::main();
}

#[cfg(target_os = "macos")]
mod mac {
    use super::common::{self, Built, Shell};
    use gpui_kit::{prelude::*, *};
    use objc2::{Message, msg_send, rc::Retained, runtime::AnyObject};
    use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSView};
    use objc2_foundation::{
        MainThreadMarker, NSArray, NSObjectProtocol, NSPoint, NSRange, NSRect, NSString,
    };
    use std::{cell::RefCell, rc::Rc, time::Duration};
    use terminal::Content;

    const NONE: NSRange = NSRange {
        location: isize::MAX as usize,
        length: 0,
    };

    type Text = Option<Retained<NSString>>;

    struct Rig {
        top: Retained<NSView>,
        view: Retained<NSView>,
        window: AnyWindowHandle,
        built: Built,
    }

    impl Rig {
        fn draw(&self, cx: &mut AsyncApp) {
            self.window
                .update(cx, |_, w, cx| {
                    w.refresh();
                    w.draw(cx).clear(cx)
                })
                .unwrap();
        }

        fn sent(&self) -> String {
            self.built.sent()
        }

        /// What AppKit delivers for one press, or a repeat of it.
        fn press(
            &self,
            code: u16,
            chars: &str,
            plain: &str,
            flags: NSEventModifierFlags,
            repeat: bool,
        ) {
            let number = self.view.window().unwrap().windowNumber();
            let (chars, plain) = (NSString::from_str(chars), NSString::from_str(plain));
            let nothing: Option<&AnyObject> = None;
            let event: Retained<NSEvent> = unsafe {
                msg_send![
                    objc2::class!(NSEvent),
                    keyEventWithType: NSEventType::KeyDown,
                    location: NSPoint::new(0., 0.),
                    modifierFlags: flags,
                    timestamp: 0f64,
                    windowNumber: number,
                    context: nothing,
                    characters: &*chars,
                    charactersIgnoringModifiers: &*plain,
                    isARepeat: repeat,
                    keyCode: code
                ]
            };
            // As a window does: shortcuts first, then the key itself.
            let taken: bool = unsafe { msg_send![&self.view, performKeyEquivalent: &*event] };
            if !taken {
                self.view.keyDown(&event);
            }
        }

        fn mark(&self, text: &str, selected: NSRange) {
            let text = NSString::from_str(text);
            unsafe {
                msg_send![&self.view, setMarkedText: &*text, selectedRange: selected, replacementRange: NONE]
            }
        }

        fn insert(&self, text: &str) {
            let text = NSString::from_str(text);
            unsafe { msg_send![&self.view, insertText: &*text, replacementRange: NONE] }
        }

        fn marked(&self) -> bool {
            unsafe { msg_send![&self.view, hasMarkedText] }
        }

        fn candidates(&self) -> NSRect {
            let actual: *mut NSRange = std::ptr::null_mut();
            unsafe {
                msg_send![&self.view, firstRectForCharacterRange: NSRange::new(0, 1), actualRange: actual]
            }
        }

        fn output(&self, bytes: &[u8], cx: &mut AsyncApp) {
            self.built.session.with(|engine| engine.advance(bytes));
            self.draw(cx);
        }
    }

    fn keys(rig: &Rig, cx: &mut AsyncApp) {
        let none = NSEventModifierFlags::empty();
        rig.draw(cx);
        // AppKit gives the first press of a letter to its input context, which
        // only answers in the active window. This is the call it makes there.
        rig.insert("a");
        assert_eq!(rig.sent(), "a");
        // Held: repeats, and offers no accents.
        for _ in 0..5 {
            rig.press(0, "a", "a", none, true);
        }
        assert_eq!(rig.sent(), "aaaaa", "a held key must repeat");
        for (code, chars, bytes) in [
            (48, "\t", "\t"),
            (53, "\x1b", "\x1b"),
            (36, "\r", "\r"),
            (51, "\x7f", "\x7f"),
            (126, "\u{f700}", "\x1b[A"),
            (124, "\u{f703}", "\x1b[C"),
            (115, "\u{f729}", "\x1b[H"),
            (116, "\u{f72c}", "\x1b[5~"),
        ] {
            let flags = if chars.starts_with('\u{f7}') || chars > "\u{f6ff}" {
                NSEventModifierFlags::Function
            } else {
                none
            };
            rig.press(code, chars, chars, flags, false);
            assert_eq!(rig.sent(), bytes, "key code {code}");
            rig.press(code, chars, chars, flags, true);
            assert_eq!(rig.sent(), bytes, "key code {code} held");
        }
        rig.press(8, "\x03", "c", NSEventModifierFlags::Control, false);
        assert_eq!(rig.sent(), "\x03");
        // Never Command-C or Command-V. This window has the Mac's own clipboard,
        // and the headless tests cover them with one of their own.
        for (code, key) in [(40, "k"), (0, "a"), (11, "b")] {
            rig.press(code, key, key, NSEventModifierFlags::Command, false);
            assert_eq!(rig.sent(), "", "Command-{key} was sent");
        }
        // Held with Command, GPUI types what these keys would.
        for (code, chars) in [(36, "\r"), (49, " "), (48, "\t")] {
            for held in [false, true] {
                rig.press(code, chars, chars, NSEventModifierFlags::Command, held);
                assert_eq!(rig.sent(), "", "Command with key code {code} was sent");
            }
        }
        println!("keys, repeat, Control and Command ... ok");
    }

    fn input_method(rig: &Rig, cx: &mut AsyncApp) {
        rig.output(b"\x1b[2J\x1b[5;11H", cx);
        let start = rig.candidates();
        assert!(!rig.marked());
        rig.mark("に", NSRange::new(1, 0));
        rig.draw(cx);
        rig.mark("にほん", NSRange::new(3, 0));
        rig.draw(cx);
        assert!(rig.marked());
        assert_eq!(rig.sent(), "", "text was sent while it was composed");
        let marked: NSRange = unsafe { msg_send![&rig.view, markedRange] };
        assert_eq!(marked, NSRange::new(0, 3));
        // The candidate window goes to the cursor: row 5, column 11.
        let rect = rig.candidates();
        let caret = rig.built.terminal.read_with(cx, |t, _| t.caret().unwrap());
        let frame = rig.view.window().unwrap().frame();
        let x = f64::from(f32::from(caret.left()));
        let below = f64::from(f32::from(caret.bottom()));
        assert!((rect.origin.x - frame.origin.x - x).abs() < 1., "{rect:?}");
        let bar = frame.size.height - rig.top.frame().size.height;
        let bottom = frame.size.height - (rect.origin.y - frame.origin.y);
        println!(
            "candidates {bottom:.0} below the window's top, cursor {below:.0} below its {bar:.0} title bar"
        );
        assert!((bottom - bar - below).abs() < 1.);
        assert_eq!(start.origin.x, rect.origin.x);
        rig.insert("日本");
        rig.draw(cx);
        assert_eq!(rig.sent(), "日本");
        assert!(!rig.marked());
        // Given up: the input method empties it, or the system unmarks it.
        rig.mark("か", NSRange::new(1, 0));
        rig.mark("", NSRange::new(0, 0));
        assert!(!rig.marked());
        rig.mark("か", NSRange::new(1, 0));
        let _: () = unsafe { msg_send![&rig.view, unmarkText] };
        assert!(!rig.marked());
        rig.draw(cx);
        assert_eq!(rig.sent(), "", "cancelled text was sent");
        // A dead key marks its accent, then inserts the result.
        rig.mark("´", NSRange::new(1, 0));
        rig.draw(cx);
        rig.insert("é");
        rig.draw(cx);
        assert_eq!(rig.sent(), "é");
        println!("composing, candidates, accepting, cancelling, dead key ... ok");
    }

    /// The element of a role below `element`.
    fn find(element: &AnyObject, role: &str) -> Option<Retained<AnyObject>> {
        let children: Option<Retained<NSArray<AnyObject>>> =
            unsafe { msg_send![element, accessibilityChildren] };
        for child in children?.iter() {
            let own: Text = unsafe { msg_send![&child, accessibilityRole] };
            if own.is_some_and(|r| r.to_string() == role) {
                return Some(child);
            }
            if let Some(found) = find(&child, role) {
                return Some(found);
            }
        }
        None
    }

    /// Output from the reader's thread asks for one update, not one per part.
    async fn wakes(rig: &Rig, cx: &mut AsyncApp) {
        let told = Rc::new(std::cell::Cell::new(0));
        let count = told.clone();
        let terminal = rig.built.terminal.clone();
        cx.update(|cx| {
            cx.observe(&terminal, move |_, _| count.set(count.get() + 1))
                .detach();
        });
        for _ in 0..100 {
            rig.built.output.send(Content::new("sample\r\n")).unwrap();
        }
        cx.background_executor()
            .timer(Duration::from_millis(100))
            .await;
        rig.draw(cx);
        assert_eq!(told.get(), 1);
        rig.built.output.send(Content::new("\x1b[c")).unwrap();
        cx.background_executor()
            .timer(Duration::from_millis(100))
            .await;
        assert_eq!(told.get(), 2);
        println!("100 parts of output, one update ... ok");
    }

    async fn voice_over(rig: &Rig, cx: &mut AsyncApp) {
        rig.output(
            "\x1b[2J\x1b[Hsample $ echo 世界\r\n世界\r\nsample $ ls".as_bytes(),
            cx,
        );
        // The first question turns the tree on, as a screen reader does.
        let _ = find(&rig.top, "AXTextArea");
        cx.background_executor()
            .timer(Duration::from_millis(100))
            .await;
        rig.draw(cx);
        rig.draw(cx);
        let node = find(&rig.top, "AXTextArea").expect("the terminal as a text area");
        let text = |name: Text| name.map(|n| n.to_string());
        let (label, title, help): (Text, Text, Text) = unsafe {
            (
                msg_send![&node, accessibilityLabel],
                msg_send![&node, accessibilityTitle],
                msg_send![&node, accessibilityHelp],
            )
        };
        println!(
            "label {:?}, title {:?}, help {:?}",
            text(label),
            text(title),
            text(help)
        );
        let value: Text = unsafe { msg_send![&node, accessibilityValue] };
        let value = text(value).expect("a value");
        assert!(
            value.starts_with("sample $ echo 世界\n世界\nsample $ ls\n"),
            "{value:?}"
        );
        let count: isize = unsafe { msg_send![&node, accessibilityNumberOfCharacters] };
        assert_eq!(count as usize, value.encode_utf16().count());
        for (line, expected) in ["sample $ echo 世界\n", "世界\n", "sample $ ls\n"]
            .into_iter()
            .enumerate()
        {
            let range: NSRange =
                unsafe { msg_send![&node, accessibilityRangeForLine: line as isize] };
            let string: Text = unsafe { msg_send![&node, accessibilityStringForRange: range] };
            assert_eq!(text(string).as_deref(), Some(expected));
            let back: isize =
                unsafe { msg_send![&node, accessibilityLineForIndex: range.location as isize] };
            assert_eq!(back, line as isize);
            let rect: NSRect = unsafe { msg_send![&node, accessibilityFrameForRange: range] };
            assert!(
                rect.size.width > 0. && (rect.size.height - 18.).abs() < 1.,
                "{rect:?}"
            );
        }
        let caret: NSRange = unsafe { msg_send![&node, accessibilitySelectedTextRange] };
        let line: isize = unsafe { msg_send![&node, accessibilityInsertionPointLineNumber] };
        assert_eq!(
            (caret.location, caret.length, line),
            (
                "sample $ echo 世界\n世界\nsample $ ls"
                    .encode_utf16()
                    .count(),
                0,
                2
            )
        );
        let focused: bool = unsafe { msg_send![&node, isAccessibilityFocused] };
        println!(
            "focused {focused}, cursor at {} on line {line}, {count} characters",
            caret.location
        );
        // New output is there at the next question.
        rig.output(b"\r\nsample.txt", cx);
        let value: Text = unsafe { msg_send![&node, accessibilityValue] };
        assert!(text(value).unwrap().contains("ls\nsample.txt\n"));
        println!("lines, ranges, cursor and new output for VoiceOver ... ok");
    }

    fn takes_text(view: &NSView) -> Option<Retained<NSView>> {
        if view.respondsToSelector(objc2::sel!(insertText:replacementRange:)) {
            return Some(view.retain());
        }
        view.subviews().iter().find_map(|v| takes_text(&v))
    }

    pub fn main() {
        let platform = gpui_kit::platform::current_platform(false);
        // No Dock icon, and it never comes to the front.
        platform.set_activation_policy(ActivationPolicy::Accessory);
        Application::with_platform(platform).run(|cx| {
            common::initialize(cx);
            let built = Rc::new(RefCell::new(None));
            let fill = built.clone();
            let bounds = Bounds::new(point(px(0.), px(0.)), size(px(800.), px(540.)));
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                show: false,
                focus: false,
                ..Default::default()
            };
            let opening = cx.open_window(options, move |window, cx| {
                let b = common::build(window, cx);
                let focus = b.terminal.focus_handle(cx);
                window.focus(&focus, cx);
                let root = b.root.clone();
                *fill.borrow_mut() = Some(b);
                cx.new(|_| Shell(root))
            });
            cx.spawn(async move |cx| {
                let window = opening.await.expect("a window");
                let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
                // GPUI's own view is the one that takes keys.
                let native = app.windows().iter().next().expect("a window");
                let top = native.contentView().unwrap();
                let view = takes_text(&top).expect("GPUI's view");
                native.makeFirstResponder(Some(&view));
                let rig = Rig {
                    top,
                    view,
                    window: window.into(),
                    built: built.take().unwrap(),
                };
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                rig.draw(cx);
                assert!(!native.isVisible(), "the window must stay hidden");
                keys(&rig, cx);
                input_method(&rig, cx);
                wakes(&rig, cx).await;
                voice_over(&rig, cx).await;
                assert!(!native.isVisible() && !native.isKeyWindow());
                println!("native ... ok");
                std::process::exit(0);
            })
            .detach();
        });
        panic!("the application ended before the checks did");
    }
}
