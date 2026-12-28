//! The app's menus at the top of the screen. macOS uses the first one for the
//! app itself. The item beside the clock is in `menu`.
use gpui_kit::{App, KeyBinding, Menu, MenuItem};
use workspace_ui::{
    find, map,
    ready::ConnectAgent,
    settings::{OpenSettings, ShowHistory, ShowHome, ShowMap},
    titlebar::Find,
};

gpui_kit::actions!(macus, [Quit]);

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
        cx.bind_keys([KeyBinding::new("cmd-k", Find, None)]);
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
    use gpui_kit::{OwnedMenuItem, TestAppContext};
    use std::{cell::Cell, rc::Rc};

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
            ("View", &["Now", "Map", "History"]),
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
}
