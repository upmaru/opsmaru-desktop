use super::*;
use crate::tests::{labels, observe, sample_row, tree};
use gpui_kit::{TestAppContext, VisualTestContext};
use observation::{Event, Update};
use std::time::UNIX_EPOCH;

fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_795_428_900)
}

fn asked(id: &str, title: &str) -> Asked {
    Workspace::agent_request(id, Agent::ClaudeCode, now(), title)
}

fn sample() -> Vec<Record> {
    vec![
        asked("one", "Create load-test in shop").refused(Some((4, 2))),
        asked("two", "Open a project for notes").denied(now()),
        asked("three", "Open shop again").failed_after_approval(now()),
        asked("four", "Create test in shop")
            .refused(None)
            .gap_before(),
    ]
}

fn gateway() -> Update {
    Update {
        observation: observe(Event::Offline),
        detail: String::new(),
        restricted: false,
        access: Some(Access {
            source: AccessSource::Saved,
            rows: vec![
                sample_row("get", "GET", "/version"),
                sample_row("post", "POST", "/start"),
            ]
            .into(),
            ..Default::default()
        }),
        instances: None,
        opened: None,
    }
}

fn open(
    cx: &mut TestAppContext,
    rows: Vec<Record>,
    more: Option<Record>,
) -> (Entity<Workspace>, &mut VisualTestContext) {
    cx.update(crate::initialize);
    let (view, w) = cx.add_window_view(|w, cx| {
        let mut view = Workspace::new(observe(Event::Offline), w, cx);
        view.use_clock(now);
        view.bind(w, cx, |_, _| {});
        view.rehearse_history(gateway(), rows, Some("one"), more, w, cx);
        view
    });
    w.simulate_accessibility_activation();
    tree(w);
    (view, w)
}

fn click(w: &mut VisualTestContext, id: &'static str) {
    let point = w
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("missing {id}"))
        .center();
    w.simulate_click(point, Default::default());
    tree(w);
}

#[test]
fn words_keep_the_owner_settings_capacity_and_result_apart() {
    let request = || asked("one", "Create web");
    let rows = [
        (request().blocked(now()), "Denied", "Your settings"),
        (request().denied(now()), "Denied", "You denied"),
        (request().expired(now()), "Expired", "Time ran out"),
        (request().approved(now()), "Approved", "No result yet"),
        (
            request().failed_after_approval(now()),
            "Failed",
            "You approved, but it failed",
        ),
        (
            request().completed_after_approval(now()),
            "Done",
            "It succeeded",
        ),
        (request().refused(None), "Refused", "Nobody was asked"),
    ];
    for (record, state, why) in rows {
        assert_eq!(record.outcome.state().1, state);
        assert!(record.line().contains(why));
    }
}

#[gpui_kit::test]
fn refused_has_no_question_and_only_shows_reported_amounts(cx: &mut TestAppContext) {
    let (_, w) = open(cx, sample(), None);
    let page = tree(w);
    assert!(page.contains("4 GiB of memory") && page.contains("2 GiB for agents"));
    assert!(page.contains("Nobody was asked") && page.contains("What helps"));
    assert!(page.contains("Open shop again") && page.contains("Open a project for notes"));
    assert!(page.contains(ABOUT));
    for label in ["Approve", "Deny", "Memory settings", "Needs you"] {
        assert!(
            !labels(&page, "Button")
                .iter()
                .any(|name| name.contains(label))
        );
    }
    click(w, "action-row-3");
    let page = tree(w);
    assert!(page.contains("There was no room") && page.contains(GAP));
    assert!(!page.contains("2 GiB for agents"));
    assert!(!page.contains("Wanted"));
    assert!(page.contains("Copy record"));
}

#[gpui_kit::test]
fn switch_keeps_each_filter_and_selection(cx: &mut TestAppContext) {
    let mut app = crate::sidebar::tests::App::new(cx, &[]);
    app.act(|view, w, cx| {
        let update = Update {
            observation: crate::sidebar::tests::live(),
            ..gateway()
        };
        view.rehearse_history(update, sample(), Some("one"), None, w, cx);
    });
    app.tree();
    assert_eq!(app.focused(), "Search history");
    app.w.simulate_keystrokes("s h o p down");
    app.tree();
    app.click("show-gateway");
    app.keys("tab");
    assert_eq!(app.focused(), "Filter requests");
    app.w.simulate_keystrokes("g e t");
    app.tree();
    app.keys("down");
    app.click("show-actions");
    app.view.read_with(app.w, |view, cx| {
        let actions = view.history.read(cx).actions.as_ref().unwrap();
        assert_eq!(actions.input.read(cx).value().as_ref(), "shop");
        assert_eq!(actions.selected().unwrap().asked.id, "three");
    });
    app.click("show-gateway");
    app.view.read_with(app.w, |view, cx| {
        let gateway = view.history.read(cx).controls.as_ref().unwrap();
        assert_eq!(gateway.input.read(cx).value().as_ref(), "get");
        assert_eq!(gateway.selected().unwrap().id, "get");
    });
}

#[gpui_kit::test]
fn read_again_keeps_the_same_record(cx: &mut TestAppContext) {
    let more = asked("next", "Join docs").denied(now());
    let (view, w) = open(cx, sample(), Some(more));
    let page = tree(w);
    assert!(page.contains("Read again") && !page.contains("Join docs"));
    click(w, "read-actions");
    let page = tree(w);
    assert!(page.contains("Join docs") && !page.contains("Read again"));
    w.update(|_, cx| {
        let actions = view.read(cx).history.read(cx).actions.as_ref().unwrap();
        assert_eq!(actions.selected, Some(1));
        assert_eq!(actions.selected().unwrap().asked.id, "one");
    });
}

#[gpui_kit::test]
fn large_history_only_draws_visible_rows_and_groups_by_the_day_they_ended(cx: &mut TestAppContext) {
    let rows = (0..50_000)
        .map(|i| {
            let end = now() - Duration::from_secs(i * 2);
            Workspace::agent_request(
                &format!("id-{i}"),
                Agent::Codex,
                end,
                &format!("Open project-{i}"),
            )
            .expired(end)
        })
        .collect();
    let (view, w) = open(cx, rows, None);
    let page = tree(w);
    assert!(page.contains("Open project-0") && !page.contains("Open project-49999"));
    assert!(labels(&page, "ListBoxOption").len() < 100);
    w.update(|w, cx| {
        let actions = view.read(cx).history.read(cx).actions.as_ref().unwrap();
        assert_eq!(actions.shown.len(), 50_000);
        assert!(actions.places.days().len() >= 2);
        w.focus(&actions.list.clone(), cx);
    });
    w.simulate_keystrokes("end");
    assert!(tree(w).contains("Open project-49999"));
    w.simulate_keystrokes("escape home");
    assert!(tree(w).contains("Open project-0"));
}

#[gpui_kit::test]
fn leaving_or_losing_access_forgets_actions_and_their_details(cx: &mut TestAppContext) {
    let (view, w) = open(cx, sample(), None);
    for event in [
        "closed",
        "hidden",
        "installation",
        "replacement reader",
        "unsafe",
        "denied",
    ] {
        w.update(|w, cx| {
            view.update(cx, |view, cx| {
                view.rehearse_history(gateway(), sample(), Some("one"), None, w, cx);
            })
        });
        assert!(tree(w).contains("Create load-test in shop"));
        w.update(|w, cx| {
            view.update(cx, |view, cx| {
                match event {
                    "closed" => view.select(Page::Now, w, cx),
                    "hidden" => view.history.update(cx, |page, cx| page.hidden(w, cx)),
                    "installation" => view.replace(Observation::new(Product::Macus, "Other"), cx),
                    "replacement reader" => view.receive(gateway(), cx),
                    "unsafe" => view.history.update(cx, |page, cx| {
                        let mut data = page.data.clone();
                        data.source = AccessSource::Unsafe;
                        page.update(Some(data), cx);
                    }),
                    _ => view.replace(observe(Event::Denied), cx),
                }
                assert!(view.history.read(cx).actions.is_none(), "{event}");
            })
        });
        let page = tree(w);
        assert!(
            !page.contains("Create load-test in shop") && !page.contains("2 GiB for agents"),
            "{event}"
        );
        assert!(w.debug_bounds("show-actions").is_none());
    }
}

#[gpui_kit::test]
fn headings_follow_the_local_day_without_changing_the_selection(cx: &mut TestAppContext) {
    let (view, w) = open(cx, sample(), None);
    assert!(labels(&tree(w), "Heading").iter().any(|s| s == "Today"));
    view.update(w, |view, cx| {
        view.use_clock(|| now() + Duration::from_secs(86400));
        cx.notify();
    });
    let page = tree(w);
    assert!(labels(&page, "Heading").iter().any(|s| s == "Yesterday"));
    assert!(page.contains("2 GiB for agents"));
}

#[gpui_kit::test]
fn gateway_history_on_its_own_has_no_switch(cx: &mut TestAppContext) {
    let (view, w) = open(cx, sample(), None);
    view.update(w, |view, cx| view.receive(gateway(), cx));
    let page = tree(w);
    assert!(page.contains("Filter requests"));
    assert!(page.contains("/version"));
    assert!(w.debug_bounds("show-gateway").is_none());
    assert!(w.debug_bounds("show-actions").is_none());
    assert!(!page.contains("Search history"));
}
