//! Starting, stopping and restarting an instance: the buttons, the
//! confirmation and what became of the action. The product decides and acts.
//! Nothing here reaches it except through [`Control`].
use super::*;
use gpui_kit::{
    AnyElement, SharedString,
    assets::IconName,
    base::actions::Confirm,
    component::{
        Disableable, Icon, Sizable, WindowExt,
        button::{Button, ButtonVariants},
        dialog::{AlertDialog, DialogFooter, DialogId},
    },
};
use observation::{
    Action, Actions, AskState, Blocked, Instance, InstanceKey, InstanceRows, InstanceState,
    Message, NoShell, Outcome, Run, Subject, Withheld, offered, visible,
};
use panel::Tone;
use parts::text;
use project::Projects;
use std::{cell::RefCell, rc::Rc, time::UNIX_EPOCH};
use titlebar::Group;

const STARTED: &str = "Started in the summary shows when it last started.";
pub(super) const ELSEWHERE: &str = "This was in the installation selected before.";

/// How the page reaches the product.
#[derive(Clone)]
pub(super) struct Control {
    /// Read the instance for a confirmation, and return its number.
    pub(super) ask: Rc<dyn Fn(InstanceKey, Action) -> u64>,
    pub(super) confirm: Rc<dyn Fn(u64)>,
    pub(super) dismiss: Rc<dyn Fn()>,
}

/// The open confirmation. It stays with one instance.
pub(super) struct Dialog {
    id: u64,
    place: Place,
    pub(super) key: InstanceKey,
    action: Action,
    /// The product has answered about it.
    seen: bool,
    state: AskState,
    /// An earlier request for the instance has an unknown result.
    unsure: bool,
    cancel: FocusHandle,
    accept: FocusHandle,
}

/// Where it appears: where the owner chose the action.
enum Place {
    /// Above the page of the instance.
    Window(DialogId),
    /// In the details, in place of their buttons. The focus goes back to the
    /// one that asked.
    Details(FocusHandle),
}

impl Dialog {
    pub(super) fn is_inline(&self) -> bool {
        matches!(self.place, Place::Details(_))
    }

    pub(super) fn handles(&self) -> [FocusHandle; 2] {
        [self.cancel.clone(), self.accept.clone()]
    }
}

type Press = (FocusHandle, parts::Action);

/// What the details offer for their instance.
pub(super) struct Offer {
    pub(super) buttons: Vec<Press>,
    /// Why the buttons are missing or cannot be used.
    pub(super) why: Option<String>,
    /// What became of the last action, and what the owner can do about it.
    pub(super) line: Option<(Line, Vec<Press>)>,
}

/// What a dialog shows. Kit draws it a little longer after it has closed.
#[derive(Clone)]
pub(super) struct Shown {
    pub(super) title: String,
    pub(super) body: String,
    pub(super) spoken: String,
    key: InstanceKey,
    action: Action,
    ready: bool,
    blocked: bool,
}

pub(super) struct Board {
    pub(super) control: Option<Control>,
    state: Actions,
    /// The owner has dismissed the result.
    read: bool,
    pub(super) dialog: Option<Dialog>,
    /// The number of what the owner confirmed, until the product answers.
    waiting: Option<u64>,
    /// By position: the first and the second button.
    actions: [FocusHandle; 2],
    force: FocusHandle,
    dismiss: FocusHandle,
    speaker: Speaker,
}

/// Says each step of something under way once, between what the page says.
#[derive(Default)]
pub(super) struct Speaker {
    page: String,
    step: Option<String>,
    /// The step spoke last.
    speaks: bool,
}

impl Speaker {
    pub(super) fn say(&mut self, step: Option<String>, page: String) -> String {
        if step.is_some() && self.step != step {
            self.speaks = true;
        } else if self.page != page || step.is_none() {
            self.speaks = false;
        }
        self.step = step;
        self.page = page;
        match &self.step {
            Some(step) if self.speaks => step.clone(),
            _ => self.page.clone(),
        }
    }
}

// Words

pub(super) fn who((project, name): &InstanceKey, with_project: bool) -> String {
    let shown = |text: &str| match visible(text) {
        text if text.trim().is_empty() => "—".to_owned(),
        text => text,
    };
    match with_project {
        true => format!("{} in project {}", shown(name), shown(project)),
        false => shown(name),
    }
}

/// As on the button and at the start of a question.
fn verb(action: Action) -> &'static str {
    match action {
        Action::Start => "Start",
        Action::Stop => "Stop",
        Action::Restart => "Restart",
        Action::ForceStop => "Force stop",
        Action::ForceRestart => "Force restart",
    }
}

fn button_id(action: Action) -> &'static str {
    match action {
        Action::Start => "action-start",
        Action::Stop | Action::ForceStop => "action-stop",
        Action::Restart | Action::ForceRestart => "action-restart",
    }
}

/// Doing, to do and done. Force is a way to do it, not another result.
fn forms(action: Action) -> [&'static str; 3] {
    match action {
        Action::Start => ["Starting", "start", "started"],
        Action::Stop | Action::ForceStop => ["Stopping", "stop", "stopped"],
        Action::Restart | Action::ForceRestart => ["Restarting", "restart", "restarted"],
    }
}

pub(super) fn sentences(parts: impl IntoIterator<Item = String>) -> String {
    let parts: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    parts.join(" ")
}

/// Why the owner cannot confirm, or why nothing was sent.
fn blocked(why: Blocked, name: &str) -> String {
    match why {
        Blocked::Temporary => format!(
            "{name} is temporary. Incus deletes it when it stops, so Macus does not stop it here."
        ),
        Blocked::Gone => format!("{name} was removed or renamed."),
        Blocked::Replaced => {
            format!("{name} is no longer the same instance, or it was changed.")
        }
        Blocked::Status => format!("The status of {name} no longer fits this action."),
        Blocked::NotCurrent => "The live list is no longer current.".into(),
        Blocked::Unreadable => format!("The app could not check {name}."),
        Blocked::NoConnection => "The app could not reach Macus.".into(),
        Blocked::Busy => "Another action is still under way.".into(),
        Blocked::Creating => "Macus is still creating this instance.".into(),
        Blocked::NotOffered => format!("This action is no longer offered for {name}."),
        Blocked::AccessRemoved => "Macus no longer trusts this app with workloads.".into(),
        Blocked::OtherInstallation => "Another installation was selected.".into(),
    }
}

/// Why there is no usable action.
fn withheld(why: Withheld) -> String {
    match why {
        Withheld::Docker => {
            "Docker manages this instance. Use the docker command to start or stop it."
        }
        Withheld::UnknownKind => "This app does not know this type of instance.",
        Withheld::NotCurrent(Some(why)) => {
            return format!("Not available. {}", access::reason(why));
        }
        Withheld::NotCurrent(None) => "Not available until the list is current.",
        Withheld::Paused => "The instance is paused. Use incus resume first.",
        Withheld::Failed => "Incus reports an error. Use incus info to see it.",
        Withheld::Changing => "The instance is changing.",
        Withheld::Creating => "Macus is still creating this instance.",
        Withheld::UnknownStatus => "This app does not know this status.",
    }
    .into()
}

/// Whether `why`, which the buttons of the actions give, is also the reason
/// that no shell can open.
pub(super) fn explains(why: &str, shell: NoShell, list: InstanceState) -> bool {
    let same = match (shell, list) {
        (NoShell::Paused, _) => Withheld::Paused,
        (NoShell::Creating, _) => Withheld::Creating,
        (NoShell::NotCurrent, InstanceState::NotCurrent(why)) => Withheld::NotCurrent(Some(why)),
        _ => return false,
    };
    why == withheld(same)
}

/// What the owner confirms: which instance, and what happens to it.
fn question(
    key: &InstanceKey,
    action: Action,
    subject: &Subject,
    processes: Option<u64>,
    unsure: bool,
) -> String {
    let listed = Instance {
        project: key.0.clone(),
        name: key.1.clone(),
        kind: subject.kind.clone(),
        status: subject.status.clone(),
        image: None,
    };
    let created = subject.created.duration_since(UNIX_EPOCH).ok();
    let created = created.map_or_else(
        || "—".into(),
        |since| format!("{} UTC", instance::utc(since.as_secs() as i64)),
    );
    let mut lines = vec![format!(
        "Project {} · {} · Created {created}",
        instances::cell(&listed, 1),
        instances::cell(&listed, 2)
    )];
    let again = matches!(action, Action::Restart | Action::ForceRestart);
    if action == Action::Start {
        lines.push("Its programs will run and use CPU and memory.".into());
        if subject.saved_memory {
            lines.push("It continues from its saved memory.".into());
        }
        if subject.temporary {
            lines.push("It is temporary. Incus will delete it when it stops.".into());
        }
    } else if action.is_forced() {
        lines.push("It ends at once, as if the power was cut. Unsaved data may be lost.".into());
    } else {
        lines.push(
            "Everything in it stops, including open terminals and connections. Its disk is kept."
                .into(),
        );
        if let Some(count) = processes {
            let unit = if count == 1 { "process" } else { "processes" };
            lines.push(format!("It has {} {unit} now.", instance::count(count)));
        }
        lines.push("It has 60 seconds to shut down.".into());
    }
    if again {
        lines.push("Then it starts again.".into());
    }
    if unsure {
        lines.push("An earlier request may still be running.".into());
    }
    lines.join("\n")
}

/// What became of something the owner asked for, in words. Icon and color
/// repeat it.
pub(super) struct Line {
    pub(super) tone: Tone,
    pub(super) icon: IconName,
    pub(super) title: String,
    pub(super) body: String,
    /// From Incus, for the screen only.
    pub(super) message: Option<Message>,
}

impl Line {
    /// For the live region, without the message from Incus.
    pub(super) fn words(&self) -> String {
        sentences([format!("{}.", self.title), self.body.clone()])
    }

    /// The line, with `more` below its words and its buttons at the end.
    pub(super) fn draw(
        self,
        [line, detail]: [&'static str; 2],
        more: Option<AnyElement>,
        buttons: impl IntoIterator<Item = AnyElement>,
        p: Palette,
    ) -> AnyElement {
        let message = self.message.as_ref();
        let message = message.map(|message| format!("Incus says: {}", message.text()));
        let body = sentences([self.body, message.unwrap_or_default()]);
        div()
            .id(line)
            .debug_selector(|| line.into())
            .role(Role::Group)
            .aria_label(self.title.clone())
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded(px(theme::CONTROL_RADIUS))
            .bg(rgb(self.tone.fill))
            .border_1()
            .border_color(rgb(self.tone.border))
            .child(Icon::new(self.icon).text_color(rgb(self.tone.text)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(self.title))
                    .when(!body.is_empty(), |s| {
                        s.child(text(detail, &body, p).text_size(px(theme::SMALL)))
                    })
                    .children(more),
            )
            .children(buttons)
            .into_any_element()
    }
}

/// `status` is what the current list says about the same instance.
fn line(run: &Run, with_project: bool, status: Option<&str>, p: Palette) -> Line {
    let mut line = result(run, with_project, status, p);
    // This reason says it already.
    if run.elsewhere && run.outcome != Some(Outcome::NotSent(Blocked::OtherInstallation)) {
        line.body = sentences([line.body, ELSEWHERE.into()]);
    }
    line
}

fn result(run: &Run, with_project: bool, status: Option<&str>, p: Palette) -> Line {
    let who = who(&run.key, with_project);
    let [doing, act, done] = forms(run.action);
    let failed: Tone = p.denied.into();
    let doubt: Tone = p.stale.into();
    let clean = matches!(run.action, Action::Stop | Action::Restart);
    let restart = run.action.forced() == Some(Action::ForceRestart);
    let new = |tone, icon, title: String, body: String, message: Option<Message>| Line {
        tone,
        icon,
        title,
        body,
        message,
    };
    match &run.outcome {
        None => {
            let time = if clean {
                "It has 60 seconds to shut down."
            } else {
                ""
            };
            let body = sentences([time.into(), "You can leave this page.".into()]);
            new(
                p.live.into(),
                IconName::Info,
                format!("{doing} {who}"),
                body,
                None,
            )
        }
        Some(Outcome::Done) => {
            let boots = run.action != Action::Stop
                && run.action != Action::ForceStop
                && run.subject.kind == "virtual-machine";
            let body = if boots {
                "The virtual machine may still be booting."
            } else {
                ""
            };
            let title = format!("{who} was {done}");
            new(
                p.current.into(),
                IconName::CircleCheck,
                title,
                body.into(),
                None,
            )
        }
        Some(Outcome::NotSent(why)) => {
            let body = sentences([blocked(*why, &who), "Nothing was sent.".into()]);
            let title = format!("{who} was not {done}");
            new(failed, IconName::CircleX, title, body, None)
        }
        Some(Outcome::Refused { gone, message }) => {
            let body = if *gone {
                "The instance no longer exists."
            } else {
                "Nothing changed."
            };
            let title = format!("Macus refused to {act} {who}");
            new(
                failed,
                IconName::CircleX,
                title,
                body.into(),
                message.clone(),
            )
        }
        Some(Outcome::OutOfTime { .. }) => {
            let body = if restart {
                "It may still stop later, and then it may not start again."
            } else {
                "It may still stop later."
            };
            let title = format!("{who} did not shut down in 60 seconds");
            new(doubt, IconName::ClockAlert, title, body.into(), None)
        }
        Some(Outcome::Failed(message)) => new(
            failed,
            IconName::CircleX,
            format!("Incus could not {act} {who}"),
            String::new(),
            message.clone(),
        ),
        Some(Outcome::Unknown { accepted, .. }) => {
            let known = if *accepted {
                "Macus accepted this request, but the app does not know how it ended. It did not send it again."
            } else {
                "Macus may have received this request. The app did not send it again."
            };
            // Only a current list says what is so now.
            let fact = match (run.action, status) {
                // The list and the summary are of another installation.
                _ if run.elsewhere => String::new(),
                (Action::Restart | Action::ForceRestart, _) => STARTED.to_owned(),
                (Action::Start, Some("Running" | "Ready")) => "It is running now.".into(),
                (Action::Stop | Action::ForceStop, Some("Stopped")) => "It is stopped now.".into(),
                _ => String::new(),
            };
            let title = format!("Unknown whether {who} was {done}");
            let body = sentences([known.into(), fact]);
            new(doubt, IconName::ClockAlert, title, body, None)
        }
    }
}

/// Whose actions a page shows.
#[derive(Clone, Copy)]
pub(super) enum Among<'a> {
    All,
    Project(&'a str),
    Instance(&'a InstanceKey),
}

impl Board {
    pub(super) fn new(cx: &mut Context<Projects>) -> Self {
        let handle = || cx.focus_handle().tab_stop(true);
        Self {
            control: None,
            state: Actions::default(),
            read: false,
            dialog: None,
            waiting: None,
            actions: [handle(), handle()],
            force: handle(),
            dismiss: handle(),
            speaker: Speaker::default(),
        }
    }

    /// The buttons beside the result of an action.
    pub(super) fn news(&self) -> [&FocusHandle; 2] {
        [&self.force, &self.dismiss]
    }

    /// The confirmation in the details, if one is open.
    pub(super) fn inline(&self) -> Option<&Dialog> {
        self.dialog.as_ref().filter(|dialog| dialog.is_inline())
    }

    /// The action to show, unless the owner has read its result.
    fn run(&self) -> Option<&Run> {
        self.state.run.as_ref().filter(|_| !self.read)
    }

    /// The buttons for an instance, and why they cannot be used.
    fn choices(
        &self,
        instance: &Instance,
        list: InstanceState,
        making: bool,
    ) -> (&'static [Action], Option<String>) {
        if making {
            return (&[], Some(withheld(Withheld::Creating)));
        }
        let offer = offered(instance, list);
        if self.state.is_running()
            && let Some(run) = &self.state.run
            && !matches!(offer, Err(Withheld::Docker))
        {
            let [doing, ..] = forms(run.action);
            let why = format!(
                "Not available while {} {}.",
                doing.to_lowercase(),
                // Another instance has to be named in full.
                who(&run.key, run.key != instance.key())
            );
            return (
                Action::for_status(&instance.status).unwrap_or(&[]),
                Some(why),
            );
        }
        match offer {
            Ok(actions) => (actions, None),
            // The status is the last known one, so the buttons stay in place.
            Err(why @ Withheld::NotCurrent(_)) => (
                Action::for_status(&instance.status).unwrap_or(&[]),
                Some(withheld(why)),
            ),
            Err(why) => (&[], Some(withheld(why))),
        }
    }

    fn run_on(&self, among: Among) -> Option<&Run> {
        self.run().filter(|run| match among {
            Among::All => true,
            // The same name in another installation is another one.
            Among::Project(name) => run.key.0 == name && !run.elsewhere,
            Among::Instance(key) => run.key == *key && !run.elsewhere,
        })
    }

    /// Each step of an action once, between what the page says.
    pub(super) fn announce(&mut self, page: String, p: Palette) -> String {
        let step = self.run().map(|run| line(run, true, None, p).words());
        self.speaker.say(step, page)
    }
}

impl Projects {
    /// The open instance, or else the one whose details show, with the state
    /// of the list, unless it is gone.
    pub(super) fn opened_instance(&self) -> Option<(&Instance, InstanceState)> {
        let listed = match &self.instances.opened {
            Some(opened) => (!opened.is_gone()).then(|| opened.listed()),
            None => {
                let beside = self.instances.beside().filter(|b| !b.is_gone());
                beside.map(|beside| beside.listed())
            }
        }?;
        let list = self.instances.data.clone();
        let list = list.and_then(|list| access::known(self.connection, list));
        let state = list.map_or(InstanceState::Waiting, |list| list.state);
        Some((listed, state))
    }

    /// Whether Macus is still creating the open instance for this app.
    pub(super) fn is_making(&self, instance: &Instance) -> bool {
        let list = self.instances.data.as_ref();
        list.is_some_and(|list| list.is_making(instance))
    }

    /// The buttons for the open instance, and why they cannot be used.
    fn opened_choices(&self) -> Option<(&'static [Action], Option<String>)> {
        let (instance, list) = self.opened_instance()?;
        let making = self.is_making(instance);
        Some(self.board.choices(instance, list, making))
    }

    /// What can have focus here, in the order of the page. Now shows every
    /// action.
    pub(super) fn action_handles(&self, everywhere: bool) -> Vec<FocusHandle> {
        let board = &self.board;
        if board.control.is_none() {
            return Vec::new();
        }
        // It takes the place of the buttons in the details.
        let asks = board.inline().is_some();
        let mut handles = Vec::new();
        if let Some((actions, _)) = self.opened_choices()
            && !asks
        {
            handles.extend(board.actions[..actions.len()].iter().cloned());
        }
        let opened = self.instances.opened.as_ref().map(|open| open.key());
        let among = match opened {
            Some(key) => Among::Instance(key),
            None if everywhere => Among::All,
            None => Among::Project(self.instances.project()),
        };
        if let Some(run) = board.run_on(among) {
            let beside = self.is_beside(&run.key);
            if beside && asks {
                return handles;
            }
            if (opened.is_some() || beside)
                && run.outcome == Some(Outcome::OutOfTime { force: true })
            {
                handles.push(board.force.clone());
            }
            if run.outcome.is_some() {
                handles.push(board.dismiss.clone());
            }
        }
        handles
    }

    /// Where focus goes when a button of an instance is gone: to its first
    /// action, or else to the way back.
    pub(super) fn action_fallback(&self, window: &Window) -> Option<FocusHandle> {
        let board = &self.board;
        let mut own = board.actions.iter().chain([&board.force, &board.dismiss]);
        if !own.any(|handle| handle.is_focused(window)) {
            return None;
        }
        let place = match &self.instances.opened {
            Some(opened) => opened.back(),
            None => {
                self.instances.beside().filter(|b| !b.is_gone())?;
                &self.instances.panel[1]
            }
        };
        let choices = self.opened_choices();
        let usable = choices.is_some_and(|(actions, why)| !actions.is_empty() && why.is_none());
        let handle = if usable { &board.actions[0] } else { place };
        Some(handle.clone())
    }

    /// Whether the details of this instance show, so that they say what became
    /// of its action.
    fn is_beside(&self, key: &InstanceKey) -> bool {
        let beside = self.instances.beside().filter(|b| !b.is_gone());
        beside.is_some_and(|beside| beside.key() == key)
    }

    /// What the details offer. The caller puts each button in its place.
    pub(super) fn panel_offer(&self, cx: &mut Context<Self>) -> Offer {
        let mut offer = Offer {
            buttons: Vec::new(),
            why: None,
            line: None,
        };
        let board = &self.board;
        let Some((instance, list)) = self.opened_instance() else {
            return offer;
        };
        if board.control.is_none() {
            return offer;
        }
        let key = instance.key();
        let (actions, why) = board.choices(instance, list, self.is_making(instance));
        let ask = |id, action: Action, focus: &FocusHandle| {
            let (key, from) = (key.clone(), focus.clone());
            let button = parts::Action::new(id, format!("{}…", verb(action)), focus)
                .name(format!("{} {}", verb(action), who(&key, true)))
                .disabled(why.is_some())
                .on_press(cx.listener(move |this, _, window, cx| {
                    this.ask_action(key.clone(), action, &from, window, cx)
                }));
            (focus.clone(), button)
        };
        // Restart comes first, as on the page of the instance.
        let shown = actions.iter().rev().zip(&board.actions);
        offer.buttons = shown
            .map(|(&action, focus)| ask(button_id(action), action, focus))
            .collect();
        if let Some(run) = board.run_on(Among::Instance(&key)) {
            let status = (list == InstanceState::Current).then_some(instance.status.as_str());
            let line = line(run, false, status, palette(cx));
            let force = match run.outcome {
                Some(Outcome::OutOfTime { force: true }) => run.action.forced(),
                _ => None,
            };
            let force = force.map(|action| ask("action-force", action, &board.force));
            let dismiss = run.outcome.is_some().then(|| {
                let button = parts::Action::new("action-dismiss", "Dismiss", &board.dismiss)
                    .name("Dismiss this result")
                    .on_press(cx.listener(|this, _, _, cx| this.dismiss_result(cx)));
                (board.dismiss.clone(), button)
            });
            offer.line = Some((line, force.into_iter().chain(dismiss).collect()));
        }
        offer.why = why;
        offer
    }

    /// The text of a confirmation as it is now.
    pub(super) fn asked(&self, dialog: &Dialog) -> Option<String> {
        self.shown(dialog.id).map(|shown| shown.body)
    }

    /// The words of the confirmation in the details, and its buttons.
    pub(super) fn inline_question(
        &self,
        dialog: &Dialog,
        cx: &mut Context<Self>,
    ) -> Option<(Shown, [Press; 2])> {
        let id = dialog.id;
        let shown = self.shown(id)?;
        let answer = |yes| cx.listener(move |this, _, window, cx| this.answer(id, yes, window, cx));
        let no = if shown.blocked { "Close" } else { "Cancel" };
        let no = parts::Action::new("action-cancel", no, &dialog.cancel).on_press(answer(false));
        let yes = parts::Action::new("action-confirm", verb(dialog.action), &dialog.accept)
            .name(format!(
                "{} {}",
                verb(dialog.action),
                who(&dialog.key, true)
            ))
            .primary()
            .disabled(!shown.ready)
            .on_press(answer(true));
        let buttons = [(dialog.cancel.clone(), no), (dialog.accept.clone(), yes)];
        Some((shown, buttons))
    }

    /// The owner has read what became of the action.
    fn dismiss_result(&mut self, cx: &mut Context<Self>) {
        self.board.read = true;
        cx.notify();
    }

    /// The actions of the open instance, for the title bar.
    pub(super) fn action_controls(&self, cx: &mut Context<Self>) -> Option<Group> {
        self.board.control.as_ref()?;
        let (instance, list) = self.opened_instance()?;
        let key = instance.key();
        let (actions, why) = self.board.choices(instance, list, self.is_making(instance));
        // Restart comes first, so that Stop stays at the edge.
        let shown = actions.iter().rev().zip(&self.board.actions);
        let controls = shown.map(|(&action, focus)| {
            let (key, from) = (key.clone(), focus.clone());
            let text = format!("{}…", verb(action));
            let button = titlebar::Control::text(button_id(action), text, focus)
                .name(format!("{} {}", verb(action), who(&key, true)))
                .disabled(why.is_some());
            // The page says why it is off, and the button says so to assistive
            // technology.
            let button = match &why {
                Some(why) => button.description(why.clone()),
                None => button,
            };
            button.on_press(cx.listener(move |this, _, window, cx| {
                this.ask_action(key.clone(), action, &from, window, cx)
            }))
        });
        let controls: Vec<_> = controls.collect();
        (!controls.is_empty()).then(|| Group::new(controls))
    }

    /// What the page of the open instance says first: what became of the last
    /// action, and why there is none now.
    pub(super) fn action_news(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(opened) = &self.instances.opened else {
            return Vec::new();
        };
        let among = Among::Instance(opened.key());
        let list = self.instances.data.as_ref();
        let live = self.connection == Connection::Live;
        let list = list.filter(|list| live && list.state == InstanceState::Current);
        let line = self.action_line(among, list.map(|list| &list.rows), cx);
        // The line says that this one is under way.
        let runs = self.board.run_on(among).filter(|run| run.outcome.is_none());
        let why = self.board.control.as_ref().and(self.opened_choices());
        let why = why.and_then(|(_, why)| why).filter(|_| runs.is_none());
        let why = why.map(|why| {
            text("action-reason", &why, palette(cx))
                .flex_shrink_0()
                .text_size(px(theme::RECORD))
                .line_height(px(18.))
                .into_any_element()
        });
        line.into_iter().chain(why).collect()
    }

    /// Show what the product says about the confirmation and the action.
    pub(super) fn receive_actions(
        &mut self,
        mut actions: Actions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let board = &mut self.board;
        // The product keeps the question until it has seen the confirmation.
        // Its last result is over until then.
        let ask = actions.ask.as_ref().map(|ask| ask.id);
        board.waiting = board.waiting.filter(|id| ask == Some(*id));
        if board.waiting.is_some() {
            actions.run = None;
        }
        if let Some(dialog) = &mut board.dialog
            && !matches!(dialog.state, AskState::Blocked(_))
        {
            match &actions.ask {
                Some(ask) if ask.id == dialog.id => {
                    dialog.seen = true;
                    dialog.state = ask.state.clone();
                }
                // The product has closed it. Its reason can have been lost.
                _ if dialog.seen => dialog.state = AskState::Blocked(Blocked::NotOffered),
                _ => {}
            }
            if !matches!(dialog.state, AskState::Ready(_)) && dialog.accept.is_focused(window) {
                window.focus(&dialog.cancel, cx);
            }
        }
        board.state = actions;
        cx.notify();
    }

    fn ask_action(
        &mut self,
        key: InstanceKey,
        action: Action,
        from: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(control) = self.board.control.clone() else {
            return;
        };
        let board = &self.board;
        if board.dialog.is_some() || board.waiting.is_some() || board.state.is_running() {
            return;
        }
        let id = (control.ask)(key.clone(), action);
        let unsure = self.board.state.run.as_ref().is_some_and(|run| {
            let unknown = matches!(run.outcome, Some(Outcome::Unknown { .. }));
            run.key == key && unknown && !run.elsewhere
        });
        let [cancel, accept] = std::array::from_fn(|_| cx.focus_handle().tab_stop(true));
        let place = if self.instances.opened.is_none() {
            Place::Details(from.clone())
        } else {
            let view = cx.entity().downgrade();
            let last = RefCell::new(None);
            let handles = [cancel.clone(), accept.clone()];
            Place::Window(window.open_alert_dialog(cx, move |alert, window, cx| {
                let Some(view) = view.upgrade() else {
                    return alert;
                };
                if let Some(shown) = view.read(cx).shown(id) {
                    // The project can disappear between product answers.
                    if shown.blocked && handles[1].is_focused(window) {
                        window.focus(&handles[0], cx);
                    }
                    last.replace(Some(shown));
                }
                match &*last.borrow() {
                    Some(shown) => confirmation(alert, id, shown, &handles, &view),
                    None => alert,
                }
            }))
        };
        window.focus(&cancel, cx);
        self.board.dialog = Some(Dialog {
            id,
            place,
            key,
            action,
            seen: false,
            state: AskState::Checking,
            unsure,
            cancel,
            accept,
        });
        cx.notify();
    }

    /// The words of the open dialog, if it is this one.
    fn shown(&self, id: u64) -> Option<Shown> {
        let dialog = self.board.dialog.as_ref().filter(|open| open.id == id)?;
        let name = who(&dialog.key, false);
        let processes = match &self.instances.opened {
            Some(open) if *open.key() == dialog.key => open.processes(),
            Some(_) => None,
            None => {
                let beside = self.instances.beside();
                let beside = beside.filter(|beside| *beside.key() == dialog.key);
                beside.and_then(|beside| beside.processes())
            }
        };
        let body = match &dialog.state {
            AskState::Checking => format!("Checking {name}…"),
            AskState::Blocked(why) => sentences([blocked(*why, &name), "Nothing was sent.".into()]),
            AskState::Ready(subject) => question(
                &dialog.key,
                dialog.action,
                subject,
                processes,
                dialog.unsure,
            ),
        };
        let checking = dialog.state == AskState::Checking;
        Some(Shown {
            title: format!("{} {name}?", verb(dialog.action)),
            spoken: if checking {
                String::new()
            } else {
                body.clone()
            },
            body,
            key: dialog.key.clone(),
            action: dialog.action,
            ready: matches!(dialog.state, AskState::Ready(_)),
            blocked: matches!(dialog.state, AskState::Blocked(_)),
        })
    }

    /// The owner pressed a button of this dialog. It may have closed already.
    fn answer(&mut self, id: u64, yes: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.board.dialog.as_ref().is_none_or(|open| open.id != id) {
            return;
        }
        if yes {
            self.confirm_action(window, cx);
        } else {
            self.cancel_action(window, cx);
        }
    }

    /// Close the confirmation. Nothing is sent.
    pub(super) fn cancel_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.close_dialog(window, cx).is_some()
            && let Some(control) = &self.board.control
        {
            (control.dismiss)();
        }
    }

    /// The page below an open confirmation is gone. It stays in the window and
    /// says that nothing was sent. One in the details goes with them.
    pub(super) fn withdraw_action(&mut self) {
        let board = &mut self.board;
        if board.dialog.is_some()
            && let Some(control) = &board.control
        {
            (control.dismiss)();
        }
        board.dialog.take_if(|dialog| dialog.is_inline());
        // Dismissal can take time. Even a late Ready must not enable an
        // action on a replacement with the same project and instance names.
        if let Some(dialog) = &mut board.dialog
            && !matches!(dialog.state, AskState::Blocked(_))
        {
            dialog.state = AskState::Blocked(Blocked::NotOffered);
        }
    }

    fn confirm_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ready = |dialog: &Dialog| matches!(dialog.state, AskState::Ready(_));
        if self.board.dialog.as_ref().is_some_and(ready)
            && let Some(dialog) = self.close_dialog(window, cx)
            && let Some(control) = &self.board.control
        {
            (control.confirm)(dialog.id);
            // The last result is over, also if the next one is the same.
            self.board.state.run = None;
            self.board.read = false;
            self.board.waiting = Some(dialog.id);
        }
    }

    fn close_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Dialog> {
        let dialog = self.board.dialog.take()?;
        cx.notify();
        match &dialog.place {
            // Kit gives focus back to the button.
            Place::Window(id) => window.close_dialog_by_id(*id, cx),
            Place::Details(from) => {
                // The owner can be elsewhere, and stays there.
                if !dialog.handles().iter().any(|own| own.is_focused(window)) {
                    return Some(dialog);
                }
                window.focus(from, cx);
            }
        }
        // The button may be gone by now.
        let handles = self.handles(cx);
        if !handles.iter().any(|handle| handle.is_focused(window)) {
            match self.instances.fallback(cx) {
                Some(target) => window.focus(&target, cx),
                // The page can have changed below the dialog.
                None => cx.emit(page::Ask::Focus),
            }
        }
        cx.notify();
        Some(dialog)
    }

    /// Progress or result, if there is one for this place. `rows` are those
    /// of a current list.
    pub(super) fn action_line(
        &self,
        among: Among,
        rows: Option<&InstanceRows>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let p = palette(cx);
        let run = self.board.run_on(among)?;
        // The details of the instance say it.
        if matches!(among, Among::Project(_)) && self.is_beside(&run.key) {
            return None;
        }
        let opened = matches!(among, Among::Instance(_));
        let row = rows.and_then(|rows| rows.iter().find(|row| row.key() == run.key));
        let status = row.map(|row| row.status.as_str());
        let line = line(run, !opened, status, p);
        let force = match run.outcome {
            Some(Outcome::OutOfTime { force: true }) if opened => run.action.forced(),
            _ => None,
        };
        let (key, from) = (run.key.clone(), self.board.force.clone());
        // Without a current list nothing can be confirmed.
        let why = self.opened_choices().and_then(|(_, why)| why);
        let force = force.map(|action| {
            let label = format!("{} {}", verb(action), who(&key, true));
            div()
                .debug_selector(|| "action-force".into())
                .flex_shrink_0()
                .child(
                    Button::new("action-force")
                        .label(verb(action))
                        .accessibility_label(label)
                        .small()
                        .outline()
                        .disabled(why.is_some())
                        .track_focus(&self.board.force)
                        .when_some(why, |button, why| button.tooltip(why))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.ask_action(key.clone(), action, &from, window, cx)
                        })),
                )
                .into_any_element()
        });
        let dismiss = run.outcome.is_some().then(|| {
            div()
                .debug_selector(|| "action-dismiss".into())
                .flex_shrink_0()
                .child(
                    Button::new("action-dismiss")
                        .label("Dismiss")
                        .accessibility_label("Dismiss this result")
                        .small()
                        .outline()
                        .track_focus(&self.board.dismiss)
                        .on_click(cx.listener(|this, _, _, cx| this.dismiss_result(cx))),
                )
                .into_any_element()
        });
        let buttons = force.into_iter().chain(dismiss);
        Some(line.draw(["action-line", "action-detail"], None, buttons, p))
    }
}

fn confirmation(
    alert: AlertDialog,
    id: u64,
    shown: &Shown,
    [cancel, accept]: &[FocusHandle; 2],
    view: &Entity<Projects>,
) -> AlertDialog {
    let answer = |yes| {
        let view = view.clone();
        move |window: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| view.answer(id, yes, window, cx))
        }
    };
    let named = format!("{} {}", verb(shown.action), who(&shown.key, true));
    let yes = Button::new("action-confirm")
        .label(verb(shown.action))
        .accessibility_label(named)
        .disabled(!shown.ready)
        .track_focus(accept);
    let yes = if shown.action.is_forced() {
        yes.danger()
    } else {
        yes.primary()
    };
    let no = Button::new("action-cancel")
        .label(if shown.blocked { "Close" } else { "Cancel" })
        .outline()
        .track_focus(cancel);
    // Kit's dialog takes Enter before the button does, so the button's place
    // answers it.
    let button = |name: &'static str, yes, button: Button| {
        let (click, enter) = (answer(yes), answer(yes));
        div()
            .debug_selector(move || name.into())
            .on_action(move |_: &Confirm, window, cx| enter(window, cx))
            .child(button.on_click(move |_, window, cx| click(window, cx)))
    };
    let escape = answer(false);
    alert
        .title(SharedString::from(shown.title.clone()))
        .description(SharedString::from(shown.body.clone()))
        // Enter from anywhere else in the dialog does nothing.
        .on_ok(|_, _, _| false)
        .on_cancel(move |_, window, cx| {
            escape(window, cx);
            false
        })
        .child(
            LiveRegion::new("action-dialog-status", shown.spoken.clone())
                .absolute()
                .size_0()
                .overflow_hidden(),
        )
        .footer(
            DialogFooter::new()
                .child(button("action-cancel", false, no))
                .child(button("action-confirm", true, yes)),
        )
}

#[cfg(test)]
#[path = "actions_tests.rs"]
mod tests;
