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
fn hidden_replaced_denied_or_stale_cannot_answer(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &[("shop", "web")]);
    let answers = Rc::new(Cell::new(0));
    for event in ["hidden", "stale", "replacement", "denied"] {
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
            "hidden" => {
                app.w.simulate_visibility_change(WindowVisibility::Hidden);
                app.w.simulate_visibility_change(WindowVisibility::Visible);
            }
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
