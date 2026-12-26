//! The Terminal tab of an open instance: the tabs, the user, the state of the
//! shell and the question before leaving it. The host opens the shell and hands
//! over the terminal as a [`Console`]. No terminal content passes here.
use super::*;
use gpui_kit::{
    AnyElement, AnyView, Focusable, Subscription, Task,
    assets::IconName,
    base::{Tab, Tabs, actions::Confirm},
    component::{
        Disableable, Icon, Sizable, WindowExt,
        button::{Button, ButtonVariants},
        dialog::{DialogFooter, DialogId},
        input::{Input, InputEvent, InputState},
    },
};
use instances::text;
use observation::{Instance, InstanceState, NoShell, ShellEnd, ShellState, ShellUser};
use panel::Tone;
use std::{rc::Rc, sync::Arc, time::Duration};

const NOTE: &str = "What you do in this shell can change the instance. Macus records that a shell was opened, not what you type.";
const INVALID: &str = "This user name is not valid. Use 1 to 32 letters, digits, dots, hyphens or underscores. Do not start with a dot or a hyphen.";
const REFUSED: &str =
    "The shell is behind. What you typed or pasted last was not sent. Try again in a moment.";
const PROBABLY: &str = "Programs in the shell have probably ended too.";
/// How long the bell marks the state line, and how long a refusal stays.
const MARK: Duration = Duration::from_millis(600);
const REFUSAL: Duration = Duration::from_secs(5);
/// The width of the user field.
const USER: f32 = 140.;

/// One shell in a terminal of the host. Dropping it ends the shell and forgets
/// its text.
pub trait Console {
    fn view(&self) -> AnyView;
    fn focus_handle(&self, cx: &App) -> FocusHandle;
    /// Whether the owner has typed or pasted.
    fn used(&self, cx: &App) -> bool;
    /// Take input only while the shell is open and not paused. `name` is for
    /// assistive technology.
    fn set_state(&self, state: ShellState, name: String, window: &mut Window, cx: &mut App);
}

/// What the host says about the shell it opened last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellNews {
    State(ShellState),
    Bell,
    /// Too much input waits, so what came last was not taken.
    Refused,
}

type Opener =
    Rc<dyn Fn(ShellUser, &mut Window, &mut Context<Workspace>) -> Option<Box<dyn Console>>>;

/// What the owner does that ends the shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Leave {
    Back,
    Page(Page),
    Quit,
}

/// Asked before the owner leaves a shell they have used.
struct Question {
    window: DialogId,
    to: Leave,
}

/// The host's part, and the question while it is open.
#[derive(Default)]
pub(super) struct Shells {
    opener: Option<Opener>,
    question: Option<Question>,
}

/// Why no shell can open now.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Closed {
    /// The list is on its way.
    Unknown,
    /// With the status of the instance.
    No(NoShell, String),
}

/// The state in words. Icon and color repeat it.
struct Words {
    title: &'static str,
    body: String,
    icon: IconName,
    tone: Tone,
}

/// The tab of one open instance. It goes with its page.
pub(super) struct Shell {
    /// The Terminal tab shows. The page opens on the other one.
    shown: bool,
    /// Around both tabs.
    tabs: FocusHandle,
    user: Entity<InputState>,
    open: FocusHandle,
    /// Holds the focus from the click until the shell is open.
    panel: FocusHandle,
    console: Option<Box<dyn Console>>,
    state: Option<ShellState>,
    /// Whose shell it is.
    owner: String,
    marked: bool,
    refused: bool,
    timers: [Task<()>; 2],
    /// Said instead of the state until that changes.
    aside: Option<&'static str>,
    /// What the state, the shell and the page said last, and whether the shell
    /// spoke last on the other tab.
    said: String,
    shell_said: Option<String>,
    page_said: String,
    speaks: bool,
    _events: [Subscription; 2],
}

fn reason(why: NoShell, status: &str) -> String {
    match why {
        NoShell::NotRunning if status.trim().is_empty() => "The instance is not running.".into(),
        NoShell::NotRunning => format!(
            "The instance is not running. Its status is {}.",
            observation::visible(status)
        ),
        NoShell::Paused => "The instance is paused.".into(),
        NoShell::Gone => "The instance no longer exists.".into(),
        NoShell::NotCurrent => "The list of instances is not current.".into(),
        NoShell::Creating => "Macus is still creating this instance.".into(),
    }
}

impl Words {
    fn new(title: &'static str, body: impl Into<String>, icon: IconName, tone: Tone) -> Self {
        Self {
            title,
            body: body.into(),
            icon,
            tone,
        }
    }

    fn unavailable(title: &'static str, why: NoShell, status: &str, p: Palette) -> Self {
        let (icon, tone) = match why {
            NoShell::NotRunning | NoShell::Paused | NoShell::Creating => {
                (IconName::Info, Tone::neutral(p))
            }
            NoShell::NotCurrent => (IconName::ClockAlert, p.stale.into()),
            NoShell::Gone => (IconName::CircleX, p.denied.into()),
        };
        Self::new(title, reason(why, status), icon, tone)
    }

    fn ended(why: ShellEnd, p: Palette) -> Self {
        const NOT_OPENED: &str = "The shell did not open";
        const ENDED: &str = "Shell ended";
        let failed = |body: &str| Self::new(NOT_OPENED, body, IconName::CircleX, p.denied.into());
        let over = |body: String| Self::new(ENDED, body, IconName::Info, Tone::neutral(p));
        let cut = |why: &str| {
            let body = format!("{why} {PROBABLY}");
            Self::new(ENDED, body, IconName::ClockAlert, p.stale.into())
        };
        match why {
            ShellEnd::Unavailable(why) => Self::unavailable(NOT_OPENED, why, "", p),
            ShellEnd::Busy => failed("Macus is busy with other connections. Try again later."),
            ShellEnd::NotOpened => {
                failed("Macus did not confirm an open shell. The app did not ask again.")
            }
            ShellEnd::NoSh => failed("This image has no sh, which a shell needs."),
            ShellEnd::NoSu => failed("This image has no su, so only root can open a shell."),
            ShellEnd::AgentSilent => failed(
                "The virtual machine's agent does not answer. It may still be starting, or it has no Incus agent.",
            ),
            ShellEnd::Exited(None | Some(0)) | ShellEnd::Withdrawn => over(String::new()),
            ShellEnd::Exited(Some(status)) => over(format!("Its exit status was {status}.")),
            ShellEnd::Stopped => over("The instance stopped.".into()),
            ShellEnd::Gone => Self::new(
                ENDED,
                "The instance no longer exists.",
                IconName::CircleX,
                p.denied.into(),
            ),
            ShellEnd::TimeLimit => cut("Macus reached its time limit for a connection."),
            ShellEnd::Closed => cut("Macus ended the connection."),
            ShellEnd::Lost => cut("The connection was lost."),
        }
    }
}

/// Whether the shell never ran, so that there is nothing to read.
fn never_ran(why: ShellEnd) -> bool {
    use ShellEnd::*;
    matches!(
        why,
        Unavailable(_) | Busy | NotOpened | NoSh | NoSu | AgentSilent | Withdrawn
    )
}

impl Shell {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let user = cx.new(|cx| InputState::new(window, cx).default_value("root"));
        let tabs = cx.focus_handle();
        let typed = cx.subscribe(&user, |this, user, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(opened) = &mut this.instances.opened
            {
                let valid = ShellUser::new(&user.read(cx).value()).is_some();
                opened.shell.check(valid);
                cx.notify();
            }
        });
        // Focus must not go to a tab that is scrolled out of view.
        let entered = cx.on_focus_in(&tabs, window, |this, _, cx| {
            this.scroll.set_offset(Default::default());
            cx.notify();
        });
        Self {
            shown: false,
            tabs,
            user,
            open: cx.focus_handle().tab_stop(true),
            panel: cx.focus_handle(),
            console: None,
            state: None,
            owner: String::new(),
            marked: false,
            refused: false,
            timers: [Task::ready(()), Task::ready(())],
            aside: None,
            said: String::new(),
            shell_said: None,
            page_said: String::new(),
            speaks: false,
            _events: [typed, entered],
        }
    }

    pub(super) fn shown(&self) -> bool {
        self.shown
    }

    pub(super) fn tabs(&self) -> &FocusHandle {
        &self.tabs
    }

    /// Opening or open.
    fn runs(&self) -> bool {
        matches!(
            self.state,
            Some(ShellState::Opening | ShellState::Open { .. })
        )
    }

    /// Leaving it now would end what the owner may be doing.
    fn in_use(&self, cx: &App) -> bool {
        self.runs() && self.console.as_ref().is_some_and(|shell| shell.used(cx))
    }

    /// The terminal, once the shell has run.
    fn terminal(&self) -> Option<&dyn Console> {
        let opening = self.state == Some(ShellState::Opening);
        self.console.as_deref().filter(|_| !opening)
    }

    /// What can have focus below the top row.
    pub(super) fn focus_handles(&self, cx: &App) -> Vec<FocusHandle> {
        let mut handles = vec![self.panel.clone()];
        if !self.runs() {
            handles.extend([self.user.focus_handle(cx), self.open.clone()]);
        }
        handles.extend(self.terminal().map(|shell| shell.focus_handle(cx)));
        handles
    }

    /// Where focus goes from a control of this tab that is gone.
    pub(super) fn fallback(&self, cx: &App) -> FocusHandle {
        match self.terminal() {
            Some(shell) => shell.focus_handle(cx),
            None if self.runs() => self.panel.clone(),
            None => self.open.clone(),
        }
    }

    fn check(&mut self, valid: bool) {
        match (valid, self.aside == Some(INVALID)) {
            (false, _) => self.aside = Some(INVALID),
            // The state needs no words again.
            (true, true) => self.aside = Some(""),
            _ => {}
        }
    }

    fn words(&self, closed: Option<&Closed>, p: Palette) -> Words {
        match (self.state, closed) {
            (Some(ShellState::Opening), _) => {
                Words::new("Opening a shell", "", IconName::Info, p.live.into())
            }
            (Some(ShellState::Open { paused: false }), _) => {
                Words::new("Shell open", "", IconName::CircleCheck, p.current.into())
            }
            (Some(ShellState::Open { paused: true }), _) => Words::new(
                "The instance is paused",
                "Typing is off until it resumes. What you type now is not kept.",
                IconName::ClockAlert,
                p.stale.into(),
            ),
            (Some(ShellState::Ended(why)), _) => Words::ended(why, p),
            (None, Some(Closed::No(why, status))) => {
                Words::unavailable("No shell can open now", *why, status, p)
            }
            (None, _) => Words::new("No shell open", NOTE, IconName::Info, Tone::neutral(p)),
        }
    }

    /// The user belongs to the state while the shell runs.
    fn title(&self, words: &Words) -> String {
        match self.state {
            Some(ShellState::Opening | ShellState::Open { paused: false }) => {
                format!("{} as {}", words.title, self.owner)
            }
            _ => words.title.into(),
        }
    }

    fn sentence(&self, words: &Words) -> String {
        format!("{}. {}", self.title(words), words.body)
            .trim()
            .into()
    }

    /// For the live region on the Terminal tab: each state once.
    fn speech(&mut self, words: &Words) -> String {
        let state = self.sentence(words);
        if self.said != state {
            self.said = state.clone();
            self.aside = None;
        }
        self.shell_said = self.state.is_some().then(|| state.clone());
        self.speaks = false;
        self.aside.map_or(state, Into::into)
    }

    /// For the live region on the other tab: what the page says, and each new
    /// state of the shell in between.
    pub(super) fn beside(&mut self, page: String, p: Palette) -> String {
        let shell = self.state.map(|_| self.sentence(&self.words(None, p)));
        if shell.is_some() && shell != self.shell_said {
            self.speaks = true;
        } else if page != self.page_said || shell.is_none() {
            self.speaks = false;
        }
        self.page_said = page;
        self.shell_said = shell;
        match &self.shell_said {
            Some(shell) if self.speaks => shell.clone(),
            _ => self.page_said.clone(),
        }
    }
}

impl Workspace {
    /// Offer a shell in the open instance. `open` runs only when the owner
    /// chooses **Open shell**, once for each time. The host then reports to
    /// [`Self::receive_shell`]. Without this call there is no Terminal tab.
    pub fn offer_shell(
        &mut self,
        open: impl Fn(ShellUser, &mut Window, &mut Context<Self>) -> Option<Box<dyn Console>> + 'static,
        cx: &mut Context<Self>,
    ) {
        self.shells.opener = Some(Rc::new(open));
        cx.notify();
    }

    /// Show what became of the shell. The page can be below the one that
    /// connects an agent.
    pub fn receive_shell(&mut self, news: ShellNews, window: &mut Window, cx: &mut Context<Self>) {
        match news {
            // Only a new state moves the focus.
            ShellNews::State(_) => {
                self.below(window, cx, |this, w, cx| this.take_shell_news(news, w, cx))
            }
            _ => self.take_shell_news(news, window, cx),
        }
    }

    fn take_shell_news(&mut self, news: ShellNews, window: &mut Window, cx: &mut Context<Self>) {
        let Some(opened) = &mut self.instances.opened else {
            return;
        };
        let title = opened.title();
        let shell = &mut opened.shell;
        // Nothing comes from one that is gone.
        let Some(console) = &shell.console else {
            return;
        };
        cx.notify();
        let state = match news {
            ShellNews::Bell => {
                shell.marked = true;
                shell.aside.get_or_insert("Bell");
                return self.after(0, MARK, cx);
            }
            ShellNews::Refused => {
                shell.refused = true;
                shell.aside = Some(REFUSED);
                return self.after(1, REFUSAL, cx);
            }
            ShellNews::State(state) => state,
        };
        shell.state = Some(state);
        shell.refused = false;
        match state {
            ShellState::Opening => {}
            ShellState::Ended(why) if never_ran(why) => {
                // It takes the focus back from a question of its own.
                console.set_state(state, format!("Terminal, {title}, shell ended"), window, cx);
                let terminal = console.focus_handle(cx);
                let focused =
                    terminal.contains_focused(window, cx) || shell.panel.is_focused(window);
                shell.console = None;
                if why == ShellEnd::Withdrawn {
                    shell.state = None;
                }
                if focused {
                    window.focus(&shell.open, cx);
                }
            }
            ShellState::Open { .. } | ShellState::Ended(_) => {
                let what = match state {
                    ShellState::Open { paused: true } => "paused".into(),
                    ShellState::Ended(_) => "shell ended".into(),
                    _ => format!("shell open as {}", shell.owner),
                };
                console.set_state(state, format!("Terminal, {title}, {what}"), window, cx);
                if shell.panel.is_focused(window) {
                    window.focus(&console.focus_handle(cx), cx);
                }
            }
        }
    }

    /// Take the mark of a bell or the words of a refusal away again.
    fn after(&mut self, which: usize, time: Duration, cx: &mut Context<Self>) {
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(time).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(opened) = &mut this.instances.opened {
                    let shell = &mut opened.shell;
                    *[&mut shell.marked, &mut shell.refused][which] = false;
                    cx.notify();
                }
            });
        });
        if let Some(opened) = &mut self.instances.opened {
            opened.shell.timers[which] = task;
        }
    }

    /// Whether a shell can open in the open instance.
    fn shell_closed(&self) -> Option<Closed> {
        let no = |why, status: &str| Some(Closed::No(why, status.into()));
        let Some((instance, list)) = self.opened_instance() else {
            return no(NoShell::Gone, "");
        };
        match list {
            InstanceState::Current if self.is_making(instance) => no(NoShell::Creating, ""),
            InstanceState::Current => NoShell::status(&instance.status)
                .err()
                .and_then(|why| no(why, &instance.status)),
            // A window that was hidden has no list yet.
            InstanceState::Waiting => Some(Closed::Unknown),
            _ => no(NoShell::NotCurrent, ""),
        }
    }

    /// The owner chose **Open shell**.
    fn open_shell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(opener) = self.shells.opener.clone() else {
            return;
        };
        if self.shell_closed().is_some() {
            return;
        }
        let Some(opened) = &mut self.instances.opened else {
            return;
        };
        let shell = &mut opened.shell;
        // The second click of a double click.
        if shell.runs() {
            return;
        }
        let Some(user) = ShellUser::new(&shell.user.read(cx).value()) else {
            return;
        };
        // The text of the last one goes before the next one opens.
        shell.console = None;
        (shell.marked, shell.refused) = (false, false);
        shell.owner = user.name().into();
        shell.state = Some(ShellState::Opening);
        window.focus(&shell.panel, cx);
        cx.notify();
        let console = opener(user, window, cx);
        if let Some(opened) = &mut self.instances.opened {
            if console.is_none() {
                opened.shell.state = Some(ShellState::Ended(ShellEnd::NotOpened));
                window.focus(&opened.shell.open, cx);
            }
            opened.shell.console = console;
        }
    }

    /// Show the Terminal tab of this instance without a shell, or open one for
    /// this user, as if the owner had chosen it. For design review only: in an
    /// app, nothing but the owner opens a shell.
    pub fn rehearse_shell(
        &mut self,
        instance: Arc<Instance>,
        user: &str,
        open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.page != Page::Instances {
            self.select(Page::Instances, window, cx);
        }
        let opened = self.instances.opened.as_ref();
        if opened.is_none_or(|opened| *opened.key() != instance.key()) {
            self.open_listed(instance, window, cx);
        }
        self.show_tab(true, cx);
        let Some(opened) = &mut self.instances.opened else {
            return;
        };
        let shell = &mut opened.shell;
        (shell.console, shell.state) = (None, None);
        (shell.marked, shell.refused) = (false, false);
        let input = shell.user.clone();
        input.update(cx, |input, cx| input.set_value(user.to_owned(), window, cx));
        if open {
            self.open_shell(window, cx);
        }
    }

    fn show_tab(&mut self, terminal: bool, cx: &mut Context<Self>) {
        if let Some(opened) = &mut self.instances.opened
            && opened.shell.shown != terminal
        {
            opened.shell.shown = terminal;
            self.scroll.set_offset(Default::default());
            cx.notify();
        }
    }

    // Leaving

    /// Ask before the owner ends a shell they have used. False if there is
    /// nothing to ask, so that they can go on.
    pub(super) fn asks_to_leave(
        &mut self,
        to: Leave,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(opened) = &self.instances.opened else {
            return false;
        };
        if !opened.shell.in_use(cx) {
            return false;
        }
        if let Some(question) = &mut self.shells.question {
            question.to = to;
            return true;
        }
        let title = format!("End the shell in {}?", opened.title());
        // Only one question at a time.
        self.cancel_action(window, cx);
        let view = cx.entity().downgrade();
        let [keep, end] = std::array::from_fn(|_| cx.focus_handle().tab_stop(true));
        let first = keep.clone();
        let dialog = window.open_alert_dialog(cx, move |alert, _, _| {
            let answer = |yes: bool| {
                let view = view.clone();
                move |window: &mut Window, cx: &mut App| {
                    let _ = view.update(cx, |view, cx| view.answer_leaving(yes, window, cx));
                }
            };
            // Kit's dialog takes Enter before the button does, so the button's
            // place answers it.
            let button = |name: &'static str, yes, button: Button| {
                let (click, enter) = (answer(yes), answer(yes));
                div()
                    .debug_selector(move || name.into())
                    .on_action(move |_: &Confirm, window, cx| enter(window, cx))
                    .child(button.on_click(move |_, window, cx| click(window, cx)))
            };
            let no = Button::new("shell-keep")
                .label("Keep shell")
                .outline()
                .track_focus(&keep);
            let yes = Button::new("shell-end")
                .label("End shell")
                .danger()
                .track_focus(&end);
            let escape = answer(false);
            alert
                .title(title.clone())
                .description("Programs running in it will end.")
                // Enter from anywhere else in the dialog does nothing.
                .on_ok(|_, _, _| false)
                .on_cancel(move |_, window, cx| {
                    escape(window, cx);
                    false
                })
                .footer(
                    DialogFooter::new()
                        .child(button("shell-keep", false, no))
                        .child(button("shell-end", true, yes)),
                )
        });
        window.focus(&first, cx);
        self.shells.question = Some(Question { window: dialog, to });
        cx.notify();
        true
    }

    fn answer_leaving(&mut self, yes: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(question) = self.shells.question.take() else {
            return;
        };
        window.close_dialog_by_id(question.window, cx);
        cx.notify();
        if !yes {
            return;
        }
        if let Some(opened) = &mut self.instances.opened {
            opened.shell.console = None;
        }
        match question.to {
            Leave::Back => self.close_instance(window, cx),
            Leave::Page(page) => self.select(page, window, cx),
            Leave::Quit => cx.quit(),
        }
    }

    /// The shell ended by itself, or its page closed. There is nothing left to
    /// decide, and the owner stays where they are.
    pub(super) fn follow_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let opened = self.instances.opened.as_ref();
        if self.shells.question.is_some() && !opened.is_some_and(|open| open.shell.in_use(cx)) {
            cx.defer_in(window, |this, window, cx| {
                this.answer_leaving(false, window, cx)
            });
        }
    }

    /// Whether the window can close, which quits the app. If not, the owner is
    /// asked and the app quits when they choose it.
    pub fn may_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        !self.asks_to_leave(Leave::Quit, window, cx)
    }

    // The page

    /// The two tabs, if the host offers a shell.
    pub(super) fn instance_tabs(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.shells.opener.as_ref()?;
        let shell = &self.instances.opened.as_ref()?.shell;
        let p = palette(cx);
        let ring = window.last_input_was_keyboard();
        let tab = |label: &'static str, position, terminal| {
            let selected = shell.shown == terminal;
            Tab::new(label)
                .debug_selector(move || format!("tab-{label}"))
                .accessibility_label(label)
                .selected(selected)
                .set_position(position, 2)
                .h(px(24.))
                .px_2()
                .rounded(px(theme::CONTROL_RADIUS))
                .border_2()
                .border_color(gpui_kit::transparent_black())
                .cursor_pointer()
                .map(|tab| match selected {
                    true => tab
                        .bg(rgb(p.selection))
                        .text_color(rgb(p.text))
                        .font_weight(FontWeight::SEMIBOLD),
                    false => tab
                        .text_color(rgb(p.secondary))
                        .hover(|style| style.bg(rgb(p.hover))),
                })
                .when(ring, |tab| {
                    tab.focus(|style| style.border_color(rgb(p.focus)))
                })
                .on_click(cx.listener(move |this, _, _, cx| this.show_tab(terminal, cx)))
                .child(label)
        };
        Some(
            Tabs::new("instance-tabs")
                .debug_selector(|| "instance-tabs".into())
                .aria_label("Instance")
                .track_focus(&shell.tabs)
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap_1()
                .child(tab("Processes", 1, false))
                .child(tab("Terminal", 2, true))
                .into_any_element(),
        )
    }

    /// The page on the Terminal tab, below its top row, and what the live
    /// region says. It does not scroll. The terminal does.
    pub(super) fn terminal_view(
        &mut self,
        top: impl IntoElement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(AnyElement, String)> {
        let p = palette(cx);
        let closed = self.shell_closed();
        let shell = &mut self.instances.opened.as_mut()?.shell;
        let words = shell.words(closed.as_ref(), p);
        let announcement = shell.speech(&words);
        let shell = &self.instances.opened.as_ref()?.shell;
        let name = shell.user.read(cx).value();
        let invalid = !shell.runs() && ShellUser::new(&name).is_none();
        // The state says why, unless an ended shell has a reason of its own.
        let blocked = match &closed {
            Some(Closed::No(why, status)) if matches!(shell.state, Some(ShellState::Ended(_))) => {
                Some(reason(*why, status)).filter(|why| !words.body.contains(why.as_str()))
            }
            _ => None,
        };
        let body = if shell.refused {
            REFUSED.to_owned()
        } else if invalid && closed.is_none() {
            INVALID.to_owned()
        } else {
            match &blocked {
                Some(why) => format!("{} No shell can open now. {why}", words.body),
                None => words.body.clone(),
            }
        };
        let body = body.trim();
        let title = shell.title(&words);
        let user = title.strip_prefix(words.title).unwrap_or_default().trim();
        let line = div()
            .id("shell-state")
            .debug_selector(|| "shell-state".into())
            .role(Role::Heading)
            .aria_level(2)
            .aria_label(title.clone())
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded(px(theme::CONTROL_RADIUS))
            .when(shell.marked, |s| s.bg(rgb(p.selection)))
            .child(
                Icon::new(words.icon)
                    .small()
                    .text_color(rgb(words.tone.text)),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(words.title),
            )
            .when(!user.is_empty(), |s| {
                s.child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(rgb(p.secondary))
                        .child(user.to_owned()),
                )
            });
        let form = (!shell.runs()).then(|| self.shell_form(shell, closed.is_some(), invalid, cx));
        let ring = theme::focus_ring(&shell.panel, window, cx);
        let content = div()
            .id("shell-panel")
            .debug_selector(|| "shell-panel".into())
            .role(Role::TabPanel)
            .aria_label("Terminal")
            .track_focus(&shell.panel)
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(theme::GAP))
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
                            .gap(px(theme::GAP))
                            .min_h(px(theme::ROW))
                            .child(line)
                            .children(form),
                    )
                    .when(!body.is_empty(), |s| {
                        s.child(text("shell-reason", body, p).px_2())
                    }),
            )
            .children(shell.terminal().map(|shell| {
                div()
                    .debug_selector(|| "shell-terminal".into())
                    .flex_1()
                    .min_h_0()
                    .rounded(px(theme::CONTROL_RADIUS))
                    .border_1()
                    .border_color(rgb(p.divider))
                    .overflow_hidden()
                    .child(shell.view())
            }))
            .children(ring);
        let page = div()
            .id("instance-panel")
            .debug_selector(|| "instance-panel".into())
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .p(px(theme::GUTTER))
            .gap(px(theme::GAP))
            .child(top)
            .child(content);
        Some((page.into_any_element(), announcement))
    }

    /// The user and the button that opens a shell.
    fn shell_form(
        &self,
        shell: &Shell,
        closed: bool,
        invalid: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .child("User")
            .child(
                div()
                    .debug_selector(|| "shell-user".into())
                    .w(px(USER))
                    .child(
                        Input::new(&shell.user)
                            .aria_label("User")
                            .small()
                            .disabled(closed),
                    ),
            )
            .child(
                div().debug_selector(|| "open-shell".into()).child(
                    Button::new("open-shell")
                        .label("Open shell")
                        .small()
                        .outline()
                        .disabled(closed || invalid)
                        .track_focus(&shell.open)
                        .on_click(cx.listener(|this, _, window, cx| this.open_shell(window, cx))),
                ),
            )
    }
}

#[cfg(test)]
#[path = "shell_tests.rs"]
mod tests;
