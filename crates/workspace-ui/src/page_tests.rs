//! A page needs nothing of the frame but this connection. The two samples take
//! the places of Map and Find, which are free until those are ready.
use super::*;
use crate::{
    Workspace,
    sidebar::tests::App as Mac,
    tests::{announced, labels},
    theme,
};
use gpui_kit::{TestAppContext, px};
use observation::{InstanceState, Page};
use sample::{Over, Sample};

#[path = "page_sample.rs"]
mod sample;

const LIST: [(&str, &str); 2] = [("api", "db"), ("web", "shop")];

/// The app with the sample as its page.
fn with_page(app: &mut Mac) -> Entity<Sample> {
    let mut page = None;
    app.act(|view, window, cx| {
        let facts = view.facts(cx);
        let sample = cx.new(|cx| Sample::new(facts, cx));
        Workspace::listen(&sample, window, cx);
        view.map = Some(Rc::new(sample.clone()));
        page = Some(sample);
        cx.notify();
    });
    app.click("go-map");
    page.unwrap()
}

fn with_over(app: &mut Mac) {
    app.act(|view, window, cx| {
        let facts = view.facts(cx);
        let over = cx.new(|cx| Over::new(facts, cx));
        Workspace::listen(&over, window, cx);
        view.find = Some(Rc::new(over));
        cx.notify();
    });
}

fn find(app: &mut Mac) -> String {
    app.act(|view, window, cx| view.open_find(window, cx));
    app.tree()
}

#[gpui_kit::test]
fn a_page_brings_its_title_controls_and_words(cx: &mut TestAppContext) {
    let mut app = Mac::new(cx, &LIST);
    let page = with_page(&mut app);
    let shown = app.tree();
    assert_eq!(app.place(), Place::Map);
    assert!(labels(&shown, "Heading").contains(&"Sample".into()));
    assert!(labels(&shown, "Label").contains(&"2 instances".into()));
    assert!(labels(&shown, "Button").contains(&"More".into()));
    assert_eq!(announced(&shown), "Nothing extra.");
    // A press changes the page, and the frame draws and says it.
    let shown = app.click("sample-more");
    assert!(labels(&shown, "Button").contains(&"Extra".into()));
    assert_eq!(announced(&shown), "The extra button shows.");
    // New facts reach the page by themselves.
    let shown = app.only(InstanceState::NotConnected);
    assert!(labels(&shown, "Label").contains(&"0 instances".into()));
    let heard = page.read_with(app.w, |page, _| page.heard.clone());
    assert_eq!(heard, ["opened"]);
}

#[gpui_kit::test]
fn a_page_keeps_the_focus_when_a_control_goes(cx: &mut TestAppContext) {
    let mut app = Mac::new(cx, &LIST);
    with_page(&mut app);
    // The owner chose the page, and it had something for the focus.
    assert_eq!(app.focused(), "Requests");
    app.click("sample-more");
    // Tab goes from the bar into the page.
    app.keys("tab");
    assert_eq!(app.focused(), "Requests");
    app.keys("tab");
    assert_eq!(app.focused(), "Extra");
    // The button takes itself away.
    app.keys("enter");
    assert_eq!(app.focused(), "More");
}

#[gpui_kit::test]
fn a_page_takes_the_focus_only_while_it_waits(cx: &mut TestAppContext) {
    for moves in [false, true] {
        let mut app = Mac::new(cx, &LIST);
        app.only(InstanceState::NotConnected);
        with_page(&mut app);
        assert_eq!(app.focused(), "Map");
        if moves {
            app.keys("down");
        }
        app.show();
        let expected = if moves { "History" } else { "Requests" };
        assert_eq!(app.focused(), expected, "{moves}");
    }
}

#[gpui_kit::test]
fn a_page_asks_the_frame_and_gets_the_keys(cx: &mut TestAppContext) {
    let mut app = Mac::new(cx, &LIST);
    let page = with_page(&mut app);
    // This key is for the page also while the sidebar has the focus.
    app.focus_sidebar();
    app.keys("x");
    assert!(page.read_with(app.w, |page, _| page.shows_extra));
    // Escape closes what is open on the page, and then goes up.
    app.keys("escape");
    assert!(!page.read_with(app.w, |page, _| page.shows_extra));
    assert_eq!(app.place(), Place::Map);
    app.keys("escape");
    assert_eq!(app.place(), Place::Now);
    // Back on it, a button leads to another page.
    app.click("go-map");
    app.click("sample-go");
    assert_eq!(app.place(), Place::History);
    let heard = page.read_with(app.w, |page, _| page.heard.clone());
    assert_eq!(heard, ["opened", "closed", "opened", "closed"]);
    // A page that is not open gets no keys.
    app.keys("x");
    assert!(!page.read_with(app.w, |page, _| page.shows_extra));
}

#[gpui_kit::test]
fn every_wish_reaches_the_app(cx: &mut TestAppContext) {
    let mut app = Mac::new(cx, &LIST);
    let page = with_page(&mut app);
    let ask = |app: &mut Mac, ask: Ask| {
        page.update(app.w, |_, cx| cx.emit(ask));
        app.tree()
    };
    app.only(InstanceState::NotConnected);
    ask(&mut app, Ask::Connect);
    assert_eq!(app.connects.get(), 1);
    app.show();
    ask(&mut app, Ask::TryAgain);
    assert_eq!(app.retries.get(), 1);
    ask(&mut app, Ask::Focus);
    assert_eq!(app.focused(), "Map");
    for wish in [Ask::ConnectAgent, Ask::Agent(Agent::ClaudeCode)] {
        ask(&mut app, wish);
        assert!(app.find("ready").is_some());
        app.click("ready-done");
    }
    // Nothing happens for a wish that cannot come true.
    ask(&mut app, Ask::Go(Place::NewInstance));
    assert_eq!(app.place(), Place::Map);
    let first = app.roster.snapshot().rows[0].clone();
    ask(&mut app, Ask::Go(Place::Instance(first.clone())));
    assert_eq!(app.place(), Place::Project("api".into()));
    assert_eq!(app.visits.borrow().last(), Some(&Some(first.key())));
    // From an open instance to another one.
    let second = app.roster.snapshot().rows[1].clone();
    ask(&mut app, Ask::Go(Place::Instance(second.clone())));
    assert_eq!(app.place(), Place::Project("web".into()));
    assert_eq!(app.visits.borrow().last(), Some(&Some(second.key())));
    let visits = app.visits.borrow().len();
    ask(&mut app, Ask::Go(Place::Instance(second)));
    assert_eq!(app.visits.borrow().len(), visits, "It is open already");
}

#[gpui_kit::test]
fn a_page_may_reach_behind_the_bar(cx: &mut TestAppContext) {
    let mut app = Mac::new(cx, &LIST);
    let page = with_page(&mut app);
    let (below, bar) = (app.area("sample"), app.area("title-bar"));
    assert_eq!(below.top(), bar.bottom());
    page.update(app.w, |page, cx| {
        page.behind = true;
        cx.notify();
    });
    app.tree();
    let behind = app.area("sample");
    assert_eq!(app.area("title-bar"), bar);
    assert_eq!(behind.top(), bar.top());
    assert_eq!(behind.bottom(), below.bottom());
    assert_eq!(
        (behind.left(), behind.right()),
        (below.left(), below.right())
    );
    // A press on the bar is not for what lies behind it, and Tab still comes
    // to the bar first.
    app.click("sample-more");
    assert_eq!(app.place(), Place::Map);
    assert!(page.read_with(app.w, |page, _| page.shows_extra));
    app.keys("tab");
    assert_eq!(app.focused(), "Requests");
}

/// The test platform cannot move a window and panics when it is asked to.
#[cfg(all(target_os = "macos", debug_assertions))]
#[gpui_kit::test]
#[should_panic(expected = "not implemented")]
fn the_empty_bar_moves_the_window_also_over_a_page(cx: &mut TestAppContext) {
    let mut app = Mac::new(cx, &LIST);
    let page = with_page(&mut app);
    page.update(app.w, |page, cx| {
        page.behind = true;
        cx.notify();
    });
    app.tree();
    let bar = app.area("title-bar");
    let at = gpui_kit::point(bar.left() + px(400.), bar.center().y);
    let left = gpui_kit::MouseButton::Left;
    app.w.simulate_mouse_down(at, left, Default::default());
    let to = at + gpui_kit::point(px(2.), px(0.));
    app.w
        .simulate_mouse_move(to, Some(left), Default::default());
}

#[gpui_kit::test]
fn the_frame_scrolls_a_long_page(cx: &mut TestAppContext) {
    let mut app = Mac::new(cx, &LIST);
    let page = with_page(&mut app);
    page.update(app.w, |page, cx| {
        page.tall = true;
        cx.notify();
    });
    app.tree();
    let offset = |app: &mut Mac| app.view.read_with(app.w, |view, _| view.scroll.offset().y);
    app.keys("pagedown");
    assert!(offset(&mut app) < px(-theme::HEADER));
    app.keys("home");
    assert_eq!(offset(&mut app), px(0.));
}

#[gpui_kit::test]
fn what_lies_over_a_page_has_the_words_and_the_keys(cx: &mut TestAppContext) {
    let mut app = Mac::new(cx, &LIST);
    let page = with_page(&mut app);
    with_over(&mut app);
    assert!(labels(&app.tree(), "Button").contains(&"Find".into()));
    assert!(app.find("over").is_none());
    app.click("sample-more");
    let shown = find(&mut app);
    assert!(app.find("over").is_some());
    assert_eq!(announced(&shown), "Over the page.");
    // The page below hears nothing, and goes nowhere.
    app.keys("pagedown");
    assert!(page.read_with(app.w, |page, _| page.shows_extra));
    let shown = app.keys("escape");
    assert!(app.find("over").is_none());
    assert_eq!(announced(&shown), "The extra button shows.");
    assert_eq!(app.focused(), "More");
    assert_eq!(app.place(), Place::Map);
    // It leads on to what it found.
    find(&mut app);
    app.keys("enter");
    assert_eq!(app.place(), Place::Project("api".into()));
    assert!(app.find("over").is_none());
    assert_eq!(app.focused(), "Back to api");
}

#[gpui_kit::test]
fn the_sample_is_not_in_the_app(cx: &mut TestAppContext) {
    let mut app = Mac::new(cx, &LIST);
    let shown = app.tree();
    assert!(!shown.contains("Find") && !shown.contains("Sample"));
    let pages = app.view.read_with(app.w, |view, _| view.pages());
    assert_eq!(
        pages,
        [Page::Now, Page::Map, Page::Instances, Page::History]
    );
}
