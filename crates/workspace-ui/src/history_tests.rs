use super::*;
use crate::tests::{observe, sample_row, tree};
use gpui_kit::component::Theme;
use gpui_kit::{TestAppContext, VisualTestContext};
use observation::{Event, Update};

fn open(cx: &mut TestAppContext) -> (Entity<Workspace>, &mut VisualTestContext) {
    cx.update(crate::initialize);
    let (view, w) = cx.add_window_view(|w, cx| {
        let mut view = Workspace::new(observe(Event::Offline), w, cx);
        view.bind(w, cx, |_, _| {});
        view.select(Page::History, w, cx);
        view
    });
    w.simulate_accessibility_activation();
    (view, w)
}

fn saved(rows: Requests, context: &observation::AccessContext) -> Update {
    Update {
        observation: observe(Event::Offline),
        detail: String::new(),
        restricted: false,
        access: Some(Access {
            source: AccessSource::Saved,
            context: context.clone(),
            rows,
        }),
        instances: None,
        opened: None,
    }
}

/// The filter, the list and the details. None without access.
fn controls<T>(
    view: &Entity<Workspace>,
    w: &mut VisualTestContext,
    read: impl FnOnce(&Controls, &App) -> T,
) -> T {
    w.update(|_, cx| {
        read(
            view.read(cx).history.read(cx).controls.as_ref().unwrap(),
            cx,
        )
    })
}

fn chosen(c: &Controls) -> Option<String> {
    c.selected().map(|row| row.id.clone())
}

fn selected(view: &Entity<Workspace>, w: &mut VisualTestContext) -> Option<String> {
    controls(view, w, |c, _| chosen(c))
}

/// The rows that the last frame drew.
fn drawn(view: &Entity<Workspace>, w: &mut VisualTestContext) -> Vec<usize> {
    controls(view, w, |c, _| c.drawn.borrow().clone())
}

fn found(rows: Requests) -> Found {
    Found::new(rows, "prior".into(), TimeZone::UTC)
}

fn many() -> Requests {
    (0..50_000)
        .map(|i| sample_row(&i.to_string(), "GET", &format!("/instances/{i}")))
        .collect()
}

#[gpui_kit::test]
fn virtual_list_reconciles_selection_by_id_and_clears_evictions(cx: &mut TestAppContext) {
    let (view, w) = open(cx);
    let rows = many();
    let context = Default::default();
    view.update(w, |v, cx| v.receive(saved(rows.clone(), &context), cx));
    let labels = tree(w);
    assert!(labels.contains("50000 requests") && labels.contains("/instances/49999"));
    assert!(!labels.contains("/instances/0"));
    assert!((1..100).contains(&drawn(&view, w).len()));
    w.simulate_keystrokes("down down down up");
    assert_eq!(selected(&view, w).as_deref(), Some("49998"));
    let list = controls(&view, w, |c, _| c.list.clone());
    focus(w, &list);
    w.simulate_keystrokes("end up");
    assert_eq!(selected(&view, w).as_deref(), Some("1"));
    for offset in 1..=2 {
        let mut batch = rows[offset..].to_vec();
        batch.push(sample_row("new", "GET", "/new"));
        view.update(w, |v, cx| v.receive(saved(batch.into(), &context), cx));
        tree(w);
        let kept = (offset == 1).then_some("1");
        assert_eq!(selected(&view, w).as_deref(), kept);
        let row = controls(&view, w, |c, _| c.selected);
        assert_eq!(row, (offset == 1).then_some(49_999));
        // The details go with the request.
        assert_eq!(w.debug_bounds("details-panel").is_some(), offset == 1);
    }
    let input = controls(&view, w, |c, cx| c.input.focus_handle(cx));
    focus(w, &input);
    w.simulate_keystrokes("down z");
    assert!(tree(w).contains("No matching requests"));
    assert_eq!(selected(&view, w), None);
    w.simulate_keystrokes("escape");
    view.update(w, |v, cx| v.receive(saved(Arc::default(), &context), cx));
    let empty = tree(w);
    assert!(empty.contains("No requests recorded") && !empty.contains("No matching requests"));
    w.simulate_keystrokes("escape");
    w.update(|_, cx| assert_eq!(view.read(cx).page, Page::Now));
}

// Start a real replacement search, then simulate a result already in flight
// before cancellation. The ticket must fail even after returning to A.
fn pending(view: &mut Workspace, cx: &mut Context<Workspace>) -> Arc<AtomicBool> {
    let c = view.history.read(cx).controls.as_ref().unwrap();
    assert_eq!(c.input.read(cx).value().as_ref(), "prior");
    assert_eq!(chosen(c).as_deref(), Some("id"));
    view.history.update(cx, |history, cx| {
        history.search(cx);
        history.pending.clone().unwrap()
    })
}

fn prior() -> Requests {
    vec![sample_row("id", "GET", "/prior-record")].into()
}

fn prime(view: &Entity<Workspace>, w: &mut VisualTestContext) -> observation::AccessContext {
    let context = Default::default();
    view.update(w, |v, cx| v.receive(saved(prior(), &context), cx));
    assert!(tree(w).contains("/prior-record"));
    w.simulate_keystrokes("p r i o r down");
    assert!(tree(w).contains("Selected 1"));
    context
}

#[gpui_kit::test]
fn unauthorized_sources_discard_rows_controls_and_delayed_results(cx: &mut TestAppContext) {
    let (view, w) = open(cx);
    for (source, diagnostic) in [
        (AccessSource::Checking, "Checking access"),
        (AccessSource::Unsafe, "Cannot verify local history"),
        (AccessSource::Denied, "Access denied"),
    ] {
        let context = prime(&view, w);
        view.update(w, |v, cx| {
            let ticket = pending(v, cx);
            let mut update = saved(prior(), &context);
            update.access.as_mut().unwrap().source = source;
            v.receive(update, cx);
            assert!(ticket.load(Ordering::Relaxed));
            assert!(filter(&prior(), "prior", &ticket).is_none());
            v.history
                .update(cx, |h, cx| h.finish(&ticket, found(prior()), cx));
            assert!(
                v.history.read(cx).controls.is_none() && v.history.read(cx).data.rows.is_empty()
            );
        });
        let labels = tree(w);
        assert!(labels.contains(diagnostic));
        for forbidden in ["prior", "Selected 1", "Filter requests", "0 requests"] {
            assert!(!labels.contains(forbidden), "{forbidden}");
        }
        w.update(|w, cx| assert!(view.read(cx).focus(Page::History).is_focused(w)));
    }
}

#[gpui_kit::test]
fn installation_round_trip_and_same_path_replacement_cannot_restore_prior_search(
    cx: &mut TestAppContext,
) {
    let (view, w) = open(cx);
    for visit_b in [true, false] {
        let context = prime(&view, w);
        let ticket = view.update(w, pending);
        if visit_b {
            let mut b = saved(
                vec![sample_row("id", "GET", "/other-record")].into(),
                &context,
            );
            b.observation = Observation::new(Product::Macus, "B");
            view.update(w, |v, cx| v.receive(b, cx));
            let labels = tree(w);
            assert!(labels.contains("/other-record") && !labels.contains("prior"));
            w.simulate_keystrokes("o t h e r down");
            tree(w);
        }
        view.update(w, |v, cx| {
            let reader = if visit_b { context } else { Default::default() };
            v.receive(
                saved(
                    vec![sample_row("id", "GET", "/fresh-record")].into(),
                    &reader,
                ),
                cx,
            );
            assert!(ticket.load(Ordering::Relaxed));
            v.history
                .update(cx, |h, cx| h.finish(&ticket, found(prior()), cx));
        });
        let labels = tree(w);
        assert!(labels.contains("/fresh-record"));
        assert!(
            !labels.contains("prior")
                && !labels.contains("other")
                && !labels.contains("Selected 1")
        );
        w.update(|_, cx| {
            let c = view.read(cx).history.read(cx).controls.as_ref().unwrap();
            assert!(c.input.read(cx).value().is_empty());
            assert_eq!(chosen(c), None);
        });
    }
}

#[gpui_kit::test]
fn source_handoff_preserves_filtered_selection_and_announces_loss(cx: &mut TestAppContext) {
    let (view, w) = open(cx);
    let context = prime(&view, w);
    let mut request = prior()[0].fields().clone();
    request.dropped_before = Some(3);
    request.sequence_gap = Some(7);
    request.admitted_as = Some("local owner".into());
    for (source, expected) in [
        (AccessSource::CatchingUp, "Catching up with local history"),
        (AccessSource::Live, "Live history"),
    ] {
        let mut update = saved(
            vec![
                request.clone().into_shared(),
                sample_row("other", "GET", "/new"),
            ]
            .into(),
            &context,
        );
        update.access.as_mut().unwrap().source = source;
        view.update(w, |v, cx| v.receive(update, cx));
        let labels = tree(w);
        for marker in [
            expected,
            "Selected 1",
            "local owner",
            "3 dropped before",
            "Sequence gap: 7",
        ] {
            assert!(labels.contains(marker), "{marker}");
        }
        assert!(!labels.contains("/new"));
    }
}

#[gpui_kit::test]
fn appearance_keeps_inflight_search_input_selection_and_visible_range(cx: &mut TestAppContext) {
    use gpui_kit::component::ThemeMode;
    let (view, w) = open(cx);
    let rows = many();
    let context = Default::default();
    view.update(w, |v, cx| v.receive(saved(rows.clone(), &context), cx));
    tree(w);
    w.simulate_keystrokes("g e t");
    assert!(tree(w).contains("50000 requests"));
    let history = view.read_with(w, |v, _| v.history.clone());
    history.update(w, |h, _| h.controls.as_mut().unwrap().select(25_000));
    tree(w);
    let visible = drawn(&view, w);
    assert!(visible[0] > 0 && visible.contains(&25_000), "{visible:?}");
    for mode in [ThemeMode::Dark, ThemeMode::Light] {
        let old = history.update(w, |h, cx| {
            h.search(cx);
            let old = h.pending.clone().unwrap();
            h.search(cx);
            let current = h.pending.clone().unwrap();
            theme::apply(cx, mode, None);
            assert_eq!(Theme::global(cx).mode, mode);
            assert!(!current.load(Ordering::Relaxed));
            h.finish(&old, found(Arc::default()), cx);
            assert!(Arc::ptr_eq(h.pending.as_ref().unwrap(), &current));
            old
        });
        assert!(old.load(Ordering::Relaxed));
        let labels = tree(w);
        assert!(labels.contains("50000 requests") && labels.contains("Selected 25001"));
        w.update(|w, cx| {
            let h = view.read(cx).history.read(cx);
            assert!(h.pending.is_none());
            let c = h.controls.as_ref().unwrap();
            assert!(c.input.focus_handle(cx).is_focused(w));
            assert_eq!(c.input.read(cx).value().as_ref(), "get");
            assert_eq!(chosen(c).as_deref(), Some("24999"));
            assert_eq!(*c.drawn.borrow(), visible);
        });
    }
    w.simulate_keystrokes("escape escape 4 9 9 9 9");
    let last = tree(w);
    assert!(last.contains("1 request") && last.contains("/instances/49999"));
    assert!(!last.contains("Selected 25001"));
}

#[gpui_kit::test]
fn clicking_a_request_uses_the_same_selection_and_escape_behavior(cx: &mut TestAppContext) {
    let (view, w) = open(cx);
    view.update(w, |v, cx| {
        v.receive(saved(prior(), &Default::default()), cx)
    });
    tree(w);
    w.simulate_keystrokes("p r i o r");
    tree(w);
    let cell = w.debug_bounds("history-time-0").unwrap().center();
    w.simulate_click(cell, Default::default());
    assert!(tree(w).contains("Selected 1"));
    // Step by step: the details, the filter, the page.
    w.simulate_keystrokes("escape");
    let labels = tree(w);
    assert!(!labels.contains("Selected 1") && w.debug_bounds("details-panel").is_none());
    controls(&view, w, |c, cx| {
        assert_eq!(c.input.read(cx).value().as_ref(), "prior");
    });
    assert!(w.update(|w, cx| {
        let c = view.read(cx).history.read(cx).controls.as_ref().unwrap();
        c.list.is_focused(w)
    }));
    w.simulate_keystrokes("escape");
    assert!(tree(w).contains("Saved history"));
    controls(&view, w, |c, cx| {
        assert!(c.input.read(cx).value().is_empty());
    });
    assert!(filter_focused(&view, w));
    w.update(|_, cx| assert_eq!(view.read(cx).page, Page::History));
    w.simulate_keystrokes("escape");
    w.update(|_, cx| assert_eq!(view.read(cx).page, Page::Now));
}

fn feedback(tree: &str) -> String {
    let dump: serde_json::Value = serde_json::from_str(tree).unwrap();
    let mut live = dump["nodes"]
        .as_object()
        .unwrap()
        .values()
        .filter(|node| node["aria"]["role"] == "Status");
    let node = live.next().expect("history live region");
    assert!(live.next().is_none());
    assert_eq!(node["aria"]["label"], node["aria"]["value"]);
    node["aria"]["value"].as_str().unwrap_or_default().into()
}

/// Orca ignores a region that was removed and then added again under the same
/// ID, so every announcement must come from one lasting node.
#[gpui_kit::test]
fn one_live_region_outlasts_history_access_and_page_changes(cx: &mut TestAppContext) {
    fn heard(w: &mut VisualTestContext, first: &mut Option<String>) -> String {
        let tree = tree(w);
        let dump: serde_json::Value = serde_json::from_str(&tree).unwrap();
        let nodes = dump["nodes"].as_object().unwrap();
        let node = nodes.values().find(|n| n["aria"]["role"] == "Status");
        let id = node.unwrap()["accesskit_id"].to_string();
        assert_eq!(first.get_or_insert_with(|| id.clone()), &id);
        feedback(&tree)
    }
    let (view, w) = open(cx);
    let mut node = None;
    assert_eq!(heard(w, &mut node), "Checking access");
    for (source, expected) in [
        (AccessSource::Saved, "Saved history"),
        (AccessSource::Unsafe, "Cannot verify local history"),
        (AccessSource::Saved, "Saved history"),
        (AccessSource::Denied, "Access denied"),
        (AccessSource::Live, "Live history"),
    ] {
        let mut update = saved(prior(), &Default::default());
        update.access.as_mut().unwrap().source = source;
        view.update(w, |v, cx| v.receive(update, cx));
        assert_eq!(heard(w, &mut node), expected);
    }
    for (event, expected) in [
        (Event::Denied, "Access denied"),
        (Event::Incompatible, "Incompatible version"),
    ] {
        view.update(w, |v, cx| v.replace(observe(event), cx));
        assert_eq!(heard(w, &mut node), expected);
    }
    view.update(w, |v, cx| {
        v.receive(saved(prior(), &Default::default()), cx)
    });
    assert_eq!(heard(w, &mut node), "Saved history");
    // An older service keeps its saved history readable.
    let mut older = saved(prior(), &Default::default());
    older.observation = observe(Event::Outdated);
    view.update(w, |v, cx| v.receive(older, cx));
    assert!(tree(w).contains("/prior-record"));
    view.update(w, |v, cx| {
        v.receive(saved(prior(), &Default::default()), cx)
    });
    for page in [Page::Now, Page::History, Page::Now] {
        view.update_in(w, |v, w, cx| v.select(page, w, cx));
        let expected = match page {
            Page::History => "Checking access",
            _ => "Macus isn’t answering.",
        };
        let heard = heard(w, &mut node);
        assert!(heard.starts_with(expected), "{heard}");
    }
}

#[gpui_kit::test]
fn filter_announcement_survives_source_changes(cx: &mut TestAppContext) {
    let (view, w) = open(cx);
    let context = Default::default();
    let update = |source, rows| {
        let mut data = saved(rows, &context);
        data.access.as_mut().unwrap().source = source;
        data
    };
    let rows = prior();
    view.update(w, |v, cx| {
        v.receive(update(AccessSource::CatchingUp, rows.clone()), cx)
    });
    assert_eq!(feedback(&tree(w)), "Catching up with local history");
    w.simulate_keystrokes("p r i o r");
    assert_eq!(feedback(&tree(w)), "");
    w.executor()
        .advance_clock(std::time::Duration::from_millis(240));
    view.update(w, |v, cx| v.receive(update(AccessSource::Live, rows), cx));
    // Let the original deadline pass. Orca needs a pause after the source change.
    w.executor()
        .advance_clock(std::time::Duration::from_millis(20));
    assert_eq!(feedback(&tree(w)), "Live history");
    let pause = std::time::Duration::from_millis(300);
    w.executor().advance_clock(pause);
    assert_eq!(feedback(&tree(w)), "1 request");

    // A replacement search during the pause must speak the latest result.
    w.simulate_keystrokes("z");
    assert!(tree(w).contains("No matching requests"));
    let fresh = vec![
        sample_row("a", "GET", "/priorz/1"),
        sample_row("b", "GET", "/priorz/2"),
    ]
    .into();
    view.update(w, |v, cx| v.receive(update(AccessSource::Saved, fresh), cx));
    assert_eq!(feedback(&tree(w)), "Saved history");
    w.executor().advance_clock(pause);
    assert_eq!(feedback(&tree(w)), "2 requests");

    // Restoring access must not resurrect a revoked announcement.
    w.simulate_keystrokes("backspace");
    view.update(w, |v, cx| {
        v.receive(update(AccessSource::Denied, prior()), cx)
    });
    assert_eq!(feedback(&tree(w)), "Access denied");
    view.update(w, |v, cx| {
        v.receive(update(AccessSource::Live, prior()), cx)
    });
    w.executor().advance_clock(pause);
    assert_eq!(feedback(&tree(w)), "Live history");

    w.simulate_keystrokes("p down");
    w.executor().advance_clock(pause);
    assert_eq!(feedback(&tree(w)), "Selected request 1 of 1");
}

#[gpui_kit::test]
fn history_live_feedback_tracks_user_actions_without_speaking_log_traffic(cx: &mut TestAppContext) {
    let (view, w) = open(cx);
    let context = Default::default();
    view.update(w, |v, cx| v.receive(saved(prior(), &context), cx));
    assert_eq!(feedback(&tree(w)), "Saved history");
    w.simulate_keystrokes("p r i o r");
    let pause = std::time::Duration::from_millis(300);
    assert_eq!(feedback(&tree(w)), "");
    w.executor().advance_clock(pause);
    assert_eq!(feedback(&tree(w)), "1 request");
    w.simulate_keystrokes("down");
    assert_eq!(feedback(&tree(w)), "Selected request 1 of 1");
    w.update(|_, cx| theme::apply(cx, gpui_kit::component::ThemeMode::Dark, None));
    assert_eq!(feedback(&tree(w)), "Selected request 1 of 1");
    let rows = vec![prior()[0].clone(), sample_row("next", "GET", "/prior-two")].into();
    view.update(w, |v, cx| v.receive(saved(rows, &context), cx));
    let updated = tree(w);
    assert!(updated.contains("2 requests"));
    assert_eq!(feedback(&updated), "");
    w.simulate_keystrokes("z");
    w.executor().advance_clock(pause);
    assert!(feedback(&tree(w)).contains("No matching requests"));
    w.simulate_keystrokes("backspace");
    view.update(w, |v, cx| {
        let mut revoked = saved(prior(), &context);
        revoked.access.as_mut().unwrap().source = AccessSource::Denied;
        v.receive(revoked, cx);
    });
    w.executor().advance_clock(pause);
    assert_eq!(feedback(&tree(w)), "Access denied");
    for (event, label) in [
        (Event::Incompatible, "Incompatible version"),
        (Event::Denied, "Access denied"),
    ] {
        view.update(w, |v, cx| {
            let mut update = saved(prior(), &context);
            update.observation = observe(event);
            v.receive(update, cx);
        });
        let state = tree(w);
        assert_eq!(feedback(&state), label);
        assert!(!state.contains("prior"));
    }
}

/// Gateway times, with dropped records, a sequence gap or both on alternate rows.
fn gateway_rows() -> Requests {
    (0..50_000)
        .map(|i| {
            let mut row = sample_row(&i.to_string(), "GET", &format!("/instances/{i}"))
                .fields()
                .clone();
            row.time = Some(format!(
                "2026-11-23T{:02}:{:02}:{:02}.{:03}Z",
                10 + i / 3_600_000,
                i / 60_000 % 60,
                i / 1000 % 60,
                i % 1000
            ));
            row.dropped_before = (i % 4 == 1 || i % 4 == 3).then_some(3);
            row.sequence_gap = (i % 4 >= 2).then_some(7);
            row.into_shared()
        })
        .collect()
}

#[gpui_kit::test]
fn loss_markers_keep_search_text_order_selection_and_bounded_rendering(cx: &mut TestAppContext) {
    use gpui_kit::{px, size};
    let rows = gateway_rows();
    // The marker's label stays out of the search text.
    assert_eq!(
        rows[3].fields().search_text(),
        "2026-11-23T10:00:00.003Z   —   GET   /instances/3   — · 3 dropped before · Sequence gap: 7"
    );
    for (width, height) in [(960., 640.), (800., 540.)] {
        let (view, w) = open(cx);
        w.simulate_resize(size(px(width), px(height)));
        view.update(w, |v, cx| {
            v.receive(saved(rows.clone(), &Default::default()), cx)
        });
        let labels = tree(w);
        let visible = drawn(&view, w);
        assert!((4..100).contains(&visible.len()), "{visible:?}");
        // One labelled marker per visible request that follows lost records.
        let lost = visible.iter().filter(|i| (49_999 - *i) % 4 != 0).count();
        assert_eq!(labels.matches(LOSS_LABEL).count(), lost);
        assert!(labels.contains("2026-11-23T10:00:49.999Z"));
        assert!(!labels.contains("/instances/0"));

        w.simulate_keystrokes("d r o p p e d");
        let filtered = tree(w);
        assert!(filtered.contains("25000 requests"), "{width}");
        let ids = controls(&view, w, |c, _| {
            let first = c.rows.iter().take(4);
            first.map(|r| r.fields().id.clone()).collect::<Vec<_>>()
        });
        assert_eq!(ids, ["49999", "49997", "49995", "49993"]);
        w.simulate_keystrokes("down down down");
        let labels = tree(w);
        for part in [
            "Selected 3 of 25000",
            "Lost: 3 dropped before this was recorded · Sequence gap: 7",
            "Recorded: 2026-11-23T10:00:49.995Z",
        ] {
            assert!(labels.contains(part), "{part}");
        }
        assert_eq!(selected(&view, w).as_deref(), Some("49995"));
        // A marker label is not searchable.
        w.simulate_keystrokes("escape escape r e c o r d s");
        assert!(tree(w).contains("No matching requests"));
        assert_eq!(selected(&view, w), None);
        w.simulate_keystrokes("escape");
        tree(w);
        assert!((4..100).contains(&drawn(&view, w).len()));
    }
}

type TestWindow<'a> = &'a mut VisualTestContext;

/// The workspace below the appearance selector, with saved history open and
/// focus on its filter.
fn open_below_selector(
    cx: &mut TestAppContext,
) -> (
    Entity<Desktop<Workspace>>,
    Entity<Workspace>,
    TestWindow<'_>,
) {
    cx.update(crate::initialize);
    let mut workspace = None;
    let (desktop, w) = cx.add_window_view(|w, cx| {
        let view = cx.new(|cx| {
            let mut view = Workspace::new(observe(Event::Offline), w, cx);
            view.bind(w, cx, |_, _| {});
            view.select(Page::History, w, cx);
            view
        });
        workspace = Some(view.clone());
        Desktop::new(view, WindowLayout::Sidebar, w, cx)
    });
    w.simulate_accessibility_activation();
    let view = workspace.unwrap();
    allow(&view, w);
    assert!(filter_focused(&view, w));
    (desktop, view, w)
}

fn allow(view: &Entity<Workspace>, w: TestWindow) {
    view.update(w, |v, cx| {
        v.receive(saved(prior(), &Default::default()), cx)
    });
    assert!(tree(w).contains("/prior-record"));
}

/// Every update that takes history away while its page stays open.
fn blocked() -> Vec<Update> {
    let mut updates = Vec::new();
    for source in [
        AccessSource::Checking,
        AccessSource::Unsafe,
        AccessSource::Denied,
    ] {
        let mut update = saved(prior(), &Default::default());
        update.access.as_mut().unwrap().source = source;
        updates.push(update);
    }
    for event in [Event::Missing, Event::Denied, Event::Incompatible] {
        let mut update = saved(prior(), &Default::default());
        update.observation = observe(event);
        update.access = None;
        updates.push(update);
    }
    updates
}

fn block(view: &Entity<Workspace>, w: TestWindow, update: Update) {
    view.update(w, |v, cx| v.receive(update, cx));
    let labels = tree(w);
    assert!(!labels.contains("Filter requests") && !labels.contains("/prior-record"));
}

fn focus(w: TestWindow, handle: &FocusHandle) {
    w.update(|w, cx| w.focus(handle, cx));
    tree(w);
    assert!(w.update(|w, _| handle.is_focused(w)));
}

fn page(view: &Entity<Workspace>, w: TestWindow, page: Page) -> FocusHandle {
    w.update(|_, cx| view.read(cx).focus(page).clone())
}

fn filter_focused(view: &Entity<Workspace>, w: TestWindow) -> bool {
    w.update(|w, cx| {
        let c = view.read(cx).history.read(cx).controls.as_ref();
        c.is_some_and(|c| c.input.focus_handle(cx).is_focused(w))
    })
}

#[gpui_kit::test]
fn access_changes_leave_focus_on_the_appearance_selector(cx: &mut TestAppContext) {
    let (desktop, view, w) = open_below_selector(cx);
    let options = w.update(|_, cx| desktop.read(cx).focus.clone());
    for (i, update) in blocked().into_iter().enumerate() {
        let option = &options[i % options.len()];
        focus(w, option);
        block(&view, w, update);
        assert!(w.update(|w, _| option.is_focused(w)), "blocked, {i}");
        allow(&view, w);
        assert!(w.update(|w, _| option.is_focused(w)), "allowed, {i}");
    }
    let option = &options[1];
    focus(w, option);
    // Another reader replaces the filter and the list in one update.
    view.update(w, |v, cx| {
        let mut update = saved(prior(), &Default::default());
        update.observation = Observation::new(Product::Macus, "Other");
        v.receive(update, cx);
    });
    tree(w);
    assert!(w.update(|w, _| option.is_focused(w)), "replaced");
    // A hidden window drops its history and reads it again when it returns.
    w.simulate_visibility_change(gpui_kit::WindowVisibility::Hidden);
    w.simulate_visibility_change(gpui_kit::WindowVisibility::Visible);
    tree(w);
    allow(&view, w);
    assert!(w.update(|w, _| option.is_focused(w)), "shown again");
    // The page itself goes away.
    view.update(w, |v, cx| {
        v.replace(Observation::new(Product::Omacus, "Other"), cx)
    });
    assert!(tree(w).contains("History is unavailable"));
    w.update(|w, cx| {
        assert_eq!(view.read(cx).page, Page::Now);
        assert!(option.is_focused(w), "removed");
    });
}

#[gpui_kit::test]
fn history_that_arrives_after_the_owner_moved_on_leaves_focus(cx: &mut TestAppContext) {
    let (desktop, view, w) = open_below_selector(cx);
    let option = w.update(|_, cx| desktop.read(cx).focus[0].clone());
    block(&view, w, blocked().remove(0));
    view.update_in(w, |v, w, cx| v.select(Page::History, w, cx));
    tree(w);
    focus(w, &option);
    allow(&view, w);
    assert!(w.update(|w, _| option.is_focused(w)));
}

#[gpui_kit::test]
fn focus_inside_removed_history_moves_to_its_page_and_back(cx: &mut TestAppContext) {
    let (_, view, w) = open_below_selector(cx);
    let history = page(&view, w, Page::History);
    let menu = w.update(|_, cx| cx.focus_handle());
    for part in ["filter", "list", "details", "filter menu"] {
        for (i, update) in blocked().into_iter().enumerate() {
            if part == "details" {
                w.simulate_keystrokes("down");
                tree(w);
            }
            let handle = w.update(|_, cx| {
                let c = view.read(cx).history.read(cx).controls.as_ref().unwrap();
                let input = c.input.clone();
                match part {
                    "filter" => input.focus_handle(cx),
                    "list" => c.list.clone(),
                    "details" => c.copy.clone(),
                    // Kit links a menu that it draws itself to the filter.
                    _ => {
                        input.update(cx, |input, cx| {
                            input.set_selection_focus(Some(menu.clone()), cx)
                        });
                        menu.clone()
                    }
                }
            });
            focus(w, &handle);
            block(&view, w, update);
            assert!(w.update(|w, _| history.is_focused(w)), "{part}, {i}");
            allow(&view, w);
            assert!(filter_focused(&view, w), "{part}, {i}");
        }
    }
    // Other rows replace the filter and the list in one update.
    view.update(w, |v, cx| {
        let mut update = saved(prior(), &Default::default());
        update.observation = Observation::new(Product::Macus, "Other");
        v.receive(update, cx);
    });
    tree(w);
    assert!(filter_focused(&view, w));
    w.simulate_visibility_change(gpui_kit::WindowVisibility::Hidden);
    w.simulate_visibility_change(gpui_kit::WindowVisibility::Visible);
    tree(w);
    allow(&view, w);
    assert!(filter_focused(&view, w));
}

#[gpui_kit::test]
fn returning_history_leaves_an_entry_the_owner_chose(cx: &mut TestAppContext) {
    let (_, view, w) = open_below_selector(cx);
    let sidebar = page(&view, w, Page::History);
    // Focus follows the filter out, then the owner goes on in the sidebar.
    block(&view, w, blocked().remove(1));
    assert!(w.update(|w, _| sidebar.is_focused(w)));
    w.simulate_keystrokes("up");
    allow(&view, w);
    assert!(w.update(|w, _| sidebar.is_focused(w)));
    // The owner was there before the filter went.
    block(&view, w, blocked().remove(1));
    assert!(w.update(|w, _| sidebar.is_focused(w)));
    allow(&view, w);
    assert!(w.update(|w, _| sidebar.is_focused(w)));
}

#[gpui_kit::test]
fn focus_on_a_removed_page_moves_to_the_open_one(cx: &mut TestAppContext) {
    let (_, view, w) = open_below_selector(cx);
    view.update_in(w, |v, w, cx| v.select(Page::Now, w, cx));
    tree(w);
    let history = page(&view, w, Page::History);
    focus(w, &history);
    view.update(w, |v, cx| {
        v.replace(Observation::new(Product::Omacus, "Other"), cx)
    });
    assert!(!tree(w).contains("Access history"));
    w.update(|w, cx| {
        assert_eq!(view.read(cx).page, Page::Now);
        assert!(view.read(cx).focus(Page::Now).is_focused(w));
    });
}

#[gpui_kit::test]
fn access_page_filters_saved_rows_and_clears_on_denial(cx: &mut TestAppContext) {
    cx.update(crate::initialize);
    use observation::{Access, Update};
    let mut slot = None;
    let (_, window) = cx.add_window_view(|w, cx| {
        let view = cx.new(|cx| {
            let mut view = Workspace::new(observe(Event::Offline), w, cx);
            view.bind(w, cx, |_, _| {});
            view
        });
        slot = Some(view.clone());
        crate::window_root(view, WindowLayout::Sidebar, w, cx)
    });
    let view = slot.unwrap();
    window.simulate_accessibility_activation();
    assert!(tree(window).contains("History"));
    window.simulate_keystrokes("down down");
    crate::tests::activate(window, "enter");
    view.update(window, |v, cx| {
        v.receive(
            Update {
                observation: observe(Event::Offline),
                detail: String::new(),
                restricted: false,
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
                restricted: false,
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

/// The clock and the time zone of the computer, which a test moves.
mod computer {
    use super::*;
    use std::{cell::Cell, time::SystemTime};

    thread_local! {
        static HOURS: Cell<i8> = const { Cell::new(0) };
        static NOW: Cell<u64> = const { Cell::new(0) };
    }

    pub(super) fn travel(hours: i8) {
        HOURS.set(hours);
    }

    pub(super) fn wait_until(time: &str) {
        let at: jiff::Timestamp = time.parse().unwrap();
        NOW.set(at.as_second() as u64);
    }

    pub(super) fn zone() -> TimeZone {
        TimeZone::fixed(jiff::tz::Offset::constant(HOURS.get()))
    }

    pub(super) fn now() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(NOW.get())
    }
}

fn timed(id: &str, time: &str) -> Arc<observation::Request> {
    let mut row = sample_row(id, "GET", &format!("/{id}")).fields().clone();
    row.time = (!time.is_empty()).then(|| time.into());
    row.into_shared()
}

/// History with these requests, on a computer that a test moves.
fn on_computer<'a>(
    cx: &'a mut TestAppContext,
    rows: &[(&str, &str)],
) -> (Entity<Workspace>, TestWindow<'a>) {
    let (view, w) = open(cx);
    view.update(w, |v, cx| {
        v.use_clock(computer::now);
        v.history.update(cx, |h, _| h.zone = computer::zone);
        let rows: Vec<_> = rows.iter().map(|(id, time)| timed(id, time)).collect();
        v.receive(saved(rows.into(), &Default::default()), cx);
    });
    tree(w);
    (view, w)
}

const WEEK: [(&str, &str); 6] = [
    ("old", "2026-11-20T08:00:00.000Z"),
    ("late", "2026-11-22T23:59:59.999Z"),
    ("early", "2026-11-23T00:00:00.000Z"),
    ("noon", "2026-11-23T12:00:00.000Z"),
    ("unread", "yesterday"),
    ("none", ""),
];

fn headings(w: TestWindow) -> Vec<String> {
    let dump: serde_json::Value = serde_json::from_str(&tree(w)).unwrap();
    let nodes = dump["nodes"].as_object().unwrap().values();
    let mut days: Vec<_> = nodes
        .filter(|n| n["aria"]["role"] == "Heading" && n["aria"]["level"] == 2)
        .map(|n| n["aria"]["label"].as_str().unwrap().to_owned())
        // The title of the details.
        .filter(|name| !name.starts_with("GET "))
        .collect();
    days.sort();
    days
}

#[gpui_kit::test]
fn requests_are_below_the_day_on_which_they_ended(cx: &mut TestAppContext) {
    computer::travel(0);
    computer::wait_until("2026-11-23T13:00:00Z");
    let (view, w) = on_computer(cx, &WEEK);
    let of = |days: &[Day]| days.iter().map(|day| day.first).collect::<Vec<_>>();
    assert_eq!(
        headings(w),
        ["20 November 2026", "Today", "Unknown day", "Yesterday"]
    );
    assert_eq!(controls(&view, w, |c, _| of(c.places.days())), [0, 2, 4, 5]);
    // Each heading is right above the first request of its day.
    for (day, row) in [(0, 0), (1, 2), (2, 4), (3, 5)] {
        let name = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
        let day = w.debug_bounds(name(format!("history-day-{day}"))).unwrap();
        let row = w.debug_bounds(name(format!("history-row-{row}"))).unwrap();
        assert_eq!(day.bottom(), row.top());
    }
    // The filter leaves out the days that have nothing.
    w.simulate_keystrokes("n o o n");
    assert_eq!(headings(w), ["Today"]);
}

#[gpui_kit::test]
fn the_days_follow_midnight_and_the_time_zone(cx: &mut TestAppContext) {
    computer::travel(0);
    computer::wait_until("2026-11-23T23:59:30Z");
    let (view, w) = on_computer(cx, &WEEK[..4]);
    w.simulate_keystrokes("down down down");
    assert_eq!(headings(w), ["20 November 2026", "Today", "Yesterday"]);
    computer::wait_until("2026-11-24T00:00:30Z");
    // Nothing else happens on the page.
    w.executor().advance_clock(MINUTE);
    assert_eq!(
        headings(w),
        ["20 November 2026", "22 November 2026", "Yesterday"]
    );
    // Two hours further east, 22 November ended two hours earlier.
    computer::travel(2);
    w.executor().advance_clock(MINUTE);
    assert_eq!(headings(w), ["20 November 2026", "Yesterday"]);
    let labels = tree(w);
    assert!(labels.contains("Time: 23 November 2026, 1:59:59"));
    // The record itself does not change.
    assert!(labels.contains("Recorded: 2026-11-22T23:59:59.999Z"));
    assert_eq!(selected(&view, w).as_deref(), Some("late"));
}

#[test]
fn fifty_thousand_requests_get_their_days() {
    let zone = TimeZone::fixed(jiff::tz::offset(-11));
    let rows = gateway_rows();
    let days = days::days(rows.iter().rev(), &zone);
    assert_eq!(days.len(), 1);
    assert_eq!(days::name(days[0].date, None), "22 November 2026");
    // A clock that was set back gives a day a second time, in the order of
    // the record.
    let times = [
        "2026-11-23T01:00:00Z",
        "2026-11-22T01:00:00Z",
        "2026-11-23T02:00:00Z",
    ];
    let rows: Requests = times.iter().map(|time| timed(time, time)).collect();
    assert_eq!(days::days(rows.iter().rev(), &TimeZone::UTC).len(), 3);
}

#[gpui_kit::test]
fn a_time_that_cannot_be_read_has_no_day_within_a_minute_that_has(cx: &mut TestAppContext) {
    computer::travel(0);
    computer::wait_until("2026-11-24T13:00:00Z");
    // The record has the oldest first.
    let times = ["01Z", "xxZ", "02Z"];
    let times = times.map(|end| (end, format!("2026-11-23T10:15:{end}")));
    let rows = times.each_ref().map(|(id, time)| (*id, &**time));
    let (view, w) = on_computer(cx, &rows);
    let three = ["Unknown day", "Yesterday", "Yesterday"];
    assert_eq!(headings(w), three);
    // The filter finds all three, then the two that follow each other.
    w.simulate_keystrokes("1 0 : 1 5");
    assert_eq!(headings(w), three);
    w.simulate_keystrokes("escape x x");
    assert_eq!(headings(w), ["Unknown day"]);
    w.simulate_keystrokes("escape : 0 2");
    assert_eq!(headings(w), ["Yesterday"]);
    assert_eq!(controls(&view, w, |c, _| c.rows.len()), 1);
}

#[test]
fn only_a_time_that_can_be_read_shares_the_day_of_its_minute() {
    let dates = |end: &str| -> Vec<Option<String>> {
        let times = ["02Z", end, "01Z"].map(|end| format!("2026-11-23T10:15:{end}"));
        let rows: Requests = times.iter().map(|time| timed(time, time)).collect();
        let days = days::days(rows.iter(), &TimeZone::UTC);
        days.iter()
            .map(|day| day.date.map(|date| date.to_string()))
            .collect()
    };
    let day = || Some("2026-11-23".to_owned());
    for end in ["00Z", "59Z", "02.4Z", "02.412Z", "02.412345678Z", "02,5Z"] {
        assert_eq!(dates(end), [day()], "{end}");
    }
    for end in [
        "xxZ",
        "Z",
        "2Z",
        "61Z",
        "+1Z",
        "02.Z",
        "02.xZ",
        "02.0123456789Z",
        "02ZZ",
        "02 Z",
    ] {
        assert_eq!(dates(end), [day(), None, day()], "{end}");
    }
}

#[gpui_kit::test]
fn a_selected_request_that_leaves_gives_the_focus_to_the_list(cx: &mut TestAppContext) {
    let (view, w) = open(cx);
    let context = Default::default();
    let rows = |ids: &[&str]| -> Requests {
        let row = |id: &&str| sample_row(id, "GET", &format!("/{id}"));
        ids.iter().map(row).collect()
    };
    let on_button = |w: TestWindow| {
        w.simulate_keystrokes("down");
        tree(w);
        let copy = controls(&view, w, |c, _| c.copy.clone());
        focus(w, &copy);
    };
    view.update(w, |v, cx| v.receive(saved(rows(&["a", "b"]), &context), cx));
    tree(w);
    on_button(w);
    view.update(w, |v, cx| v.receive(saved(rows(&["a"]), &context), cx));
    tree(w);
    assert!(w.debug_bounds("details-panel").is_none());
    let list = controls(&view, w, |c, _| c.list.clone());
    assert!(w.update(|w, _| list.is_focused(w)));
    // Without any request there is no list either.
    on_button(w);
    view.update(w, |v, cx| v.receive(saved(rows(&[]), &context), cx));
    tree(w);
    assert!(filter_focused(&view, w));
}

#[gpui_kit::test]
fn the_details_have_the_whole_record_to_copy(cx: &mut TestAppContext) {
    computer::travel(1);
    let (view, w) = on_computer(cx, &[]);
    let row = RequestFields {
        id: "one".into(),
        time: Some("2026-11-23T10:15:02.412Z".into()),
        protocol: Some("http".into()),
        method: Some("POST".into()),
        path: Some("/sample-path".into()),
        status: Some(403),
        admitted_as: None,
        outcome: Some("not_sent".into()),
        dropped_before: Some(2),
        sequence_gap: None,
    };
    let rows: Requests = vec![row.into_shared()].into();
    view.update(w, |v, cx| v.receive(saved(rows, &Default::default()), cx));
    tree(w);
    w.simulate_keystrokes("down");
    let labels = tree(w);
    for part in [
        "Selected 1 of 1",
        "POST /sample-path",
        "Time: 23 November 2026, 11:15:02",
        "Recorded: 2026-11-23T10:15:02.412Z",
        "Outcome: not_sent",
        "Protocol: http",
        "Admitted as: —",
        "Lost: 2 dropped before this was recorded",
    ] {
        assert!(labels.contains(part), "{part}");
    }
    let copy = w.debug_bounds("copy-record").unwrap().center();
    w.simulate_click(copy, Default::default());
    let text = w.read_from_clipboard().and_then(|item| item.text());
    let expected = "Recorded: 2026-11-23T10:15:02.412Z\nMethod: POST\n\
        Path: /sample-path\nStatus: 403\nOutcome: not_sent\nProtocol: http\n\
        Admitted as: —\nLost: 2 dropped before this was recorded";
    assert_eq!(text.as_deref(), Some(expected));
}

#[gpui_kit::test]
fn tab_reaches_the_button_that_copies(cx: &mut TestAppContext) {
    let mut app = crate::sidebar::tests::App::new(cx, &[]);
    app.act(|view, w, cx| view.select(Page::History, w, cx));
    let mut update = saved(many(), &Default::default());
    update.observation = crate::sidebar::tests::live();
    app.act(|view, _, cx| view.receive(update, cx));
    let filter = app.view.read_with(app.w, |view, cx| {
        let history = view.history.read(cx);
        history.controls.as_ref().unwrap().input.focus_handle(cx)
    });
    app.act(|_, w, cx| w.focus(&filter, cx));
    app.keys("tab");
    assert_eq!(app.focused(), "Find");
    app.keys("tab");
    assert_eq!(app.focused(), "Requests");
    app.keys("down tab");
    assert_eq!(app.focused(), "Copy record");
    app.keys("shift-tab");
    assert_eq!(app.focused(), "Requests");
    app.keys("tab enter");
    let text = app.w.read_from_clipboard().and_then(|item| item.text());
    assert!(text.is_some_and(|text| text.starts_with("Recorded: ")));
    // It goes with the details, and the list has the focus.
    app.keys("escape");
    assert_eq!(app.focused(), "Requests");
}

#[gpui_kit::test]
fn the_list_takes_every_key_that_moves_in_it(cx: &mut TestAppContext) {
    let (view, w) = open(cx);
    view.update(w, |v, cx| v.receive(saved(many(), &Default::default()), cx));
    tree(w);
    // In the filter, these move the cursor.
    w.simulate_keystrokes("home end pagedown");
    assert_eq!(selected(&view, w), None);
    let list = controls(&view, w, |c, _| c.list.clone());
    focus(w, &list);
    let mut press = |key: &'static str| {
        w.simulate_keystrokes(key);
        tree(w);
        let row = controls(&view, w, |c, _| c.selected).unwrap();
        // The selected request is whole.
        let name: &'static str = Box::leak(format!("history-row-{row}").into_boxed_str());
        let (row_at, area) = (
            w.debug_bounds(name).unwrap(),
            w.debug_bounds("requests").unwrap(),
        );
        assert!(
            row_at.top() >= area.top() && row_at.bottom() <= area.bottom(),
            "{key}"
        );
        row
    };
    assert_eq!(press("end"), 49_999);
    assert_eq!(press("down"), 49_999);
    let up = press("pageup");
    assert!((49_900..49_999).contains(&up), "{up}");
    assert_eq!(press("pagedown"), 49_999);
    assert_eq!(press("home"), 0);
    assert_eq!(press("up"), 0);
    // The heading of its day is above it.
    assert!(w.debug_bounds("history-day-0").is_some());
}

/// New requests arrive and the oldest leave, as with a full record.
#[gpui_kit::test]
fn new_requests_do_not_move_what_the_owner_reads(cx: &mut TestAppContext) {
    let (view, w) = open(cx);
    let (rows, context) = (many(), Default::default());
    view.update(w, |v, cx| {
        v.receive(saved(rows[..40_000].into(), &context), cx)
    });
    tree(w);
    let first = |w: TestWindow, view: &Entity<Workspace>| {
        controls(view, w, |c, _| {
            let top = -c.scroll.offset().y.as_f32();
            let first = c.places.at(top);
            let id = c.rows.get(first).unwrap().fields().id.clone();
            (id, top - c.places.top(first))
        })
    };
    // At the top, they appear above the others.
    assert_eq!(first(w, &view), ("39999".into(), -lines::HEADING));
    view.update(w, |v, cx| {
        v.receive(saved(rows[..40_003].into(), &context), cx)
    });
    tree(w);
    assert_eq!(first(w, &view), ("40002".into(), -lines::HEADING));
    // Further down, nothing moves.
    let to = point(px(0.), px(-100_010.));
    controls(&view, w, |c, _| c.scroll.set_offset(to));
    tree(w);
    let before = first(w, &view);
    // What the pointer is on, before the list changes below it.
    let at = w.debug_bounds("requests").unwrap().center();
    view.update(w, |v, cx| {
        v.receive(saved(rows[7..40_010].into(), &context), cx)
    });
    tree(w);
    assert_eq!(first(w, &view), before);
    w.simulate_click(at, Default::default());
    let chosen = selected(&view, w).unwrap();
    assert!(tree(w).contains(&format!("GET /instances/{chosen}")));
}

#[gpui_kit::test]
fn positions_follow_the_order_on_the_screen(cx: &mut TestAppContext) {
    let (view, w) = open(cx);
    let rows = ["old", "middle", "new"].map(|id| sample_row(id, "GET", &format!("/{id}")));
    view.update(w, |v, cx| {
        v.receive(saved(rows.into(), &Default::default()), cx)
    });
    tree(w);
    let list = controls(&view, w, |c, _| c.list.clone());
    focus(w, &list);
    for (key, id, place) in [
        ("down", "new", 1),
        ("down", "middle", 2),
        ("end", "old", 3),
        ("up", "middle", 2),
        ("home", "new", 1),
    ] {
        w.simulate_keystrokes(key);
        let labels = tree(w);
        assert_eq!(selected(&view, w).as_deref(), Some(id), "{key}");
        assert_eq!(
            feedback(&labels),
            format!("Selected request {place} of 3"),
            "{key}"
        );
        assert!(labels.contains(&format!("Selected {place} of 3")), "{key}");
    }
    // The highest on the screen is the first in the set.
    let row = |w: TestWindow, name| w.debug_bounds(name).unwrap().top();
    assert!(row(w, "history-row-0") < row(w, "history-row-1"));
    let dump: serde_json::Value = serde_json::from_str(&tree(w)).unwrap();
    let nodes = dump["nodes"].as_object().unwrap().values();
    let newest = nodes
        .filter(|n| n["aria"]["role"] == "ListBoxOption")
        .find(|n| n["aria"]["label"].as_str().unwrap().contains("/new"))
        .unwrap();
    assert!(
        newest.to_string().contains("\"position_in_set\":1"),
        "{newest}"
    );
}

/// The lost requests are older, and older ones are below. So no text may say
/// only "before".
#[gpui_kit::test]
fn the_note_about_lost_records_names_the_time(cx: &mut TestAppContext) {
    let (view, w) = open(cx);
    let lost = |id: &str, dropped, gap| {
        let mut row = sample_row(id, "GET", &format!("/{id}")).fields().clone();
        (row.dropped_before, row.sequence_gap) = (dropped, gap);
        row.into_shared()
    };
    let rows: Requests = vec![
        lost("both", Some(3), Some(2)),
        lost("dropped", Some(3), None),
        lost("gap", None, Some(2)),
    ]
    .into();
    view.update(w, |v, cx| v.receive(saved(rows, &Default::default()), cx));
    let labels = tree(w);
    for note in [
        "/both   — · 3 dropped before this was recorded · Sequence gap: 2",
        "/dropped   — · 3 dropped before this was recorded",
        "/gap   — · Sequence gap: 2 before this was recorded",
    ] {
        assert!(labels.contains(note), "{note}: {labels}");
    }
    let before = labels.matches("before").count();
    assert_eq!(labels.matches("before this was recorded").count(), before);
    assert_eq!(labels.matches(LOSS_LABEL).count(), 3);
    // The words of the search are as they were.
    w.simulate_keystrokes("d r o p p e d space b e f o r e");
    assert!(tree(w).contains("2 requests"));
}

#[gpui_kit::test]
fn rows_end_at_the_ring_and_clear_of_the_window(cx: &mut TestAppContext) {
    let (view, w) = open(cx);
    view.update(w, |v, cx| v.receive(saved(many(), &Default::default()), cx));
    for (width, height) in [(1280., 820.), (960., 640.), (800., 540.)] {
        w.simulate_resize(gpui_kit::size(px(width), px(height)));
        let to = point(px(0.), px(-100_025.));
        controls(&view, w, |c, _| c.scroll.set_offset(to));
        tree(w);
        let list = w.debug_bounds("requests").unwrap();
        assert_eq!(
            (list.right(), list.bottom()),
            (px(width - 4.), px(height - 4.))
        );
        let (scale, quads) = w.update(|w, _| (w.scale_factor(), w.painted_quads()));
        // The fills of the status labels, which are 22 px high.
        let labels = quads
            .iter()
            .filter(|q| q.bounds.size.height.as_f32() == 22. * scale);
        let mut seen = 0;
        for quad in labels {
            let mask = quad.content_mask.bounds;
            assert!(mask.top().as_f32() >= list.top().as_f32() * scale);
            assert!(mask.bottom().as_f32() <= list.bottom().as_f32() * scale);
            seen += 1;
        }
        assert!(seen > 5, "{seen} labels at {width}");
    }
}

/// Omacus has no title bar for the filter.
#[gpui_kit::test]
fn the_filter_of_omacus_is_on_the_page(cx: &mut TestAppContext) {
    let (view, w) = open(cx);
    let mut omacus = Observation::new(Product::Omacus, "Sample");
    let generation = omacus.begin();
    let ready = observation::Snapshot {
        principal: "owner".into(),
        target: "sample-host".into(),
        protocol: observation::PROTOCOL,
        health: observation::Health::Ready,
        access_history: true,
    };
    assert!(omacus.apply(&generation, Event::Authenticated(ready)));
    view.update(w, |v, cx| {
        v.now.places = &[crate::omacus::Place {
            page: Page::History,
            supported: |snapshot| snapshot.access_history,
        }];
        v.replace(omacus.clone(), cx)
    });
    view.update_in(w, |v, w, cx| v.select(Page::History, w, cx));
    let mut update = saved(prior(), &Default::default());
    update.observation = omacus;
    view.update(w, |v, cx| v.receive(update, cx));
    assert!(tree(w).contains("/prior-record"));
    let bounds = |w: TestWindow, name| w.debug_bounds(name).unwrap();
    let (field, list) = (bounds(w, "title-field"), bounds(w, "requests"));
    assert!(field.left() >= list.left() && field.bottom() <= list.top());
    let input = controls(&view, w, |c, cx| c.input.focus_handle(cx));
    focus(w, &input);
    w.simulate_keystrokes("z");
    assert!(tree(w).contains("No matching requests"));
}
