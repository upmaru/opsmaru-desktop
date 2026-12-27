use super::*;
use crate::panel::Tone;
use crate::tests::{observe, tree};
use gpui_kit::{TestAppContext, VisualTestContext, assets::IconName, component::ThemeMode};
use observation::{ConnectFailure, Event, Outdated, PROTOCOL, Roster, Snapshot, Update};
use std::cell::Cell;

type Cx<'a> = &'a mut VisualTestContext;

fn live() -> Observation {
    observe(Event::Authenticated(Snapshot {
        principal: "owner".into(),
        target: "Host A".into(),
        protocol: PROTOCOL,
        health: Health::Ready,
        access_history: true,
    }))
}

fn instance(project: &str, name: &str, status: &str) -> Instance {
    Instance {
        project: project.into(),
        name: name.into(),
        kind: "container".into(),
        status: status.into(),
        image: Some("Sample 1".into()),
    }
}

fn update(observation: Observation, instances: Instances) -> Update {
    Update {
        observation,
        detail: String::new(),
        access: None,
        instances: Some(instances),
        opened: None,
    }
}

fn only(state: InstanceState) -> Instances {
    Instances {
        state,
        ..Default::default()
    }
}

/// The open page, with a count of connect requests.
fn open(cx: &mut TestAppContext) -> (Entity<Workspace>, Rc<Cell<usize>>, Cx<'_>) {
    cx.update(crate::initialize);
    let calls = Rc::new(Cell::new(0));
    let count = calls.clone();
    let (view, w) = cx.add_window_view(|w, cx| {
        let mut view = Workspace::new(live(), w, cx);
        view.bind(w, cx, |_, _| {});
        view.offer_instances(move || count.set(count.get() + 1), |_| {}, cx);
        view.select(Page::Instances, w, cx);
        view
    });
    w.simulate_accessibility_activation();
    w.update(|w, _| w.activate_window());
    (view, calls, w)
}

fn show(view: &Entity<Workspace>, w: Cx, instances: Instances) -> String {
    view.update(w, |v, cx| v.receive(update(live(), instances), cx));
    tree(w)
}

/// Labels of every node with this role.
fn labels(tree: &str, role: &str) -> Vec<String> {
    let dump: serde_json::Value = serde_json::from_str(tree).unwrap();
    let nodes = dump["nodes"].as_object().unwrap();
    nodes
        .values()
        .map(|n| &n["aria"])
        .filter(|a| a["role"] == role)
        .map(|a| a["label"].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn announced(tree: &str) -> String {
    let live = labels(tree, "Status");
    assert_eq!(live.len(), 1, "{live:?}");
    live[0].clone()
}

fn selected(view: &Entity<Workspace>, w: Cx) -> Option<String> {
    w.update(|_, cx| {
        let list = &view.read(cx).projects.read(cx).instances;
        let table = list.table.as_ref()?.0.read(cx);
        let row = &table.delegate().0[table.selected_row()?];
        Some(format!("{}/{}", row.project, row.name))
    })
}

fn table_focused(view: &Entity<Workspace>, w: Cx) -> bool {
    w.update(|w, cx| {
        let list = &view.read(cx).projects.read(cx).instances;
        let table = list.table.as_ref().map(|t| t.0.focus_handle(cx));
        table.is_some_and(|t| t.is_focused(w))
    })
}

#[gpui_kit::test]
fn every_state_has_its_words_and_only_some_offer_to_connect(cx: &mut TestAppContext) {
    use InstanceState::*;
    let (view, calls, w) = open(cx);
    let mut roster = Roster::default();
    roster.complete(vec![instance("default", "web", "Stopped")]);
    let current = roster.snapshot();
    roster.outdated(Outdated::Closed);
    let known = roster.snapshot();
    let mut states = vec![
        (
            only(NotConnected),
            "Not connected to workloads",
            "full access to Incus",
            true,
        ),
        (
            only(Connecting),
            "Connecting to workloads",
            "Asking Macus",
            false,
        ),
        (
            only(Removed),
            "Access to workloads was removed",
            "no longer trusts",
            true,
        ),
        (
            only(Waiting),
            "Waiting for the first list",
            "not sent",
            false,
        ),
        (
            only(Current),
            "No instances",
            "There are no instances yet.",
            false,
        ),
        (
            current,
            "Live list",
            "Open an instance to start, stop or restart it",
            false,
        ),
        (known, "Last known list", "Incus is closed", false),
    ];
    for (why, words) in [
        (ConnectFailure::NotPackaged, "packaged Macus app"),
        (ConnectFailure::HelperOutdated, "Update Macus"),
        (ConnectFailure::Identity, "was not changed"),
        (ConnectFailure::DockerOnly, "for Docker only"),
        (ConnectFailure::Refused, "did not accept"),
    ] {
        states.push((
            only(Failed(why)),
            "Could not connect to workloads",
            words,
            true,
        ));
    }
    for (why, words) in [
        (Outdated::Closed, "Incus is closed"),
        (Outdated::Unavailable, "cannot read the instances"),
        (Outdated::Interrupted, "was interrupted"),
        (Outdated::Incompatible, "Check the installed versions"),
        (Outdated::TooLarge, "larger than this app can read"),
    ] {
        states.push((only(NotCurrent(why)), "No current list", words, false));
    }
    for (width, height) in [(960., 640.), (800., 540.)] {
        w.simulate_resize(size(px(width), px(height)));
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            w.update(|_, cx| theme::apply(cx, mode, None));
            for (data, title, words, connect) in &states {
                let at = format!("{title} {words} {width} {mode:?}");
                let tree = show(&view, w, data.clone());
                assert!(
                    labels(&tree, "Heading").contains(&title.to_string()),
                    "{at}"
                );
                // On the page itself, not only in the announcement.
                assert!(
                    labels(&tree, "Group").iter().any(|l| l.contains(words)),
                    "{at}"
                );
                assert!(announced(&tree).starts_with(title), "{at}");
                // Nothing here starts, stops, creates or deletes.
                let mut buttons = labels(&tree, "Button");
                buttons.retain(|b| {
                    !["Overview", "Instances", "Connection", "Access history"].contains(&b.as_str())
                });
                let busy = data.state == Connecting;
                let expected: &[&str] = if *connect || busy {
                    &["Connect to workloads"]
                } else {
                    &[]
                };
                assert_eq!(buttons, expected, "{at}");
                assert_eq!(
                    tree.contains("incus config trust remove"),
                    matches!(
                        data.state,
                        NotConnected | Failed(ConnectFailure::DockerOnly)
                    ),
                    "{at}"
                );
                #[cfg(debug_assertions)]
                {
                    let mut inside = |id| {
                        let area = w.debug_bounds(id)?;
                        assert!(
                            area.right() <= px(width) && area.bottom() <= px(height),
                            "{at} {id}"
                        );
                        Some(area)
                    };
                    let title = inside("instances-title").unwrap();
                    let icon = inside("instances-icon").unwrap();
                    assert!(icon.right() <= title.right() && icon.top() >= title.top());
                    assert!(
                        inside("instances-reason").is_some() || data.state == Current,
                        "{at}"
                    );
                    for id in ["instances-reason", "connect-workloads", "instances"] {
                        if let Some(area) = inside(id) {
                            assert!(title.bottom() <= area.top(), "{at} {id}");
                        }
                    }
                }
            }
        }
    }
    assert_eq!(calls.get(), 0);
}

#[gpui_kit::test]
fn selection_and_focus_follow_an_instance(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    let mut roster = Roster::default();
    roster.complete(vec![
        instance("default", "b", "Running"),
        instance("default", "d", "Running"),
        instance("other", "d", "Running"),
    ]);
    let before = announced(&show(&view, w, roster.snapshot()));
    // Tab leaves the sidebar for the table.
    w.update(|w, cx| {
        let table = &view
            .read(cx)
            .projects
            .read(cx)
            .instances
            .table
            .as_ref()
            .unwrap()
            .0;
        w.focus(&table.focus_handle(cx), cx)
    });
    tree(w);
    w.simulate_keystrokes("down down");
    assert_eq!(selected(&view, w).as_deref(), Some("default/d"));

    let mut follow = |change: &mut dyn FnMut(&mut Roster), expected: Option<&str>| {
        change(&mut roster);
        let tree = show(&view, w, roster.snapshot());
        assert_eq!(selected(&view, w).as_deref(), expected);
        assert!(table_focused(&view, w));
        // Rows changed, the state did not, so nothing is announced.
        assert_eq!(announced(&tree), before);
        tree
    };
    follow(
        &mut |r| {
            r.upsert(vec![
                instance("default", "a", "Running"),
                instance("default", "c", "Running"),
            ])
        },
        Some("default/d"),
    );
    follow(
        &mut |r| r.remove(&[("default".into(), "b".into())]),
        Some("default/d"),
    );
    let tree = follow(
        &mut |r| r.upsert(vec![instance("default", "d", "Stopped")]),
        Some("default/d"),
    );
    assert!(tree.contains("Selected d · default · Container · Stopped · Sample 1"));
    // Its namesake in another project does not take over.
    follow(&mut |r| r.remove(&[("default".into(), "d".into())]), None);

    // Without rows there is no table. Its focus returns to the page.
    roster.complete(vec![]);
    show(&view, w, roster.snapshot());
    w.update(|w, cx| assert!(view.read(cx).focus(Page::Instances).is_focused(w)));
}

#[gpui_kit::test]
fn escape_clears_the_selection_and_stays_on_the_page(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    let mut roster = Roster::default();
    roster.complete(vec![instance("default", "a", "Running")]);
    show(&view, w, roster.snapshot());
    w.update(|w, cx| {
        let table = &view
            .read(cx)
            .projects
            .read(cx)
            .instances
            .table
            .as_ref()
            .unwrap()
            .0;
        w.focus(&table.focus_handle(cx), cx)
    });
    tree(w);
    w.simulate_keystrokes("down");
    assert!(selected(&view, w).is_some());
    w.simulate_keystrokes("escape");
    assert!(selected(&view, w).is_none());
    w.update(|_, cx| assert_eq!(view.read(cx).page, Page::Instances));
}

#[gpui_kit::test]
fn only_a_click_asks_to_connect_and_only_once(cx: &mut TestAppContext) {
    let (view, calls, w) = open(cx);
    show(&view, w, only(InstanceState::NotConnected));
    w.update(|w, cx| {
        w.focus(
            &view
                .read(cx)
                .projects
                .read(cx)
                .instances
                .connect_focus
                .clone(),
            cx,
        )
    });
    tree(w);
    assert_eq!(calls.get(), 0);
    crate::tests::activate(w, "enter");
    assert_eq!(calls.get(), 1);
    // A disabled button takes no action from assistive technology either.
    let enabled = |tree: &str| {
        let dump: serde_json::Value = serde_json::from_str(tree).unwrap();
        let nodes = dump["nodes"].as_object().unwrap();
        let mut nodes = nodes.values().map(|n| &n["aria"]);
        let button = nodes.find(|a| a["label"] == "Connect to workloads");
        !button.expect("connect button")["on_action"].is_null()
    };
    let idle = only(InstanceState::NotConnected);
    assert!(enabled(&show(&view, w, idle)));
    assert!(!enabled(&show(&view, w, only(InstanceState::Connecting))));
    #[cfg(debug_assertions)]
    {
        let button = w.debug_bounds("connect-workloads").unwrap();
        w.simulate_click(button.center(), Default::default());
    }
    assert_eq!(calls.get(), 1);
    // The button is busy, then gone. Focus is never lost with it.
    w.update(|w, cx| assert!(view.read(cx).focus(Page::Instances).is_focused(w)));
    show(&view, w, only(InstanceState::Waiting));
    w.update(|w, cx| assert!(view.read(cx).focus(Page::Instances).is_focused(w)));
}

#[gpui_kit::test]
fn a_missing_gateway_shows_its_message_instead_of_the_list(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    let mut roster = Roster::default();
    roster.complete(vec![instance("default", "web", "Running")]);
    let rows = roster.snapshot();
    roster.disconnected();
    let known = roster.snapshot();
    for (event, words) in [
        (Event::Offline, "Offline"),
        (Event::Missing, "Setup required"),
        (Event::Denied, "Access denied"),
        (Event::Incompatible, "Incompatible version"),
        (Event::Outdated, "Update required"),
    ] {
        for data in [rows.clone(), only(InstanceState::NotConnected)] {
            let gone = observe_after(&event);
            view.update(w, |v, cx| v.receive(update(gone, data), cx));
            let tree = tree(w);
            assert!(announced(&tree).starts_with(words), "{tree}");
            assert!(!tree.contains("Sample 1") && !tree.contains("Connect to workloads"));
        }
    }
    let mut lost = live();
    let generation = lost.begin();
    lost.apply(&generation, Event::Offline);
    view.update(w, |v, cx| v.receive(update(lost.clone(), known), cx));
    let shown = tree(w);
    assert!(shown.contains("Last known list") && shown.contains("Sample 1"));
    view.update(w, |v, cx| {
        v.receive(update(lost, only(InstanceState::NotConnected)), cx)
    });
    let shown = tree(w);
    assert!(shown.contains("Connection lost") && !shown.contains("Connect to workloads"));
}

fn observe_after(event: &Event) -> Observation {
    observe(match event {
        Event::Offline => Event::Offline,
        Event::Missing => Event::Missing,
        Event::Denied => Event::Denied,
        Event::Outdated => Event::Outdated,
        _ => Event::Incompatible,
    })
}

#[gpui_kit::test]
fn values_are_shown_as_received_without_hidden_characters(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    let mut odd = instance("de\u{202E}fault", "w\u{200B}eb", "Reticulating");
    odd.kind = "micro-vm".into();
    odd.image = None;
    let mut vm = instance("default", "vm", "");
    vm.kind = "virtual-machine".into();
    assert_eq!(
        (0..5).map(|c| cell(&odd, c)).collect::<Vec<_>>(),
        ["web", "default", "micro-vm", "Reticulating", "—"]
    );
    assert_eq!(
        (0..5).map(|c| cell(&vm, c)).collect::<Vec<_>>(),
        ["vm", "default", "Virtual machine", "—", "Sample 1"]
    );
    let mut roster = Roster::default();
    roster.complete(vec![odd, vm]);
    let mut data = roster.snapshot();
    data.more = true;
    let tree = show(&view, w, data);
    assert!(tree.contains("2 instances") && tree.contains("Showing the first 10000 instances"));
    assert!(!tree.contains('\u{202E}') && !tree.contains("\\u202e"));
}

#[gpui_kit::test]
fn the_page_exists_only_where_a_macus_product_offers_it(cx: &mut TestAppContext) {
    cx.update(crate::initialize);
    for (product, offered) in [
        (Product::Macus, false),
        (Product::Omacus, true),
        (Product::Omacus, false),
    ] {
        let (view, w) = cx.add_window_view(|w, cx| {
            let mut view = Workspace::new(Observation::new(product, "Local"), w, cx);
            view.bind(w, cx, |_, _| {});
            if offered {
                view.offer_instances(|| {}, |_| {}, cx);
            }
            view.select(Page::Instances, w, cx);
            view
        });
        w.simulate_accessibility_activation();
        let tree = tree(w);
        assert!(!labels(&tree, "Button").contains(&"Instances".into()));
        w.update(|_, cx| assert_eq!(view.read(cx).page, crate::home(product)));
    }
    // A change of product takes the open page away.
    let (view, _, w) = open(cx);
    show(&view, w, only(InstanceState::NotConnected));
    view.update(w, |v, cx| {
        v.replace(Observation::new(Product::Omacus, "Other"), cx)
    });
    assert!(tree(w).contains("Instances are unavailable for this installation"));
    w.update(|w, cx| assert!(view.read(cx).focus(Page::Now).is_focused(w)));
}

#[gpui_kit::test]
fn the_list_stays_between_pages_and_goes_with_the_window(cx: &mut TestAppContext) {
    use gpui_kit::WindowVisibility;
    let (view, _, w) = open(cx);
    let mut roster = Roster::default();
    roster.complete(vec![instance("default", "web", "Running")]);
    // Whether there is a list, and a table that shows it.
    let kept = |w: Cx| {
        w.update(|_, cx| {
            let list = &view.read(cx).projects.read(cx).instances;
            (list.data.is_some(), list.table.is_some())
        })
    };
    show(&view, w, roster.snapshot());
    assert_eq!(kept(w), (true, true));
    view.update_in(w, |v, w, cx| v.select(Page::Connection, w, cx));
    assert_eq!(kept(w), (true, false));
    // It goes on behind the other page, and shows at once on the way back.
    roster.upsert(vec![instance("default", "later", "Running")]);
    let elsewhere = show(&view, w, roster.snapshot());
    assert!(!elsewhere.contains("later"));
    view.update_in(w, |v, w, cx| v.select(Page::Instances, w, cx));
    assert!(tree(w).contains("later"));
    w.simulate_visibility_change(WindowVisibility::Hidden);
    w.run_until_parked();
    assert_eq!(kept(w), (false, false));
    // A late update is not kept, and nothing says that there are none.
    show(&view, w, roster.snapshot());
    assert_eq!(kept(w), (false, false));
    w.simulate_visibility_change(WindowVisibility::Visible);
    let blank = tree(w);
    assert!(announced(&blank).is_empty() && !blank.contains("No instances"));
}

#[gpui_kit::test]
fn a_lost_gateway_does_not_take_focus_with_the_page(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    let mut roster = Roster::default();
    roster.complete(vec![instance("default", "web", "Running")]);
    for data in [only(InstanceState::NotConnected), roster.snapshot()] {
        show(&view, w, data.clone());
        w.update(|w, cx| {
            let handles = view.read(cx).projects.read(cx).instances.focus_handles(cx);
            assert_eq!(handles.len(), 1);
            w.focus(&handles[0], cx);
        });
        tree(w);
        view.update(w, |v, cx| {
            v.receive(update(observe(Event::Offline), data), cx)
        });
        tree(w);
        w.update(|w, cx| assert!(view.read(cx).focus(Page::Instances).is_focused(w)));
    }
}

#[gpui_kit::test]
fn icons_and_colors_repeat_the_state(cx: &mut TestAppContext) {
    use InstanceState::*;
    cx.update(crate::initialize);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        let p = cx.update(|cx| {
            theme::apply(cx, mode, None);
            palette(cx)
        });
        for (state, icon, tone) in [
            (NotConnected, IconName::Info, Tone::neutral(p)),
            (Connecting, IconName::Info, p.live.into()),
            (
                Failed(ConnectFailure::Refused),
                IconName::CircleX,
                p.denied.into(),
            ),
            (Removed, IconName::CircleX, p.denied.into()),
            (Waiting, IconName::Info, p.live.into()),
            (Current, IconName::CircleCheck, p.current.into()),
            (
                NotCurrent(Outdated::Closed),
                IconName::ClockAlert,
                p.stale.into(),
            ),
        ] {
            let shown = describe(&only(state), p);
            assert_eq!(shown.icon.path(), icon.path(), "{state:?}");
            assert_eq!(shown.tone.text, tone.text, "{state:?}");
        }
    }
}

/// The runtime reports an outage before the list does. The owner keeps the
/// place in the table through both.
#[gpui_kit::test]
fn an_outage_keeps_the_rows_selection_and_focus(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    let mut roster = Roster::default();
    roster.complete(vec![
        instance("default", "a", "Running"),
        instance("default", "b", "Running"),
        instance("default", "c", "Running"),
    ]);
    show(&view, w, roster.snapshot());
    w.update(|w, cx| {
        let table = &view
            .read(cx)
            .projects
            .read(cx)
            .instances
            .table
            .as_ref()
            .unwrap()
            .0;
        w.focus(&table.focus_handle(cx), cx)
    });
    tree(w);
    w.simulate_keystrokes("down down");
    let mut lost = live();
    let generation = lost.begin();
    lost.apply(&generation, Event::Offline);
    let current = roster.snapshot();
    roster.outdated(Outdated::Closed);
    for data in [current, roster.snapshot()] {
        view.update(w, |v, cx| v.receive(update(lost.clone(), data), cx));
        let shown = tree(w);
        assert!(announced(&shown).starts_with("Last known list"), "{shown}");
        assert_eq!(selected(&view, w).as_deref(), Some("default/b"));
        assert!(table_focused(&view, w));
    }
    w.simulate_keystrokes("down");
    assert_eq!(selected(&view, w).as_deref(), Some("default/c"));
    w.update(|_, cx| assert_eq!(view.read(cx).page, Page::Instances));
}
