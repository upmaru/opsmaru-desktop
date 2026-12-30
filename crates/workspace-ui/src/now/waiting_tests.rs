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
