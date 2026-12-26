#[cfg(target_os = "linux")]
mod omarchy;

#[cfg(target_os = "linux")]
fn main() {
    use gpui_kit::prelude::*;
    use workspace_ui::{Workspace, theme::supply};
    workspace_ui::launch(
        "com.upmaru.omacus.app",
        "Omacus",
        workspace_ui::WindowLayout::Sidebar,
        |window, cx| {
            // Before the window's first frame, so that it has the right colors.
            if let Some((theme, changes)) = omarchy::start() {
                supply(cx, theme);
                cx.spawn(async move |cx| {
                    while let Ok(theme) = changes.recv().await {
                        cx.update(|cx| supply(cx, theme));
                    }
                })
                .detach();
            }
            let (client, initial, updates) = omacus_observer::start();
            cx.new(|cx| {
                let mut view = Workspace::new(initial, window, cx);
                // Every page shows the same status, so only visibility counts.
                view.bind(window, cx, move |visible, _| client.window(visible));
                cx.spawn(async move |view, cx| {
                    while let Ok(update) = updates.recv().await {
                        if view
                            .update(cx, |view, cx| view.receive(update, cx))
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
                view
            })
        },
    );
}

#[cfg(target_os = "macos")]
fn main() {
    use gpui_kit::prelude::*;
    use workspace_ui::Workspace;
    // Dispatch before constructing GPUI or starting the observer. This is the
    // sole CLI entry to the adapter. Mutations have no CLI forwarding path.
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    if args
        .iter()
        .any(|arg| arg.as_encoded_bytes().starts_with(b"--check-macus-helper"))
    {
        let (status, code) = if args.len() != 1 || args[0] != "--check-macus-helper" {
            ("invalid_request", 2)
        } else {
            match macus_helper::check() {
                Ok(true) => ("compatible", 0),
                Ok(false) => ("unsupported_host", 1),
                Err(macus_helper::Error::Refused) => ("refused", 1),
                Err(_) => ("incompatible", 1),
            }
        };
        println!(r#"{{"status":"{status}"}}"#);
        std::process::exit(code);
    }
    workspace_ui::launch(
        "com.upmaru.macus.app",
        "Macus",
        workspace_ui::WindowLayout::Sidebar,
        |window, cx| {
            let (client, updates) = macus_observer::start(enrollment::tokens());
            // Location is local and passive. Inspection is only bound here,
            // to the observer's own selection, and runs on explicit request.
            let installation = installation::present(client.selection());
            let initial = client.observation();
            let setup = setup::host(&client);
            let menu = (!std::env::args_os().any(|arg| arg == "--no-menu"))
                .then(|| std::rc::Rc::new(menu::Status::new()));
            if let Some(status) = menu.clone() {
                client.menu(true);
                // The observer may end on a bad launch argument. Keep the menu
                // alive with the window so a hidden app can always be reopened.
                window.on_window_should_close(cx, move |_, cx| {
                    if !status.visible() {
                        return true;
                    }
                    cx.hide();
                    false
                });
            }
            cx.new(|cx| {
                let mut view = Workspace::new(initial, window, cx);
                view.present(installation, cx);
                if let Some(setup) = setup {
                    view.offer_setup(setup, window, cx);
                }
                let owner = client.clone();
                let watcher = client.clone();
                view.offer_instances(
                    move || owner.connect(),
                    move |instance| watcher.open(instance),
                    cx,
                );
                // Only a confirmation in the window reaches `confirm`.
                let (ask, confirm, dismiss) = (client.clone(), client.clone(), client.clone());
                view.offer_actions(
                    move |instance, action| ask.ask(instance, action),
                    move |id| confirm.confirm(id),
                    move || dismiss.dismiss(),
                    cx,
                );
                let actions = client.actions();
                cx.spawn_in(window, async move |view, cx| {
                    while let Ok(actions) = actions.recv().await {
                        let shown = view.update_in(cx, |view, window, cx| {
                            view.receive_actions(actions, window, cx)
                        });
                        if shown.is_err() {
                            break;
                        }
                    }
                })
                .detach();
                view.bind(window, cx, move |visible, page| {
                    client.window(visible, page)
                });
                cx.spawn(async move |view, cx| {
                    while let Ok(update) = updates.recv().await {
                        if let Some(menu) = &menu {
                            menu.refresh(&update);
                        }
                        if view
                            .update(cx, |view, cx| view.receive(update, cx))
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
                view
            })
        },
    );
}

#[cfg(target_os = "macos")]
mod enrollment;
#[cfg(target_os = "macos")]
mod installation;
#[cfg(target_os = "macos")]
mod setup;

#[cfg(target_os = "macos")]
mod menu {
    use objc2::{MainThreadMarker, rc::Retained, sel};
    use objc2_app_kit::{
        NSMenu, NSMenuItem, NSStatusBar, NSStatusItem, NSVariableStatusItemLength,
    };
    use objc2_foundation::NSString;
    use observation::{Connection, Update};

    pub struct Status {
        item: Retained<NSStatusItem>,
        summary: Retained<NSMenuItem>,
        detail: Retained<NSMenuItem>,
        main: MainThreadMarker,
    }

    impl Status {
        pub fn new() -> Self {
            let main = MainThreadMarker::new().expect("GPUI main thread");
            let item =
                NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
            let menu = NSMenu::new(main);
            let summary = NSMenuItem::new(main);
            let detail = NSMenuItem::new(main);
            menu.addItem(&summary);
            menu.addItem(&detail);
            menu.addItem(&NSMenuItem::separatorItem(main));
            // SAFETY: standard one-sender NSApplication actions, dispatched by
            // AppKit through the responder chain on its main thread.
            unsafe {
                let empty = NSString::from_str("");
                let _ = menu.addItemWithTitle_action_keyEquivalent(
                    &NSString::from_str("Show Macus"),
                    Some(sel!(unhide:)),
                    &empty,
                );
                let _ = menu.addItemWithTitle_action_keyEquivalent(
                    &NSString::from_str("Quit Macus"),
                    Some(sel!(terminate:)),
                    &NSString::from_str("q"),
                );
            }
            item.setMenu(Some(&menu));
            Self {
                item,
                summary,
                detail,
                main,
            }
        }
        pub fn visible(&self) -> bool {
            self.item.isVisible()
        }

        pub fn refresh(&self, update: &Update) {
            let obs = &update.observation;
            let label = match (obs.connection(), obs.snapshot()) {
                (Connection::Live, Some(s)) => format!("{:?}", s.health),
                (state, _) => format!("{state:?}"),
            };
            let title = NSString::from_str(&format!("Macus · {label}"));
            if let Some(button) = self.item.button(self.main) {
                button.setTitle(&title);
            }
            self.summary.setTitle(&title);
            self.detail.setTitle(&NSString::from_str(&update.detail));
        }
    }

    impl Drop for Status {
        fn drop(&mut self) {
            NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
        }
    }
}
