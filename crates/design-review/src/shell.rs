//! An invented shell in the real Terminal tab. Nothing runs behind it, so what
//! is typed goes nowhere.
use crate::{actions, sample};
use gpui_kit::{
    AnyView, App, Context, Entity, FocusHandle, Focusable, IntoElement, Render, Subscription,
    Window, prelude::*,
};
use observation::{InstanceKey, ShellEnd, ShellState};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};
use terminal::{Engine, Event, Session, Size, State, Terminal};
use workspace_ui::{Console, ShellNews, Workspace};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Ready,
    Opening,
    Open,
    WholeScreen,
    Bell,
    Paused,
    NotRunning,
    NotCurrent,
    Ended,
    Status,
    NoShell,
    NoSu,
    AgentSilent,
    Stopped,
    Gone,
    TimeLimit,
    Closed,
    Lost,
    Behind,
    Busy,
    NotOpened,
    BadUser,
}

pub const SCENES: [(&str, Scene); 22] = [
    ("ShellReady", Scene::Ready),
    ("ShellOpening", Scene::Opening),
    ("ShellOpen", Scene::Open),
    ("ShellWholeScreen", Scene::WholeScreen),
    ("ShellBell", Scene::Bell),
    ("ShellPaused", Scene::Paused),
    ("ShellNotRunning", Scene::NotRunning),
    ("ShellNotCurrent", Scene::NotCurrent),
    ("ShellEnded", Scene::Ended),
    ("ShellExitStatus", Scene::Status),
    ("ShellNoSh", Scene::NoShell),
    ("ShellNoSu", Scene::NoSu),
    ("ShellAgentSilent", Scene::AgentSilent),
    ("ShellStopped", Scene::Stopped),
    ("ShellGone", Scene::Gone),
    ("ShellTimeLimit", Scene::TimeLimit),
    ("ShellClosed", Scene::Closed),
    ("ShellLost", Scene::Lost),
    ("ShellBehind", Scene::Behind),
    ("ShellBusy", Scene::Busy),
    ("ShellNotOpened", Scene::NotOpened),
    ("ShellBadUser", Scene::BadUser),
];

impl Scene {
    fn user(self) -> &'static str {
        match self {
            Self::NoSu => "sample-user",
            Self::BadUser => "sample user",
            _ => "root",
        }
    }

    /// Whether the owner has chosen **Open shell**, and what came of it.
    fn news(self) -> Option<Vec<ShellNews>> {
        use Scene::*;
        let ended = |why| Some(vec![ShellNews::State(ShellState::Ended(why))]);
        let open = |more: &[ShellNews]| Some([&[OPENED], more].concat());
        match self {
            Ready | NotRunning | NotCurrent | BadUser => None,
            Opening => Some(Vec::new()),
            // The terminal rings by itself when it has printed.
            Open | WholeScreen | Bell => open(&[]),
            Paused => open(&[ShellNews::State(ShellState::Open { paused: true })]),
            Behind => open(&[ShellNews::Refused]),
            Ended => ended(ShellEnd::Exited(Some(0))),
            Status => ended(ShellEnd::Exited(Some(1))),
            NoShell => ended(ShellEnd::NoSh),
            NoSu => ended(ShellEnd::NoSu),
            AgentSilent => ended(ShellEnd::AgentSilent),
            Stopped => ended(ShellEnd::Stopped),
            Gone => ended(ShellEnd::Gone),
            TimeLimit => ended(ShellEnd::TimeLimit),
            Closed => ended(ShellEnd::Closed),
            Lost => ended(ShellEnd::Lost),
            Busy => ended(ShellEnd::Busy),
            NotOpened => ended(ShellEnd::NotOpened),
        }
    }

    /// Written by hand, for this size of the terminal.
    fn output(self, size: Size) -> String {
        match self {
            Self::WholeScreen => whole_screen(size),
            Self::Bell => format!("{}\x07", session()),
            Self::Ended => format!("{}exit\r\n", session()),
            Self::Status => format!("{}exit 1\r\n", session()),
            _ => session(),
        }
    }
}

const OPENED: ShellNews = ShellNews::State(ShellState::Open { paused: false });

const PROMPT: &str = "\x1b[1;32msample-web\x1b[0m:\x1b[1;34m~\x1b[0m$ ";

/// A shell that shows colors, styles, wide and combining characters. Enough
/// lines come before it to scroll back.
fn session() -> String {
    use std::fmt::Write;
    let mut out = format!("{PROMPT}sample-log --all\r\n");
    for line in 1..=60 {
        let minute = line - 1;
        let (color, word) = match line % 10 {
            0 => (31, "error"),
            5 => (33, "warn "),
            _ => (32, "info "),
        };
        write!(
            out,
            "\x1b[90m2026-11-23 10:{minute:02}\x1b[0m \x1b[{color}m{word}\x1b[0m sample line {line}\r\n"
        )
        .unwrap();
    }
    write!(out, "{PROMPT}sample-colors\r\n").unwrap();
    for first in [30, 90] {
        for color in first..first + 8 {
            write!(out, "\x1b[{color}m sample \x1b[0m").unwrap();
        }
        out.push_str("\r\n");
    }
    write!(
        out,
        "\x1b[1mbold\x1b[0m \x1b[4munderline\x1b[0m \x1b[9mstrike\x1b[0m \x1b[7m inverse \x1b[0m \x1b[38;2;200;80;160mits own color\x1b[0m\r\n\
         世界 こんにちは e\u{301} │ ├── ─┐\r\n\
         This session is invented. What you type goes nowhere.\r\n{PROMPT}"
    )
    .unwrap();
    out
}

/// A program that uses the whole screen draws all of it again for each size.
fn whole_screen(size: Size) -> String {
    use std::fmt::Write;
    let width = size.columns;
    let bar = |text: &str| {
        let text: String = text.chars().take(width).collect();
        format!("\x1b[7m{text:<width$}\x1b[0m")
    };
    let mut out = format!("\x1b[?1049h\x1b[2J\x1b[H{}", bar(" sample-monitor"));
    for (row, (name, load)) in [
        ("sample-init", 2),
        ("sample-worker", 18),
        ("sample-cache", 9),
        ("sample-proxy", 5),
        ("sample-logger", 1),
    ]
    .into_iter()
    .enumerate()
    {
        let (color, line) = (32 + row % 5, row + 3);
        let load = "█".repeat(load);
        write!(
            out,
            "\x1b[{line};2H{:>5}  {name:<16}\x1b[{color}m{load}\x1b[0m",
            row * 40 + 1
        )
        .unwrap();
    }
    let last = size.rows;
    write!(out, "\x1b[{last};1H{}\x1b[3;2H", bar(" q quit")).unwrap();
    out
}

/// Where the review stands, for the page and for the shells it opens.
#[derive(Clone, Default)]
pub struct Stage(Rc<Set>);

#[derive(Default)]
struct Set {
    /// The scene under way, unless the owner opens a shell themself.
    scene: Cell<Option<Scene>>,
    /// The owner opened a shell.
    opened: Cell<bool>,
    terminal: RefCell<Option<Entity<Terminal>>>,
}

/// A terminal with an invented session.
struct Invented {
    terminal: Entity<Terminal>,
    _events: Subscription,
}

impl Console for Invented {
    fn view(&self) -> AnyView {
        self.terminal.clone().into()
    }
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.terminal.focus_handle(cx)
    }
    fn used(&self, cx: &App) -> bool {
        self.terminal.read(cx).used()
    }
    fn set_state(&self, state: ShellState, name: String, window: &mut Window, cx: &mut App) {
        let state = match state {
            ShellState::Opening => return,
            ShellState::Open { paused: false } => State::Open,
            ShellState::Open { paused: true } => State::Paused,
            ShellState::Ended(_) => State::Ended,
        };
        self.terminal
            .update(cx, |view, cx| view.set_state(state, name, window, cx));
    }
}

/// Give the page a Terminal tab.
pub fn offer(stage: &Stage, view: &mut Workspace, cx: &mut Context<Workspace>) {
    let set = stage.0.clone();
    view.offer_shell(
        move |_, window, cx| {
            let given = set.scene.get();
            let scene = given.unwrap_or(Scene::Open);
            if given.is_none() {
                set.opened.set(true);
                cx.defer_in(window, |view, window, cx| {
                    view.receive_shell(OPENED, window, cx)
                });
            }
            let session = Session::written(Engine::new(Size {
                columns: 80,
                rows: 24,
            }));
            let terminal = cx.new(|cx| Terminal::new(session, "Terminal", window, cx));
            let mut printed = false;
            let events = cx.subscribe_in(&terminal, window, move |view, terminal, event, w, cx| {
                match event {
                    // There is no program to take it.
                    Event::Input(_) => {}
                    Event::Resized(size) => {
                        if !printed || scene == Scene::WholeScreen {
                            let output = scene.output(*size);
                            terminal.update(cx, |view, cx| view.show(output.as_bytes(), cx));
                        }
                        printed = true;
                    }
                    Event::Bell => view.receive_shell(ShellNews::Bell, w, cx),
                }
            });
            set.terminal.replace(Some(terminal.clone()));
            Some(Box::new(Invented {
                terminal,
                _events: events,
            }))
        },
        cx,
    );
}

/// The Terminal page: the real workspace with one instance open.
pub struct Shell {
    pub workspace: Entity<Workspace>,
    stage: Stage,
    actions: actions::Shared,
    scene: usize,
    open: Rc<RefCell<Option<InstanceKey>>>,
}

impl Shell {
    pub fn new(embedded: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (stage, actions) = (Stage::default(), actions::Shared::default());
        let open = Rc::new(RefCell::new(None));
        let (visits, choose) = (actions.clone(), open.clone());
        let moved = Rc::new(Cell::new(false));
        let moves = moved.clone();
        let workspace = cx.new(|cx| {
            let first = sample::sample(sample::Scenario::Healthy);
            let mut view = Workspace::new(first.observation, window, cx);
            if embedded {
                view.embed();
            }
            view.use_clock(sample::clock);
            view.bind(window, cx, |_, _| {});
            view.offer_instances(
                || {},
                move |instance| {
                    visits.borrow_mut().leave();
                    choose.replace(instance);
                    moves.set(true);
                },
                cx,
            );
            actions::offer(&actions, &mut view, cx);
            offer(&stage, &mut view, cx);
            view
        });
        cx.observe_in(&workspace, window, move |this, view, window, cx| {
            if moved.take() {
                this.publish(None, cx);
            }
            if this.stage.0.opened.take() {
                let open = SCENES.iter().position(|(_, scene)| *scene == Scene::Open);
                this.scene = open.unwrap();
                cx.notify();
            }
            actions::pass(&this.actions, &view, window, cx);
        })
        .detach();
        let mut this = Self {
            workspace,
            stage,
            actions,
            scene: 0,
            open,
        };
        this.show(0, window, cx);
        this
    }

    #[allow(dead_code)] // The renderer names its pictures itself.
    pub fn scene(&self) -> &'static str {
        SCENES[self.scene].0
    }

    pub fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // An action under way ends first.
        if self.actions.borrow_mut().advance() {
            self.publish(None, cx);
            return cx.notify();
        }
        self.show((self.scene + 1) % SCENES.len(), window, cx);
    }

    fn show(&mut self, to: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.scene = to;
        let scene = SCENES[to].1;
        let web = sample::instance_rows()
            .into_iter()
            .find(|row| row.project == "default" && row.name == "sample-web")
            .map(Arc::new)
            .expect("a sample instance");
        self.workspace.update(cx, |view, cx| {
            view.rehearse_shell(web.clone(), scene.user(), false, window, cx)
        });
        // A shell opens only in an instance that runs.
        self.publish(None, cx);
        if let Some(news) = scene.news() {
            self.stage.0.scene.set(Some(scene));
            self.workspace.update(cx, |view, cx| {
                view.rehearse_shell(web, scene.user(), true, window, cx);
                for news in news {
                    view.receive_shell(news, window, cx);
                }
            });
            self.stage.0.scene.set(None);
        }
        self.publish(Some(scene), cx);
        cx.notify();
    }

    /// Send the page its list and the open instance, as this scene has them.
    fn publish(&self, scene: Option<Scene>, cx: &mut Context<Self>) {
        use sample::Scenario::{Closed, Healthy};
        let (list, instance, status) = match scene {
            Some(Scene::Gone) => (Healthy, sample::Scene::Gone, None),
            Some(Scene::NotRunning | Scene::Stopped) => (Healthy, sample::Scene::NotRunning, None),
            Some(Scene::Paused) => (Healthy, sample::Scene::Live, Some("Frozen")),
            Some(Scene::NotCurrent) => (Closed, sample::Scene::Closed, None),
            _ => (Healthy, sample::Scene::Live, None),
        };
        let mut update = sample::sample(list);
        let open = self.open.borrow();
        let mut actions = self.actions.borrow_mut();
        update.opened = open.as_ref().map(|key| {
            let status = status.or_else(|| actions.status(key));
            sample::opened_as(instance, key, status)
        });
        actions.follow(&mut update);
        drop(actions);
        self.workspace
            .update(cx, |view, cx| view.receive(update, cx));
    }

    #[allow(dead_code)] // Only the renderer types without a person.
    pub fn focus_terminal(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(terminal) = &*self.stage.0.terminal.borrow() {
            window.focus(&terminal.focus_handle(cx), cx);
        }
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.workspace.clone()
    }
}
