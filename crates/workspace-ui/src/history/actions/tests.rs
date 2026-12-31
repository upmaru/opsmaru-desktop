use super::*;
use crate::tests::{announced, labels, observe, sample_row, tree};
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
        (request().refused(None), "Refused", "Nobody was asked"),
    ];
    for (record, state, why) in rows {
        assert_eq!(record.outcome.state().1, state);
        assert!(record.line().contains(why));
    }
}

#[test]
fn done_says_only_who_asked_and_who_approved() {
    let done = asked("one", "Open docs").completed_after_approval(now());
    assert_eq!(done.outcome.state().1, "Done");
    assert_eq!(done.line(), "Claude Code asked. You approved.");
}

#[gpui_kit::test]
fn selection_does_not_move_the_reader_on_refresh_or_zone_change(cx: &mut TestAppContext) {
    for selected in [5, 102] {
        // Midnight in UTC is between the first row and the visible one.
        let at =
            SystemTime::try_from("2026-12-31T00:30:00Z".parse::<Timestamp>().unwrap()).unwrap();
        let rows = (0..200)
            .map(|i| {
                let at = at - Duration::from_secs(i * 60);
                Workspace::agent_request(&format!("id-{i}"), Agent::Codex, at, "Open shop")
                    .denied(at)
            })
            .collect();
        let more = Workspace::agent_request("new", Agent::Codex, at, "Open docs").denied(at);
        let (view, w) = open(cx, rows, Some(more));
        let history = view.read_with(w, |v, _| v.history.clone());
        history.update(w, |h, cx| {
            h.zone = || TimeZone::UTC;
            cx.notify();
        });
        tree(w);
        history.update(w, |h, cx| {
            let actions = h.actions.as_mut().unwrap();
            actions.select(selected);
            let offset = actions.places.top(100) + 13.;
            actions.scroll.set_offset(point(px(0.), px(-offset)));
            cx.notify();
        });
        let check = |w: &mut VisualTestContext| {
            tree(w);
            history.read_with(w, |h, _| {
                let actions = h.actions.as_ref().unwrap();
                let offset = -actions.scroll.offset().y.as_f32();
                let first = actions.places.at(offset);
                assert_eq!(actions.shown[first].record.asked.id, "id-100");
                assert_eq!(offset - actions.places.top(first), 13.);
                assert_eq!(
                    actions.selected().unwrap().asked.id,
                    format!("id-{selected}")
                );
            });
        };
        check(w);
        click(w, "read-actions");
        check(w);
        history.update(w, |h, cx| {
            h.zone = || TimeZone::fixed(jiff::tz::offset(7));
            cx.notify();
        });
        check(w);
        w.simulate_keystrokes("s h o p");
        tree(w);
        history.read_with(w, |h, _| {
            let actions = h.actions.as_ref().unwrap();
            assert_eq!(actions.places.days().len(), 1);
            assert_eq!(actions.selected, Some(selected));
            let offset = -actions.scroll.offset().y.as_f32();
            let top = actions.places.top(selected);
            assert!(top >= offset && top < offset + actions.scroll.bounds().size.height.as_f32());
        });
    }
}

#[gpui_kit::test]
fn actions_announce_settled_results_hidden_gaps_and_selection(cx: &mut TestAppContext) {
    let (_, w) = open(cx, sample(), None);
    let pause = Duration::from_millis(250);
    w.simulate_keystrokes("n o t e");
    w.executor().advance_clock(Duration::from_millis(240));
    assert_eq!(announced(&tree(w)), "");
    w.simulate_keystrokes("s");
    w.executor().advance_clock(Duration::from_millis(20));
    assert_eq!(announced(&tree(w)), "");
    w.executor().advance_clock(pause);
    assert_eq!(announced(&tree(w)), format!("1 action · {HIDDEN_GAP}"));
    w.simulate_keystrokes("down");
    assert_eq!(announced(&tree(w)), "Selected action 1 of 1");
    w.simulate_keystrokes("x");
    w.executor().advance_clock(pause);
    assert_eq!(
        announced(&tree(w)),
        format!("0 actions · No matching actions · {HIDDEN_GAP}")
    );
    w.simulate_keystrokes("escape");
    w.executor().advance_clock(pause);
    assert_eq!(announced(&tree(w)), "4 actions");
    w.simulate_keystrokes("s h o p");
    tree(w);
    w.simulate_keystrokes("down");
    w.executor().advance_clock(pause);
    assert_eq!(announced(&tree(w)), "Selected action 1 of 3");
}

fn step_labels(cx: &mut TestAppContext, zone: fn() -> TimeZone) -> Vec<String> {
    let start = SystemTime::try_from("2026-12-30T23:50:00Z".parse::<Timestamp>().unwrap()).unwrap();
    let end = start + Duration::from_secs(22 * 60);
    let record = Workspace::agent_request("one", Agent::Codex, start, "Open shop").denied(end);
    let (view, w) = open(cx, vec![record], None);
    let history = view.read_with(w, |v, _| v.history.clone());
    history.update(w, |h, cx| {
        h.zone = zone;
        cx.notify();
    });
    labels(&tree(w), "Label")
}

#[gpui_kit::test]
fn each_step_names_the_event_and_time_on_one_local_day(cx: &mut TestAppContext) {
    let steps = step_labels(cx, || TimeZone::fixed(jiff::tz::offset(7)));
    assert!(steps.contains(&"Codex asked · 6:50:00".into()), "{steps:?}");
    assert!(
        steps.contains(&"You denied it · 7:12:00".into()),
        "{steps:?}"
    );
}

#[gpui_kit::test]
fn each_step_has_a_date_across_local_midnight(cx: &mut TestAppContext) {
    let steps = step_labels(cx, || TimeZone::UTC);
    assert!(
        steps.contains(&"Codex asked · 30 December 2026, 23:50:00".into()),
        "{steps:?}"
    );
    assert!(
        steps.contains(&"You denied it · 31 December 2026, 0:12:00".into()),
        "{steps:?}"
    );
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
    app.w.simulate_keystrokes("s h o p");
    app.tree();
    app.keys("down");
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
fn read_again_keeps_the_visible_record_and_its_position(cx: &mut TestAppContext) {
    let day = Duration::from_secs(86_400);
    let rows = || {
        let mut rows = sample();
        rows.extend((0..80).map(|i| {
            let at = if i < 20 { now() } else { now() - day };
            Workspace::agent_request(&format!("id-{i}"), Agent::Codex, at, "Open shop").denied(at)
        }));
        rows
    };
    // A partly visible row, a day heading and a search that excludes the
    // new entry. No selection is available to restore the scroll position.
    for (at, within, filter) in [
        (now(), 13., false),
        (now() + day, -7., false),
        (now(), 4., true),
    ] {
        let newer = Workspace::agent_request("new", Agent::Codex, at, "Open docs").denied(at);
        let (view, w) = open(cx, rows(), Some(newer));
        w.simulate_keystrokes("escape");
        tree(w);
        if filter {
            w.simulate_keystrokes("s h o p");
            tree(w);
        }
        w.update(|_, cx| {
            let actions = view.read(cx).history.read(cx).actions.as_ref().unwrap();
            assert_eq!(actions.query, if filter { "shop" } else { "" });
            let row = actions.position("id-20").unwrap();
            let top = actions.places.top(row) + within;
            actions.scroll.set_offset(point(px(0.), px(-top)));
        });
        let position = |w: &mut VisualTestContext| {
            w.update(|_, cx| {
                let actions = view.read(cx).history.read(cx).actions.as_ref().unwrap();
                assert!(actions.selected.is_none());
                let offset = -actions.scroll.offset().y.as_f32();
                let first = actions.places.at(offset);
                (
                    actions.shown[first].record.asked.id.clone(),
                    offset - actions.places.top(first),
                )
            })
        };
        tree(w);
        let before = position(w);
        assert_eq!(before, ("id-20".into(), within));
        click(w, "read-actions");
        tree(w);
        assert_eq!(position(w), before);
        w.update(|_, cx| {
            let actions = view.read(cx).history.read(cx).actions.as_ref().unwrap();
            assert_eq!(actions.position("new"), (!filter).then_some(0));
        });
        // A new query, unlike a refresh, starts at its first match.
        w.simulate_keystrokes(if filter { "x" } else { "s h o p" });
        tree(w);
        w.update(|_, cx| {
            let actions = view.read(cx).history.read(cx).actions.as_ref().unwrap();
            assert_eq!(actions.scroll.offset().y, px(0.));
        });
    }
}

#[gpui_kit::test]
fn large_history_only_draws_visible_rows_and_groups_by_the_day_they_ended(cx: &mut TestAppContext) {
    let rows = (0..LIMIT)
        .map(|i| {
            let end = now() - Duration::from_secs(i as u64 * 2);
            Workspace::agent_request(
                &format!("id-{i}"),
                Agent::Codex,
                end,
                &format!("Open project-{i}"),
            )
            .expired(end)
        })
        .collect();
    let newest = asked("next", "Join docs").denied(now());
    let (view, w) = open(cx, rows, Some(newest));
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
    click(w, "read-actions");
    let page = tree(w);
    assert!(!page.contains("Open project-49999"));
    assert!(
        page.contains("Open project-49998"),
        "stay near the evicted record"
    );
    w.update(|_, cx| {
        let actions = view.read(cx).history.read(cx).actions.as_ref().unwrap();
        assert_eq!(actions.rows.len(), LIMIT);
        assert_eq!(actions.shown.len(), LIMIT);
        assert!(actions.selected().is_none());
        assert_eq!(actions.position("next"), Some(0));
        assert_eq!(actions.position("id-49999"), None);
    });
    w.simulate_keystrokes("p r o j e c t - 4 9 9 9 8");
    assert!(tree(w).contains("Open project-49998"));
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
                let pending = view.history.update(cx, |history, cx| {
                    let actions = history.actions.as_mut().unwrap();
                    actions.filter(cx);
                    actions.pending.clone().unwrap()
                });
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
                assert!(pending.load(Ordering::Relaxed), "{event}");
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

#[gpui_kit::test]
fn filtering_keeps_the_gap_visible_even_without_a_match(cx: &mut TestAppContext) {
    let (_, w) = open(cx, sample(), None);
    w.simulate_keystrokes("n o t e s");
    let page = tree(w);
    assert!(page.contains(HIDDEN_GAP) && !page.contains("Create test in shop"));
    w.simulate_keystrokes("x");
    let page = tree(w);
    assert!(page.contains(HIDDEN_GAP) && page.contains("No matching actions"));
    w.simulate_keystrokes("escape");
    let page = tree(w);
    assert!(!page.contains(HIDDEN_GAP) && page.contains(GAP));
}

#[gpui_kit::test]
fn a_late_filter_never_replaces_a_newer_one_or_loses_the_selection(cx: &mut TestAppContext) {
    let (view, w) = open(cx, sample(), None);
    w.update(|w, cx| {
        view.read(cx).history.clone().update(cx, |history, cx| {
            let actions = history.actions.as_mut().unwrap();
            actions.select(2);
            let search =
                |actions: &mut Actions, query: &str, w: &mut Window, cx: &mut Context<History>| {
                    actions
                        .input
                        .update(cx, |input, cx| input.set_value(query.to_owned(), w, cx));
                    actions.filter(cx);
                    actions.pending.clone().unwrap()
                };
            let older = search(actions, "notes", w, cx);
            let old_result =
                matching(&actions.rows, "notes", &actions.zone, Some("three"), &older).unwrap();
            let newer = search(actions, "SHOP", w, cx);
            assert!(older.load(Ordering::Relaxed));
            assert!(matching(&actions.rows, "notes", &actions.zone, None, &older).is_none());
            assert!(!actions.publish(&older, Some("three".into()), old_result));
            assert!(!newer.load(Ordering::Relaxed));
        });
    });
    let page = tree(w);
    assert!(page.contains("Open shop again") && !page.contains("Open a project for notes"));
    w.update(|_, cx| {
        let actions = view.read(cx).history.read(cx).actions.as_ref().unwrap();
        assert_eq!(actions.selected().unwrap().asked.id, "three");
        assert_eq!(actions.selected, Some(1));
        assert!(actions.pending.is_none());
    });
}
