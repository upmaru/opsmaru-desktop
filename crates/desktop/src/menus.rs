//! The app's menus at the top of the screen. macOS uses the first one for the
//! app itself. The item beside the clock is in `menu`.
use gpui_kit::{App, KeyBinding, Menu, MenuItem};
use workspace_ui::ready::ConnectAgent;

gpui_kit::actions!(macus, [Quit]);

/// `quit` asks about an open shell first, like the item beside the clock.
pub fn install(cx: &mut App, quit: impl Fn() + 'static) {
    cx.on_action(move |_: &Quit, _| quit());
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
    cx.set_menus([
        Menu::new("Macus").items([MenuItem::action("Quit Macus", Quit)]),
        // GPUI disables the item while no page takes the action.
        Menu::new("Help").items([MenuItem::action("Connect an Agent…", ConnectAgent)]),
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{OwnedMenuItem, TestAppContext};
    use std::{cell::Cell, rc::Rc};

    #[gpui_kit::test]
    fn quit_asks_first_and_help_connects_an_agent(cx: &mut TestAppContext) {
        let asked = Rc::new(Cell::new(0));
        let count = asked.clone();
        cx.update(|cx| install(cx, move || count.set(count.get() + 1)));
        let menus = cx.update(|cx| cx.get_menus()).unwrap();
        let shown: Vec<_> = menus
            .iter()
            .map(|menu| {
                let items = menu.items.iter().map(|item| match item {
                    OwnedMenuItem::Action { name, .. } => name.to_string(),
                    _ => panic!("only actions"),
                });
                (menu.name.to_string(), items.collect::<Vec<_>>())
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("Macus".to_owned(), vec!["Quit Macus".to_owned()]),
                ("Help".to_owned(), vec!["Connect an Agent…".to_owned()]),
            ]
        );
        cx.update(|cx| cx.dispatch_action(&Quit));
        assert_eq!(asked.get(), 1);
    }
}
