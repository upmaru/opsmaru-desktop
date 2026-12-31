use super::*;
use crate::{
    now::tests::{SOME, button, heading, lost},
    sidebar::tests::{App as Frame, at, snapshot},
    tests::{announced, labels, observe},
};
use gpui_kit::TestAppContext;
use observation::{Event, InstanceState};
use std::cell::RefCell;

fn notice(id: usize) -> WaitingRequest {
    WaitingRequest {
        id: format!("private-id-{id}"),
        agent: Agent::ClaudeCode,
        asking: Asking::Container(format!("shop-{id}")),
        ends: at(1_799_000_060 + id as u64 * 60),
    }
}

type Presses = Rc<RefCell<Vec<String>>>;

fn show(app: &mut Frame, rows: Vec<WaitingRequest>, current: bool, presses: &Presses) -> String {
    let presses = presses.clone();
    app.act(|view, _, cx| {
        view.show_waiting(
            rows,
            current,
            move |id, _, _| presses.borrow_mut().push(id.into()),
            cx,
        );
    });
    app.tree()
}

#[gpui_kit::test]
fn a_project_leaves_a_place_free_and_a_container_takes_none(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &SOME);
    let presses = Presses::default();
    let before = app.tree();
    assert!(!before.contains("Review request"));
    app.focus_sidebar();
    let mut project = notice(2);
    project.asking = Asking::OpenProject;
    let one = show(&mut app, vec![project.clone()], true, &presses);
    assert_eq!(app.focused(), "Now");
    assert!(presses.borrow().is_empty());
    assert!(one.contains("It wants to open a project."));
    assert!(!one.contains("dashed container"));
    assert!(app.find("waiting-outline").is_none());
    assert!(button(&one, "Review request"));
    let two = show(&mut app, vec![project, notice(1)], true, &presses);
    assert_eq!(heading(&two), "Claude Code is at the gate");
    assert!(two.contains("It wants a container in the shop-1 project."));
    assert!(two.contains("A dashed container waits for you."));
    assert!(two.contains("3 instances"));
    assert!(app.find("waiting-outline").is_some());
    assert!(!two.contains("private-id"));
    assert!(announced(&two).contains("shop-1"));
    assert!(!announced(&two).contains("open a project"));
    app.click("review-request");
    app.click("waiting-1");
    assert_eq!(presses.take(), ["private-id-1", "private-id-2"]);
    let empty = show(&mut app, vec![], true, &presses);
    assert_eq!(heading(&before), heading(&empty));
    assert!(!empty.contains("Review request") && !empty.contains("In progress"));
    assert_eq!(announced(&empty), announced(&before));
}

#[gpui_kit::test]
fn nine_requests_keep_selection_through_reordering_and_announce_only_new_ids(
    cx: &mut TestAppContext,
) {
    let mut app = Frame::new(cx, &SOME);
    let presses = Presses::default();
    app.focus_sidebar();
    let rows: Vec<_> = (0..9).rev().map(notice).collect();
    let all = show(&mut app, rows.clone(), true, &presses);
    let news = announced(&all);
    assert_eq!(news.matches("is at the gate").count(), 9);
    assert_eq!(
        labels(&all, "Button")
            .iter()
            .filter(|line| line.contains("Needs you"))
            .count(),
        9
    );
    app.keys("tab tab tab");
    assert_eq!(app.focused(), "Review request");
    app.keys("enter tab end");
    assert!(app.focused().contains("shop-8"));
    let replay = show(&mut app, rows.into_iter().rev().collect(), true, &presses);
    assert_eq!(announced(&replay), news);
    let mut earlier = notice(9);
    earlier.ends = notice(0).ends;
    let next = show(&mut app, vec![earlier, notice(8)], true, &presses);
    assert!(app.focused().contains("shop-8"));
    assert!(announced(&next).contains("shop-9"));
    assert_eq!(announced(&next).matches("is at the gate").count(), 1);
    app.keys("enter up enter");
    assert_eq!(
        presses.take(),
        ["private-id-0", "private-id-8", "private-id-9"]
    );
    show(&mut app, vec![notice(8)], true, &presses);
    assert_eq!(app.focused(), "Now");
    app.keys("enter");
    assert!(presses.borrow().is_empty(), "No press on a replacement row");
}

#[gpui_kit::test]
fn the_same_second_and_identical_words_do_not_merge_ids(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &SOME);
    let presses = Presses::default();
    let one = notice(1);
    let mut two = one.clone();
    two.id = notice(2).id;
    let first = show(&mut app, vec![one.clone()], true, &presses);
    let next = show(
        &mut app,
        vec![two.clone(), one.clone(), one.clone()],
        true,
        &presses,
    );
    assert_ne!(announced(&first), announced(&next));
    let replay = show(&mut app, vec![one, two], true, &presses);
    assert_eq!(announced(&replay), announced(&next));
    app.click("review-request");
    app.click("waiting-1");
    assert_eq!(presses.take(), ["private-id-1", "private-id-2"]);
    assert!(app.find("waiting-2").is_none());
}

#[gpui_kit::test]
fn a_partial_instance_list_cannot_confirm_a_free_place(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &SOME);
    let mut list = app.roster.snapshot();
    list.more = true;
    app.receive(crate::sidebar::tests::live(), list);
    let shown = show(&mut app, vec![notice(1)], true, &Presses::default());
    assert!(shown.contains("at least 3 instances"));
    assert!(button(&shown, "Review request"));
    assert!(!shown.contains("dashed container"));
    assert!(app.find("waiting-outline").is_none());
    assert!(app.show().contains("A dashed container waits for you."));
    assert!(app.find("waiting-outline").is_some());
}

#[gpui_kit::test]
fn full_ring_and_no_grant_do_not_invent_instances_or_access(cx: &mut TestAppContext) {
    let mut app = Frame::with(
        cx,
        &[
            ("p", "a"),
            ("p", "b"),
            ("p", "c"),
            ("p", "d"),
            ("p", "e"),
            ("p", "f"),
        ],
        &[],
    );
    let shown = show(&mut app, vec![notice(1)], true, &Presses::default());
    assert!(shown.contains("6 instances"));
    assert!(shown.contains("1 more"));
    assert!(!shown.contains("dashed container"));
    assert!(button(&shown, "Review request"));
    assert!(app.find("label Claude Code").is_some());
    assert!(app.find("spot-agent-0").is_none());
    assert!(shown.contains("no agents with access"));
}

#[gpui_kit::test]
fn last_known_is_inert_and_a_different_owner_clears_everything(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &SOME);
    let presses = Presses::default();
    show(&mut app, vec![notice(1)], true, &presses);
    let stale = show(&mut app, vec![notice(1)], false, &presses);
    assert!(!stale.contains("Review request"));
    assert!(stale.contains("In progress, last known"));
    app.click("waiting-0");
    assert!(presses.borrow().is_empty());
    let live = show(&mut app, vec![notice(1)], true, &presses);
    assert!(!announced(&live).contains("shop-1"));
    let lost = app.receive(lost(), Default::default());
    assert!(lost.contains("Try Again"));
    assert!(!lost.contains("Review request"));
    assert!(lost.contains("In progress, last known"));
    let reconnected = app.show();
    assert!(!reconnected.contains("Review request"));
    show(&mut app, vec![notice(1)], true, &presses);
    let changed = app.receive(
        observe(Event::Authenticated(snapshot("Host B"))),
        Default::default(),
    );
    assert!(!changed.contains("shop-1"));
    app.show();
    show(&mut app, vec![notice(1)], true, &presses);
    let denied = app.receive(observe(Event::Denied), Default::default());
    assert!(!denied.contains("shop-1"));
    app.show();
    assert!(!app.only(InstanceState::Current).contains("Review request"));
}

#[gpui_kit::test]
fn omacus_never_shows_requests(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &SOME);
    let presses = Presses::default();
    show(&mut app, vec![notice(1)], true, &presses);
    app.receive(
        Observation::new(Product::Omacus, "Other"),
        Default::default(),
    );
    let shown = show(&mut app, vec![notice(1)], true, &presses);
    assert!(!shown.contains("shop-1"));
    assert!(!app.show().contains("shop-1"));
}

#[gpui_kit::test]
fn returning_from_map_keeps_a_status_without_repeating_an_arrival(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &SOME);
    let presses = Presses::default();
    let normal = announced(&app.tree());
    let rows = vec![notice(1), notice(2)];
    let first = announced(&show(&mut app, rows.clone(), true, &presses));
    assert_eq!(first.matches("is at the gate").count(), 2);
    assert_eq!(announced(&app.tree()), first);
    app.click("go-map");
    assert_eq!(app.focused(), "Map");
    let back = app.keys("home enter");
    assert_eq!(app.focused(), "Now");
    assert!(button(&back, "Review request"));
    let status = announced(&back);
    assert_eq!(status, "Review request available.");
    assert_eq!(announced(&show(&mut app, rows, true, &presses)), status);
    assert_eq!(app.focused(), "Now");

    // Only the new request arrived while the owner was away.
    app.click("go-map");
    let map = show(&mut app, vec![notice(2), notice(3)], true, &presses);
    assert_eq!(app.focused(), "Map");
    let new = announced(&map);
    assert!(new.contains("2 waiting requests"));
    assert!(new.contains("shop-3") && !new.contains("shop-2"), "{new}");
    assert_eq!(new.matches("is at the gate").count(), 1);
    assert_eq!(announced(&app.tree()), new);
    assert_eq!(announced(&app.click("go-now")), "Review request available.");
    assert_eq!(app.focused(), "Now");
    assert!(presses.borrow().is_empty());
    assert_eq!(announced(&show(&mut app, vec![], true, &presses)), normal);
    app.click("go-map");
    assert_eq!(announced(&app.click("go-now")), normal);
}

#[gpui_kit::test]
fn a_changed_notice_does_not_repeat_a_request(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &SOME);
    let presses = Presses::default();
    let first = show(&mut app, vec![notice(1)], true, &presses);
    assert!(announced(&first).contains("shop-1"));
    app.act(|view, _, cx| {
        view.restricted = true;
        view.detail = "Sample restriction.".into();
        cx.notify();
    });
    let next = announced(&app.tree());
    assert!(next.contains("Sample restriction"));
    assert!(!next.contains("shop-1"), "{next}");
    let removed = announced(&app.show());
    assert_eq!(removed, "Review request available.");
    assert_eq!(announced(&app.tree()), removed);
    let new = announced(&show(&mut app, vec![notice(1), notice(2)], true, &presses));
    assert!(new.contains("shop-2") && !new.contains("shop-1"), "{new}");
    assert!(!new.contains(&removed));
}

#[gpui_kit::test]
fn returning_to_last_known_requests_never_offers_review(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &SOME);
    let presses = Presses::default();
    show(&mut app, vec![notice(1)], true, &presses);
    app.receive(lost(), Default::default());
    app.show();
    app.click("go-map");
    let back = app.click("go-now");
    assert!(!button(&back, "Review request"));
    let old = announced(&back);
    assert!(old.contains("Last known requests."), "{old}");
    assert!(!old.contains("Review request") && !old.contains("shop-1"));

    let fresh = show(&mut app, vec![notice(1)], true, &presses);
    assert_eq!(announced(&fresh), "Review request available.");
    assert_eq!(app.focused(), "Now");
    assert!(presses.borrow().is_empty());
}

#[gpui_kit::test]
fn a_last_known_arrival_waits_for_its_first_fresh_reading(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &SOME);
    let presses = Presses::default();
    show(&mut app, vec![notice(1)], true, &presses);
    let rows = vec![notice(1), notice(2)];
    let old = show(&mut app, rows.clone(), false, &presses);
    assert!(!announced(&old).contains("shop-"));
    let fresh = announced(&show(&mut app, rows.clone(), true, &presses));
    assert!(fresh.contains("shop-2"), "{fresh}");
    assert!(!fresh.contains("shop-1"));
    show(&mut app, rows.clone(), false, &presses);
    assert!(!announced(&show(&mut app, rows, true, &presses)).contains("shop-"));
}

#[gpui_kit::test]
fn releasing_a_key_after_changing_host_never_reviews_a_reused_id(cx: &mut TestAppContext) {
    use gpui_kit::{KeyDownEvent, KeyUpEvent, Keystroke, PlatformInput};
    let mut app = Frame::new(cx, &SOME);
    for tabs in ["tab tab tab", "tab tab tab tab"] {
        app.show();
        let first = Presses::default();
        let second = Presses::default();
        show(&mut app, vec![notice(1)], true, &first);
        app.focus_sidebar();
        app.keys(tabs);
        assert!(app.focused() == "Review request" || app.focused().contains("shop-1"));
        let key = Keystroke::parse("enter").unwrap();
        app.w.simulate_event(KeyDownEvent {
            keystroke: key.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        let view = app.view.clone();
        app.w.update(|window, cx| {
            view.update(cx, |view, cx| {
                view.replace(observe(Event::Authenticated(snapshot("Host B"))), cx);
                let presses = second.clone();
                view.show_waiting(
                    vec![notice(1)],
                    true,
                    move |id, _, _| presses.borrow_mut().push(id.into()),
                    cx,
                );
            });
            // The previous drawing may still be on screen.
            window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke: key }), cx);
        });
        app.tree();
        assert!(second.borrow().is_empty(), "The new host never got a press");
    }
}

#[gpui_kit::test]
fn a_queued_press_cannot_cross_hosts_even_if_the_id_is_reused(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &SOME);
    let first = Presses::default();
    let second = Presses::default();
    show(&mut app, vec![notice(1)], true, &first);
    let target = app.view.read_with(app.w, |view, cx| {
        let waiting = &view.first.read(cx).waiting;
        waiting.target(&waiting.rows[0])
    });
    app.act(|view, _, cx| view.replace(observe(Event::Authenticated(snapshot("Host B"))), cx));
    show(&mut app, vec![notice(1)], true, &second);
    app.act(|view, window, cx| {
        view.first
            .update(cx, |now, cx| now.review_press(&target, window, cx));
    });
    assert!(first.borrow().is_empty() && second.borrow().is_empty());
    app.click("review-request");
    assert_eq!(second.take(), ["private-id-1"]);
}

#[gpui_kit::test]
fn a_day_long_project_request_names_tomorrow_in_all_three_places(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &SOME);
    let mut project = notice(1);
    project.asking = Asking::OpenProject;
    project.ends = at(1_799_000_000 + 86_400);
    let tree = show(&mut app, vec![project], true, &Presses::default());
    let sentence = labels(&tree, "Group")
        .into_iter()
        .find(|line| line.starts_with("It wants to open a project."))
        .unwrap();
    assert!(sentence.ends_with(" tomorrow."), "{sentence}");
    assert!(announced(&tree).contains(&sentence));
    assert!(
        labels(&tree, "Button")
            .iter()
            .any(|row| row.contains(" tomorrow, Needs you"))
    );
}

#[test]
fn deadlines_use_the_local_calendar_across_midnight_and_new_year() {
    // 31 December 2026, 16:59 UTC. Two minutes later is the next day in +07.
    let now = at(1_798_736_340);
    let local = |hours| {
        jiff::Timestamp::try_from(now)
            .unwrap()
            .to_zoned_datetime(TimeZone::fixed(jiff::tz::offset(hours)))
    };
    let mut request = notice(1);
    request.ends = now + std::time::Duration::from_secs(120);
    assert_eq!(request.deadline(Some(&local(0))), "17:01");
    assert_eq!(request.deadline(Some(&local(7))), "00:01 tomorrow");
    let delay = |hours| next_delay(now, request.ends, local(hours).time_zone().clone());
    assert_eq!(delay(0).as_secs(), 120);
    assert_eq!(delay(7).as_secs(), 60);
    request.ends += std::time::Duration::from_secs(86_400);
    assert_eq!(request.deadline(Some(&local(7))), "00:01 on 2 January 2027");
    assert_eq!(request.deadline(None), "an unknown time");
}

#[gpui_kit::test]
fn releasing_a_pointer_after_reordering_cannot_review_a_different_request(cx: &mut TestAppContext) {
    use gpui_kit::MouseButton;
    let mut app = Frame::new(cx, &SOME);
    let presses = Presses::default();
    for id in ["waiting-0", "review-request"] {
        show(&mut app, vec![notice(2)], true, &presses);
        let point = app.area(id).center();
        app.w
            .simulate_mouse_down(point, MouseButton::Left, Default::default());
        show(&mut app, vec![notice(2), notice(1)], true, &presses);
        assert!(app.area(id).contains(&point));
        app.w
            .simulate_mouse_up(point, MouseButton::Left, Default::default());
        app.tree();
        assert!(presses.borrow().is_empty(), "{id} opened the replacement");
        app.click(id);
        assert_eq!(presses.take(), ["private-id-1"]);
    }
}

#[gpui_kit::test]
fn releasing_a_pointer_on_a_redrawn_host_cannot_review_a_reused_id(cx: &mut TestAppContext) {
    use gpui_kit::MouseButton;
    let mut app = Frame::new(cx, &SOME);
    let presses = Presses::default();
    for (id, host) in [("waiting-0", "Host B"), ("review-request", "Host C")] {
        show(&mut app, vec![notice(1)], true, &presses);
        let point = app.area(id).center();
        app.w
            .simulate_mouse_down(point, MouseButton::Left, Default::default());
        app.act(|view, _, cx| {
            view.replace(observe(Event::Authenticated(snapshot(host))), cx);
            let presses = presses.clone();
            view.show_waiting(
                vec![notice(1)],
                true,
                move |id, _, _| presses.borrow_mut().push(id.into()),
                cx,
            );
        });
        app.tree();
        assert!(app.area(id).contains(&point));
        app.w
            .simulate_mouse_up(point, MouseButton::Left, Default::default());
        app.tree();
        assert!(presses.borrow().is_empty(), "{id} opened the replacement");
        app.click(id);
        assert_eq!(presses.take(), ["private-id-1"]);
    }
}

#[gpui_kit::test]
fn a_review_callback_can_replace_the_waiting_list(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &SOME);
    for id in ["review-request", "waiting-0"] {
        app.act(|view, _, cx| {
            let owner = cx.weak_entity();
            view.show_waiting(
                vec![notice(1)],
                true,
                move |id, _, cx| {
                    assert_eq!(id, "private-id-1");
                    owner
                        .update(cx, |view, cx| {
                            view.show_waiting(vec![], true, |_, _, _| {}, cx)
                        })
                        .unwrap();
                },
                cx,
            );
        });
        app.tree();
        assert!(!app.click(id).contains("Review request"));
    }
}

#[gpui_kit::test]
fn an_earlier_arrival_keeps_button_focus_but_cancels_a_held_key(cx: &mut TestAppContext) {
    use gpui_kit::{KeyDownEvent, KeyUpEvent, Keystroke};
    let mut app = Frame::new(cx, &SOME);
    let presses = Presses::default();
    show(&mut app, vec![notice(2)], true, &presses);
    app.focus_sidebar();
    app.keys("tab tab tab");
    assert_eq!(app.focused(), "Review request");
    let key = Keystroke::parse("enter").unwrap();
    app.w.simulate_event(KeyDownEvent {
        keystroke: key.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    show(&mut app, vec![notice(2), notice(1)], true, &presses);
    assert_eq!(app.focused(), "Review request");
    app.w.simulate_event(KeyUpEvent { keystroke: key });
    app.tree();
    assert!(presses.borrow().is_empty());
    app.keys("enter");
    assert_eq!(presses.take(), ["private-id-1"]);
}

#[gpui_kit::test]
fn deadlines_remove_current_and_last_known_rows_without_another_read(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &SOME);
    let presses = Presses::default();
    show(&mut app, vec![notice(0), notice(1)], true, &presses);
    let first = app.wait_until(60);
    assert!(!first.contains("shop-0"));
    assert!(first.contains("shop-1"));
    app.click("review-request");
    assert_eq!(presses.take(), ["private-id-1"]);
    let last = show(&mut app, vec![notice(0), notice(1)], false, &presses);
    assert!(!last.contains("shop-0"));
    assert!(last.contains("shop-1"));
    assert!(!app.wait_until(120).contains("In progress"));
    assert!(!show(&mut app, vec![notice(1)], true, &presses).contains("Review request"));
}

#[gpui_kit::test]
fn an_other_client_uses_the_single_shared_access_when_every_agent_is_connected(
    cx: &mut TestAppContext,
) {
    let mut app = Frame::with(cx, &SOME, &Agent::ALL);
    let mut other = notice(1);
    other.agent = Agent::Other;
    let shown = show(&mut app, vec![other], true, &Presses::default());
    assert!(shown.contains("3 agents with access"));
    assert_eq!(heading(&shown), "Another MCP client is at the gate");
    assert!(shown.contains("Another MCP client is at the gate."));
    assert!(!shown.contains("Other MCP client is at the gate."));
    assert!(app.find("spot-agent-2").is_some());
    assert!(app.find("spot-agent-3").is_none());
}

#[gpui_kit::test]
fn a_redraw_after_sleep_drops_expired_rows_before_the_timer_runs(cx: &mut TestAppContext) {
    use std::cell::Cell;
    thread_local! { static SECOND: Cell<u64> = const { Cell::new(1_799_000_000) }; }
    fn clock() -> SystemTime {
        at(SECOND.get())
    }
    let mut app = Frame::new(cx, &SOME);
    app.act(|view, _, _| view.use_clock(clock));
    let presses = Presses::default();
    show(&mut app, vec![notice(0), notice(1)], true, &presses);
    // Only wall time changed. The executor has not advanced.
    SECOND.set(1_799_000_060);
    let next = app.tree();
    assert!(!next.contains("shop-0"));
    assert!(next.contains("shop-1"));
    app.click("review-request");
    assert_eq!(presses.take(), ["private-id-1"]);
    // Activation also rechecks time while Now is offscreen.
    app.click("go-map");
    app.w.deactivate_window();
    SECOND.set(1_799_000_120);
    app.w.update(|window, _| window.activate_window());
    app.w.run_until_parked();
    app.act(|view, _, cx| assert!(view.first.read(cx).waiting.rows.is_empty()));
    let done = app.click("go-now");
    assert!(!done.contains("Review request"));
    assert!(!done.contains("In progress"));
}

#[gpui_kit::test]
fn a_queued_review_rechecks_the_host_and_clock_after_the_press(cx: &mut TestAppContext) {
    use std::cell::Cell;
    thread_local! { static SECOND: Cell<u64> = const { Cell::new(1_799_000_000) }; }
    fn clock() -> SystemTime {
        at(SECOND.get())
    }
    let mut app = Frame::new(cx, &SOME);
    app.act(|view, _, _| view.use_clock(clock));
    let presses = Presses::default();
    for switch in [true, false] {
        show(&mut app, vec![notice(1)], true, &presses);
        app.act(|view, window, cx| {
            view.first.update(cx, |now, cx| {
                let target = now.waiting.target(&now.waiting.rows[0]);
                now.review_press(&target, window, cx);
            });
            if switch {
                view.replace(observe(Event::Authenticated(snapshot("Host B"))), cx);
                let presses = presses.clone();
                view.show_waiting(
                    vec![notice(1)],
                    true,
                    move |id, _, _| presses.borrow_mut().push(id.into()),
                    cx,
                );
            } else {
                SECOND.set(1_799_000_120);
            }
        });
        let shown = app.tree();
        assert_eq!(button(&shown, "Review request"), switch);
        assert!(presses.borrow().is_empty());
    }
}

fn check_focus_after_clock_jump(cx: &mut TestAppContext, rows: Vec<WaitingRequest>, review: bool) {
    use gpui_kit::{KeyDownEvent, KeyUpEvent, Keystroke};
    use std::cell::Cell;
    thread_local! { static SECOND: Cell<u64> = const { Cell::new(1_799_000_000) }; }
    fn clock() -> SystemTime {
        at(SECOND.get())
    }
    SECOND.set(1_799_000_000);
    let mut app = Frame::new(cx, &SOME);
    app.act(|view, _, _| view.use_clock(clock));
    let presses = Presses::default();
    let remaining = rows.len() > 1;
    show(&mut app, rows, true, &presses);
    app.focus_sidebar();
    app.keys("tab tab tab");
    assert_eq!(app.focused(), "Review request");
    if !review {
        app.keys("tab");
        assert!(app.focused().contains("shop-0"));
    }
    let key = Keystroke::parse("enter").unwrap();
    app.w.simulate_event(KeyDownEvent {
        keystroke: key.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    // The clock jumped before the timer could return focus to Now.
    SECOND.set(1_799_000_060);
    let shown = app.tree();
    assert!(!shown.contains("shop-0"));
    assert_eq!(shown.contains("shop-1"), remaining);
    assert_eq!(button(&shown, "Review request"), remaining);
    assert_eq!(app.focused(), "Now");
    app.w.simulate_event(KeyUpEvent { keystroke: key });
    app.keys("enter");
    assert!(presses.borrow().is_empty());
    if remaining {
        app.keys("tab tab tab enter");
        assert_eq!(presses.take(), ["private-id-1"]);
    }
}

#[gpui_kit::test]
fn a_clock_jump_past_the_selected_request_returns_focus_to_now(cx: &mut TestAppContext) {
    check_focus_after_clock_jump(cx, vec![notice(0), notice(1)], false);
}

#[gpui_kit::test]
fn a_clock_jump_past_the_last_row_returns_focus_to_now(cx: &mut TestAppContext) {
    check_focus_after_clock_jump(cx, vec![notice(0)], false);
}

#[gpui_kit::test]
fn a_clock_jump_past_the_last_request_returns_review_focus_to_now(cx: &mut TestAppContext) {
    check_focus_after_clock_jump(cx, vec![notice(0)], true);
}

#[gpui_kit::test]
fn midnight_retires_tomorrow_without_repeating_the_request(cx: &mut TestAppContext) {
    use std::{cell::Cell, time::Duration};
    thread_local! { static CLOCK: Cell<SystemTime> = const { Cell::new(SystemTime::UNIX_EPOCH) }; }
    fn clock() -> SystemTime {
        CLOCK.get()
    }
    let mut app = Frame::new(cx, &SOME);
    let before = jiff::civil::date(2027, 1, 3)
        .at(23, 59, 0, 0)
        .to_zoned_datetime(TimeZone::system())
        .unwrap();
    CLOCK.set(before.timestamp().try_into().unwrap());
    app.act(|view, _, _| view.use_clock(clock));
    let mut row = notice(1);
    row.ends = clock() + Duration::from_secs(120);
    let presses = Presses::default();
    let arrival = announced(&show(&mut app, vec![row], true, &presses));
    assert!(arrival.contains("00:01 tomorrow."), "{arrival}");
    assert_eq!(announced(&app.tree()), arrival);
    CLOCK.set(clock() + Duration::from_secs(60));
    app.w.executor().advance_clock(Duration::from_secs(60));
    let shown = app.tree();
    assert!(shown.contains("The request ends at 00:01."));
    assert!(shown.contains("Ends at 00:01, Needs you"));
    assert_eq!(announced(&shown), "Review request available.");
    assert!(!shown.contains("tomorrow"));
    assert_eq!(announced(&app.tree()), announced(&shown));
}

#[gpui_kit::test]
fn a_changed_deadline_for_a_spoken_id_retires_the_old_announcement(cx: &mut TestAppContext) {
    use std::time::Duration;
    let mut app = Frame::new(cx, &SOME);
    let presses = Presses::default();
    let mut changed = notice(1);
    let first = announced(&show(&mut app, vec![changed.clone()], true, &presses));
    assert!(first.contains("shop-1"));
    changed.ends += Duration::from_secs(60);
    let updated = show(&mut app, vec![changed.clone()], true, &presses);
    assert!(!updated.contains(&first));
    assert_eq!(announced(&updated), "Review request available.");
    let next = announced(&show(
        &mut app,
        vec![changed.clone(), notice(3)],
        true,
        &presses,
    ));
    assert!(next.contains("shop-3") && !next.contains("shop-1"));
    let mut current = notice(3);
    current.asking = Asking::JoinProject("garden".into());
    let latest = show(&mut app, vec![changed, current], true, &presses);
    assert!(latest.contains("Join the garden project"));
    assert!(!latest.contains("shop-3"));
    assert_eq!(announced(&latest), "Review request available.");
}

#[gpui_kit::test]
fn only_a_changed_notice_accompanies_a_new_arrival(cx: &mut TestAppContext) {
    let mut app = Frame::new(cx, &SOME);
    let mut update = |detail: &str, count: usize| {
        app.act(|view, _, cx| {
            view.restricted = true;
            view.detail = detail.into();
            view.show_waiting((1..=count).map(notice).collect(), true, |_, _, _| {}, cx);
        });
        app.tree()
    };
    assert!(announced(&update("First restriction.", 0)).contains("First restriction."));
    let first = announced(&update("First restriction.", 1));
    assert!(!first.contains("First restriction.") && first.contains("shop-1"));
    let next = update("First restriction.", 2);
    assert!(next.contains("First restriction."));
    let new = announced(&next);
    assert!(new.contains("shop-2") && !new.contains("shop-1"));
    assert!(!new.contains("First restriction."), "{new}");
    assert_eq!(announced(&update("First restriction.", 2)), new);
    let both = announced(&update("New restriction.", 3));
    assert!(
        both.contains("New restriction.") && both.contains("shop-3"),
        "{both}"
    );
    assert!(!both.contains("shop-1") && !both.contains("shop-2"));
}

#[gpui_kit::test]
fn an_idle_page_rechecks_the_wall_clock_while_requests_wait(cx: &mut TestAppContext) {
    use std::{cell::Cell, time::Duration};
    thread_local! { static CLOCK: Cell<SystemTime> = const { Cell::new(SystemTime::UNIX_EPOCH) }; }
    fn clock() -> SystemTime {
        CLOCK.get()
    }
    let mut app = Frame::new(cx, &SOME);
    let noon = jiff::civil::date(2027, 1, 3)
        .at(12, 0, 0, 0)
        .to_zoned_datetime(TimeZone::system())
        .unwrap();
    CLOCK.set(noon.timestamp().try_into().unwrap());
    app.act(|view, _, _| view.use_clock(clock));
    let mut project = notice(1);
    project.asking = Asking::OpenProject;
    project.ends = clock() + Duration::from_secs(3600);
    let end = project.ends;
    show(&mut app, vec![project], true, &Presses::default());
    // With the wall clock held still, the timer parks again.
    app.w.executor().advance_clock(Duration::from_secs(60));
    app.w.run_until_parked();
    app.view.read_with(app.w, |view, cx| {
        assert_eq!(view.first.read(cx).waiting.rows.len(), 1)
    });
    CLOCK.set(end);
    // No activation, forced drawing or other update. Inspect the model itself.
    app.w.executor().advance_clock(Duration::from_secs(60));
    app.w.run_until_parked();
    app.view.read_with(app.w, |view, cx| {
        let waiting = &view.first.read(cx).waiting;
        assert!(waiting.rows.is_empty());
        assert!(waiting.deadline.is_none());
    });
}
