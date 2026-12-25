use super::Workspace;
use gpui_kit::{TestAppContext, VisualTestContext};
use observation::{Event, Health, Observation, PROTOCOL, Page, Product, Snapshot};

pub(super) fn observe(event: Event) -> Observation {
    let mut obs = Observation::new(Product::Macus, "Test installation");
    let generation = obs.begin();
    assert!(obs.apply(&generation, event));
    obs
}

pub(super) fn tree(cx: &mut VisualTestContext) -> String {
    cx.run_until_parked();
    cx.update(|window, app| {
        window.draw(app).clear(app);
        window.debug_a11y_tree_json().expect("accessibility tree")
    })
}

#[gpui_kit::test]
fn startup_diagnostics(cx: &mut TestAppContext) {
    cx.update(super::initialize);
    let mut connecting = Observation::new(Product::Macus, "Test installation");
    connecting.begin();
    for (obs, label) in [
        (connecting, "Connecting"),
        (
            Observation::new(Product::Omacus, "Default"),
            "Adapter unavailable",
        ),
        (observe(Event::Missing), "Setup required"),
        (observe(Event::Offline), "Offline"),
        (observe(Event::Denied), "Access denied"),
        (observe(Event::Incompatible), "Incompatible version"),
        (observe(Event::Outdated), "Update required"),
    ] {
        let (_, window) = cx.add_window_view(|w, cx| Workspace::new(obs, w, cx));
        window.simulate_accessibility_activation();
        let labels = tree(window);
        assert!(
            labels.contains(&format!(
                "{label}. Service health: Unknown. Freshness: Unavailable."
            )),
            "{labels}"
        );
        assert!(labels.contains(&format!(" · {label}")));
        assert!(labels.contains("Local workspace, Overview, Unverified"));
        assert!(labels.contains("Target: Unverified"));
        assert!(labels.contains("Last verified scope: Unavailable"));
        assert!(!labels.contains("Sign in"));
    }
}

/// `tests/status.rs` replays the states on screen. This covers every connection
/// where no renderer can draw text and icons.
#[gpui_kit::test]
fn each_connection_takes_one_color_and_icon(cx: &mut TestAppContext) {
    use super::panel::{Status, Tone};
    use super::theme::Material;
    use gpui_kit::{assets::IconName, component::ThemeMode};
    use observation::Connection;
    cx.update(super::initialize);
    let mut connecting = Observation::new(Product::Macus, "Test installation");
    connecting.begin();
    let mut live = Observation::new(Product::Macus, "Test installation");
    let generation = live.begin();
    live.apply(
        &generation,
        Event::Authenticated(Snapshot {
            principal: "owner".into(),
            target: "Host A".into(),
            protocol: PROTOCOL,
            health: Health::Ready,
            access_history: false,
        }),
    );
    let mut lost = live.clone();
    lost.apply(&generation, Event::Offline);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        cx.update(|cx| super::theme::apply(cx, mode, None));
        let p = cx.update(|cx| super::theme::palette(cx));
        let neutral = Tone {
            text: p.secondary,
            fill: p.sidebar,
            border: p.divider,
        };
        for (obs, connection, tone, icon) in [
            (
                live.clone(),
                Connection::Live,
                p.current.into(),
                IconName::CircleCheck,
            ),
            (
                connecting.clone(),
                Connection::Connecting,
                p.live.into(),
                IconName::Info,
            ),
            (
                lost.clone(),
                Connection::Stale,
                p.stale.into(),
                IconName::ClockAlert,
            ),
            (
                observe(Event::Offline),
                Connection::Offline,
                p.denied.into(),
                IconName::CircleX,
            ),
            (
                observe(Event::Denied),
                Connection::Denied,
                p.denied.into(),
                IconName::CircleX,
            ),
            (
                observe(Event::Incompatible),
                Connection::Incompatible,
                p.denied.into(),
                IconName::CircleX,
            ),
            (
                observe(Event::Outdated),
                Connection::Outdated,
                p.denied.into(),
                IconName::CircleX,
            ),
            (
                observe(Event::Missing),
                Connection::Missing,
                neutral,
                IconName::Info,
            ),
            (
                Observation::new(Product::Omacus, "Default"),
                Connection::Unsupported,
                neutral,
                IconName::Info,
            ),
        ] {
            assert_eq!(obs.connection(), connection);
            let status = Status::new(&obs, p);
            assert_eq!(
                (status.tone, status.icon),
                (tone, icon),
                "{connection:?} {mode:?}"
            );
            // The icon beside the device. `muted` can fall below 3:1 on glass.
            for material in [Material::Solid, Material::Frosted] {
                cx.update(|cx| cx.set_global(material));
                let bar = cx.update(|cx| super::theme::sidebar(cx));
                let expected = match (tone == neutral, material) {
                    (true, Material::Frosted) => p.text,
                    _ => tone.text,
                };
                assert_eq!(
                    status.sidebar_icon(p, &bar),
                    expected,
                    "{connection:?} {mode:?} {material:?}"
                );
            }
        }
    }
}

#[gpui_kit::test]
fn keyboard_selection_survives_status_refresh(cx: &mut TestAppContext) {
    cx.update(super::initialize);
    let status = |health| {
        observe(Event::Authenticated(Snapshot {
            principal: "owner".into(),
            target: "Host A".into(),
            protocol: PROTOCOL,
            health,
            access_history: false,
        }))
    };
    let (view, window) =
        cx.add_window_view(|w, cx| Workspace::new(status(Health::Starting), w, cx));
    window.simulate_accessibility_activation();
    let overview = tree(window);
    assert!(
        overview.contains("Overview") && overview.contains("Target: Host A"),
        "{overview}"
    );
    window.simulate_keystrokes("down");
    let labels = tree(window);
    assert!(
        labels.contains("Status only") && !labels.contains("VM controls"),
        "{labels}"
    );
    assert!(
        labels.contains("Local workspace, Connection, Host A") && labels.contains("Navigation")
    );
    view.update(window, |v, cx| {
        v.receive(
            observation::Update {
                observation: status(Health::Ready),
                detail: "Upgrade · verifying · Instance access closed".into(),
                access: None,
                instances: None,
                opened: None,
            },
            cx,
        )
    });
    let updated = tree(window);
    assert!(updated.contains("Instance access closed"));
    assert!(updated.contains("Connected. Service health: Ready. Freshness: Current."));
    window.update(|w, app| {
        assert_eq!(view.read(app).page, Page::Connection);
        assert!(view.read(app).focus(Page::Connection).is_focused(w));
    });
    view.update(window, |v, cx| v.replace(observe(Event::Denied), cx));
    let denied = tree(window);
    assert!(denied.contains("Access denied") && !denied.contains("Host A"));
    assert!(!denied.contains("Instance access closed") && !denied.contains("Status only"));
    window.simulate_keystrokes("up");
    window.update(|w, app| assert!(view.read(app).focus(Page::Overview).is_focused(w)));
}

#[gpui_kit::test]
fn access_page_filters_saved_rows_and_clears_on_denial(cx: &mut TestAppContext) {
    cx.update(super::initialize);
    use observation::{Access, Update};
    let (view, window) = cx.add_window_view(|w, cx| {
        let mut view = Workspace::new(observe(Event::Offline), w, cx);
        view.bind(w, cx, |_, _| {});
        view
    });
    window.simulate_accessibility_activation();
    assert!(tree(window).contains("Access history"));
    window.simulate_keystrokes("up");
    view.update(window, |v, cx| {
        v.receive(
            Update {
                observation: observe(Event::Offline),
                detail: String::new(),
                access: Some(Access {
                    source: observation::AccessSource::Saved,
                    context: Default::default(),
                    rows: vec![
                        sample_row("a", "GET", "/instances"),
                        sample_row("b", "POST", "/images"),
                    ]
                    .into(),
                }),
                instances: None,
                opened: None,
            },
            cx,
        )
    });
    let saved = tree(window);
    assert!(
        saved.contains("Saved history · 2 requests") && saved.contains("/instances"),
        "{saved}"
    );
    window.simulate_keystrokes("z z");
    assert!(tree(window).contains("0 requests"));
    for arrow in ["up", "down"] {
        window.simulate_keystrokes(arrow);
        let empty = tree(window);
        assert!(
            empty.contains("zz") && empty.contains("0 requests"),
            "{arrow}"
        );
    }
    window.simulate_keystrokes("escape");
    assert!(tree(window).contains("Saved history · 2 requests"));
    window.simulate_keystrokes("p o s t");
    let filtered = tree(window);
    assert!(
        filtered.contains("/images") && !filtered.contains("/instances"),
        "{filtered}"
    );
    window.simulate_keystrokes("down");
    view.update(window, |v, cx| {
        v.receive(
            Update {
                observation: observe(Event::Denied),
                detail: "Authorization refused".into(),
                access: None,
                instances: None,
                opened: None,
            },
            cx,
        )
    });
    let denied = tree(window);
    assert!(!denied.contains("/images") && !denied.contains("post"));
    assert!(denied.contains("Authorization refused"));
}

pub(super) fn activate(window: &mut VisualTestContext, key: &str) {
    use gpui_kit::{KeyDownEvent, KeyUpEvent, Keystroke};
    let keystroke =
        window.update(|_, cx| Keystroke::parse_with_os(key, cx.platform_info().os).unwrap());
    window.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    window.simulate_event(KeyUpEvent { keystroke });
    window.run_until_parked();
}

#[gpui_kit::test]
fn kit_navigation_and_capability_removal(cx: &mut TestAppContext) {
    use observation::{Access, Update};
    use std::{cell::RefCell, rc::Rc};
    cx.update(super::initialize);
    let calls = Rc::new(RefCell::new(vec![]));
    let record = calls.clone();
    let (view, w) = cx.add_window_view(|w, cx| {
        let mut workspace = Workspace::new(observe(Event::Offline), w, cx);
        workspace.bind(w, cx, move |visible, history| {
            record.borrow_mut().push((visible, history))
        });
        workspace
    });
    w.simulate_accessibility_activation();
    assert!(tree(w).contains("Access history"));
    for (page, key) in [(Page::Connection, "enter"), (Page::History, "space")] {
        w.update(|w, cx| w.focus_next(cx));
        w.update(|w, cx| assert!(view.read(cx).focus(page).is_focused(w)));
        activate(w, key);
        w.update(|_, cx| assert_eq!(view.read(cx).page, page));
    }
    view.update(w, |v, cx| {
        v.receive(
            Update {
                observation: observe(Event::Offline),
                detail: String::new(),
                access: Some(Access {
                    source: observation::AccessSource::Saved,
                    context: Default::default(),
                    rows: vec![sample_row("a", "GET", "/prior")].into(),
                }),
                instances: None,
                opened: None,
            },
            cx,
        )
    });
    assert!(tree(w).contains("/prior"));
    view.update(w, |v, cx| {
        v.replace(Observation::new(Product::Omacus, "Other"), cx)
    });
    let labels = tree(w);
    assert!(
        labels.contains("History is unavailable") && labels.contains("Installation: Other"),
        "{labels}"
    );
    assert!(!labels.contains("Access history") && !labels.contains("/prior"));
    assert_eq!(calls.borrow().last(), Some(&(false, Page::Overview)));
    w.update(|w, cx| {
        assert!(view.read(cx).focus(Page::Overview).is_focused(w));
        assert!(view.read(cx).history.blocked());
    });
    w.simulate_keystrokes("up");
    assert!(!tree(w).contains("History is unavailable"));
    w.update(|_, cx| assert_eq!(view.read(cx).page, Page::Connection));
    w.update(|w, cx| w.focus_next(cx));
    w.update(|w, cx| assert!(view.read(cx).focus(Page::Overview).is_focused(w)));
    activate(w, "enter");
    w.update(|_, cx| assert_eq!(view.read(cx).page, Page::Overview));
}

#[cfg(debug_assertions)]
/// An adapter learns only whether its own product is on screen.
#[gpui_kit::test]
fn an_omacus_adapter_follows_the_window(cx: &mut TestAppContext) {
    use gpui_kit::WindowVisibility;
    use std::{cell::RefCell, rc::Rc};
    cx.update(super::initialize);
    let calls = Rc::new(RefCell::new(vec![]));
    let record = calls.clone();
    let (view, w) = cx.add_window_view(|w, cx| {
        let mut view = Workspace::new(Observation::new(Product::Omacus, "Default"), w, cx);
        view.bind(w, cx, move |visible, _| record.borrow_mut().push(visible));
        view
    });
    assert_eq!(*calls.borrow(), [true]);
    for (visibility, shown) in [
        (WindowVisibility::Hidden, false),
        (WindowVisibility::Visible, true),
    ] {
        w.simulate_visibility_change(visibility);
        w.run_until_parked();
        assert_eq!(calls.borrow().last(), Some(&shown));
    }
    view.update(w, |v, cx| {
        v.replace(Observation::new(Product::Macus, "Other"), cx)
    });
    assert_eq!(calls.borrow().last(), Some(&false));
}

#[gpui_kit::test]
fn long_identities_are_readable_and_reachable(cx: &mut TestAppContext) {
    use gpui_kit::{prelude::*, px, size};
    cx.update(super::initialize);
    for product in [Product::Macus, Product::Omacus] {
        let installation = "Local installation for development ".repeat(16);
        let target = "a-long-hostname-".repeat(38);
        let mut obs = Observation::new(product, &installation);
        let generation = obs.begin();
        obs.apply(
            &generation,
            Event::Authenticated(Snapshot {
                principal: "owner".into(),
                target: target.clone(),
                protocol: PROTOCOL,
                health: Health::Ready,
                access_history: false,
            }),
        );
        let (_, w) = cx.add_window_view(|w, cx| {
            let workspace = cx.new(|cx| {
                let mut v = Workspace::new(obs, w, cx);
                if product == Product::Macus {
                    v.bind(w, cx, |_, _| {});
                }
                v
            });
            super::window_root(workspace, super::WindowLayout::Sidebar, w, cx)
        });
        w.simulate_accessibility_activation();
        for (width, height) in [(800., 540.), (960., 640.)] {
            w.simulate_resize(size(px(width), px(height)));
            for mode in [
                gpui_kit::component::ThemeMode::Light,
                gpui_kit::component::ThemeMode::Dark,
            ] {
                w.update(|_, cx| super::theme::apply(cx, mode, None));
                w.simulate_keystrokes("home");
                let labels = tree(w);
                assert!(labels.contains(&installation) && labels.contains(&target));
                assert_eq!(labels.contains("Access history"), product == Product::Macus);
                let mut bounds = |id| w.debug_bounds(id).unwrap();
                let order = [
                    "context",
                    "connection-badge",
                    "summary",
                    "Workspace",
                    "Installation",
                    "Target",
                    "Last verified scope",
                    "Inspect",
                    "card-1",
                ];
                for pair in order.windows(2) {
                    assert!(
                        bounds(pair[0]).bottom() <= bounds(pair[1]).top(),
                        "{pair:?}"
                    );
                }
                let first = bounds("card-1");
                if product == Product::Macus {
                    let last = bounds("card-2");
                    if width == 960. {
                        assert_eq!(first.top(), last.top());
                        assert!(first.right() < last.left());
                    } else {
                        assert_eq!(first.left(), last.left());
                        assert!(first.bottom() < last.top());
                    }
                    assert!(last.right() <= px(width));
                } else {
                    assert!(first.size.width > bounds("summary").size.width);
                    assert!(w.debug_bounds("card-2").is_none());
                    assert!(!labels.contains("View history"));
                }
                let nav = w.debug_bounds("Connection").unwrap();
                let summary = w.debug_bounds("summary").unwrap();
                assert!(nav.right() < summary.left() && summary.right() <= px(width));
                assert!(summary.top() >= w.debug_bounds("appearance-buttons").unwrap().bottom());
                assert!(summary.bottom() < w.debug_bounds("Installation").unwrap().top());
                let target_bounds = w.debug_bounds("Target").unwrap();
                assert!(
                    target_bounds.size.height > px(32.) && target_bounds.right() <= px(width),
                    "{target_bounds:?}"
                );
                w.simulate_keystrokes("end");
                tree(w);
                let scope = w.debug_bounds("Last verified scope").unwrap();
                assert!(
                    scope.bottom() <= px(height) && scope.top() > px(0.),
                    "{scope:?}"
                );
            }
        }
    }
}

#[gpui_kit::test]
fn interrupted_status_stays_stale_until_authenticated(cx: &mut TestAppContext) {
    use gpui_kit::component::ThemeMode;
    use std::{cell::Cell, rc::Rc};
    cx.update(super::initialize);
    let calls = Rc::new(Cell::new(0));
    let record = calls.clone();
    let mut obs = Observation::new(Product::Macus, "Studio");
    let initial = obs.begin();
    let snapshot = Snapshot {
        principal: "owner".into(),
        target: "Studio host".into(),
        protocol: PROTOCOL,
        health: Health::Ready,
        access_history: false,
    };
    obs.apply(&initial, Event::Authenticated(snapshot.clone()));
    let (view, w) = cx.add_window_view(|w, cx| {
        let mut v = Workspace::new(obs.clone(), w, cx);
        v.bind(w, cx, move |_, _| record.set(record.get() + 1));
        v
    });
    w.simulate_accessibility_activation();
    assert!(tree(w).contains("Freshness: Current."));
    obs.apply(&initial, Event::Offline);
    view.update(w, |v, cx| v.replace(obs.clone(), cx));
    fn status_node(tree: &str) -> serde_json::Value {
        let dump: serde_json::Value = serde_json::from_str(tree).unwrap();
        let mut statuses = dump["nodes"]
            .as_object()
            .unwrap()
            .values()
            .filter(|n| n["aria"]["role"] == "Status");
        let status = statuses.next().expect("workspace live region");
        assert!(statuses.next().is_none());
        assert_eq!(status["aria"]["label"], status["aria"]["value"]);
        status.clone()
    }

    let stale = tree(w);
    assert!(stale.contains("Local workspace, Overview, Last known · Studio host"));
    assert!(stale.contains(" · Connection lost"));
    assert!(stale.contains("Connection lost. Last known health: Ready. Freshness: Stale."));
    let stale_node = status_node(&stale);
    let retry = obs.begin();
    assert!(!obs.apply(&initial, Event::Authenticated(snapshot.clone())));
    view.update(w, |v, cx| v.replace(obs.clone(), cx));
    for mode in [ThemeMode::Dark, ThemeMode::Light] {
        w.update(|_, cx| super::theme::apply(cx, mode, None));
        assert_eq!(status_node(&tree(w)), stale_node);
    }
    assert_eq!(calls.get(), 1);
    assert!(obs.apply(&retry, Event::Authenticated(snapshot)));
    view.update(w, |v, cx| v.replace(obs, cx));
    let current = tree(w);
    assert_eq!(
        status_node(&current)["accesskit_id"],
        stale_node["accesskit_id"]
    );
    assert!(current.contains("Local workspace, Overview, Studio host"));
    assert!(current.contains(" · Connected"));
    assert!(current.contains("Freshness: Current.") && !current.contains("Last known health"));
}

pub(super) fn sample_row(
    id: &str,
    method: &str,
    path: &str,
) -> std::sync::Arc<observation::Request> {
    observation::RequestFields {
        id: id.into(),
        method: Some(method.into()),
        path: Some(path.into()),
        ..Default::default()
    }
    .into_shared()
}

#[cfg(debug_assertions)]
#[gpui_kit::test]
fn inspect_navigation_respects_interest_focus_and_product_changes(cx: &mut TestAppContext) {
    use gpui_kit::{component::ThemeMode, px, size};
    use std::{cell::RefCell, rc::Rc};
    cx.update(super::initialize);
    let calls = Rc::new(RefCell::new(vec![]));
    let record = calls.clone();
    let (view, w) = cx.add_window_view(|w, cx| {
        let mut workspace = Workspace::new(observe(Event::Offline), w, cx);
        workspace.bind(w, cx, move |visible, history| {
            record.borrow_mut().push((visible, history))
        });
        workspace
    });
    w.simulate_accessibility_activation();
    w.update(|w, _| w.activate_window());
    w.simulate_resize(size(px(800.), px(540.)));
    let labels = tree(w);
    assert!(labels.contains("View connection") && labels.contains("View history"));
    assert_eq!(&*calls.borrow(), &[(true, Page::Overview)]);
    let tab = |w: &mut VisualTestContext, n| {
        for _ in 0..n {
            w.update(|w, cx| w.focus_next(cx));
        }
        tree(w);
    };
    tab(w, 3);
    for mode in [ThemeMode::Dark, ThemeMode::Light] {
        w.update(|_, cx| super::theme::apply(cx, mode, None));
        tree(w);
        w.update(|w, cx| assert!(view.read(cx).inspect[0].is_focused(w)));
        let bounds = w.debug_bounds("View connection").unwrap();
        assert!(
            bounds.top() > w.debug_bounds("context").unwrap().bottom()
                && bounds.bottom() < px(540.),
            "{bounds:?}"
        );
    }
    activate(w, "enter");
    assert!(tree(w).contains("Local workspace, Connection, Unverified"));
    w.simulate_keystrokes("up end");
    tree(w);
    let button = w.debug_bounds("View history").unwrap();
    assert!(button.bottom() < px(540.));
    assert!(
        !calls
            .borrow()
            .iter()
            .any(|&(_, page)| page == Page::History)
    );
    w.simulate_click(button.center(), Default::default());
    let history = tree(w);
    assert!(
        history.contains("Local workspace, Access history, Unverified")
            && history.contains("Checking access")
    );
    assert_eq!(calls.borrow().last(), Some(&(true, Page::History)));
    w.simulate_keystrokes("escape");
    tree(w);
    tab(w, 4);
    activate(w, "space");
    assert!(tree(w).contains("Local workspace, Access history, Unverified"));
    w.simulate_keystrokes("escape");
    tree(w);
    tab(w, 4);
    w.update(|w, cx| assert!(view.read(cx).inspect[1].is_focused(w)));
    view.update(w, |v, cx| {
        v.replace(Observation::new(Product::Omacus, "Other"), cx)
    });
    let labels = tree(w);
    assert!(!labels.contains("View history") && labels.contains("History is unavailable"));
    w.update(|w, cx| assert!(view.read(cx).focus(Page::Overview).is_focused(w)));
    tab(w, 2);
    activate(w, "enter");
    assert!(tree(w).contains("Local workspace, Connection, Unverified"));
    assert_eq!(calls.borrow().last(), Some(&(false, Page::Connection)));
}

/// The name, role and heading level of every node assistive technology reads.
#[cfg(debug_assertions)]
fn nodes(tree: &str) -> Vec<(String, String, Option<u64>)> {
    let dump: serde_json::Value = serde_json::from_str(tree).unwrap();
    let text = |value: &serde_json::Value| value.as_str().unwrap_or_default().to_owned();
    dump["nodes"]
        .as_object()
        .unwrap()
        .values()
        .map(|n| {
            let aria = &n["aria"];
            (
                text(&aria["role"]),
                text(&aria["label"]),
                aria["level"].as_u64(),
            )
        })
        .collect()
}

/// Every page and connection shows the same header: one heading, the context
/// and the named selector, in the same place.
#[cfg(debug_assertions)]
#[gpui_kit::test]
fn one_header_names_every_page_and_keeps_its_height(cx: &mut TestAppContext) {
    use gpui_kit::{bounds, point, prelude::*, px, size};
    cx.update(super::initialize);
    let live = |access_history| {
        Event::Authenticated(Snapshot {
            principal: "owner".into(),
            target: "Host A".into(),
            protocol: PROTOCOL,
            health: Health::Ready,
            access_history,
        })
    };
    for product in [Product::Macus, Product::Omacus] {
        let start = || Observation::new(product, "Test installation");
        let after = |events: Vec<Event>| {
            let mut obs = start();
            let generation = obs.begin();
            for event in events {
                assert!(obs.apply(&generation, event));
            }
            obs
        };
        let states = [
            (start(), "Unverified"),
            (after(vec![]), "Unverified"),
            (after(vec![live(true)]), "Host A"),
            (
                after(vec![live(true), Event::Offline]),
                "Last known · Host A",
            ),
            (after(vec![Event::Offline]), "Unverified"),
            (after(vec![Event::Missing]), "Unverified"),
            (after(vec![Event::Denied]), "Unverified"),
            (after(vec![Event::Incompatible]), "Unverified"),
        ];
        let mut workspace = None;
        let (_, w) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| {
                let mut view = Workspace::new(start(), w, cx);
                view.bind(w, cx, |_, _| {});
                view.offer_instances(|| {}, |_| {}, cx);
                view
            });
            workspace = Some(view.clone());
            super::window_root(view, super::WindowLayout::Sidebar, w, cx)
        });
        let workspace = workspace.unwrap();
        w.simulate_accessibility_activation();
        w.simulate_resize(size(px(800.), px(540.)));
        let pages: &[_] = match product {
            Product::Macus => &[
                (Page::Overview, "Runtime overview"),
                (Page::Instances, "Instances"),
                (Page::Connection, "Connection"),
                (Page::History, "Access history"),
            ],
            Product::Omacus => &[
                (Page::Overview, "Service overview"),
                (Page::Connection, "Connection"),
            ],
        };
        for &(page, title) in pages {
            for (obs, target) in &states {
                workspace.update(w, |v, cx| v.replace(obs.clone(), cx));
                w.update(|w, cx| workspace.update(cx, |v, cx| v.select(page, w, cx)));
                let tree = tree(w);
                let nodes = nodes(&tree);
                let page = super::label(page);
                let at = format!("{product:?} {page} {:?}", obs.connection());
                let named = |role: &str, level| {
                    let found = nodes.iter().filter(|n| n.0 == role && n.2 == level);
                    found.map(|n| n.1.as_str()).collect::<Vec<_>>()
                };
                assert_eq!(named("Heading", Some(1)), [title], "{at}");
                assert_eq!(named("Heading", None), [super::name(product)], "{at}");
                let groups = named("Group", None);
                let context = format!("Local workspace, {page}, {target}");
                for name in [context.as_str(), "Appearance"] {
                    let count = groups.iter().filter(|g| **g == name).count();
                    assert_eq!(count, 1, "{at}: {name} in {groups:?}");
                }
                let header = bounds(
                    point(px(super::theme::SIDEBAR), px(0.)),
                    size(px(800. - super::theme::SIDEBAR), px(52.)),
                );
                assert_eq!(w.debug_bounds("context").unwrap(), header, "{at}");
                for id in ["page", "subtitle", "appearance-buttons"] {
                    let part = w.debug_bounds(id).unwrap();
                    assert!(header.contains(&part.origin), "{at}: {id}");
                    assert!(header.contains(&part.bottom_right()), "{at}: {id}");
                }
            }
        }
    }
}

#[cfg(debug_assertions)]
#[gpui_kit::test]
fn the_header_stays_in_place_while_a_page_scrolls(cx: &mut TestAppContext) {
    use gpui_kit::{prelude::*, px, size};
    cx.update(super::initialize);
    let (_, w) = cx.add_window_view(|w, cx| {
        let workspace = cx.new(|cx| Workspace::new(observe(Event::Offline), w, cx));
        super::window_root(workspace, super::WindowLayout::Sidebar, w, cx)
    });
    w.simulate_accessibility_activation();
    // Short enough that both pages scroll.
    w.simulate_resize(size(px(800.), px(320.)));
    for keys in ["home", "down"] {
        w.simulate_keystrokes(keys);
        tree(w);
        let parts = ["context", "page", "subtitle", "appearance-buttons"];
        let before = parts.map(|id| w.debug_bounds(id).unwrap());
        let summary = w.debug_bounds("summary").unwrap();
        w.simulate_keystrokes("end");
        tree(w);
        assert!(w.debug_bounds("summary").unwrap().top() < summary.top());
        assert_eq!(parts.map(|id| w.debug_bounds(id).unwrap()), before);
    }
}
