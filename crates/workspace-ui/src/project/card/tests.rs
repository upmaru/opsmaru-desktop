//! Every project and agent here is invented. Nothing is sent: a host in the
//! test counts what the card hands over.
use super::*;
use crate::tests::{activate, announced, labels, nodes, tree};
use Agent::{ClaudeCode, Codex, Other};
use gpui_kit::{
    Bounds, ClipboardItem, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Pixels, TestAppContext,
    VisualTestContext, base::Root, px, size,
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    future::poll_fn,
    task::{Poll, Waker},
};

const GIB: u64 = 1 << 30;
const ALL: [(Agent, Access); 3] = [
    (ClaudeCode, Access::Changes),
    (Codex, Access::Changes),
    (Other, Access::LookOnly),
];

fn shop() -> Project {
    Project {
        id: "first".into(),
        name: "shop".into(),
        source: Some(Source::Repository("acme/shop".into())),
        containers: Some(vec!["web-build".into(), "postgres".into()]),
        memory: Some(3 * GIB),
        disk: Some(20 * GIB),
        waiting: 1,
        agents: vec![Member {
            agent: ClaudeCode,
            has_normal: true,
            waiting: Some(1),
        }],
    }
}

fn key(id: &str) -> Key {
    Key {
        id: id.into(),
        name: "shop".into(),
    }
}

fn face(question: Question) -> words::Face {
    words::face(&question, Some(Codex))
}

fn titles(face: &words::Face) -> Vec<&str> {
    face.points.iter().map(|point| &point.title[..]).collect()
}

// The address

#[test]
fn an_address_has_an_owner_and_a_name() {
    for text in [
        "acme/shop",
        " acme/shop\n",
        "Acme/Shop.git",
        "github.com/acme/shop",
        "git.example.com/team/web/shop",
        "acme/my_shop-2.0",
    ] {
        assert_eq!(address::read(text), Ok(text.trim()), "{text}");
    }
    for text in [
        "shop",
        "acme/",
        "/shop",
        "acme/../shop",
        "./shop",
        "git.example.com/shop",
        "git..com/acme/shop",
        "acme/.git",
    ] {
        assert_eq!(address::read(text), Err(Problem::Parts), "{text}");
    }
    for text in [
        "acme/shöp",
        "acme/my shop",
        "acme/shop~1",
        "acme/\u{202e}shop",
    ] {
        assert_eq!(address::read(text), Err(Problem::Characters), "{text}");
    }
    assert_eq!(address::read(" \n"), Err(Problem::Empty));
}

#[test]
fn what_can_have_a_password_in_it_is_a_link() {
    let long = "a".repeat(256);
    for text in [
        "https://user:secret@example.com/acme/shop",
        "https://example.com/acme/shop",
        "git@example.com:acme/shop.git",
        "ssh://git@example.com/acme/shop",
        "user:secret@example.com/acme/shop",
        "example.com:8443/acme/shop",
        "//example.com/acme/shop",
        "acme/shop?token=secret",
        "acme/shop#secret",
        "acme/shop&key=secret",
        "acme/%73hop",
        "acme\\shop",
        &long,
    ] {
        assert_eq!(address::read(text), Err(Problem::Link), "{text}");
    }
    for problem in [Problem::Link, Problem::Characters, Problem::Parts] {
        assert!(!words::problem(problem).contains("secret"));
    }
}

#[test]
fn the_same_repository_can_be_written_in_more_than_one_way() {
    assert!(address::same("acme/shop", "GitHub.com/Acme/shop.git"));
    assert!(!address::same("acme/shop", "git.example.com/acme/shop"));
    assert!(!address::same("acme/shop", "acme/webshop"));
}

// The words

#[test]
fn a_card_says_what_happens_to_the_containers() {
    let closes = face(Question::Close(shop()));
    assert_eq!(closes.title, "Close shop?");
    assert_eq!(
        titles(&closes),
        [
            "Its 2 containers stay",
            "Claude Code can’t see or use them any more",
            "The request for a container ends",
            "The name shop stays with acme/shop",
        ]
    );
    assert_eq!(
        closes.points[0].text,
        "They can go on using up to 3 GiB of memory and 20 GiB of disk"
    );
    let removes = face(Question::RemoveAgent(shop(), ClaudeCode));
    assert_eq!(removes.title, "Remove Claude Code from shop?");
    assert_eq!(
        titles(&removes),
        [
            "Claude Code can’t see or use shop any more",
            "The 2 containers there stay",
            "Its request for a container ends",
            "Its normal in shop is gone",
        ]
    );
    let adds = face(Question::AddAgent(shop()));
    assert_eq!(adds.main, "Add Codex");
    assert_eq!(
        adds.warning.unwrap().said(),
        "The agent could then see everything in shop. It has 2 containers: web-build and postgres. Claude Code uses it now."
    );
}

#[test]
fn a_card_says_only_what_is_known() {
    let mut project = shop();
    project.memory = None;
    project.waiting = 0;
    project.agents[0].waiting = Some(0);
    project.agents[0].has_normal = false;
    let closes = face(Question::Close(project.clone()));
    // One has no limit, so no number is true.
    assert_eq!(
        closes.points[0].text,
        "They can go on using memory and disk"
    );
    assert_eq!(closes.points.len(), 3);
    let removes = face(Question::RemoveAgent(project.clone(), ClaudeCode));
    assert_eq!(removes.points.len(), 2);

    // Two wait, and nobody knows whether one of them is from this agent.
    project.waiting = 2;
    project.agents[0].waiting = None;
    let removes = face(Question::RemoveAgent(project.clone(), ClaudeCode));
    assert_eq!(removes.points.len(), 2);
    let closes = face(Question::Close(project.clone()));
    assert_eq!(titles(&closes)[2], "The 2 requests for containers end");
    project.waiting = 0;

    project.containers = None;
    let adds = face(Question::AddAgent(project.clone()));
    assert_eq!(adds.warning.unwrap().text, "Claude Code uses it now.");
    assert_eq!(
        titles(&face(Question::Close(project.clone())))[0],
        "Its containers stay"
    );

    project.containers = Some(Vec::new());
    let closes = face(Question::Close(project.clone()));
    assert_eq!(
        titles(&closes),
        [
            "Claude Code can’t use it any more",
            "The name shop stays with acme/shop",
        ]
    );
    assert_eq!(closes.picture, crate::card::picture::Picture::Place);

    project.source = Some(Source::Folder("notes".into()));
    let changes = face(Question::Repository(project.clone()));
    assert_eq!(changes.about, "It has a folder and no repository now");
    let closes = face(Question::Close(project));
    assert_eq!(
        titles(&closes)[1],
        "The name shop stays with the folder notes"
    );
}

#[test]
fn many_names_and_requests_stay_short() {
    let mut project = shop();
    let names = ["a", "b", "c\u{202e}", "d", "e"].map(String::from);
    project.containers = Some(names.into());
    project.waiting = 3;
    project.agents.push(Member {
        agent: Codex,
        has_normal: false,
        waiting: Some(2),
    });
    let adds = face(Question::AddAgent(project.clone()));
    assert_eq!(
        adds.warning.unwrap().text,
        "It has 5 containers: a, b, c and 2 more. Claude Code and Codex use it now."
    );
    let closes = face(Question::Close(project));
    assert_eq!(titles(&closes)[2], "The 3 requests for containers end");
}

/// A text with a repository or the name of a container must reach no log, so
/// these types cannot be printed. This does not compile if one of them can.
#[test]
fn private_text_cannot_be_printed() {
    trait Quiet<Marker> {
        fn holds() {}
    }
    struct Printed;
    impl<T: ?Sized> Quiet<()> for T {}
    impl<T: ?Sized + std::fmt::Debug> Quiet<Printed> for T {}
    <Project as Quiet<_>>::holds();
    <Question as Quiet<_>>::holds();
    <Wish as Quiet<_>>::holds();
    <Outcome as Quiet<_>>::holds();
    <Key as Quiet<_>>::holds();
    <Left as Quiet<_>>::holds();
}

/// The shared palette has no colors for a question.
#[test]
fn the_empty_place_has_the_colors_of_the_tokens() {
    let tokens = include_str!("../../../assets/tokens.json");
    let tokens: serde_json::Value = serde_json::from_str(tokens).unwrap();
    let tokens = tokens["color"]["tokens"].as_array().unwrap();
    let color = |name: &str, mode: &str| {
        let token = tokens.iter().find(|token| token["name"] == name).unwrap();
        let hex = token["value"][mode].as_str().unwrap();
        u32::from_str_radix(&hex[1..], 16).unwrap()
    };
    for (index, mode) in ["light", "dark"].into_iter().enumerate() {
        assert_eq!(crate::card::ASK[index].text, color("ask", mode));
        assert_eq!(crate::card::ASK[index].fill, color("ask-tint", mode));
    }
}

// The card

/// Answers that arrive when the test sends them.
#[derive(Default)]
struct Line(Rc<RefCell<(VecDeque<Outcome>, Option<Waker>)>>);

impl Line {
    fn send(&self, value: Outcome) {
        let mut line = self.0.borrow_mut();
        line.0.push_back(value);
        if let Some(waker) = line.1.take() {
            waker.wake();
        }
    }

    fn next(&self) -> Later<Outcome> {
        let line = self.0.clone();
        Box::pin(poll_fn(move |cx| {
            let mut line = line.borrow_mut();
            line.1 = Some(cx.waker().clone());
            line.0.pop_front().map_or(Poll::Pending, Poll::Ready)
        }))
    }
}

type Calls = Rc<RefCell<Vec<Wish>>>;

struct App<'a> {
    card: Entity<Card>,
    answers: Rc<Line>,
    sent: Calls,
    checked: Calls,
    left: Rc<RefCell<Vec<Left>>>,
    w: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, question: Question) -> Self {
        Self::with(cx, question, ALL.into())
    }

    fn with(cx: &'a mut TestAppContext, question: Question, access: Vec<(Agent, Access)>) -> Self {
        cx.update(crate::initialize);
        let answers = Rc::new(Line::default());
        let left: Rc<RefCell<Vec<Left>>> = Default::default();
        let (sent, checked) = (Calls::default(), Calls::default());
        let record = |calls: &Calls| -> Rc<dyn Fn(Wish) -> Later<Outcome>> {
            let (calls, answers) = (calls.clone(), answers.clone());
            Rc::new(move |wish| {
                calls.borrow_mut().push(wish);
                answers.next()
            })
        };
        let host = Host {
            send: record(&sent),
            check: record(&checked),
            confirms: true,
        };
        let (mut card, events) = (None, left.clone());
        let (_, w) = cx.add_window_view(|window, cx| {
            let new = cx.new(|cx| Card::new(question, access, host, window, cx));
            cx.subscribe(&new, move |_, _, left: &Left, _| {
                events.borrow_mut().push(left.clone());
            })
            .detach();
            card = Some(new.clone());
            Root::new(new, window, cx)
        });
        w.simulate_accessibility_activation();
        w.update(|window, _| window.activate_window());
        let mut app = Self {
            card: card.unwrap(),
            answers,
            sent,
            checked,
            left,
            w,
        };
        app.resize(1000., 900.);
        app
    }

    fn resize(&mut self, width: f32, height: f32) {
        self.w.simulate_resize(size(px(width), px(height)));
        // The second time with the line above the buttons, if it is there.
        self.tree();
        self.tree();
    }

    fn tree(&mut self) -> String {
        tree(self.w)
    }

    fn press(&mut self, keys: &str) {
        for key in keys.split_whitespace() {
            activate(self.w, key);
            self.tree();
        }
    }

    fn held(&mut self, key: &'static str) {
        let keystroke = Keystroke::parse(key).unwrap();
        self.w.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: true,
            prefer_character_input: false,
        });
        self.w.simulate_event(KeyUpEvent { keystroke });
        self.w.run_until_parked();
    }

    fn bounds(&mut self, name: &'static str) -> Option<Bounds<Pixels>> {
        self.tree();
        self.w.debug_bounds(name)
    }

    fn click(&mut self, name: &'static str) {
        let at = self.bounds(name).expect(name).center();
        self.w.simulate_click(at, Modifiers::default());
        self.tree();
    }

    fn answer(&mut self, outcome: Outcome) {
        self.answers.send(outcome);
        self.w.run_until_parked();
        self.tree();
    }

    fn focused(&mut self, handle: fn(&Card) -> &FocusHandle) -> bool {
        let card = self.card.clone();
        self.w
            .update(|window, cx| handle(card.read(cx)).is_focused(window))
    }

    fn in_field(&mut self) -> bool {
        let card = self.card.clone();
        self.w.update(|window, cx| {
            let field = card.read(cx).field.as_ref().unwrap();
            field.part.contains_focused(window, cx)
        })
    }

    fn update(&mut self, change: impl FnOnce(&mut Card, &mut Window, &mut Context<Card>)) {
        let card = self.card.clone();
        self.w
            .update(|window, cx| card.update(cx, |card, cx| change(card, window, cx)));
        self.tree();
    }

    fn pass(&mut self, time: Duration) {
        self.w.executor().advance_clock(time);
        self.w.run_until_parked();
        self.tree();
    }

    fn go_to_field(&mut self) {
        self.update(|card, window, cx| {
            let input = card.field.as_ref().unwrap().input.clone();
            input.update(cx, |input, cx| input.focus(window, cx));
        });
    }

    /// In place of what is in the field.
    fn type_in(&mut self, text: &str) {
        self.go_to_field();
        self.w.simulate_keystrokes("secondary-a backspace");
        self.w.simulate_input(text);
        self.tree();
    }

    fn paste(&mut self, text: &str) {
        self.go_to_field();
        self.w
            .write_to_clipboard(ClipboardItem::new_string(text.into()));
        self.w.simulate_keystrokes("secondary-v");
        self.tree();
    }

    fn text(&mut self) -> String {
        self.card.read_with(self.w, |card, cx| card.text(cx))
    }

    fn title(&mut self) -> String {
        let tree = self.tree();
        labels(&tree, "Heading")[0].clone()
    }

    fn buttons(&mut self) -> Vec<String> {
        let tree = self.tree();
        let mut buttons = labels(&tree, "Button");
        buttons.sort();
        buttons
    }

    fn sent(&self) -> usize {
        self.sent.borrow().len()
    }

    fn has_sent(&self, wish: Wish) -> bool {
        *self.sent.borrow() == [wish]
    }

    fn has_left(&self, left: Left) -> bool {
        *self.left.borrow() == [left]
    }
}

fn every_question() -> [Question; 5] {
    [
        Question::Open,
        Question::AddAgent(shop()),
        Question::RemoveAgent(shop(), ClaudeCode),
        Question::Repository(shop()),
        Question::Close(shop()),
    ]
}

#[gpui_kit::test]
fn every_card_starts_on_cancel_and_return_changes_nothing(cx: &mut TestAppContext) {
    for question in every_question() {
        let mut app = App::new(cx, question);
        assert!(app.focused(|card| &card.cancel));
        // The key that opened the card is still down.
        app.held("enter");
        app.held("space");
        assert!(app.left.borrow().is_empty());
        app.press("enter");
        assert!(app.has_left(Left::Closed));
        assert_eq!(app.sent(), 0);
    }
}

#[gpui_kit::test]
fn a_held_key_does_not_say_yes(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Close(shop()));
    app.press("tab");
    assert!(app.focused(|card| &card.main));
    app.held("enter");
    app.held("space");
    assert_eq!(app.sent(), 0);
}

#[gpui_kit::test]
fn escape_closes_every_card_also_from_the_field(cx: &mut TestAppContext) {
    for question in every_question() {
        let has_field = matches!(question, Question::Open | Question::Repository(_));
        let mut app = App::new(cx, question);
        app.press("escape");
        assert!(app.has_left(Left::Closed));
        if has_field {
            app.type_in("acme/billing");
            app.press("enter escape");
            assert_eq!(app.left.borrow().len(), 2);
        }
        assert_eq!(app.sent(), 0);
    }
}

#[gpui_kit::test]
fn a_press_beside_the_card_does_nothing(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Close(shop()));
    app.w
        .simulate_click(gpui_kit::point(px(5.), px(5.)), Modifiers::default());
    app.tree();
    assert!(app.left.borrow().is_empty() && app.sent() == 0);
    assert!(app.focused(|card| &card.cancel));
}

#[gpui_kit::test]
fn each_wish_goes_out_once_and_names_the_project(cx: &mut TestAppContext) {
    let project = || key("first");
    let wishes = [
        Wish::AddAgent {
            project: project(),
            agent: Codex,
        },
        Wish::RemoveAgent {
            project: project(),
            agent: ClaudeCode,
        },
        Wish::Close { project: project() },
    ];
    let questions = [
        Question::AddAgent(shop()),
        Question::RemoveAgent(shop(), ClaudeCode),
        Question::Close(shop()),
    ];
    for (question, wish) in questions.into_iter().zip(wishes) {
        let mut app = App::new(cx, question);
        for _ in 0..3 {
            app.click("project-card-main");
        }
        app.press("enter");
        app.click("project-card-cancel");
        assert!(app.has_sent(wish));
        assert!(app.left.borrow().is_empty());
        assert_eq!(announced(&app.tree()), words::SENDING);
        app.answer(Outcome::Done);
        assert!(app.has_left(Left::Closed));
    }
}

#[gpui_kit::test]
fn a_double_click_sends_once(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Close(shop()));
    let at = app.bounds("project-card-main").unwrap().center();
    // Nothing is drawn between the two.
    app.w.simulate_click(at, Modifiers::default());
    app.w.simulate_click(at, Modifiers::default());
    assert_eq!(app.sent(), 1);
}

#[gpui_kit::test]
fn what_was_sent_goes_on_without_the_card(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Close(shop()));
    app.click("project-card-main");
    app.press("escape");
    assert!(app.has_left(Left::Closed));
    assert_eq!(app.sent(), 1);
    assert!(app.checked.borrow().is_empty());
}

#[gpui_kit::test]
fn a_project_opens_with_the_keyboard_only(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Open);
    // Back over the agents to the field.
    app.press("shift-tab shift-tab");
    assert!(app.in_field());
    app.w.simulate_input("acme/billing");
    app.press("enter");
    assert_eq!(app.sent(), 0);
    // Tab stops once at the agents, and the arrows choose.
    app.press("tab");
    assert!(app.focused(|card| &card.choices[0]));
    app.press("down");
    assert!(app.focused(|card| &card.choices[1]));
    app.press("tab");
    assert!(app.focused(|card| &card.cancel));
    app.press("tab");
    assert!(app.focused(|card| &card.main));
    app.press("enter enter");
    assert!(app.has_sent(Wish::Open {
        repository: "acme/billing".into(),
        agent: Codex,
    }));
    let opened = Key {
        id: "new".into(),
        name: "billing".into(),
    };
    app.answer(Outcome::Opened(opened.clone()));
    assert!(app.has_left(Left::ForProject(opened)));
}

struct Behind(Entity<Card>, FocusHandle);

impl Render for Behind {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let control = gpui_kit::div().id("behind").track_focus(&self.1);
        gpui_kit::div()
            .size_full()
            .child(control)
            .child(self.0.clone())
    }
}

#[gpui_kit::test]
fn tab_does_not_leave_the_card(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Open);
    let card = app.card.clone();
    let behind = app.w.update(|window, cx| {
        let control = cx.focus_handle().tab_stop(true);
        let page = cx.new(|_| Behind(card.clone(), control.clone()));
        window.replace_root(cx, |window, cx| Root::new(page, window, cx));
        control
    });
    app.tree();
    app.update(|card, window, cx| card.focus_first(window, cx));
    for key in ["tab"; 6].into_iter().chain(["shift-tab"; 6]) {
        app.press(key);
        assert!(
            !app.w.update(|window, _| behind.is_focused(window)),
            "{key}"
        );
    }
}

#[gpui_kit::test]
fn a_link_does_not_stay_anywhere(cx: &mut TestAppContext) {
    for link in [
        "https://user:hunter2@example.com/acme/shop.git",
        "acme/shop?token=hunter2",
        "git@example.com:hunter2/shop",
    ] {
        let mut app = App::new(cx, Question::Open);
        app.type_in("acme/billing");
        // Over what was there.
        app.w.simulate_keystrokes("secondary-a");
        app.paste(link);
        assert_eq!(app.text(), "");
        let shown = app.tree();
        assert_eq!(announced(&shown), words::LINK);
        assert!(labels(&shown, "TextInput")[0].contains(words::LINK));
        assert!(!shown.contains("hunter2") && !shown.contains("example.com"));
        // It is not in the history of the field either, which goes on.
        assert!(app.in_field());
        app.w.simulate_keystrokes("secondary-z secondary-z");
        assert_eq!(app.text(), "");
        app.click("project-card-main");
        app.press("enter");
        assert_eq!(app.sent(), 0);
        // The message goes with the next address.
        app.type_in("acme/billing");
        let shown = app.tree();
        assert!(!shown.contains(words::LINK) && announced(&shown).is_empty());
        app.click("project-card-main");
        assert_eq!(app.sent(), 1);
    }
}

#[gpui_kit::test]
fn a_link_is_refused_for_a_new_repository_too(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Repository(shop()));
    assert_eq!(app.text(), "acme/shop");
    app.paste("https://user:hunter2@example.com/");
    assert_eq!(app.text(), "");
    assert!(!app.tree().contains("hunter2"));
    app.click("project-card-main");
    assert_eq!(app.sent(), 0);
}

#[gpui_kit::test]
fn an_address_with_a_host_goes_out_as_it_is(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Open);
    app.paste(" git.example.com/acme/billing\n");
    app.click("project-card-main");
    assert!(app.has_sent(Wish::Open {
        repository: "git.example.com/acme/billing".into(),
        agent: ClaudeCode,
    }));
}

#[gpui_kit::test]
fn an_address_that_is_not_complete_is_a_mistake_after_the_field(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Open);
    let parts = words::problem(Problem::Parts);
    app.type_in("acme");
    assert!(!app.tree().contains(parts));
    app.click("project-card-main");
    assert_eq!(app.sent(), 0);
    app.go_to_field();
    app.press("tab");
    assert_eq!(announced(&app.tree()), parts);
    // What can never be right says so at once.
    app.type_in("acme/my shop");
    assert_eq!(announced(&app.tree()), words::problem(Problem::Characters));
    app.click("project-card-main");
    assert_eq!(app.sent(), 0);
    app.type_in("acme/billing");
    assert!(announced(&app.tree()).is_empty());
}

#[gpui_kit::test]
fn an_address_that_macus_refuses_can_be_corrected(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Open);
    app.type_in("acme/billing");
    app.click("project-card-main");
    app.answer(Outcome::Refused);
    assert_eq!(announced(&app.tree()), words::REFUSED);
    assert!(app.in_field());
    assert_eq!(app.text(), "acme/billing");
    // Not the same again.
    app.pass(SETTLE);
    app.click("project-card-main");
    assert_eq!(app.sent(), 1);
    app.type_in("acme/bills");
    assert!(!app.tree().contains(words::REFUSED));
    app.click("project-card-main");
    assert_eq!(app.sent(), 2);
}

#[gpui_kit::test]
fn a_repository_that_has_a_project_leads_to_it(cx: &mut TestAppContext) {
    for question in [Question::Open, Question::Repository(shop())] {
        let mut app = App::new(cx, question);
        app.type_in("acme/billing");
        app.click("project-card-main");
        let there = Key {
            id: "other".into(),
            name: "bills".into(),
        };
        app.answer(Outcome::Exists(there.clone()));
        let says = "This repository already has the project bills.";
        assert_eq!(announced(&app.tree()), says);
        assert_eq!(app.buttons(), ["Cancel", words::SHOW]);
        // The second half of a double press is not one for the new button.
        app.click("project-card-main");
        assert!(app.left.borrow().is_empty());
        app.pass(SETTLE);
        app.click("project-card-main");
        assert!(app.has_left(Left::ForProject(there)));
        assert_eq!(app.sent(), 1);
        // Another address begins again.
        app.type_in("acme/web");
        assert!(!app.buttons().contains(&words::SHOW.to_owned()));
        app.click("project-card-main");
        assert_eq!(app.sent(), 2);
    }
}

#[gpui_kit::test]
fn without_an_agent_the_card_leads_to_connecting_one(cx: &mut TestAppContext) {
    let only = vec![ALL[0]];
    for (question, access) in [
        (Question::Open, Vec::new()),
        (Question::AddAgent(shop()), only),
    ] {
        let mut app = App::with(cx, question, access);
        assert!(app.focused(|card| &card.cancel));
        assert_eq!(app.buttons(), ["Cancel", words::CONNECT]);
        let shown = app.tree();
        assert!(labels(&shown, "TextInput").is_empty());
        assert!(labels(&shown, "RadioButton").is_empty());
        app.click("project-card-main");
        assert!(app.has_left(Left::ForAgents));
        assert_eq!(app.sent(), 0);
    }
}

#[gpui_kit::test]
fn only_agents_that_are_not_there_can_be_added(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::AddAgent(shop()));
    assert_eq!(
        labels(&app.tree(), "RadioButton"),
        [
            "Codex. Can ask for containers there",
            "Other MCP client. Can only look there",
        ]
    );
    app.click("choose-other");
    assert_eq!(app.buttons(), ["Add other client", "Cancel"]);
    app.click("project-card-main");
    assert!(app.has_sent(Wish::AddAgent {
        project: key("first"),
        agent: Other,
    }));
    // Nothing can be chosen while it is on its way.
    app.click("choose-codex");
    assert!(app.card.read_with(app.w, |card, _| card.chosen) == Some(Other));
}

#[gpui_kit::test]
fn a_new_repository_has_to_be_another_one(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Repository(shop()));
    app.click("project-card-main");
    app.type_in("github.com/acme/Shop");
    assert!(app.tree().contains(words::SAME));
    app.click("project-card-main");
    assert_eq!(app.sent(), 0);
    app.type_in("acme/webshop");
    app.click("project-card-main");
    assert!(app.has_sent(Wish::Repository {
        project: key("first"),
        repository: "acme/webshop".into(),
    }));
}

#[gpui_kit::test]
fn an_answer_that_is_not_confirmed_is_only_checked(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Close(shop()));
    app.click("project-card-main");
    app.answer(Outcome::Unknown);
    assert_eq!(app.title(), "Did shop close?");
    assert_eq!(app.buttons(), ["Check again", "Close"]);
    assert!(app.focused(|card| &card.close));
    assert_eq!(
        announced(&app.tree()),
        "Did shop close? Macus didn’t confirm it. Checking sends nothing again. It only asks what became of it."
    );
    app.click("project-card-check");
    app.click("project-card-check");
    assert_eq!((app.sent(), app.checked.borrow().len()), (1, 1));
    assert_eq!(announced(&app.tree()), words::CHECKING);
    app.answer(Outcome::Unknown);
    app.click("project-card-check");
    let asked = Wish::Close {
        project: key("first"),
    };
    assert!(app.checked.borrow().iter().all(|wish| *wish == asked));
    assert_eq!((app.sent(), app.checked.borrow().len()), (1, 2));
    // It never arrived, so the owner can decide again. The card does not.
    app.answer(Outcome::NotSent);
    assert_eq!(app.title(), "Close shop?");
    assert!(app.focused(|card| &card.cancel));
    assert_eq!(app.sent(), 1);
    app.pass(SETTLE);
    app.click("project-card-main");
    app.answer(Outcome::Done);
    assert_eq!(app.sent(), 2);
    assert!(app.has_left(Left::Closed));
}

/// The buttons are off while something is under way. The card does not rely on
/// that alone.
#[gpui_kit::test]
fn the_card_itself_sends_and_checks_once(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Close(shop()));
    app.update(|card, window, cx| {
        card.go(window, cx);
        card.go(window, cx);
    });
    assert_eq!(app.sent(), 1);
    app.answer(Outcome::Unknown);
    app.update(|card, window, cx| {
        card.check(window, cx);
        card.check(window, cx);
        card.go(window, cx);
    });
    assert_eq!((app.sent(), app.checked.borrow().len()), (1, 1));
}

/// Another agent than the one that was sent can be chosen meanwhile.
#[gpui_kit::test]
fn the_question_names_the_agent_that_was_sent(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::AddAgent(shop()));
    app.click("project-card-main");
    app.update(|card, window, cx| card.receive_access(vec![ALL[2]], window, cx));
    app.answer(Outcome::Unknown);
    assert_eq!(app.title(), "Did Codex get shop?");
}

#[gpui_kit::test]
fn without_touch_id_nothing_changes(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Open);
    app.type_in("acme/billing");
    app.click("project-card-main");
    app.answer(Outcome::NotConfirmed);
    assert_eq!(app.text(), "acme/billing");
    assert_eq!(app.title(), "Open a project");
    assert!(announced(&app.tree()).is_empty());
    assert!(app.left.borrow().is_empty());
    app.click("project-card-main");
    assert_eq!(app.sent(), 2);
}

#[gpui_kit::test]
fn a_change_shows_again_and_a_quick_yes_does_not_count(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Close(shop()));
    app.press("tab");
    // The same facts again are no change.
    app.update(|card, window, cx| card.receive(Some(shop()), window, cx));
    assert!(announced(&app.tree()).is_empty());
    assert!(app.focused(|card| &card.main));
    let mut project = shop();
    project.waiting = 2;
    app.update(|card, window, cx| card.receive(Some(project), window, cx));
    let shown = app.tree();
    assert!(announced(&shown).starts_with("This changed meanwhile."));
    assert!(shown.contains("The 2 requests for containers end"));
    assert!(app.focused(|card| &card.cancel));
    app.click("project-card-main");
    assert_eq!(app.sent(), 0);
    app.pass(SETTLE);
    app.click("project-card-main");
    assert_eq!(app.sent(), 1);
}

#[gpui_kit::test]
fn a_change_waits_for_the_answer_that_is_under_way(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Close(shop()));
    app.click("project-card-main");
    let mut project = shop();
    project.containers = Some(vec!["postgres".into()]);
    app.update(|card, window, cx| card.receive(Some(project), window, cx));
    assert_eq!(announced(&app.tree()), words::SENDING);
    app.answer(Outcome::NotSent);
    assert!(app.tree().contains("Its container stays"));
    app.click("project-card-main");
    assert_eq!(app.sent(), 1);
}

#[gpui_kit::test]
fn macus_can_answer_that_the_project_changed(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Close(shop()));
    app.click("project-card-main");
    app.answer(Outcome::Changed(Box::new(shop())));
    assert!(announced(&app.tree()).starts_with("This changed meanwhile."));
    app.click("project-card-main");
    assert_eq!(app.sent(), 1);
}

/// A yes was for one project, and must not reach another one with its name.
#[gpui_kit::test]
fn a_project_with_the_same_name_gets_nothing(cx: &mut TestAppContext) {
    let replacement = || Project {
        id: "second".into(),
        ..shop()
    };
    for question in every_question().into_iter().skip(1) {
        // It comes while the card is open.
        let mut app = App::new(cx, question.clone());
        app.update(|card, window, cx| card.receive(Some(replacement()), window, cx));
        assert_eq!(app.title(), "shop is another project now");
        assert_eq!(app.buttons(), ["Close"]);
        assert!(app.focused(|card| &card.close));
        app.update(|card, window, cx| card.go(window, cx));
        app.press("enter");
        assert_eq!(app.sent(), 0);
        assert!(app.has_left(Left::Closed));
    }
    // It comes while the wish is on its way, which names the first.
    let mut app = App::new(cx, Question::Close(shop()));
    app.click("project-card-main");
    app.update(|card, window, cx| card.receive(Some(replacement()), window, cx));
    app.answer(Outcome::Changed(Box::new(replacement())));
    assert_eq!(app.title(), "shop is another project now");
    assert!(app.has_sent(Wish::Close {
        project: key("first")
    }));
    // The same when the owner comes back from an answer that is not known.
    let mut app = App::new(cx, Question::Close(shop()));
    app.click("project-card-main");
    app.answer(Outcome::Unknown);
    app.update(|card, window, cx| card.receive(Some(replacement()), window, cx));
    app.click("project-card-check");
    app.answer(Outcome::NotSent);
    assert_eq!(app.title(), "shop is another project now");
    assert_eq!(app.sent(), 1);
}

#[gpui_kit::test]
fn a_project_or_agent_that_is_gone_leaves_only_close(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Repository(shop()));
    app.update(|card, window, cx| card.receive(None, window, cx));
    assert_eq!(app.title(), "shop isn’t there any more");
    assert_eq!(app.buttons(), ["Close"]);

    let mut app = App::new(cx, Question::Close(shop()));
    app.click("project-card-main");
    app.answer(Outcome::Gone);
    assert_eq!(app.title(), "shop isn’t there any more");

    let mut app = App::new(cx, Question::RemoveAgent(shop(), ClaudeCode));
    let mut project = shop();
    project.agents.clear();
    app.update(|card, window, cx| card.receive(Some(project), window, cx));
    assert_eq!(app.title(), "Claude Code isn’t in shop any more");
    assert_eq!(app.buttons(), ["Close"]);
    assert_eq!(app.sent(), 0);
}

#[gpui_kit::test]
fn an_agent_that_loses_its_access_is_not_chosen_any_more(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::AddAgent(shop()));
    app.click("project-card-main");
    app.answer(Outcome::NoAccess(Codex));
    assert_eq!(
        announced(&app.tree()),
        "Codex has no access any more. Nothing was changed."
    );
    assert_eq!(app.buttons(), ["Add other client", "Cancel"]);
    // A quick press was not for the other agent.
    app.click("project-card-main");
    assert_eq!(app.sent(), 1);

    let mut app = App::new(cx, Question::Open);
    app.type_in("acme/billing");
    app.update(|card, window, cx| card.receive_access(Vec::new(), window, cx));
    assert!(app.buttons().contains(&words::CONNECT.to_owned()));
    assert!(app.focused(|card| &card.cancel));
    // What the owner typed is still there if one comes back.
    app.update(|card, window, cx| card.receive_access(ALL.into(), window, cx));
    assert_eq!(app.text(), "acme/billing");
}

/// The button has a fingerprint only if macOS asks the owner after it.
#[gpui_kit::test]
fn taking_access_away_asks_for_no_fingerprint(cx: &mut TestAppContext) {
    let gives = [true, true, false, true, false];
    for (question, gives) in every_question().into_iter().zip(gives) {
        assert_eq!(question.gives_access(), gives);
        let mut app = App::new(cx, question);
        let with = app.bounds("project-card-main").unwrap().size.width;
        app.update(|card, _, cx| {
            card.host.confirms = false;
            cx.notify();
        });
        let without = app.bounds("project-card-main").unwrap().size.width;
        assert_eq!(with > without, gives);
    }
}

#[gpui_kit::test]
fn every_part_has_a_name(cx: &mut TestAppContext) {
    let expected = [
        "Open a project It starts empty.",
        "Add an agent to shop For acme/shop",
        "Remove Claude Code from shop? You can add it again later.",
        "Change the repository of shop For a repository that was renamed or moved",
        "Close shop? You can open it again later.",
    ];
    for (question, name) in every_question().into_iter().zip(expected) {
        let mut app = App::new(cx, question);
        let tree = app.tree();
        assert_eq!(labels(&tree, "Dialog"), [name]);
        let unnamed = nodes(&tree).into_iter().filter(|node| {
            let role = node["role"].as_str().unwrap_or_default();
            let named = [
                "Button",
                "Dialog",
                "Heading",
                "ListItem",
                "RadioButton",
                "RadioGroup",
                "TextInput",
            ];
            named.contains(&role) && node["label"].as_str().is_none_or(str::is_empty)
        });
        assert_eq!(unnamed.count(), 0, "{name}");
    }
    let mut app = App::new(cx, Question::Open);
    let tree = app.tree();
    assert_eq!(
        labels(&tree, "TextInput"),
        ["Repository. Macus names the project after the repository. The name stays."]
    );
    assert_eq!(labels(&tree, "RadioGroup"), ["Agent"]);
    assert_eq!(
        labels(&tree, "ListItem"),
        ["You still approve each container. Macus asks you every time."]
    );
}

#[gpui_kit::test]
fn a_result_is_announced_once(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Open);
    app.type_in("acme/billing");
    app.click("project-card-main");
    app.answer(Outcome::Exists(key("first")));
    let says = "This repository already has the project shop.";
    // There is one region for this, and it has the words once.
    assert_eq!(announced(&app.tree()), says);
    // Going around the card says nothing new.
    app.press("tab tab tab");
    assert_eq!(announced(&app.tree()), says);
}

#[gpui_kit::test]
fn only_the_middle_scrolls_in_a_small_window(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Question::Open);
    assert!(!app.card.read_with(app.w, |card, _| card.scrolls));
    for (width, height) in [(800., 540.), (420., 360.)] {
        app.resize(width, height);
        assert!(app.card.read_with(app.w, |card, _| card.scrolls));
        let window = Bounds::new(Default::default(), size(px(width), px(height)));
        for name in ["project-card-cancel", "project-card-main"] {
            let part = app.bounds(name).expect(name);
            assert!(part.is_contained_within(&window), "{name} at {width}");
        }
        app.press("end");
        let middle = app.bounds("project-card-middle").unwrap();
        let last = app.bounds("project-card-point-0").unwrap();
        assert!(last.bottom() <= middle.bottom());
        // The keyboard brings the field back into view.
        app.press("shift-tab shift-tab");
        app.tree();
        assert!(app.in_field());
        let field = app.bounds("project-card-repository").unwrap();
        assert!(field.is_contained_within(&middle), "{field:?} {middle:?}");
        app.press("tab tab");
    }
}
