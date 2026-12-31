//! Every project, agent and answer here is invented. The host keeps what the
//! owner sends, and answers when a test says so.
use super::*;
use crate::{
    project::agents::AgentProject,
    request::Source,
    sidebar::tests::{App as Frame, at, grant, live, snapshot},
    tests::{labels, observe},
};
use Agent::{ClaudeCode, Codex};
use gpui_kit::{
    KeyDownEvent, KeyUpEvent, Keystroke, MouseButton, PlatformInput, TestAppContext,
    WindowVisibility,
};
use observation::{Event, InstanceState, pairing};
use std::{
    ops::{Deref, DerefMut},
    time::Duration,
};

const GIB: u64 = 1 << 30;
const ASKS: Option<Access> = Some(Access::Changes);

/// A Macus that only this test plays.
#[derive(Clone, Default)]
pub(crate) struct Played {
    pub(crate) sent: Rc<RefCell<Vec<Wish>>>,
    checked: Rc<Cell<usize>>,
    /// It answers within a second after this is there.
    pub(crate) answer: Rc<RefCell<Option<Outcome>>>,
    reads: Rc<RefCell<Vec<(String, Reading)>>>,
}

impl Played {
    /// The + opens a card for an agent that has access.
    pub(crate) fn offer_with_an_agent(
        &self,
        view: &mut Workspace,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        let forever = Duration::from_secs(4_000_000_000);
        let grant = pairing::Grant {
            expires: std::time::SystemTime::UNIX_EPOCH + forever,
            ..grant(0)
        };
        let grants = pairing::Grants::from_iter([(ClaudeCode, grant)]);
        let host = ready::Host {
            location: Rc::new(|| Location::System),
            command: Rc::new(|_| None),
            list: Rc::new(move || Box::pin(std::future::ready(Ok(grants.clone())))),
            add: Rc::new(|_, _| unreachable!()),
            remove: Rc::new(|_| unreachable!()),
        };
        view.offer_agents(host, w, cx);
        view.read_agents(cx);
        self.offer(view, cx);
    }

    pub(crate) fn offer(&self, view: &mut Workspace, cx: &mut Context<Workspace>) {
        let executor = cx.background_executor().clone();
        let answer = self.answer.clone();
        let later = Rc::new(move || -> setup::Later<Outcome> {
            let (executor, answer) = (executor.clone(), answer.clone());
            Box::pin(async move {
                loop {
                    if let Some(answer) = answer.take() {
                        return answer;
                    }
                    executor.timer(Duration::from_secs(1)).await;
                }
            })
        });
        let (sent, checked, reads) = (self.sent.clone(), self.checked.clone(), self.reads.clone());
        let check = later.clone();
        let host = Host {
            send: Rc::new(move |wish| {
                sent.borrow_mut().push(wish);
                later()
            }),
            check: Rc::new(move |_| {
                checked.set(checked.get() + 1);
                check()
            }),
            confirms: false,
        };
        let read = move |_: &str, id: &str, reading| {
            reads.borrow_mut().push((id.to_owned(), reading));
        };
        view.offer_project_cards(host, read, cx);
    }
}

/// The app with two agents that have access, and the page of a project.
struct App<'a> {
    frame: Frame<'a>,
    macus: Played,
}

impl<'a> Deref for App<'a> {
    type Target = Frame<'a>;
    fn deref(&self) -> &Self::Target {
        &self.frame
    }
}

impl DerefMut for App<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.frame
    }
}

fn project(name: &str, id: &str) -> AgentProject {
    Workspace::agent_project(name, id)
        .source(Source::Repository(format!("acme/{name}")), Some(ClaudeCode))
        .agent(ClaudeCode, ASKS, None)
}

fn shop() -> AgentProject {
    project("shop", "one").uses(2, Some(3 * GIB), Some(20 * GIB))
}

const LIST: [(&str, &str); 3] = [("docs", "site"), ("shop", "db"), ("shop", "web")];

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        let frame = Frame::with(cx, &LIST, &[ClaudeCode, Codex]);
        let macus = Played::default();
        let mut app = Self { frame, macus };
        app.offer();
        app.click("project-shop");
        app.know(vec![shop()]);
        app
    }

    fn offer(&mut self) {
        let macus = self.macus.clone();
        self.act(|view, _, cx| macus.offer(view, cx));
        self.tree();
    }

    fn know(&mut self, all: Vec<AgentProject>) -> String {
        self.act(|view, _, cx| view.receive_agent_projects(all, cx));
        self.tree()
    }

    fn open(&mut self, button: &str) -> String {
        let shown = self.click(button);
        assert!(self.is_open(), "{button}");
        shown
    }

    fn is_open(&mut self) -> bool {
        self.find("project-card").is_some()
    }

    /// What was sent since the last time.
    fn sent(&self) -> Vec<Wish> {
        self.macus.sent.take()
    }

    fn answer(&mut self, answer: Outcome) -> String {
        self.macus.answer.replace(Some(answer));
        self.pass(1)
    }

    fn pass(&mut self, seconds: u64) -> String {
        self.w
            .executor()
            .advance_clock(Duration::from_secs(seconds));
        self.tree()
    }

    /// The page says that nobody knows what became of the last change.
    fn is_unsure(&mut self) -> bool {
        self.view.read_with(self.frame.w, |view, cx| {
            view.projects.read(cx).is_change_unknown("one")
        })
    }

    fn hide(&mut self, hidden: bool) {
        self.w.simulate_visibility_change(match hidden {
            true => WindowVisibility::Hidden,
            false => WindowVisibility::Visible,
        });
    }

    /// What the card stands on now.
    fn given(&mut self) -> Project {
        self.view.read_with(self.frame.w, |view, _| {
            let Some(Card::Project(form)) = view.overlay.shown.as_ref().map(|shown| &shown.card)
            else {
                panic!("no card");
            };
            form.given.borrow().project.clone().expect("a project")
        })
    }

    fn wait_for(&mut self, rows: Vec<WaitingRequest>, current: bool) -> String {
        self.act(|view, _, cx| view.show_waiting(rows, current, |_, _, _| {}, cx));
        self.tree()
    }
}

/// What is announced. An open card has a region of its own, and that of the
/// window is silent then.
fn heard(shown: &str) -> String {
    let mut live = labels(shown, "Status");
    live.retain(|words| !words.is_empty());
    assert!(live.len() < 2, "{live:?}");
    live.pop().unwrap_or_default()
}

fn key(id: &str) -> Key {
    Key {
        id: id.into(),
        name: "shop".into(),
    }
}

fn close() -> Wish {
    Wish::Close {
        project: key("one"),
    }
}

fn asks_for_container(id: &str, agent: Agent, project: &str) -> WaitingRequest {
    WaitingRequest {
        id: id.into(),
        ends: at(1_799_000_000) + Duration::from_secs(60),
        agent,
        asking: Asking::Container(project.into()),
    }
}

fn seen(change: impl FnOnce(&mut Project)) -> Box<Project> {
    let mut project = Project {
        id: "one".into(),
        name: "shop".into(),
        source: Some(Source::Repository("acme/shop".into())),
        containers: Some(vec!["db".into(), "web".into()]),
        memory: Some(3 * GIB),
        disk: Some(20 * GIB),
        waiting: 0,
        agents: vec![project_card::Member {
            agent: ClaudeCode,
            has_normal: false,
            waiting: Some(0),
        }],
    };
    change(&mut project);
    Box::new(project)
}

// Opening

#[gpui_kit::test]
fn every_button_opens_its_card_over_the_page(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    for (button, title) in [
        ("open-project", "Open a project"),
        ("add-agent", "Add an agent to shop"),
        ("remove-claude-code", "Remove Claude Code from shop?"),
        ("change-repository", "repository of shop"),
        ("close-project", "Close shop?"),
    ] {
        let before = app.focused();
        let shown = app.open(button);
        let dialogs = labels(&shown, "Dialog");
        assert_eq!(dialogs.len(), 1, "{button}");
        assert!(dialogs[0].contains(title), "{button}: {}", dialogs[0]);
        assert_eq!(app.focused(), "Cancel", "{button}");
        app.keys("escape");
        assert!(!app.is_open(), "{button}");
        if button == "open-project" {
            // A click in the sidebar does not move the focus.
            assert_eq!(app.focused(), before);
            continue;
        }
        // The focus is on the button again, so Return opens it.
        app.keys("enter");
        assert!(app.is_open(), "{button} again");
        app.keys("escape");
    }
    assert!(app.sent().is_empty());
}

#[gpui_kit::test]
fn a_yes_sends_what_the_card_says(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let project = || key("one");
    for (button, wish) in [
        (
            "add-agent",
            Wish::AddAgent {
                project: project(),
                agent: Codex,
            },
        ),
        (
            "remove-claude-code",
            Wish::RemoveAgent {
                project: project(),
                agent: ClaudeCode,
            },
        ),
        ("close-project", close()),
    ] {
        app.open(button);
        app.click("project-card-main");
        assert!(app.sent() == [wish], "{button}");
        app.answer(Outcome::Done);
        assert!(!app.is_open(), "{button}");
        // An open card says itself what came of it.
        assert!(!app.is_unsure(), "{button}");
    }
}

#[gpui_kit::test]
fn a_card_leaves_out_what_is_not_known(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.open("close-project");
    assert!(app.given() == *seen(|_| {}));
    app.keys("escape");

    // It can be old, so neither the page's repository nor its sums count.
    app.know(vec![shop().may_be_old()]);
    app.open("close-project");
    let old = app.given();
    assert!(old.source.is_none() && old.memory.is_none() && old.disk.is_none());
    assert_eq!(old.containers.unwrap(), ["db", "web"]);
    app.keys("escape");

    // The list and the reading do not agree, so one of them is behind.
    app.know(vec![shop().uses(3, None, None)]);
    app.open("close-project");
    assert!(app.given().containers.is_none());
    app.keys("escape");

    // Macus has more than it could send.
    app.know(vec![shop()]);
    let mut list = app.roster.snapshot();
    list.more = true;
    app.receive(live(), list);
    app.open("close-project");
    assert!(app.given().containers.is_none());
}

#[gpui_kit::test]
fn the_requests_of_an_agent_are_known_only_from_a_whole_list(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let two = || shop().agent(Codex, ASKS, None);
    let waiting = |app: &mut App| {
        let shown = app.given();
        let agents = shown.agents.iter();
        (shown.waiting, Vec::from_iter(agents.map(|a| a.waiting)))
    };
    // Its only agent asks for all of them.
    app.know(vec![shop().waiting(2)]);
    app.open("remove-claude-code");
    assert_eq!(waiting(&mut app), (2, vec![Some(2)]));
    app.keys("escape");

    // Nobody says who asks.
    app.know(vec![two().waiting(2)]);
    let shown = app.open("remove-claude-code");
    assert_eq!(waiting(&mut app), (2, vec![None, None]));
    assert!(!shown.contains("requests for containers"));
    app.keys("escape");
    assert!(
        app.open("close-project")
            .contains("The 2 requests for containers end")
    );

    // The notices do, if all of them are there.
    let of = |id, agent| asks_for_container(id, agent, "shop");
    app.wait_for(vec![of("a", ClaudeCode)], true);
    assert_eq!(waiting(&mut app), (2, vec![None, None]));
    let elsewhere = asks_for_container("c", Codex, "docs");
    let all = vec![of("a", ClaudeCode), of("b", Codex), elsewhere];
    app.wait_for(all.clone(), true);
    assert_eq!(waiting(&mut app), (2, vec![Some(1), Some(1)]));
    app.wait_for(all, false);
    assert_eq!(waiting(&mut app), (2, vec![None, None]));
}

#[gpui_kit::test]
fn without_an_offer_or_the_agents_nothing_opens(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.act(|view, w, cx| {
        view.withdraw_cards(cx);
        view.open_project(view.overlay.offer, w, cx);
        view.change_project("one", Change::Close, w, cx);
        assert!(!view.has_card());
    });
    app.tree();
    assert!(app.find("open-project").is_none());
    for button in ["close-project", "add-agent", "remove-claude-code"] {
        app.click(button);
        assert!(!app.is_open(), "{button}");
    }
    app.offer();
    // It is not known who has access, so a card for an agent would lie.
    app.act(|view, w, cx| {
        let list = || -> setup::Later<_> { Box::pin(std::future::pending()) };
        let host = ready::Host {
            location: Rc::new(|| Location::System),
            command: Rc::new(|_| None),
            list: Rc::new(move || list()),
            add: Rc::new(|_, _| unreachable!()),
            remove: Rc::new(|_| unreachable!()),
        };
        view.offer_agents(host, w, cx);
    });
    app.tree();
    assert!(app.find("open-project").is_none());
}

// One at a time

#[gpui_kit::test]
fn a_card_keeps_the_window_until_it_is_closed(cx: &mut TestAppContext) {
    use super::super::tests::{install, open};
    let mut app = App::new(cx);
    app.open("close-project");
    let answers = Rc::new(Cell::new(0));
    let sent = answers.clone();
    app.act(|view, _, cx| install(view, cx, sent.clone()));
    let shown = app.tree();
    // It is counted, and nothing else of it is heard or takes the focus.
    assert!(app.find("waiting-count").is_some());
    assert!(!heard(&shown).contains("waiting request"));
    assert_eq!(app.focused(), "Cancel");
    app.act(|view, w, cx| {
        assert!(!open(view, "first", answers.clone(), w, cx));
        view.open_find(w, cx);
        view.select(Page::Map, w, cx);
        view.connect_agent(w, cx);
        view.manage_agent(ClaudeCode, w, cx);
        view.open_project(view.overlay.offer, w, cx);
        view.change_project("one", Change::AddAgent, w, cx);
    });
    let shown = app.tree();
    assert_eq!(labels(&shown, "Dialog").len(), 1);
    assert!(shown.contains("Close shop?"));
    assert_eq!(app.focused(), "Cancel");
    // Now it can be heard, once.
    let shown = app.keys("escape");
    assert!(heard(&shown).contains("1 waiting request"));
    assert_eq!(app.place(), Place::Project("shop".into()));
}

#[gpui_kit::test]
fn a_request_and_find_come_before_a_project(cx: &mut TestAppContext) {
    use super::super::tests::{install, open};
    let mut app = App::new(cx);
    let tries = |view: &mut Workspace, w: &mut Window, cx: &mut Context<Workspace>| {
        view.open_project(view.overlay.offer, w, cx);
        view.change_project("one", Change::Close, w, cx);
    };
    app.act(|view, w, cx| {
        install(view, cx, Rc::default());
        assert!(open(view, "first", Rc::default(), w, cx));
        tries(view, w, cx);
    });
    let shown = app.tree();
    assert!(app.find("request-card").is_some() && !app.is_open());
    assert_eq!(labels(&shown, "Dialog").len(), 1);
    app.keys("escape");
    // Find is about to open, and then it is open.
    app.act(|view, w, cx| {
        view.open_find(w, cx);
        tries(view, w, cx);
    });
    assert_eq!(labels(&app.tree(), "Dialog"), ["Find"]);
    app.act(tries);
    assert_eq!(labels(&app.tree(), "Dialog"), ["Find"]);
}

#[gpui_kit::test]
fn a_double_press_and_a_held_return_send_nothing(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let point = app.area("close-project").center();
    app.w.simulate_click(point, Default::default());
    app.w.simulate_click(point, Default::default());
    app.tree();
    assert!(app.is_open());
    app.keys("escape");
    app.keys("enter");
    assert!(app.is_open());
    app.keys("tab");
    let keystroke = Keystroke::parse("enter").unwrap();
    for _ in 0..3 {
        app.w.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: true,
            prefer_character_input: false,
        });
        app.tree();
    }
    assert!(app.is_open() && app.sent().is_empty());
    // Two presses of the main button are one yes.
    let point = app.area("project-card-main").center();
    app.w.simulate_click(point, Default::default());
    app.w.simulate_click(point, Default::default());
    app.tree();
    assert!(app.sent() == [close()]);
}

#[gpui_kit::test]
fn a_press_belongs_to_the_project_on_which_it_began(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let point = app.area("close-project").center();
    app.w
        .simulate_mouse_down(point, MouseButton::Left, Default::default());
    app.know(vec![project("shop", "two").uses(2, None, None)]);
    app.w
        .simulate_mouse_up(point, MouseButton::Left, Default::default());
    app.tree();
    assert!(!app.is_open());
    // A wish that comes late names the project that it was for.
    app.act(|view, w, cx| view.change_project("one", Change::Close, w, cx));
    app.tree();
    assert!(!app.is_open());
    app.act(|view, w, cx| view.change_project("two", Change::Close, w, cx));
    app.tree();
    assert!(app.is_open());
}

/// A press can still be on its way when the window goes.
#[gpui_kit::test]
fn nothing_opens_in_a_window_that_nobody_sees(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.hide(true);
    app.act(|view, w, cx| {
        assert!(view.projects.read(cx).can_change("one", Change::Close));
        view.change_project("one", Change::Close, w, cx);
        assert!(!view.has_card());
    });
    app.hide(false);
    app.tree();
    assert!(!app.is_open());
}

// What drops it

#[gpui_kit::test]
fn a_card_goes_with_the_window_the_installation_and_the_access(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    for (button, event) in ["open-project", "close-project"]
        .into_iter()
        .flat_map(|button| {
            ["hidden", "other", "denied", "offline", "workloads"].map(|event| (button, event))
        })
    {
        app.open(button);
        match event {
            "hidden" => app.hide(true),
            "other" => app.act(|view, _, cx| {
                view.replace(observe(Event::Authenticated(snapshot("Host B"))), cx)
            }),
            "denied" => app.act(|view, _, cx| view.replace(observe(Event::Denied), cx)),
            "offline" => app.act(|view, _, cx| {
                let mut lost = Observation::new(Product::Macus, "Test installation");
                let generation = lost.begin();
                assert!(lost.apply(&generation, Event::Authenticated(snapshot("Host A"))));
                assert!(lost.apply(&generation, Event::Offline));
                view.replace(lost, cx);
            }),
            _ => drop(app.only(InstanceState::Removed)),
        }
        app.view
            .read_with(app.frame.w, |view, _| assert!(!view.has_card(), "{event}"));
        app.hide(false);
        app.tree();
        assert!(!app.is_open(), "{button} {event}");
        // Only a hidden window keeps the offer.
        let keeps = event == "hidden";
        assert_eq!(app.find("open-project").is_some(), keeps, "{event}");
        app.show();
        app.offer();
        app.read_access();
        app.click("project-docs");
        app.click("project-shop");
        app.know(vec![shop()]);
    }
    assert!(app.sent().is_empty());
}

#[gpui_kit::test]
fn what_was_sent_goes_on_and_the_page_says_that_nobody_knows(cx: &mut TestAppContext) {
    for event in ["escape", "hidden"] {
        let mut app = App::new(cx);
        app.open("close-project");
        app.click("project-card-main");
        assert!(app.sent() == [close()]);
        match event {
            "escape" => drop(app.keys("escape")),
            _ => {
                app.hide(true);
                app.tree();
                // Nobody sees the page, so it reads nothing.
                assert!(app.macus.reads.borrow().is_empty());
                app.hide(false);
                drop(app.tree())
            }
        }
        assert!(!app.is_open() && app.is_unsure(), "{event}");
        app.show();
        let shown = app.know(vec![shop()]);
        assert!(shown.contains("Not known if it was closed"), "{event}");
        app.click("close-project");
        assert!(!app.is_open(), "{event}");
        // The answer opens nothing. The page reads what is there after it.
        let before = app.macus.reads.borrow().len();
        app.answer(Outcome::Done);
        assert!(!app.is_open() && app.is_unsure(), "{event}");
        assert_eq!(app.macus.reads.borrow().len(), before + 1, "{event}");
        // An older reading says nothing about the change. The last one does.
        let readings = app.macus.reads.take();
        let last = readings.len() - 1;
        for (index, (_, reading)) in readings.into_iter().enumerate() {
            app.act(|view, _, cx| view.receive_project_read(reading, Some(shop()), cx));
            assert_eq!(app.is_unsure(), index < last, "{event}");
        }
        assert!(app.sent().is_empty());
    }
}

/// A reading can end before the change that it should show.
#[gpui_kit::test]
fn a_reading_from_before_the_answer_does_not_count(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let read = |app: &mut App| {
        let (_, reading) = app.macus.reads.take().pop().expect("a reading");
        app.act(|view, _, cx| view.receive_project_read(reading, Some(shop()), cx));
    };
    // The card was closed, and the page has read the project meanwhile.
    app.open("close-project");
    app.click("project-card-main");
    app.keys("escape");
    read(&mut app);
    assert!(!app.is_unsure());
    app.answer(Outcome::Done);
    assert!(app.is_unsure());
    read(&mut app);
    assert!(!app.is_unsure());

    // The card is open, and the page still reads.
    app.open("close-project");
    app.click("project-card-main");
    app.answer(Outcome::Unknown);
    app.click("project-card-check");
    let (_, old) = app.macus.reads.take().pop().expect("a reading");
    app.answer(Outcome::Done);
    app.act(|view, _, cx| view.receive_project_read(old, Some(shop()), cx));
    assert!(app.is_unsure());
    read(&mut app);
    assert!(!app.is_unsure());
}

#[gpui_kit::test]
fn a_card_that_goes_in_the_moment_of_the_yes_sends_nothing(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    for doubted in [false, true] {
        app.open("close-project");
        if doubted {
            app.act(|view, _, cx| view.project_change_unknown("one", Change::Close, cx));
        }
        app.keys("tab");
        let view = app.view.clone();
        app.w.update(|w, cx| {
            let keystroke = Keystroke::parse("enter").unwrap();
            let down = KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            };
            w.dispatch_event(PlatformInput::KeyDown(down), cx);
            w.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
            view.update(cx, |view, cx| {
                let Some(Card::Project(form)) = view.overlay.shown.as_ref().map(|s| &s.card) else {
                    panic!("no card");
                };
                assert!(form.card.read(cx).is_sending());
                view.close_card(cx);
                assert!(view.projects.read(cx).is_change_unknown("one"));
            });
        });
        app.tree();
        // It is certain that nothing went out. An earlier change is still open.
        assert!(app.sent().is_empty());
        assert_eq!(app.is_unsure(), doubted);
    }
}

/// What each answer means for the page, with the card open and after Escape.
#[gpui_kit::test]
fn every_answer_reaches_the_page(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let opened = Outcome::Opened(key("one"));
    for (number, (answer, open, closed)) in [
        (Outcome::Done, false, true),
        (opened, false, true),
        (Outcome::Changed(seen(|p| p.waiting = 1)), false, true),
        (Outcome::Gone, false, true),
        (Outcome::Unknown, true, true),
        // It is certain that nothing changed.
        (Outcome::Exists(key("one")), false, false),
        (Outcome::Refused, false, false),
        (Outcome::NoAccess(Codex), false, false),
        (Outcome::NotConfirmed, false, false),
        (Outcome::NotSent, false, false),
    ]
    .into_iter()
    .enumerate()
    {
        for (escapes, unsure) in [(false, open), (true, closed)] {
            app.open("close-project");
            app.click("project-card-main");
            assert!(app.sent() == [close()], "{number}");
            if escapes {
                app.keys("escape");
                assert!(app.is_unsure(), "{number}");
            }
            app.answer(answer.clone());
            assert_eq!(app.is_unsure(), unsure, "{number} {escapes}");
            assert!(!escapes || !app.is_open());
            if app.is_open() {
                app.keys("escape");
            }
            assert_eq!(app.is_unsure(), unsure, "{number} {escapes} after it");
            // Read again, and nothing is left of it.
            let last = app.macus.reads.take().pop();
            if let Some((_, reading)) = last {
                app.act(|view, _, cx| view.receive_project_read(reading, Some(shop()), cx));
            }
            app.tree();
            assert!(!app.is_unsure(), "{number}");
        }
    }
}

#[gpui_kit::test]
fn checking_again_can_end_the_doubt(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    for (answer, unsure) in [
        (Outcome::NotSent, false),
        // Done, so what the page has is old.
        (Outcome::Done, true),
    ] {
        app.open("close-project");
        app.click("project-card-main");
        app.answer(Outcome::Unknown);
        assert!(app.is_open() && app.is_unsure());
        app.click("project-card-check");
        app.answer(answer);
        assert_eq!(app.is_unsure(), unsure);
        if app.is_open() {
            app.keys("escape");
        }
    }
    assert_eq!(app.macus.checked.get(), 2);
    assert_eq!(app.sent().len(), 2);
}

/// A card can ask again before the page has read the project.
#[gpui_kit::test]
fn no_second_change_goes_out_while_the_first_is_not_known(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.open("close-project");
    app.click("project-card-main");
    app.answer(Outcome::Unknown);
    app.click("project-card-check");
    app.answer(Outcome::Changed(seen(|_| {})));
    app.pass(1);
    assert_eq!(app.sent().len(), 1);
    app.click("project-card-main");
    assert!(app.is_open() && app.is_unsure() && app.sent().is_empty());
    // Pressing again changes nothing about that.
    app.pass(1);
    app.click("project-card-main");
    assert!(app.is_open() && app.is_unsure() && app.sent().is_empty());
    let (_, reading) = app.macus.reads.take().pop().unwrap();
    app.act(|view, _, cx| view.receive_project_read(reading, Some(shop()), cx));
    app.pass(1);
    app.click("project-card-main");
    assert!(app.sent() == [close()]);
}

#[gpui_kit::test]
fn a_late_answer_says_nothing_about_another_installation(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.open("close-project");
    app.click("project-card-main");
    assert!(app.sent() == [close()]);
    app.act(|view, _, cx| view.replace(observe(Event::Authenticated(snapshot("Host B"))), cx));
    let list = app.roster.snapshot();
    app.receive(observe(Event::Authenticated(snapshot("Host B"))), list);
    app.offer();
    app.click("project-shop");
    // It has a project with the same ID.
    app.know(vec![shop()]);
    app.macus.reads.take();
    app.answer(Outcome::Unknown);
    assert!(!app.is_open() && !app.is_unsure());
    assert!(app.macus.reads.borrow().is_empty());
}

#[gpui_kit::test]
fn a_late_answer_about_a_project_that_is_gone_shows_nothing(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.open("close-project");
    app.click("project-card-main");
    app.keys("escape");
    app.know(vec![]);
    let shown = app.answer(Outcome::Unknown);
    assert!(!app.is_open() && !app.is_unsure());
    assert!(!shown.contains("Not known if"));
}

#[gpui_kit::test]
fn a_late_answer_to_the_plus_leads_nowhere(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    for answer in [Outcome::Opened(key("two")), Outcome::Unknown] {
        app.click("go-now");
        send_open(&mut app);
        app.keys("escape");
        app.answer(answer);
        assert!(!app.is_open());
        assert_eq!(app.place(), Place::Now);
        assert_eq!(app.focused(), "Now");
    }
}

/// Say yes to a project for `acme/billing`.
fn send_open(app: &mut App) {
    app.open("open-project");
    app.keys("shift-tab shift-tab");
    app.w.simulate_input("acme/billing");
    app.tree();
    app.click("project-card-main");
    let wish = Wish::Open {
        repository: "acme/billing".into(),
        agent: ClaudeCode,
    };
    assert!(app.sent() == [wish]);
}

// What it hears

#[gpui_kit::test]
fn an_open_card_hears_what_changes(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.open("close-project");
    app.keys("tab");
    // The same again is no news.
    let shown = app.know(vec![shop()]);
    assert!(!heard(&shown).contains("changed"));
    let shown = app.know(vec![shop().waiting(2)]);
    assert!(heard(&shown).starts_with("This changed meanwhile."));
    assert!(shown.contains("The 2 requests for containers end"));
    assert_eq!(app.focused(), "Cancel");
    // Two changes before the card is drawn again. The later one counts.
    app.act(|view, _, cx| {
        view.receive_agent_projects(vec![shop().waiting(3)], cx);
        view.receive_agent_projects(vec![shop().waiting(4)], cx);
    });
    assert!(app.tree().contains("The 4 requests for containers end"));
    // A new container is in the list first.
    app.roster
        .upsert(vec![crate::sidebar::tests::instance("shop", "new")]);
    app.know(vec![shop().uses(3, None, None)]);
    app.show();
    assert_eq!(app.given().containers.unwrap(), ["db", "new", "web"]);
    // Another project has the name, and then none has it.
    let shown = app.know(vec![project("shop", "two")]);
    assert!(
        labels(&shown, "Dialog")[0].contains("another project"),
        "{}",
        labels(&shown, "Dialog")[0]
    );
    app.keys("enter");
    assert!(!app.is_open());
    app.know(vec![shop()]);
    app.open("close-project");
    let shown = app.know(vec![]);
    assert!(shown.contains("isn’t there any more"));
    app.keys("enter");
    assert!(!app.is_open() && app.sent().is_empty());
}

#[gpui_kit::test]
fn an_open_card_hears_who_has_access(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.grants.borrow_mut().replace(Codex, grant(120));
    app.read_access();
    app.open("add-agent");
    // The access of the only other agent ends while the card is open.
    let shown = app.wait_until(121);
    assert!(app.is_open());
    assert!(!shown.contains("Codex. "), "{shown}");
    app.click("project-card-main");
    assert!(app.sent().is_empty());
}

/// Not known is not the same as nobody.
#[gpui_kit::test]
fn an_open_card_keeps_its_agents_while_access_is_not_known(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let before = app.open("add-agent");
    assert!(before.contains("Add Codex"));
    app.forget_access();
    app.view
        .read_with(app.frame.w, |view, cx| assert!(view.access(cx).is_none()));
    let shown = app.tree();
    assert!(app.is_open() && shown.contains("Add Codex"), "{shown}");
}

#[gpui_kit::test]
fn a_yes_to_something_older_does_not_go_out(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    // The change arrives in the same moment as the press.
    app.open("close-project");
    let point = app.area("project-card-main").center();
    app.w
        .simulate_mouse_down(point, MouseButton::Left, Default::default());
    let view = app.view.clone();
    app.w.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.receive_agent_projects(vec![shop().waiting(2)], cx)
        })
    });
    app.w
        .simulate_mouse_up(point, MouseButton::Left, Default::default());
    let shown = app.tree();
    assert!(app.sent().is_empty());
    assert!(shown.contains("The 2 requests for containers end"));
    assert!(!app.is_unsure());
}

/// The guard itself, with a change that the card has not heard of.
#[gpui_kit::test]
fn the_frame_looks_again_before_it_sends(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let two = || project("shop", "two");
    let changed = seen(|project| project.waiting = 1);
    let refused = |app: &mut App, all: Vec<AgentProject>| {
        app.know(vec![shop()]);
        app.macus.reads.take();
        app.open("close-project");
        let view = app.view.clone();
        let sent = app.frame.w.update(|w, cx| {
            view.update(cx, |view, cx| {
                let Some(Card::Project(form)) = view.overlay.shown.as_ref().map(|s| &s.card) else {
                    panic!("no card");
                };
                let read = form.given.borrow().clone();
                let about = form.about.clone();
                view.receive_agent_projects(all, cx);
                let refused = view.refuses(&close(), about.as_ref(), &read, cx);
                view.close_card(cx);
                let _ = w;
                refused
            })
        });
        app.tree();
        sent
    };
    assert!(refused(&mut app, vec![shop()]).is_none());
    assert!(refused(&mut app, vec![]) == Some(Outcome::Gone));
    let other = refused(&mut app, vec![two()]);
    assert!(matches!(other, Some(Outcome::Changed(project)) if project.id == "two"));
    let news = refused(&mut app, vec![shop().waiting(1)]);
    assert!(matches!(news, Some(Outcome::Changed(project)) if project.waiting == changed.waiting));
}

#[gpui_kit::test]
fn access_that_ended_or_changed_is_not_given_to_a_project(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.open("add-agent");
    app.act(|view, _, cx| {
        let Some(Card::Project(form)) = view.overlay.shown.as_ref().map(|s| &s.card) else {
            panic!("no card");
        };
        let (about, read) = (form.about.clone(), form.given.borrow().clone());
        let wish = |agent| Wish::AddAgent {
            project: key("one"),
            agent,
        };
        let about = about.as_ref();
        assert!(view.refuses(&wish(Codex), about, &read, cx).is_none());
        let none = view.refuses(&wish(Agent::Other), about, &read, cx);
        assert!(none == Some(Outcome::NoAccess(Agent::Other)));
        // The owner read that it can only look.
        let mut looks = read;
        looks.access = Some(vec![(Codex, Access::LookOnly)]);
        assert!(view.refuses(&wish(Codex), about, &looks, cx) == Some(Outcome::NotSent));
    });
}

// Leaving

#[gpui_kit::test]
fn an_opened_project_shows_and_connecting_leads_back(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.click("go-map");
    send_open(&mut app);
    let billing = project("billing", "two").uses(0, Some(0), Some(0));
    app.know(vec![shop(), billing]);
    app.answer(Outcome::Opened(Key {
        id: "two".into(),
        name: "billing".into(),
    }));
    assert!(!app.is_open());
    assert_eq!(app.place(), Place::Project("billing".into()));

    // Without any agent, the card leads to where agents are connected.
    app.grants.borrow_mut().remove(ClaudeCode);
    app.grants.borrow_mut().remove(Codex);
    app.read_access();
    app.click("go-map");
    app.open("open-project");
    app.click("project-card-main");
    assert!(!app.is_open());
    app.act(|view, w, cx| {
        assert!(view.cover.is_some());
        view.leave_ready(w, cx);
    });
    app.tree();
    assert_eq!(app.place(), Place::Map);
    assert_eq!(app.focused(), "Map");
}

#[gpui_kit::test]
fn the_focus_finds_a_place_when_the_button_is_gone(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.open("close-project");
    app.click("project-card-main");
    app.know(vec![]);
    let shown = app.answer(Outcome::Done);
    assert!(!app.is_open());
    // Its containers stay, so the page is still that of the project.
    assert!(shown.contains("web"));
    assert_eq!(app.place(), Place::Project("shop".into()));
    let focused = app.focused();
    assert!(!focused.is_empty());
    // And the keys work from there.
    app.focus_sidebar();
    app.keys("home enter");
    assert_eq!(app.place(), Place::Now);
}

/// Something else moves the focus of the page below the card.
#[gpui_kit::test]
fn what_moves_below_a_card_does_not_take_the_focus(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.open("close-project");
    app.act(|view, w, cx| {
        view.below(w, cx, |view, w, cx| {
            let now = view.focus(Page::Instances).clone();
            w.focus(&now, cx);
        });
    });
    assert_eq!(app.focused(), "Cancel");
    app.keys("escape");
    assert_eq!(app.focused(), "shop");
}
