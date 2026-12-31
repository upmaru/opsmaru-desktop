use super::*;
use crate::{
    request::{Answer, Claim, Outcome, Source},
    sidebar::tests::{App as Frame, at, snapshot},
    tests::{announced, labels, observe},
};
use gpui_kit::{TestAppContext, WindowVisibility};
use observation::{Event, pairing::Agent};
use std::{
    cell::Cell,
    future::ready,
    time::{Duration, SystemTime},
};

fn clock() -> SystemTime {
    at(1_799_000_000)
}

fn notice(id: &str) -> WaitingRequest {
    WaitingRequest {
        id: id.into(),
        ends: clock() + Duration::from_secs(60),
        agent: Agent::ClaudeCode,
        asking: Asking::OpenProject,
    }
}

pub(crate) fn install(view: &mut Workspace, cx: &mut Context<Workspace>, answers: Rc<Cell<usize>>) {
    view.use_clock(clock);
    let weak = cx.weak_entity();
    view.show_waiting(
        vec![notice("first")],
        true,
        move |id, w, cx| {
            let _ = weak.update(cx, |view, cx| {
                assert!(open(view, id, answers.clone(), w, cx));
            });
        },
        cx,
    );
}

pub(crate) fn open(
    view: &mut Workspace,
    id: &str,
    answers: Rc<Cell<usize>>,
    w: &mut Window,
    cx: &mut Context<Workspace>,
) -> bool {
    let request = Request {
        id: id.into(),
        agent: "Claude Code".into(),
        asked: clock(),
        ends: notice(id).ends,
        wants: Wants::OpenProject {
            claim: Claim {
                project: "orders".into(),
                source: Source::Repository("sample/orders".into()),
            },
        },
        exact: None,
    };
    let host = Host {
        clock,
        confirms: false,
        answer: Rc::new(move |request, answer| {
            assert_eq!(request.id, "first");
            assert_eq!(answer, Answer::Deny);
            answers.set(answers.get() + 1);
            Box::pin(ready(Outcome::Done))
        }),
        check: Rc::new(|_| unreachable!()),
        again: Rc::new(|_| unreachable!()),
        cancel: Rc::new(|_| unreachable!()),
    };
    view.review_request(request, host, w, cx)
}

#[gpui_kit::test]
fn review_stays_on_one_request_and_restores_focus(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[("shop", "web")]);
    let answers = Rc::new(Cell::new(0));
    app.act(|view, _, cx| install(view, cx, answers.clone()));
    app.tree();
    app.focus_sidebar();
    app.keys("tab tab tab");
    assert_eq!(app.focused(), "Review request");
    app.keys("enter");
    assert_eq!(app.focused(), "Deny");
    assert_eq!(answers.get(), 0);
    app.act(|view, w, cx| {
        view.open_find(w, cx);
        view.select(Page::Map, w, cx);
        view.show_waiting(
            vec![notice("first"), notice("second")],
            true,
            |_, _, _| {},
            cx,
        );
        assert!(!open(view, "second", answers.clone(), w, cx));
    });
    assert_eq!(app.place(), Place::Now);
    let shown = app.tree();
    assert_eq!(labels(&shown, "Dialog").len(), 1);
    assert!(shown.contains("sample/orders"));
    app.keys("tab shift-tab escape");
    assert_eq!(app.focused(), "Review request");
    assert_eq!(answers.get(), 0);
    assert!(app.find("request-card").is_none());
    app.act(|v, w, cx| assert!(open(v, "first", answers.clone(), w, cx)));
    app.keys("enter");
    assert_eq!(answers.get(), 1);
}

#[gpui_kit::test]
fn requests_and_the_plus_have_independent_sources(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[("shop", "web")]);
    let pressed = Rc::new(Cell::new(0));
    let offer = |app: &mut Frame, enabled| {
        let pressed = pressed.clone();
        app.act(|v, _, cx| {
            v.offer_open_project(enabled, move |_, _| pressed.set(pressed.get() + 1), cx)
        });
        app.tree()
    };
    assert!(!offer(&mut app, false).contains("Open a project"));
    assert!(app.find("waiting-count").is_none());
    assert!(app.find("open-project").is_none());
    assert!(labels(&offer(&mut app, true), "Button").contains(&"Open a project".to_string()));
    assert_eq!(app.area("open-project").size, size(px(24.), px(24.)));
    app.focus_sidebar();
    app.keys("home down down");
    assert_eq!(app.focused(), "History");
    app.keys("down");
    assert_eq!(app.focused(), "Open a project");
    app.keys("down");
    assert_eq!(app.focused(), "default");
    app.keys("up enter");
    assert_eq!(pressed.get(), 1);
    app.click("open-project");
    assert_eq!(pressed.get(), 2);
    assert_eq!(app.place(), Place::Now);
    offer(&mut app, false);
    assert!(app.find("open-project").is_none());
}

#[gpui_kit::test]
fn another_page_shows_the_count_without_repeating_arrivals_on_now(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[("shop", "web")]);
    app.click("go-map");
    app.act(|v, _, cx| v.show_waiting(vec![notice("a"), notice("b")], true, |_, _, _| {}, cx));
    let shown = app.tree();
    assert!(announced(&shown).contains("2 waiting requests"));
    assert_eq!(app.focused(), "Map");
    assert!(app.find("waiting-count").is_some());
    assert!(app.find("request-card").is_none());
    let now = app.click("go-now");
    assert!(!announced(&now).contains("Claude Code is at the gate"));
    app.act(|v, _, cx| v.show_waiting(vec![], true, |_, _, _| {}, cx));
    app.tree();
    assert!(app.find("waiting-count").is_none());
}

#[gpui_kit::test]
fn replaced_denied_or_stale_cannot_answer(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[("shop", "web")]);
    let answers = Rc::new(Cell::new(0));
    for event in ["stale", "replacement", "denied"] {
        app.show();
        app.act(|v, w, cx| {
            assert!(!open(v, "first", answers.clone(), w, cx));
            install(v, cx, answers.clone());
            v.offer_open_project(true, |_, _| unreachable!(), cx);
        });
        app.tree();
        app.click("review-request");
        assert!(app.find("request-card").is_some());
        match event {
            "replacement" => app.act(|v, _, cx| {
                v.replace(observe(Event::Authenticated(snapshot("different"))), cx)
            }),
            "denied" => app.act(|v, _, cx| v.replace(observe(Event::Denied), cx)),
            _ => app.act(|v, _, cx| {
                v.show_waiting(vec![notice("first")], false, |_, _, _| unreachable!(), cx)
            }),
        }
        app.tree();
        assert!(app.find("request-card").is_none(), "{event}");
        assert_eq!(app.find("waiting-count").is_some(), event == "stale");
        assert_eq!(app.find("open-project").is_some(), event == "stale");
        app.act(|v, w, cx| assert!(!open(v, "first", answers.clone(), w, cx)));
        assert_eq!(answers.get(), 0);
    }
}

#[gpui_kit::test]
fn releasing_the_plus_cannot_call_a_different_installation(cx: &mut TestAppContext) {
    use gpui_kit::MouseButton;
    let mut app = Frame::new(cx, &[("shop", "web")]);
    let called = Rc::new(Cell::new(false));
    app.act(|v, _, cx| v.offer_open_project(true, |_, _| unreachable!(), cx));
    app.tree();
    let point = app.area("open-project").center();
    app.w
        .simulate_mouse_down(point, MouseButton::Left, Default::default());
    app.act(|v, _, cx| {
        v.replace(observe(Event::Authenticated(snapshot("different"))), cx);
        let called = called.clone();
        v.offer_open_project(true, move |_, _| called.set(true), cx);
    });
    app.tree();
    app.w
        .simulate_mouse_up(point, MouseButton::Left, Default::default());
    app.tree();
    assert!(!called.get());
    app.click("open-project");
    assert!(called.get());
}

#[gpui_kit::test]
fn a_pending_find_and_an_open_find_take_precedence(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[]);
    let answers = Rc::new(Cell::new(0));
    app.act(|v, w, cx| {
        install(v, cx, answers.clone());
        v.open_find(w, cx);
        assert!(!open(v, "first", answers.clone(), w, cx));
    });
    assert_eq!(labels(&app.tree(), "Dialog"), ["Find"]);
    app.act(|v, w, cx| assert!(!open(v, "first", answers.clone(), w, cx)));
    app.keys("escape");
    app.act(|v, w, cx| assert!(open(v, "first", answers.clone(), w, cx)));
    app.keys("escape");
    assert_eq!(answers.get(), 0);
}

#[gpui_kit::test]
fn another_product_gets_neither_offer_even_with_matching_names(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[]);
    app.receive(
        Observation::new(Product::Omacus, "Other"),
        Default::default(),
    );
    app.act(|v, w, cx| {
        install(v, cx, Rc::default());
        v.offer_open_project(true, |_, _| unreachable!(), cx);
        assert!(!open(v, "first", Rc::default(), w, cx));
    });
    app.tree();
    app.show();
    for name in [
        "open-project",
        "waiting-count",
        "review-request",
        "request-card",
    ] {
        assert!(app.find(name).is_none());
    }
}

#[gpui_kit::test]
fn hiding_forgets_the_preview_but_keeps_the_offer_and_unread_notices(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[]);
    let reads = Rc::new(Cell::new(0));
    let answers = Rc::new(Cell::new(0));
    let presses = Rc::new(Cell::new(0));
    app.act(|v, _, cx| {
        v.use_clock(clock);
        let weak = cx.weak_entity();
        let (count, sent, plus) = (reads.clone(), answers.clone(), presses.clone());
        v.offer_open_project(true, move |_, _| plus.set(plus.get() + 1), cx);
        v.show_waiting(
            vec![notice("first")],
            true,
            move |id, w, cx| {
                count.set(count.get() + 1);
                weak.update(cx, |v, cx| assert!(open(v, id, sent.clone(), w, cx)))
                    .unwrap();
            },
            cx,
        );
    });
    app.tree();
    assert!(app.click("review-request").contains("sample/orders"));
    app.w.simulate_visibility_change(WindowVisibility::Hidden);
    app.w.simulate_visibility_change(WindowVisibility::Visible);
    let shown = app.tree();
    assert!(!shown.contains("sample/orders"));
    assert!(app.find("request-card").is_none());
    assert!(app.find("waiting-count").is_some());
    assert!(!announced(&shown).contains("Claude Code is at the gate"));
    app.click("open-project");
    assert_eq!(presses.get(), 1);
    assert_eq!(reads.get(), 1);
    assert!(app.click("review-request").contains("sample/orders"));
    assert_eq!(reads.get(), 2);
    app.w.simulate_visibility_change(WindowVisibility::Hidden);
    app.act(|v, _, cx| v.show_waiting(vec![], true, |_, _, _| unreachable!(), cx));
    app.w.simulate_visibility_change(WindowVisibility::Visible);
    app.tree();
    assert!(app.find("waiting-count").is_none());
    assert_eq!(answers.get(), 0);
}

#[gpui_kit::test]
fn returning_to_map_does_not_reannounce_a_waiting_request(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[]);
    app.click("go-map");
    for find in [true, false] {
        app.act(|v, _, cx| install(v, cx, Rc::default()));
        assert!(announced(&app.tree()).contains("1 waiting request"));
        app.act(|v, w, cx| {
            if find {
                v.open_find(w, cx);
            } else {
                assert!(open(v, "first", Rc::default(), w, cx));
            }
        });
        assert_eq!(labels(&app.tree(), "Dialog").len(), 1);
        let returned = announced(&app.keys("escape"));
        assert!(!returned.contains("waiting request"), "{returned}");
        assert!(
            !returned.contains("Claude Code is at the gate"),
            "{returned}"
        );
        app.act(|v, _, cx| v.show_waiting(vec![], true, |_, _, _| {}, cx));
        app.tree();
    }
}

pub(crate) fn start_answer(
    v: &mut Workspace,
    w: &mut Window,
    cx: &mut Context<Workspace>,
    sent: Rc<Cell<usize>>,
    outcome: Option<Outcome>,
) {
    let (mut request, mut opening) = request::tests::approval();
    request.asked = clock() - Duration::from_secs(60);
    request.ends = notice(&request.id).ends;
    opening.approved = clock() - Duration::from_secs(29);
    opening.made = Some(clock() - Duration::from_secs(27));
    let result = outcome.unwrap_or(Outcome::Opening(opening));
    let executor = cx.background_executor().clone();
    let host = Host {
        clock,
        confirms: false,
        answer: Rc::new(move |_, answer| {
            assert_eq!(answer, Answer::Approve);
            sent.set(sent.get() + 1);
            let delay = executor.timer(Duration::from_secs(1));
            let result = result.clone();
            Box::pin(async move {
                delay.await;
                result
            })
        }),
        check: Rc::new(|_| Box::pin(ready(Outcome::Ended(request::End::Time)))),
        again: Rc::new(|_| unreachable!()),
        cancel: Rc::new(|_| unreachable!()),
    };
    v.use_clock(clock);
    v.show_waiting(
        vec![notice(&request.id)],
        true,
        |_, _, _| unreachable!(),
        cx,
    );
    assert!(v.review_request(request, host, w, cx));
}

// The list can update before the answer, even when only one row was waiting.
fn delayed_answer(app: &mut Frame, outcome: Option<Outcome>, last_known: bool) -> Rc<Cell<usize>> {
    let sent = Rc::new(Cell::new(0));
    app.act(|v, w, cx| start_answer(v, w, cx, sent.clone(), outcome));
    app.tree();
    app.click("request-approve");
    assert_eq!(sent.get(), 1);
    app.act(|v, _, cx| {
        if last_known {
            v.show_waiting(
                vec![notice(&request::tests::approval().0.id)],
                false,
                |_, _, _| unreachable!(),
                cx,
            );
        } else {
            v.show_waiting(vec![], true, |_, _, _| unreachable!(), cx);
        }
    });
    app.tree();
    assert!(app.find("request-card").is_some());
    assert_eq!(app.find("waiting-count").is_some(), last_known);
    sent
}

#[gpui_kit::test]
fn a_replaced_list_keeps_progress_and_uncertain_and_ended_results(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[]);
    for outcome in [
        None,
        Some(Outcome::Unknown),
        Some(Outcome::Ended(request::End::Time)),
    ] {
        let sent = delayed_answer(&mut app, outcome.clone(), false);
        app.w.executor().advance_clock(Duration::from_secs(1));
        app.tree();
        app.act(|v, _, cx| {
            v.show_waiting(vec![notice("another")], true, |_, _, _| unreachable!(), cx)
        });
        let shown = app.tree();
        match outcome {
            None => assert!(shown.contains("Opening billing")),
            Some(Outcome::Unknown) => {
                app.click("request-check");
                assert!(app.find("request-check").is_none());
                assert!(app.find("request-close").is_some());
            }
            _ => assert!(app.find("request-close").is_some()),
        }
        assert!(app.find("request-approve").is_none());
        app.keys("escape");
        assert!(app.find("request-card").is_none());
        assert_eq!(sent.get(), 1);
    }
}

#[gpui_kit::test]
fn a_retired_request_cannot_offer_a_retry_even_if_the_id_returns(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[]);
    let sent = delayed_answer(&mut app, Some(Outcome::NotSent), false);
    let id = request::tests::approval().0.id;
    app.act(|v, _, cx| v.show_waiting(vec![notice(&id)], true, |_, _, _| unreachable!(), cx));
    app.w.executor().advance_clock(Duration::from_secs(1));
    app.tree();
    assert!(app.find("request-card").is_none());
    assert_eq!(sent.get(), 1);
}

#[gpui_kit::test]
fn a_press_on_the_previous_frame_cannot_answer_a_removed_notice(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[]);
    let answers = Rc::new(Cell::new(0));
    app.act(|v, _, cx| install(v, cx, answers.clone()));
    app.tree();
    app.click("review-request");
    let point = app.area("request-deny").center();
    // Keep the old card alive until the already-drawn button has fired.
    let previous = app.view.read_with(app.w, |v, _| v.overlay.card().unwrap());
    app.act(|v, _, cx| v.show_waiting(vec![], true, |_, _, _| unreachable!(), cx));
    app.w.simulate_click(point, Default::default());
    drop(previous);
    app.tree();
    assert!(app.find("request-card").is_none());
    assert_eq!(answers.get(), 0);
}

#[gpui_kit::test]
fn hiding_or_losing_access_drops_a_pending_result(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[]);
    for event in ["hidden", "replacement", "offline", "denied"] {
        app.show();
        let sent = delayed_answer(&mut app, Some(Outcome::Unknown), false);
        match event {
            "hidden" => {
                app.w.simulate_visibility_change(WindowVisibility::Hidden);
                app.w.simulate_visibility_change(WindowVisibility::Visible);
            }
            "replacement" => app.act(|v, _, cx| {
                v.replace(observe(Event::Authenticated(snapshot("different"))), cx)
            }),
            "offline" => app.act(|v, _, cx| v.replace(observe(Event::Offline), cx)),
            _ => app.act(|v, _, cx| v.replace(observe(Event::Denied), cx)),
        }
        app.w.executor().advance_clock(Duration::from_secs(1));
        app.tree();
        assert!(app.find("request-card").is_none(), "{event}");
        assert_eq!(sent.get(), 1);
    }
}

fn arrival_behind_dialog(cx: &mut TestAppContext, find: bool) {
    let mut app = Frame::new(cx, &[]);
    app.act(|v, _, cx| install(v, cx, Rc::default()));
    assert!(announced(&app.tree()).contains("Claude Code is at the gate"));
    app.act(|v, w, cx| {
        if find {
            v.open_find(w, cx);
        } else {
            assert!(open(v, "first", Rc::default(), w, cx));
        }
    });
    assert_eq!(labels(&app.tree(), "Dialog").len(), 1);
    app.act(|v, _, cx| {
        let second = WaitingRequest {
            agent: Agent::Codex,
            ..notice("second")
        };
        v.show_waiting(
            vec![notice("first"), second],
            true,
            |_, _, _| unreachable!(),
            cx,
        );
    });
    let arrival = "Codex is at the gate";
    let during = labels(&app.tree(), "Status");
    assert!(!during.iter().any(|s| s.contains(arrival)), "{during:?}");
    let returned = announced(&app.keys("escape"));
    assert_eq!(returned.matches(arrival).count(), 1, "{returned}");
    assert!(!returned.contains("Claude Code is at the gate"));
    assert_eq!(announced(&app.tree()), returned);
    app.act(|v, w, cx| v.open_find(w, cx));
    app.tree();
    assert!(!announced(&app.keys("escape")).contains(arrival));
}

#[gpui_kit::test]
fn now_waits_for_find_to_close_before_announcing_arrivals(cx: &mut TestAppContext) {
    arrival_behind_dialog(cx, true);
}

#[gpui_kit::test]
fn now_waits_for_the_card_to_close_before_announcing_arrivals(cx: &mut TestAppContext) {
    arrival_behind_dialog(cx, false);
}

#[gpui_kit::test]
fn showing_the_window_keeps_the_plus_cursor_but_rejects_a_press_from_before_hiding(
    cx: &mut TestAppContext,
) {
    let mut app = Frame::new(cx, &[]);
    let pressed = Rc::new(Cell::new(0));
    app.act(|v, _, cx| {
        let calls = pressed.clone();
        v.offer_open_project(true, move |_, _| calls.set(calls.get() + 1), cx);
    });
    app.tree();
    app.focus_sidebar();
    app.keys("home down down down");
    assert_eq!(app.focused(), "Open a project");
    let old = app.view.read_with(app.w, |v, _| v.project_offer().unwrap());
    app.w.simulate_visibility_change(WindowVisibility::Hidden);
    app.tree();
    app.w.simulate_visibility_change(WindowVisibility::Visible);
    app.tree();
    assert_eq!(app.focused(), "Open a project");
    app.act(|v, w, cx| v.open_project(old, w, cx));
    assert_eq!(pressed.get(), 0);
    app.keys("enter");
    assert_eq!(pressed.get(), 1);
}

#[gpui_kit::test]
fn refreshing_a_project_offer_while_hidden_requires_a_visible_press(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[]);
    app.act(|v, _, cx| v.offer_open_project(true, |_, _| unreachable!(), cx));
    app.tree();
    app.w.simulate_visibility_change(WindowVisibility::Hidden);
    let pressed = Rc::new(Cell::new(0));
    app.act(|v, w, cx| {
        let calls = pressed.clone();
        v.offer_open_project(true, move |_, _| calls.set(calls.get() + 1), cx);
        assert!(v.project_offer().is_none());
        v.open_project(v.overlay.offer, w, cx);
    });
    assert_eq!(pressed.get(), 0);
    app.w.simulate_visibility_change(WindowVisibility::Visible);
    app.tree();
    assert_eq!(pressed.get(), 0);
    app.click("open-project");
    assert_eq!(pressed.get(), 1);
}

#[gpui_kit::test]
fn last_known_cannot_cancel_a_result_or_reenable_an_unsent_answer(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[]);
    for result in [
        None,
        Some(Outcome::Unknown),
        Some(Outcome::Ended(request::End::Time)),
        Some(Outcome::NotSent),
        Some(Outcome::NotConfirmed),
    ] {
        let sent = delayed_answer(&mut app, result.clone(), true);
        app.w.executor().advance_clock(Duration::from_secs(1));
        app.tree();
        app.act(|v, _, cx| v.show_waiting(vec![], false, |_, _, _| unreachable!(), cx));
        let shown = app.tree();
        match result {
            None => assert!(shown.contains("Opening billing")),
            Some(Outcome::Unknown) => {
                assert!(app.find("request-check").is_some());
                app.click("request-check");
                assert!(app.find("request-close").is_some());
            }
            Some(Outcome::Ended(_)) => assert!(app.find("request-close").is_some()),
            _ => assert!(app.find("request-card").is_none()),
        }
        assert!(app.find("request-approve").is_none());
        app.keys("escape");
        assert_eq!(sent.get(), 1);
    }
}

#[gpui_kit::test]
fn replacing_a_card_before_redraw_restores_the_original_focus_once(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[]);
    app.act(|v, _, cx| install(v, cx, Rc::default()));
    app.tree();
    app.focus_sidebar();
    app.keys("home down");
    assert_eq!(app.focused(), "Map");
    app.act(|v, w, cx| assert!(open(v, "first", Rc::default(), w, cx)));
    assert_eq!(app.focused(), "Deny");
    app.act(|v, w, cx| {
        v.show_waiting(vec![notice("second")], true, |_, _, _| unreachable!(), cx);
        assert!(open(v, "second", Rc::default(), w, cx));
    });
    assert_eq!(app.focused(), "Deny");
    app.keys("escape");
    assert_eq!(app.focused(), "Map");
}

#[gpui_kit::test]
fn settings_does_not_consume_an_arrival_or_replay_the_old_one(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[]);
    app.act(|v, _, cx| install(v, cx, Rc::default()));
    assert!(announced(&app.tree()).contains("Claude Code is at the gate"));
    let main = app.w.update(|w, _| w.window_handle());
    app.act(|v, _, cx| v.open_settings(None, cx));
    let settings = app.w.windows().into_iter().find(|w| *w != main).unwrap();
    settings
        .update(&mut **app.w, |_, w, _| w.activate_window())
        .unwrap();
    app.act(|v, _, cx| {
        assert!(v.settings_in_front(cx));
        let second = WaitingRequest {
            agent: Agent::Codex,
            ..notice("second")
        };
        v.show_waiting(
            vec![notice("first"), second],
            true,
            |_, _, _| unreachable!(),
            cx,
        );
    });
    assert!(
        !labels(&app.tree(), "Status")
            .iter()
            .any(|s| s.contains("at the gate"))
    );
    app.w.update(|w, _| w.activate_window());
    let back = announced(&app.tree());
    assert!(back.contains("Codex is at the gate"), "{back}");
    assert!(!back.contains("Claude Code is at the gate"));
    settings
        .update(&mut **app.w, |_, w, _| w.activate_window())
        .unwrap();
    app.tree();
    app.w.update(|w, _| w.activate_window());
    assert!(!announced(&app.tree()).contains("at the gate"));
}

#[gpui_kit::test]
fn a_refreshed_plus_keeps_its_cursor_but_invalidates_the_previous_press(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[]);
    app.act(|v, _, cx| v.offer_open_project(true, |_, _| unreachable!(), cx));
    app.tree();
    app.focus_sidebar();
    app.keys("home down down down");
    assert_eq!(app.focused(), "Open a project");
    let calls = Rc::new(Cell::new(0));
    app.act(|v, w, cx| {
        let count = calls.clone();
        v.open_project(v.project_offer().unwrap(), w, cx);
        v.offer_open_project(true, move |_, _| count.set(count.get() + 1), cx);
    });
    assert_eq!(app.focused(), "Open a project");
    assert_eq!(calls.get(), 0);
    app.keys("enter");
    assert_eq!(calls.get(), 1);
    app.act(|v, _, cx| v.offer_open_project(false, |_, _| unreachable!(), cx));
    assert_eq!(app.focused(), "Now");
}
