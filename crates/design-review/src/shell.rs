//! An invented shell in the real terminal. Nothing runs behind it, so what is
//! typed goes nowhere. The Terminal tab gets these words in its own change.
use gpui_kit::{
    Context, Entity, Focusable, FontWeight, IntoElement, Render, Role, Subscription, Task, Window,
    assets::IconName,
    component::{
        Disableable, Icon, Sizable,
        button::Button,
        input::{Input, InputState},
        live_region::LiveRegion,
    },
    div,
    prelude::*,
    px, rgb,
};
use std::time::Duration;
use terminal::{Engine, Event, Session, Size, State, Terminal};
use workspace_ui::theme::{self, palette};

const INSTANCE: &str = "sample-web";
const NOTE: &str = "What you do in this shell can change the instance. Macus records that a shell was opened, not what you type.";
/// How long the bell marks the state line.
const MARK: Duration = Duration::from_millis(600);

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
}

pub const SCENES: [(&str, Scene); 18] = [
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
];

/// Where **Open shell** stands in a state.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Offer {
    /// A shell is open or opens.
    None,
    Disabled,
    Enabled,
}

impl Scene {
    pub fn user(self) -> &'static str {
        match self {
            Self::NoSu => "sample-user",
            _ => "root",
        }
    }

    /// What the terminal shows, or none if nothing was printed.
    fn terminal(self) -> Option<State> {
        use Scene::*;
        match self {
            Open | WholeScreen | Bell => Some(State::Open),
            Paused => Some(State::Paused),
            Ended | Status | Stopped | Gone | TimeLimit | Closed | Lost => Some(State::Ended),
            Ready | Opening | NotRunning | NotCurrent | NoShell | NoSu | AgentSilent => None,
        }
    }

    fn offer(self) -> Offer {
        use Scene::*;
        match self {
            Opening | Open | WholeScreen | Bell | Paused => Offer::None,
            NotRunning | NotCurrent | Stopped | Gone => Offer::Disabled,
            _ => Offer::Enabled,
        }
    }

    /// The title of the state and what explains it.
    pub fn words(self) -> (&'static str, &'static str) {
        use Scene::*;
        match self {
            Ready => ("No shell open", NOTE),
            Opening => ("Opening a shell", ""),
            Open | WholeScreen | Bell => ("Shell open", ""),
            Paused => (
                "The instance is paused",
                "Typing is off until it resumes. What you type now is not kept.",
            ),
            NotRunning => (
                "No shell can open now",
                "The instance is not running. Its status is Stopped.",
            ),
            NotCurrent => (
                "No shell can open now",
                "The list of instances is not current.",
            ),
            Ended => ("Shell ended", ""),
            Status => ("Shell ended", "Its exit status was 1."),
            NoShell => (
                "The shell did not open",
                "This image has no sh, which a shell needs.",
            ),
            NoSu => (
                "The shell did not open",
                "This image has no su, so only root can open a shell.",
            ),
            AgentSilent => (
                "The shell did not open",
                "The virtual machine's agent does not answer. It may still be starting, or it has no Incus agent.",
            ),
            Stopped => ("Shell ended", "The instance stopped."),
            Gone => ("Shell ended", "The instance no longer exists."),
            TimeLimit => (
                "Shell ended",
                "Macus reached its time limit for a connection. Programs in the shell have probably ended too.",
            ),
            Closed => (
                "Shell ended",
                "Macus ended the connection. Programs in the shell have probably ended too.",
            ),
            Lost => (
                "Shell ended",
                "The connection was lost. Programs in the shell have probably ended too.",
            ),
        }
    }

    fn look(self, p: theme::Palette) -> (u32, IconName) {
        use Scene::*;
        match self {
            Open | WholeScreen | Bell => (p.current.text, IconName::CircleCheck),
            Opening => (p.live.text, IconName::Info),
            Paused | NotCurrent | TimeLimit | Closed | Lost => (p.stale.text, IconName::ClockAlert),
            NoShell | NoSu | AgentSilent | Gone => (p.denied.text, IconName::CircleX),
            Ready | NotRunning | Ended | Status | Stopped => (p.secondary, IconName::Info),
        }
    }

    /// The terminal's name for assistive technology.
    fn terminal_name(self, user: &str) -> String {
        let state = match self.terminal() {
            Some(State::Paused) => "paused".into(),
            Some(State::Ended) => "shell ended".into(),
            _ => format!("shell open as {user}"),
        };
        format!("Terminal, {INSTANCE}, {state}")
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

pub struct Shell {
    scene: usize,
    /// Whose shell it is.
    owner: String,
    user: Entity<InputState>,
    terminal: Option<(Entity<Terminal>, Subscription)>,
    marked: bool,
    /// The bell is announced once in each state.
    rang: bool,
    _mark: Task<()>,
}

impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let user = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(Scene::Ready.user())
                .validate(|name, _| {
                    let valid = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
                    name.len() <= 32 && name.chars().all(valid)
                })
        });
        Self {
            scene: 0,
            owner: Scene::Ready.user().into(),
            user,
            terminal: None,
            marked: false,
            rang: false,
            _mark: Task::ready(()),
        }
    }

    pub fn scene(&self) -> &'static str {
        SCENES[self.scene].0
    }

    pub fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = (self.scene + 1) % SCENES.len();
        let user = SCENES[next].1.user();
        self.user
            .update(cx, |input, cx| input.set_value(user, window, cx));
        self.show(next, user.into(), window, cx);
    }

    fn show(&mut self, to: usize, owner: String, window: &mut Window, cx: &mut Context<Self>) {
        (self.scene, self.marked, self.rang) = (to, false, false);
        self._mark = Task::ready(());
        let scene = SCENES[to].1;
        let name = scene.terminal_name(&owner);
        self.owner = owner;
        self.terminal = scene.terminal().map(|state| {
            let session = Session::written(Engine::new(Size {
                columns: 80,
                rows: 24,
            }));
            let terminal = cx.new(|cx| {
                let mut view = Terminal::new(session, name.clone(), window, cx);
                view.set_state(state, name, window, cx);
                view
            });
            let mut printed = false;
            let events = cx.subscribe(&terminal, move |this, terminal, event, cx| match event {
                // There is no program to take it.
                Event::Input(_) => {}
                Event::Resized(size) => {
                    if !printed || scene == Scene::WholeScreen {
                        let output = scene.output(*size);
                        terminal.update(cx, |view, cx| view.show(output.as_bytes(), cx));
                    }
                    printed = true;
                }
                Event::Bell => this.ring(cx),
            });
            (terminal, events)
        });
        cx.notify();
    }

    fn ring(&mut self, cx: &mut Context<Self>) {
        (self.marked, self.rang) = (true, true);
        self._mark = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(MARK).await;
            let _ = this.update(cx, |this, cx| {
                this.marked = false;
                cx.notify();
            });
        });
        cx.notify();
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let user = self.user.read(cx).value().to_string();
        if user.is_empty() {
            return;
        }
        let open = SCENES.iter().position(|(_, scene)| *scene == Scene::Open);
        self.show(open.unwrap(), user, window, cx);
        self.focus_terminal(window, cx);
    }

    pub fn focus_terminal(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((terminal, _)) = &self.terminal {
            window.focus(&terminal.focus_handle(cx), cx);
        }
    }

    /// The user and the button that opens a shell.
    fn form(&self, offer: Offer, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .child("User")
            .child(
                div().w(px(140.)).child(
                    Input::new(&self.user)
                        .aria_label("User")
                        .small()
                        .disabled(offer == Offer::Disabled),
                ),
            )
            .child(
                div().debug_selector(|| "open-shell".into()).child(
                    Button::new("open-shell")
                        .label("Open shell")
                        .small()
                        .outline()
                        .disabled(offer == Offer::Disabled)
                        .on_click(cx.listener(|this, _, window, cx| this.open(window, cx))),
                ),
            )
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (p, scene) = (palette(cx), SCENES[self.scene].1);
        let (title, body) = scene.words();
        let (color, icon) = scene.look(p);
        let named = scene.offer() == Offer::None && scene != Scene::Paused;
        let user = named.then(|| format!("as {}", self.owner));
        let state = match &user {
            Some(user) => format!("{title} {user}"),
            None => title.to_owned(),
        };
        let said = match (self.rang, body) {
            (true, _) => "Bell".to_owned(),
            (_, "") => format!("{state}."),
            _ => format!("{state}. {body}"),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .p(px(theme::GUTTER))
            .gap(px(theme::GAP))
            .text_size(px(theme::CONTROL))
            .child(
                LiveRegion::new("shell-announcement", said)
                    .absolute()
                    .size_0()
                    .overflow_hidden(),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .min_h(px(theme::ROW))
                            .child(
                                div()
                                    .id("shell-state")
                                    .debug_selector(|| "shell-state".into())
                                    .role(Role::Heading)
                                    .aria_level(2)
                                    .aria_label(state)
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .px_2()
                                    .py_1()
                                    .rounded(px(theme::CONTROL_RADIUS))
                                    .when(self.marked, |s| s.bg(rgb(p.selection)))
                                    .child(Icon::new(icon).small().text_color(rgb(color)))
                                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                                    .children(
                                        user.map(|u| div().text_color(rgb(p.secondary)).child(u)),
                                    ),
                            )
                            .when(scene.offer() != Offer::None, |s| {
                                s.child(self.form(scene.offer(), cx))
                            }),
                    )
                    .when(!body.is_empty(), |s| {
                        s.child(
                            div()
                                .id("shell-reason")
                                .role(Role::Label)
                                .aria_label(body)
                                .px_2()
                                .text_color(rgb(p.secondary))
                                .child(body),
                        )
                    }),
            )
            .children(self.terminal.as_ref().map(|(terminal, _)| {
                div()
                    .flex_1()
                    .min_h_0()
                    .rounded(px(theme::CONTROL_RADIUS))
                    .border_1()
                    .border_color(rgb(p.divider))
                    .overflow_hidden()
                    .child(terminal.clone())
            }))
    }
}
