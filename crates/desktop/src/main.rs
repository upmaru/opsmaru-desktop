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
        workspace_ui::WINDOW,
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
        workspace_ui::MACUS_WINDOW,
        |window, cx| {
            terminal::init(cx);
            let (client, updates) = macus_observer::start(enrollment::tokens());
            // Location is local and passive. Inspection is only bound here,
            // to the observer's own selection, and runs on explicit request.
            let installation = installation::present(client.selection());
            let initial = client.observation();
            let setup = setup::host(&client);
            let agents = agents::host(&client);
            let menu = (!std::env::args_os().any(|arg| arg == "--no-menu"))
                .then(|| std::rc::Rc::new(menu::Status::new()));
            client.menu(menu.is_some());
            cx.new(|cx| {
                let mut view = Workspace::new(initial, window, cx);
                let (status, workspace) = (menu.clone(), cx.weak_entity());
                // The observer may end on a bad launch argument. Keep the menu
                // alive with the window so a hidden app can always be reopened.
                window.on_window_should_close(cx, move |window, cx| {
                    if status.as_ref().is_some_and(|status| status.visible()) {
                        cx.hide();
                        return false;
                    }
                    // This quits, which ends an open shell.
                    workspace
                        .update(cx, |view, cx| view.may_quit(window, cx))
                        .unwrap_or(true)
                });
                let (this, handle) = (cx.weak_entity(), window.to_async(cx));
                let leave = std::rc::Rc::new(move || quit(&this, &handle));
                if let Some(menu) = &menu {
                    let leave = leave.clone();
                    menu.on_quit(move || leave());
                }
                menus::install(cx, move || leave());
                let status = menu.clone();
                let open = move |open| {
                    if let Some(status) = &status {
                        status.shell(open);
                    }
                };
                shell::offer(client.clone(), std::rc::Rc::new(open), &mut view, cx);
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
                let selected = client.clone();
                view.offer_details(move |instance| selected.select(instance), cx);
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
                // Only **Create and start** in the form reaches `create`.
                let [open, check, close, create] = std::array::from_fn(|_| client.clone());
                view.offer_creation(
                    move || open.open_form(),
                    move || check.check_form(),
                    move || close.close_form(),
                    move |ticket, order| create.create(ticket, order),
                    cx,
                );
                let creations = client.creations();
                cx.spawn_in(window, async move |view, cx| {
                    while let Ok(state) = creations.recv().await {
                        let shown = view.update_in(cx, |view, window, cx| {
                            view.receive_creations(state, window, cx)
                        });
                        if shown.is_err() {
                            break;
                        }
                    }
                })
                .detach();
                if let Some(agents) = agents {
                    view.offer_agents(agents, window, cx);
                }
                let again = client.clone();
                view.offer_try_again(move || again.try_again(), cx);
                let settings = client.clone();
                view.offer_settings(move |visible| settings.settings(visible), cx);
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

/// The owner chose to quit in the menu. The window comes forward if it has to
/// ask about an open shell.
#[cfg(target_os = "macos")]
fn quit(
    view: &gpui_kit::WeakEntity<workspace_ui::Workspace>,
    window: &gpui_kit::AsyncWindowContext,
) {
    let view = view.clone();
    // The menu may still be closing, so not at once.
    window
        .spawn(async move |cx| {
            let quits = view.update_in(cx, |view, window, cx| view.may_quit(window, cx));
            // Also when the window is gone.
            if quits.unwrap_or(true) {
                return gpui_kit::AsyncApp::update(cx, |cx| cx.quit());
            }
            // AppKit calls back at once, so not while GPUI is in an update.
            menu::unhide();
            let _ = cx.update(|window, cx| {
                cx.activate(true);
                window.activate_window();
            });
        })
        .detach();
}

#[cfg(target_os = "macos")]
mod agents;
#[cfg(target_os = "macos")]
mod enrollment;
#[cfg(target_os = "macos")]
mod installation;
#[cfg(target_os = "macos")]
mod menu;
#[cfg(target_os = "macos")]
mod menus;
#[cfg(target_os = "macos")]
mod setup;
#[cfg(target_os = "macos")]
mod shell;
