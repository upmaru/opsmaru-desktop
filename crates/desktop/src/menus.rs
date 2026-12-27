//! The app's menus at the top of the screen. macOS uses the first one for the
//! app itself. The item beside the clock is in `menu`.
use gpui_kit::{App, KeyBinding, Menu, MenuItem};
use workspace_ui::{
    find, map,
    ready::ConnectAgent,
    settings::{OpenSettings, ShowHistory, ShowHome, ShowMap},
    titlebar::Find,
};

gpui_kit::actions!(macus, [Quit, AnswerFirst]);

/// `quit` asks about an open shell first, like the item beside the clock.
/// GPUI disables an item while the window in front does not take its action,
/// so during setup only **Quit Macus** works.
pub fn install(cx: &mut App, quit: impl Fn() + 'static) {
    cx.on_action(move |_: &Quit, _| quit());
    cx.bind_keys([
        KeyBinding::new("cmd-,", OpenSettings, None),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-1", ShowHome, None),
        KeyBinding::new("cmd-3", ShowHistory, None),
    ]);
    let mut view = vec![MenuItem::action("Now", ShowHome)];
    // A page that is not there yet is not mentioned.
    if map::READY {
        cx.bind_keys([KeyBinding::new("cmd-2", ShowMap, None)]);
        view.push(MenuItem::action("Map", ShowMap));
    }
    view.push(MenuItem::action("History", ShowHistory));
    if find::READY {
        // The terminal has these keys for itself. macOS gives the menu every key
        // that the window leaves, so its question takes them and does nothing.
        cx.on_action(|_: &AnswerFirst, _| {});
        cx.bind_keys([
            KeyBinding::new("cmd-k", Find, Some("!Terminal")),
            KeyBinding::new("cmd-k", AnswerFirst, Some("TerminalQuestion")),
        ]);
        view.push(MenuItem::action("Find", Find));
    }
    cx.set_menus([
        Menu::new("Macus").items([
            MenuItem::action("Settings…", OpenSettings),
            MenuItem::separator(),
            MenuItem::action("Quit Macus", Quit),
        ]),
        Menu::new("View").items(view),
        Menu::new("Help").items([MenuItem::action("Connect an Agent…", ConnectAgent)]),
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{
        ClipboardItem, Context, Entity, FocusHandle, Focusable, KeyContext, Keystroke,
        OwnedMenuItem, TestAppContext, Window, base::Root, div, prelude::*,
    };
    use std::{cell::Cell, rc::Rc};
    use terminal::Terminal;

    /// The terminal, and something beside it that can have the focus.
    struct Page {
        view: Entity<Terminal>,
        beside: FocusHandle,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let beside = div().id("beside").track_focus(&self.beside);
            div().size_full().child(beside).child(self.view.clone())
        }
    }

    #[gpui_kit::test]
    fn the_menus_name_what_the_app_can_do_and_quit_asks_first(cx: &mut TestAppContext) {
        let asked = Rc::new(Cell::new(0));
        let count = asked.clone();
        cx.update(|cx| install(cx, move || count.set(count.get() + 1)));
        let menus = cx.update(|cx| cx.get_menus()).unwrap();
        let shown: Vec<_> = menus
            .iter()
            .map(|menu| {
                let items = menu.items.iter().map(|item| match item {
                    OwnedMenuItem::Action { name, .. } => name.to_string(),
                    OwnedMenuItem::Separator => "-".into(),
                    _ => panic!("only actions"),
                });
                (menu.name.to_string(), items.collect::<Vec<_>>())
            })
            .collect();
        let expected: [(&str, &[&str]); 3] = [
            ("Macus", &["Settings…", "-", "Quit Macus"]),
            ("View", &["Now", "Map", "History", "Find"]),
            ("Help", &["Connect an Agent…"]),
        ];
        let expected = expected.map(|(menu, items)| {
            let items = items.iter().map(|item| item.to_string());
            (menu.to_owned(), items.collect::<Vec<_>>())
        });
        assert_eq!(shown, expected);
        cx.update(|cx| cx.dispatch_action(&Quit));
        assert_eq!(asked.get(), 1);
    }

    /// Command-K clears the terminal while that has the focus, does nothing at
    /// its question, and opens Find from anywhere else.
    #[gpui_kit::test]
    fn the_terminal_keeps_command_k(cx: &mut TestAppContext) {
        use terminal::{Engine, Session, Size};
        let found = Rc::new(Cell::new(0));
        let count = found.clone();
        cx.update(|cx| {
            workspace_ui::initialize(cx);
            terminal::init(cx);
            install(cx, || ());
            cx.on_action(move |_: &Find, _| count.set(count.get() + 1));
        });
        let (columns, rows) = (80, 24);
        let engine = Engine::new(Size { columns, rows });
        let (session, output) = Session::start(engine, |_| ());
        // GPUI's test scheduler takes no wake from another thread after its test.
        std::mem::forget(output);
        for _ in 0..100 {
            session.with(|engine| engine.advance(b"sample\r\n"));
        }
        let mut made = None;
        let shell = session.clone();
        let (_, w) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| Terminal::new(shell, "Terminal, web", w, cx));
            let beside = cx.focus_handle();
            made = Some((view.clone(), beside.clone()));
            let page = cx.new(|_| Page { view, beside });
            Root::new(page, w, cx)
        });
        let (view, beside) = made.unwrap();
        w.update(|w, cx| w.focus(&view.focus_handle(cx), cx));
        // The start of the text is out of sight of the cursor until Command-K
        // takes the lines before the screen away.
        for (keys, near) in [("shift-home", false), ("shift-end cmd-k shift-home", true)] {
            w.simulate_keystrokes(keys);
            w.update(|w, cx| w.draw(cx).clear(cx));
            let cursor = view.read_with(w, |view, _| view.caret());
            assert_eq!(cursor.is_some(), near, "{keys}");
        }
        assert_eq!(found.get(), 0);
        w.update(|w, cx| w.focus(&beside, cx));
        w.simulate_keystrokes("cmd-k");
        assert_eq!(found.get(), 1);
        // The button in the title bar asks for the keys in this way.
        let everywhere = KeyContext::default();
        let shown =
            w.update(|w, _| w.highest_precedence_binding_for_action_in_context(&Find, everywhere));
        assert!(shown.is_some());

        // The question before a paste comes first. It takes the keys, because
        // macOS would give them to the menu, which opens Find.
        w.update(|w, cx| w.focus(&view.focus_handle(cx), cx));
        w.write_to_clipboard(ClipboardItem::new_string("one\ntwo\n".into()));
        w.simulate_keystrokes("cmd-v");
        for _ in 0..2 {
            w.update(|w, cx| w.draw(cx).clear(cx));
            assert!(w.debug_bounds("paste-question").is_some());
            let keys = Keystroke::parse("cmd-k").unwrap();
            assert!(w.update(|w, cx| w.dispatch_keystroke(keys, cx)));
            assert_eq!(found.get(), 1);
        }
        w.simulate_keystrokes("escape");
        w.update(|w, cx| w.draw(cx).clear(cx));
        assert!(w.debug_bounds("paste-question").is_none());
    }
}
