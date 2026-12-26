use super::*;
use crate::{
    Workspace,
    tests::{activate, observe, tree},
};
use gpui_kit::{Entity, TestAppContext, VisualTestContext, base::Root, size};
use observation::{
    Health, Observation, PROTOCOL, Page, Product, Snapshot, Update,
    setup::{Event, Phase, StepState},
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    future::poll_fn,
    task::{Poll, Waker},
    time::UNIX_EPOCH,
};

const NOW: u64 = 1_000_000;
const SIZE: u64 = 824_000_000;

fn clock() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(NOW)
}

/// Replies that arrive when the test sends them.
struct Line<T>(Rc<RefCell<(VecDeque<T>, Option<Waker>)>>);

impl<T> Clone for Line<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: 'static> Line<T> {
    fn new() -> Self {
        Self(Rc::new(RefCell::new((VecDeque::new(), None))))
    }

    fn send(&self, value: T) {
        let mut line = self.0.borrow_mut();
        line.0.push_back(value);
        if let Some(waker) = line.1.take() {
            waker.wake();
        }
    }

    fn next(&self) -> Later<T> {
        let line = self.clone();
        Box::pin(poll_fn(move |cx| {
            let mut line = line.0.borrow_mut();
            line.1 = Some(cx.waker().clone());
            line.0.pop_front().map_or(Poll::Pending, Poll::Ready)
        }))
    }
}

/// The product's side, with what the window asked of it.
struct Adapter {
    changes: Line<Option<Standing>>,
    answers: Line<Answer>,
    starts: Line<Started>,
    texts: Line<String>,
    checks: Rc<Cell<usize>>,
    seen: Rc<RefCell<Vec<Option<Plan>>>>,
    copies: Rc<Cell<usize>>,
    enrolled: Rc<Cell<bool>>,
}

impl Adapter {
    fn new() -> Self {
        Self {
            changes: Line::new(),
            answers: Line::new(),
            starts: Line::new(),
            texts: Line::new(),
            checks: Default::default(),
            seen: Default::default(),
            copies: Default::default(),
            enrolled: Default::default(),
        }
    }

    fn host(&self, location: Location, standing: Standing) -> Host {
        let (changes, answers, starts, texts) = (
            self.changes.clone(),
            self.answers.clone(),
            self.starts.clone(),
            self.texts.clone(),
        );
        let (checks, seen, copies, enrolled) = (
            self.checks.clone(),
            self.seen.clone(),
            self.copies.clone(),
            self.enrolled.clone(),
        );
        Host {
            location,
            standing,
            follow: Rc::new(move || changes.next()),
            check: Rc::new(move || {
                checks.set(checks.get() + 1);
                answers.next()
            }),
            start: Rc::new(move |plan| {
                seen.borrow_mut().push(plan);
                starts.next()
            }),
            diagnostics: Rc::new(move || {
                copies.set(copies.get() + 1);
                texts.next()
            }),
            enrolled: Rc::new(move || enrolled.get()),
        }
    }

    fn asked(&self) -> (usize, usize, usize) {
        (
            self.checks.get(),
            self.seen.borrow().len(),
            self.copies.get(),
        )
    }
}

struct App<'a> {
    product: Adapter,
    view: Entity<Workspace>,
    w: &'a mut VisualTestContext,
}

fn missing() -> Observation {
    observe(observation::Event::Missing)
}

impl<'a> App<'a> {
    fn open(cx: &'a mut TestAppContext, standing: Standing) -> Self {
        Self::at(cx, Location::System, standing)
    }

    fn at(cx: &'a mut TestAppContext, location: Location, standing: Standing) -> Self {
        cx.update(crate::initialize);
        let product = Adapter::new();
        let host = product.host(location, standing);
        let mut view = None;
        let (_, w) = cx.add_window_view(|w, cx| {
            let workspace = cx.new(|cx| {
                let mut view = Workspace::new(missing(), w, cx);
                view.bind(w, cx, |_, _| {});
                view.offer_instances(|| {}, |_| {}, cx);
                view.use_clock(clock);
                view.offer_setup(host, w, cx);
                view
            });
            view = Some(workspace.clone());
            Root::new(workspace, w, cx)
        });
        w.simulate_accessibility_activation();
        w.update(|w, _| w.activate_window());
        w.simulate_resize(size(px(800.), px(900.)));
        Self {
            product,
            view: view.unwrap(),
            w,
        }
    }

    fn nodes(&mut self) -> Vec<(String, String)> {
        let dump: serde_json::Value = serde_json::from_str(&tree(self.w)).unwrap();
        let nodes = dump["nodes"].as_object().unwrap();
        nodes
            .values()
            .map(|node| &node["aria"])
            .map(|aria| {
                let text = |name: &str| aria[name].as_str().unwrap_or_default().to_owned();
                (text("role"), text("label"))
            })
            .collect()
    }

    /// Labels of everything with this role.
    fn all(&mut self, role: &str) -> Vec<String> {
        let nodes = self.nodes().into_iter();
        nodes.filter(|n| n.0 == role).map(|n| n.1).collect()
    }

    /// The heading of the first run, unless it is over.
    fn heading(&mut self) -> Option<String> {
        tree(self.w);
        self.w.debug_bounds("setup")?;
        self.all("Heading").first().cloned()
    }

    fn page(&mut self) -> Option<Page> {
        let over = self.heading().is_none();
        over.then(|| self.view.read_with(self.w, |view, _| view.page))
    }

    fn buttons(&mut self) -> Vec<String> {
        let mut buttons = self.all("Button");
        buttons.sort();
        buttons
    }

    fn announced(&mut self) -> String {
        let live = self.all("Status");
        assert_eq!(live.len(), 1, "{live:?}");
        live[0].clone()
    }

    fn step(&mut self, title: &str) -> String {
        let steps = self.all("ListItem").into_iter();
        let mut found = steps.filter(|step| step.starts_with(title));
        found.next().unwrap_or_else(|| panic!("no step {title}"))
    }

    fn says(&mut self, text: &str) -> bool {
        self.nodes().iter().any(|node| node.1.contains(text))
    }

    fn click(&mut self, id: &'static str) {
        tree(self.w);
        let bounds = self.w.debug_bounds(id).unwrap_or_else(|| panic!("{id}"));
        self.w.simulate_click(bounds.center(), Default::default());
        self.w.run_until_parked();
    }

    fn key(&mut self, key: &str) {
        tree(self.w);
        if key == "tab" {
            self.w.update(|w, cx| w.focus_next(cx));
        } else {
            activate(self.w, key);
        }
    }

    fn change(&mut self, standing: Standing) {
        self.product.changes.send(Some(standing));
        self.w.run_until_parked();
    }

    fn answer(&mut self, answer: Answer) {
        self.product.answers.send(answer);
        self.w.run_until_parked();
    }

    fn started(&mut self, started: Started) {
        self.product.starts.send(started);
        self.w.run_until_parked();
    }

    fn review(&mut self) {
        self.click("get-started");
        self.answer(Answer::Review(plan()));
        assert_eq!(self.heading().as_deref(), Some("Set up Macus"));
    }

    fn receive(&mut self, observation: Observation) {
        let update = Update {
            observation,
            detail: String::new(),
            access: None,
            instances: None,
            opened: None,
        };
        self.view
            .update(self.w, |view, cx| view.receive(update, cx));
        self.w.run_until_parked();
    }

    fn focused(&mut self, pick: fn(&Setup) -> &FocusHandle) -> bool {
        tree(self.w);
        self.w.update(|w, cx| {
            let setup = self.view.read(cx).setup.clone().unwrap();
            pick(setup.read(cx)).is_focused(w)
        })
    }

    fn setup(&mut self) -> Entity<Setup> {
        self.view
            .read_with(self.w, |view, _| view.setup.clone().unwrap())
    }

    /// Ask without a button, as a press does that was on its way.
    fn ask(&mut self, press: fn(&mut Setup, &mut Window, &mut Context<Setup>)) {
        let setup = self.setup();
        self.w
            .update(|w, cx| setup.update(cx, |setup, cx| press(setup, w, cx)));
        self.w.run_until_parked();
    }

    fn done(&mut self) -> f64 {
        tree(self.w);
        let setup = self.setup();
        setup.read_with(self.w, |setup, _| setup.furthest.1)
    }
}

fn live(health: Health) -> Observation {
    observe(observation::Event::Authenticated(Snapshot {
        principal: "owner".into(),
        target: "Host A".into(),
        protocol: PROTOCOL,
        health,
        access_history: true,
    }))
}

fn plan() -> Plan {
    Plan {
        folder: "/Users/sample/.tama/incus-mac".into(),
        existing: false,
        download: Some(SIZE),
        processors: 4,
        memory_mib: 8192,
        disk_gib: 64,
        skipped: Vec::new(),
    }
}

fn event(stage: Stage, state: StepState, elapsed: u64) -> Event {
    Event {
        stage,
        state,
        elapsed,
        bytes: None,
        phase: None,
    }
}

/// A run that began this long ago and works on `at`.
fn run(id: &str, at: Stage, seconds: u64) -> Run {
    let mut run = Run::new(id.into(), clock() - Duration::from_secs(seconds));
    for stage in Stage::ALL.into_iter().take_while(|stage| *stage != at) {
        run.record(event(stage, StepState::Active, 0));
        run.record(event(stage, StepState::Done, 1));
    }
    run.record(event(at, StepState::Active, 1));
    run
}

fn with(run: Run) -> Standing {
    Standing {
        run: Some(run),
        published: false,
    }
}

fn failed(id: &str, at: Stage) -> Run {
    let mut run = run(id, at, 60);
    run.record(event(at, StepState::Failed, 50));
    run.progress = Progress::Failed(Message::new("The sample failed."));
    run
}

#[gpui_kit::test]
fn opening_the_app_asks_for_nothing(cx: &mut TestAppContext) {
    let mut app = App::open(cx, Standing::default());
    assert_eq!(app.heading().as_deref(), Some("Welcome to Macus"));
    // No other page or control shows beside it.
    assert_eq!(app.buttons(), ["Get Started"]);
    assert!(app.all("Tab").is_empty());
    app.w.executor().advance_clock(Duration::from_secs(600));
    app.receive(missing());
    assert_eq!(app.product.asked(), (0, 0, 0));
}

#[gpui_kit::test]
fn only_something_to_set_up_or_to_know_opens_the_flow(cx: &mut TestAppContext) {
    let ready = |published| {
        let mut run = run("a", Stage::Readiness, 60);
        run.progress = Progress::Ready;
        Standing {
            run: Some(run),
            published,
        }
    };
    let failed = |published| Standing {
        published,
        ..with(failed("a", Stage::FirstBoot))
    };
    let published = Standing {
        published: true,
        ..Default::default()
    };
    for (standing, heading) in [
        (Standing::default(), Some("Welcome to Macus")),
        // Its state was removed since.
        (ready(false), Some("Welcome to Macus")),
        (published, None),
        (ready(true), None),
        (failed(false), Some("Setup failed")),
        (failed(true), Some("Setup failed")),
        (with(run("a", Stage::Download, 9)), Some("Setting up Macus")),
    ] {
        let mut app = App::open(cx, standing.clone());
        assert_eq!(app.heading().as_deref(), heading, "{standing:?}");
        assert_eq!(app.product.asked(), (0, 0, 0));
    }
}

#[gpui_kit::test]
fn another_product_has_no_setup(cx: &mut TestAppContext) {
    cx.update(crate::initialize);
    let host = Adapter::new().host(Location::System, Standing::default());
    let (view, w) = cx.add_window_view(|w, cx| {
        let observation = Observation::new(Product::Omacus, "sample");
        let mut view = Workspace::new(observation, w, cx);
        view.offer_setup(host, w, cx);
        view
    });
    assert!(view.read_with(w, |view, _| view.setup.is_none()));
}

#[gpui_kit::test]
fn a_copy_that_cannot_stay_offers_no_button(cx: &mut TestAppContext) {
    let mut app = App::at(cx, Location::Translocated, Standing::default());
    assert_eq!(app.heading().as_deref(), Some("Welcome to Macus"));
    assert!(app.buttons().is_empty());
    assert!(app.says(Location::Translocated.warning().unwrap()));
    assert!(app.focused(|setup| &setup.page));
    app.key("enter");
    assert_eq!(app.product.asked(), (0, 0, 0));
}

#[gpui_kit::test]
fn one_press_checks_once(cx: &mut TestAppContext) {
    let mut app = App::open(cx, Standing::default());
    assert!(app.focused(|setup| &setup.main));
    app.key("enter");
    app.key("enter");
    app.click("get-started");
    assert_eq!(app.product.asked(), (1, 0, 0));
    assert_eq!(app.announced(), "Checking this Mac");
    app.answer(Answer::Review(plan()));
    // The focus is on the page, so another Enter does not start setup.
    assert!(app.focused(|setup| &setup.page));
    app.key("enter");
    app.key("space");
    assert_eq!(app.product.asked(), (1, 0, 0));
    app.key("tab");
    assert!(app.focused(|setup| &setup.main));
    app.key("enter");
    app.key("enter");
    assert_eq!(*app.product.seen.borrow(), [Some(plan())]);
    assert_eq!(app.announced(), "Starting setup");
}

#[gpui_kit::test]
fn the_review_has_the_figures_of_the_plan(cx: &mut TestAppContext) {
    let mut app = App::open(cx, Standing::default());
    app.review();
    for text in [
        "824 MB",
        "8 GB",
        "64 GB",
        "/Users/sample/.tama/incus-mac",
        "This is what setup will do",
    ] {
        assert!(app.says(text), "{text}");
    }
    assert_eq!(app.all("ListItem").len(), Stage::ALL.len());
    assert_eq!(app.step("Download"), "Download the Linux system");
    assert_eq!(app.buttons(), ["Set Up"]);

    // Setup finds something else, asks again and says so.
    app.click("set-up");
    let other = Plan {
        existing: true,
        download: None,
        skipped: vec![Stage::Download],
        ..plan()
    };
    app.started(Started::Changed(Answer::Review(other.clone())));
    assert_eq!(app.heading().as_deref(), Some("Set up Macus"));
    for text in ["This has changed", "Already on this Mac", "keeps its disk"] {
        assert!(app.says(text), "{text}");
    }
    assert!(app.announced().contains("Nothing was started."));
    assert_eq!(
        app.step("Download"),
        "Download the Linux system, already done"
    );
    app.click("set-up");
    assert_eq!(app.product.seen.borrow()[1], Some(other));
}

#[gpui_kit::test]
fn each_other_answer_says_what_to_do(cx: &mut TestAppContext) {
    let path = || "/sample/macus".to_owned();
    let why = Message::new("The sample cannot.");
    for (answer, heading, text, button) in [
        (
            Answer::Homebrew(path()),
            "Macus is already set up",
            "/sample/macus",
            "Continue",
        ),
        (
            Answer::Other(path()),
            "Macus is already set up",
            "/sample/macus",
            "Continue",
        ),
        (
            Answer::Missing(path()),
            "The copy of Macus that was set up is missing",
            "macus services remove --stale",
            "Check Again",
        ),
        (
            Answer::Impossible(why),
            "Macus cannot be set up yet",
            "The sample cannot.",
            "Check Again",
        ),
        (
            Answer::Impossible(None),
            "Macus cannot be set up yet",
            "Macus gave no reason.",
            "Check Again",
        ),
        (
            Answer::Incompatible,
            "This version of Macus does not fit the app",
            "Nothing was changed.",
            "Check Again",
        ),
        (
            Answer::Unclear,
            "This Mac could not be checked",
            "Nothing was changed.",
            "Check Again",
        ),
    ] {
        let mut app = App::open(cx, Standing::default());
        app.click("get-started");
        app.answer(answer);
        assert_eq!(app.heading().as_deref(), Some(heading));
        assert!(app.says(text), "{text}");
        assert_eq!(app.buttons(), [button]);
        assert!(app.announced().starts_with(heading));
        if button == "Check Again" {
            app.click("check-again");
            assert_eq!(app.product.asked(), (2, 0, 0));
            app.answer(Answer::Moved(Location::Translocated));
            assert_eq!(app.heading().as_deref(), Some("Welcome to Macus"));
            assert!(app.buttons().is_empty());
        } else {
            app.click("continue");
            assert_eq!(app.page(), Some(Page::Instances));
            assert_eq!(app.product.asked(), (1, 0, 0));
        }
    }
}

#[gpui_kit::test]
fn a_setup_from_elsewhere_ends_the_questions(cx: &mut TestAppContext) {
    let going = || with(run("a", Stage::Services, 5));
    let published = Standing {
        published: true,
        ..Default::default()
    };
    for reviewed in [false, true] {
        let mut app = App::open(cx, Standing::default());
        if reviewed {
            app.review();
        }
        app.change(published.clone());
        assert_eq!(app.page(), Some(Page::Overview));

        let mut app = App::open(cx, Standing::default());
        if reviewed {
            app.review();
        } else {
            // The answer to this comes too late.
            app.click("get-started");
        }
        app.change(going());
        assert_eq!(app.heading().as_deref(), Some("Setting up Macus"));
        app.answer(Answer::Review(plan()));
        assert_eq!(app.heading().as_deref(), Some("Setting up Macus"));
    }
}

#[gpui_kit::test]
fn shows_each_state_of_a_step(cx: &mut TestAppContext) {
    let mut first = run("a", Stage::Checks, 30);
    first.record(event(Stage::Checks, StepState::AlreadyDone, 1));
    let download = |elapsed, done| Event {
        bytes: Some((done, SIZE)),
        ..event(Stage::Download, StepState::Active, elapsed)
    };
    first.record(download(2, 0));
    first.record(download(30, 336_000_000));
    let mut app = App::open(cx, with(first.clone()));
    assert_eq!(
        app.step("Check this"),
        "Check this Mac, no work needed, Already done"
    );
    assert_eq!(
        app.step("Download"),
        "Download the Linux system, under way, 28 s"
    );
    assert_eq!(app.step("Prepare"), "Prepare the disk, not started");
    assert_eq!(app.all("ProgressIndicator").len(), 2);
    assert!(app.buttons().is_empty());
    assert_eq!(
        app.announced(),
        "Setting up Macus. Download the Linux system"
    );

    // The bar never moves back, not even when the download starts over.
    let before = app.done();
    assert!(before > 0.);
    first.record(download(31, 0));
    app.change(with(first.clone()));
    assert_eq!(app.done(), before);

    let mut boot = run("a", Stage::FirstBoot, 60);
    boot.record(Event {
        phase: Some(Phase::Packages),
        ..event(Stage::FirstBoot, StepState::Active, 20)
    });
    app.change(with(boot));
    assert!(app.done() > before);
    assert_eq!(
        app.step("Start Linux"),
        "Start Linux for the first time, under way, 59 s"
    );
    assert_eq!(app.all("ProgressIndicator").len(), 1);

    // Another run has a bar of its own.
    app.change(with(run("b", Stage::Checks, 0)));
    assert!(app.done() < before);
}

#[gpui_kit::test]
fn a_run_that_ends_well_leads_on(cx: &mut TestAppContext) {
    let mut app = App::open(cx, Standing::default());
    app.review();
    app.click("set-up");
    let mut run = run("a", Stage::Readiness, 60);
    app.started(Started::Going(Box::new(with(run.clone()))));
    assert_eq!(app.heading().as_deref(), Some("Setting up Macus"));
    run.progress = Progress::Ready;
    app.change(Standing {
        run: Some(run),
        published: true,
    });
    assert_eq!(app.heading().as_deref(), Some("Macus is running"));
    assert_eq!(app.announced(), "Macus is running. Setup is complete.");
    assert!(app.focused(|setup| &setup.page));
    app.key("tab");
    app.key("enter");
    assert_eq!(app.page(), Some(Page::Instances));
    assert_eq!(app.product.asked(), (1, 1, 0));
}

#[gpui_kit::test]
fn a_failure_waits_for_the_owner(cx: &mut TestAppContext) {
    let mut app = App::open(cx, with(failed("a", Stage::Download)));
    assert_eq!(app.heading().as_deref(), Some("Setup failed"));
    assert!(app.says("The sample failed."));
    assert!(app.says("so it starts from the beginning"));
    assert_eq!(
        app.step("Download"),
        "Download the Linux system, not finished"
    );
    assert_eq!(
        app.announced(),
        "Setup failed. Download the Linux system. The sample failed. The disk and your Incus data were kept. The download was not finished, so it starts from the beginning"
    );
    assert_eq!(app.buttons(), ["Copy Diagnostics", "Try Again"]);
    app.key("enter");
    app.w.executor().advance_clock(Duration::from_secs(600));
    app.change(with(failed("a", Stage::Download)));
    assert_eq!(app.product.asked(), (0, 0, 0));

    // Continue needs a server that could be used.
    app.change(Standing {
        published: true,
        ..with(failed("a", Stage::Download))
    });
    assert_eq!(app.buttons(), ["Continue", "Copy Diagnostics", "Try Again"]);

    // Try Again has no plan that the owner saw.
    app.click("try-again");
    app.click("try-again");
    assert_eq!(*app.product.seen.borrow(), [None]);
    // The next run can show up before the reply to the press.
    app.change(with(run("b", Stage::Download, 1)));
    assert_eq!(
        app.announced(),
        "Setting up Macus. Download the Linux system"
    );
    app.change(with(failed("b", Stage::FirstBoot)));
    assert!(app.says("The disk, your Incus data and the finished download were kept."));
    app.click("try-again");
    app.started(Started::Changed(Answer::Homebrew("/sample".into())));
    assert_eq!(app.heading().as_deref(), Some("Macus is already set up"));
}

/// The buttons are disabled then, or not there. This does not rely on it.
#[gpui_kit::test]
fn a_request_out_of_turn_does_nothing(cx: &mut TestAppContext) {
    let mut app = App::open(cx, Standing::default());
    app.ask(Setup::start);
    assert_eq!(app.product.asked(), (0, 0, 0));
    app.ask(Setup::check);
    app.ask(Setup::check);
    assert_eq!(app.product.asked(), (1, 0, 0));
    app.answer(Answer::Review(plan()));
    app.ask(Setup::start);
    app.ask(Setup::start);
    app.ask(Setup::check);
    assert_eq!(app.product.asked(), (1, 1, 0));

    let mut app = App::at(cx, Location::Translocated, Standing::default());
    app.ask(Setup::check);
    let going = with(run("a", Stage::Download, 9));
    app.change(going);
    app.ask(Setup::start);
    assert_eq!(app.product.asked(), (0, 0, 0));
}

/// The files still tell of the run that failed before.
#[gpui_kit::test]
fn an_earlier_run_does_not_come_back(cx: &mut TestAppContext) {
    let earlier = |published| Standing {
        published,
        ..with(failed("a", Stage::FirstBoot))
    };
    for answer in [
        Answer::Review(plan()),
        Answer::Homebrew("/sample".into()),
        Answer::Unclear,
    ] {
        let mut app = App::open(cx, earlier(false));
        app.click("try-again");
        app.started(Started::Changed(answer));
        let heading = app.heading();
        assert_ne!(heading.as_deref(), Some("Setup failed"));
        for published in [true, false] {
            app.change(earlier(published));
            assert_eq!(app.heading(), heading);
        }
    }
}

/// A setup from a terminal can end between two looks at the files.
#[gpui_kit::test]
fn a_run_that_ended_unseen_is_shown(cx: &mut TestAppContext) {
    let interrupted = |id| {
        let mut run = run(id, Stage::Services, 9);
        run.progress = Progress::Interrupted(None);
        with(run)
    };
    let ended = [
        (with(failed("b", Stage::Services)), "Setup failed"),
        (interrupted("b"), "Setup was interrupted"),
    ];
    for (standing, heading) in ended {
        for page in 0..6 {
            let mut app = App::open(cx, Standing::default());
            let answer = match page {
                0 => None,
                // The answer to this comes too late.
                1 => {
                    app.click("get-started");
                    None
                }
                2 => Some(Answer::Review(plan())),
                3 => Some(Answer::Homebrew("/sample".into())),
                4 => Some(Answer::Unclear),
                _ => {
                    app.review();
                    app.click("set-up");
                    app.started(Started::Silent);
                    None
                }
            };
            if let Some(answer) = answer {
                app.click("get-started");
                app.answer(answer);
            }
            app.change(standing.clone());
            assert_eq!(app.heading().as_deref(), Some(heading), "page {page}");
            assert_eq!(app.buttons(), ["Copy Diagnostics", "Try Again"]);
            app.answer(Answer::Review(plan()));
            assert_eq!(app.heading().as_deref(), Some(heading), "page {page}");

            // From here on the owner knows of it.
            app.click("try-again");
            app.started(Started::Changed(Answer::Unclear));
            app.change(standing.clone());
            assert_eq!(
                app.heading().as_deref(),
                Some("This Mac could not be checked")
            );
        }
    }
}

/// One that ended well is no news, whether or not the owner knows of it.
#[gpui_kit::test]
fn a_run_that_ended_well_unseen_changes_nothing(cx: &mut TestAppContext) {
    let ready = |id| {
        let mut run = run(id, Stage::Readiness, 60);
        run.progress = Progress::Ready;
        with(run)
    };
    let mut app = App::open(cx, ready("a"));
    for id in ["a", "b"] {
        app.change(ready(id));
        assert_eq!(app.heading().as_deref(), Some("Welcome to Macus"));
    }
    app.change(Standing {
        published: true,
        ..ready("b")
    });
    assert_eq!(app.page(), Some(Page::Overview));
}

/// Setup was asked for, and another run failed before the answer.
fn pressed(cx: &mut TestAppContext, again: bool) -> App<'_> {
    let mut app;
    if again {
        app = App::open(cx, with(failed("a", Stage::Download)));
        app.click("try-again");
    } else {
        app = App::open(cx, Standing::default());
        app.review();
        app.click("set-up");
    }
    let heading = app.heading();
    app.change(with(failed("b", Stage::Services)));
    assert_eq!(app.announced(), "Starting setup");
    assert_eq!(app.heading(), heading);
    app
}

/// The owner's own press goes on. Unless it starts setup, the other run shows.
#[gpui_kit::test]
fn a_run_that_ended_meanwhile_does_not_cancel_a_press(cx: &mut TestAppContext) {
    for again in [false, true] {
        let mut app = pressed(cx, again);
        let own = with(run("c", Stage::Checks, 1));
        app.started(Started::Going(Box::new(own)));
        assert_eq!(app.heading().as_deref(), Some("Setting up Macus"));

        for result in [
            Started::Changed(Answer::Review(plan())),
            Started::Refused(None),
            Started::Silent,
        ] {
            let mut app = pressed(cx, again);
            app.started(result);
            assert_eq!(app.heading().as_deref(), Some("Setup failed"));
            assert!(app.step("Start the Macus").ends_with("not finished"));
            // It is known now.
            app.click("try-again");
            app.started(Started::Refused(None));
            assert_eq!(app.heading().as_deref(), Some("Setup could not start"));
        }
    }
}

/// The owner reads these, so they do not go away by themselves.
#[gpui_kit::test]
fn an_answer_stays_when_a_server_appears(cx: &mut TestAppContext) {
    let mut app = App::open(cx, Standing::default());
    app.click("get-started");
    app.answer(Answer::Unclear);
    assert_eq!(app.buttons(), ["Check Again"]);
    app.change(Standing {
        published: true,
        ..Default::default()
    });
    assert_eq!(app.buttons(), ["Check Again", "Continue"]);
    app.click("continue");
    assert_eq!(app.page(), Some(Page::Instances));
}

/// Macus reports seldom, and the seconds count on meanwhile.
#[gpui_kit::test]
fn only_a_run_that_goes_on_is_drawn_each_second(cx: &mut TestAppContext) {
    let mut app = App::open(cx, with(run("a", Stage::FirstBoot, 60)));
    let setup = app.setup();
    let drawn = Rc::new(Cell::new(0));
    let count = drawn.clone();
    let _watch = app
        .w
        .update(|_, cx| cx.observe(&setup, move |_, _| count.set(count.get() + 1)));
    let seconds = |app: &mut App| {
        tree(app.w);
        drawn.set(0);
        for _ in 0..5 {
            app.w.executor().advance_clock(Duration::from_secs(1));
            app.w.run_until_parked();
        }
        drawn.get()
    };
    assert_eq!(seconds(&mut app), 5);
    app.change(with(failed("a", Stage::FirstBoot)));
    assert_eq!(seconds(&mut app), 0);
}

#[gpui_kit::test]
fn a_run_that_vanishes_is_interrupted(cx: &mut TestAppContext) {
    let mut app = App::open(cx, with(run("a", Stage::FirstBoot, 60)));
    app.change(Standing::default());
    assert_eq!(app.heading().as_deref(), Some("Setup was interrupted"));
    assert_eq!(
        app.step("Start Linux"),
        "Start Linux for the first time, not finished"
    );
    assert_eq!(app.buttons(), ["Copy Diagnostics", "Try Again"]);
    assert_eq!(app.product.asked(), (0, 0, 0));
}

#[gpui_kit::test]
fn a_setup_without_a_word_is_not_repeated(cx: &mut TestAppContext) {
    for (started, heading, text) in [
        (
            Started::Refused(Message::new("Another start runs.")),
            "Setup could not start",
            "Another start runs.",
        ),
        (
            Started::Refused(None),
            "Setup could not start",
            "Macus gave no reason.",
        ),
        (
            Started::Silent,
            "Setup has not reported anything yet",
            "does not start it again by itself",
        ),
        (
            Started::Going(Default::default()),
            "Setup has not reported anything yet",
            "does not start it again by itself",
        ),
    ] {
        let mut app = App::open(cx, Standing::default());
        app.review();
        app.click("set-up");
        app.started(started);
        assert_eq!(app.heading().as_deref(), Some(heading));
        assert!(app.says(text), "{text}");
        // It can only look again, not start again.
        assert_eq!(app.buttons(), ["Check Again", "Copy Diagnostics"]);
        app.key("enter");
        app.w.executor().advance_clock(Duration::from_secs(600));
        assert_eq!(app.product.asked(), (1, 1, 0));
        // It reports after all.
        app.change(with(run("a", Stage::Download, 40)));
        assert_eq!(app.heading().as_deref(), Some("Setting up Macus"));
    }
}

#[gpui_kit::test]
fn copies_diagnostics_on_request(cx: &mut TestAppContext) {
    let mut app = App::open(cx, with(failed("a", Stage::Services)));
    app.click("copy-diagnostics");
    app.click("copy-diagnostics");
    assert_eq!(app.product.asked(), (0, 0, 1));
    assert_eq!(app.buttons(), ["Collecting diagnostics", "Try Again"]);
    app.product.texts.send("sample text".into());
    app.w.run_until_parked();
    let copied = app
        .w
        .update(|_, cx| cx.read_from_clipboard().unwrap().text().unwrap());
    assert_eq!(copied, "sample text");
    assert_eq!(app.buttons(), ["Diagnostics copied", "Try Again"]);
    assert_eq!(app.announced(), "Diagnostics copied");
}

#[gpui_kit::test]
fn a_connected_app_with_a_ready_runtime_leaves_the_failure(cx: &mut TestAppContext) {
    let standing = || Standing {
        published: true,
        ..with(failed("a", Stage::FirstBoot))
    };
    let mut app = App::open(cx, standing());
    app.receive(live(Health::Ready));
    assert!(app.heading().is_some(), "it is not connected");
    app.product.enrolled.set(true);
    app.receive(live(Health::Failed));
    app.receive(missing());
    assert!(app.heading().is_some(), "the runtime is not ready");
    let mut lost = live(Health::Ready);
    let attempt = lost.begin();
    assert!(lost.apply(&attempt, observation::Event::Offline));
    assert!(lost.snapshot().is_some());
    app.receive(lost);
    assert!(app.heading().is_some(), "that was the last reading");
    app.click("try-again");
    app.receive(live(Health::Ready));
    assert_eq!(app.announced(), "Starting setup");
    app.started(Started::Changed(Answer::Unclear));
    app.receive(live(Health::Ready));
    assert!(app.heading().is_some(), "the owner has not read this");

    let mut app = App::open(cx, standing());
    app.product.enrolled.set(true);
    app.receive(live(Health::Ready));
    assert_eq!(app.page(), Some(Page::Overview));
    assert_eq!(app.product.asked(), (0, 0, 0));

    // A run that goes on stays on screen.
    let mut app = App::open(cx, with(run("a", Stage::FirstBoot, 9)));
    app.product.enrolled.set(true);
    app.receive(live(Health::Ready));
    assert_eq!(app.heading().as_deref(), Some("Setting up Macus"));

    let mut app = App::open(cx, standing());
    app.click("continue");
    assert_eq!(app.page(), Some(Page::Instances));
}

/// Tab goes from the page to its buttons in reading order.
#[gpui_kit::test]
fn the_keyboard_reaches_every_button(cx: &mut TestAppContext) {
    let mut app = App::open(
        cx,
        Standing {
            published: true,
            ..with(failed("a", Stage::FirstBoot))
        },
    );
    assert!(app.focused(|setup| &setup.page));
    app.key("tab");
    assert!(app.focused(|setup| &setup.main));
    app.key("tab");
    assert!(app.focused(|setup| &setup.copy));
    app.key("space");
    assert_eq!(app.product.asked(), (0, 0, 1));
    app.key("tab");
    assert!(app.focused(|setup| &setup.skip));
    app.key("enter");
    assert_eq!(app.page(), Some(Page::Instances));
}

#[gpui_kit::test]
fn keys_scroll_a_page_that_does_not_fit(cx: &mut TestAppContext) {
    let mut app = App::open(cx, Standing::default());
    app.review();
    app.w.simulate_resize(size(px(800.), px(540.)));
    let offset = |app: &mut App| {
        tree(app.w);
        let setup = app.setup();
        setup.read_with(app.w, |setup, _| setup.scroll.offset().y)
    };
    assert_eq!(offset(&mut app), px(0.));
    app.key("end");
    let end = offset(&mut app);
    assert!(end < px(0.));
    app.key("pagedown");
    assert_eq!(offset(&mut app), end);
    app.key("home");
    assert_eq!(offset(&mut app), px(0.));
}
