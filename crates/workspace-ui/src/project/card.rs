//! The cards that change a project of agents: open one by hand, add and remove
//! an agent, change the repository, and close it.
//!
//! A card does nothing by itself. It gives the wish of the owner to its
//! [`Host`] once, and shows what Macus says about it. Each wish for a project
//! that is there names the ID that the owner saw, so it can never reach another
//! project with the same name.
/// What the page has of a project, and what it asks for with its buttons.
pub use super::agents::{AgentProject, Change};
use crate::{request::Source, setup::Later, theme::palette};
use address::Problem;
use gpui_kit::{
    Context, Entity, EventEmitter, FocusHandle, IntoElement, Render, ScrollHandle, Subscription,
    Window,
    component::input::{InputEvent, InputState},
    prelude::*,
};
use observation::pairing::{Access, Agent};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};

mod address;
mod view;
mod words;

/// After a change a yes does not count for this long. It was for what stood
/// here before.
const SETTLE: Duration = Duration::from_secs(1);

/// An agent that has the project.
#[derive(Clone, PartialEq, Eq)]
pub struct Member {
    pub agent: Agent,
    pub has_normal: bool,
    /// How many containers it asks for. Their names are sealed. None if some
    /// wait in the project and it is not known which of them are its own.
    pub waiting: Option<u64>,
}

/// A project as Macus has it now. It has no `Debug`, so that its repository
/// and the names of its containers reach no log.
#[derive(Clone, PartialEq, Eq)]
pub struct Project {
    /// Another project never has it, also not under the same name.
    pub id: String,
    pub name: String,
    pub source: Option<Source>,
    /// Their names. None if they are not known.
    pub containers: Option<Vec<String>>,
    /// What the containers may use together, in bytes. None if one of them has
    /// no limit, or if it is not known.
    pub memory: Option<u64>,
    pub disk: Option<u64>,
    /// How many containers all its agents ask for.
    pub waiting: u64,
    pub agents: Vec<Member>,
}

/// What the card is for.
#[derive(Clone, PartialEq, Eq)]
pub enum Question {
    Open,
    AddAgent(Project),
    RemoveAgent(Project, Agent),
    Repository(Project),
    Close(Project),
}

impl Question {
    fn project(&self) -> Option<&Project> {
        match self {
            Self::Open => None,
            Self::AddAgent(project)
            | Self::RemoveAgent(project, _)
            | Self::Repository(project)
            | Self::Close(project) => Some(project),
        }
    }

    fn project_mut(&mut self) -> Option<&mut Project> {
        match self {
            Self::Open => None,
            Self::AddAgent(project)
            | Self::RemoveAgent(project, _)
            | Self::Repository(project)
            | Self::Close(project) => Some(project),
        }
    }

    /// The owner gives access with it, so macOS confirms the owner first.
    fn gives_access(&self) -> bool {
        !matches!(self, Self::RemoveAgent(..) | Self::Close(_))
    }
}

/// A project that is there: its name, and the ID that the owner saw with it.
#[derive(Clone, PartialEq, Eq)]
pub struct Key {
    pub id: String,
    pub name: String,
}

impl From<&Project> for Key {
    fn from(project: &Project) -> Self {
        Self {
            id: project.id.clone(),
            name: project.name.clone(),
        }
    }
}

/// What the owner wants. Macus must refuse a wish for an ID that is not the
/// project's any more. No `Debug`, because of the repository.
#[derive(Clone, PartialEq, Eq)]
pub enum Wish {
    Open { repository: String, agent: Agent },
    AddAgent { project: Key, agent: Agent },
    RemoveAgent { project: Key, agent: Agent },
    Repository { project: Key, repository: String },
    Close { project: Key },
}

/// What became of a wish.
#[derive(Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Macus did it.
    Done,
    /// Macus opened this project.
    Opened(Key),
    /// The repository already has this project. Nothing was changed.
    Exists(Key),
    /// Macus does not take the address. Nothing was changed.
    Refused,
    /// This agent has no access to Macus any more. Nothing was changed.
    NoAccess(Agent),
    /// Nothing was changed, because the project is not as the owner saw it. If
    /// this has another ID, it is another project.
    Changed(Box<Project>),
    /// Nothing was changed, because there is no such project any more.
    Gone,
    /// The owner did not confirm with Touch ID or the password. Nothing was
    /// sent.
    NotConfirmed,
    /// It did not reach Macus.
    NotSent,
    /// It may have reached Macus.
    Unknown,
}

/// What the product does for a card.
#[derive(Clone)]
pub struct Host {
    /// Send this once. It goes on after the card is closed.
    pub send: Rc<dyn Fn(Wish) -> Later<Outcome>>,
    /// Ask what became of it. This must not send it again.
    pub check: Rc<dyn Fn(Wish) -> Later<Outcome>>,
    /// macOS confirms the owner before access is given.
    pub confirms: bool,
}

/// Why the card is not needed any more. The host takes it away, and the focus
/// goes back to where it was.
#[derive(Clone, PartialEq, Eq)]
pub enum Left {
    Closed,
    /// Show the page of this project.
    ForProject(Key),
    /// Show how to connect an agent.
    ForAgents,
}

/// Why nobody can say yes here any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Over {
    /// Nobody knows whether Macus did it.
    Unknown {
        checking: bool,
    },
    /// Another project has the name.
    Replaced,
    Gone,
    /// The agent is not in the project any more.
    Left(Agent),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum News {
    Changed,
    NotSent,
    NoAccess(Agent),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Asking,
    Sending,
    Over(Over),
}

/// What stands below the field until the owner types something else.
#[derive(Clone, PartialEq, Eq)]
enum Note {
    /// The app took a link away.
    Link,
    Refused,
    Exists(Key),
}

struct Field {
    input: Entity<InputState>,
    /// Around the field and what stands below it.
    part: FocusHandle,
    note: Option<Note>,
    /// The owner was in the field and left it, so an address that is not
    /// complete is a mistake now.
    visited: bool,
    _events: Vec<Subscription>,
}

/// What the main button does now.
enum Main {
    Send(Wish),
    Show(Key),
    Connect,
}

/// A part that comes into view.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Field,
    Agents,
}

/// One card. The frame draws it over the window, and drops it with [`Left`].
pub struct Card {
    question: Question,
    /// Every agent with access to Macus, and what it can do there.
    access: Vec<(Agent, Access)>,
    host: Host,
    stage: Stage,
    field: Option<Field>,
    chosen: Option<Agent>,
    /// What was sent last. **Check again** needs it.
    sent: Option<Wish>,
    /// What Macus said while something was under way. None inside if the
    /// project is gone.
    newer: Option<Option<Project>>,
    newer_access: Option<Vec<(Agent, Access)>>,
    news: Option<News>,
    /// A yes before this moment is one for what stood here before.
    settled: Option<Instant>,
    /// Tab stays inside.
    panel: FocusHandle,
    cancel: FocusHandle,
    main: FocusHandle,
    /// The button that is left once there is nothing to decide.
    close: FocusHandle,
    /// One for each of [`Agent::ALL`].
    choices: [FocusHandle; 3],
    /// Around the list of agents.
    agents: FocusHandle,
    /// The question before the app quits lies in its place and has the focus.
    pub(crate) under_question: bool,
    scroll: ScrollHandle,
    /// The middle is higher than its room.
    scrolls: bool,
    reveal: Option<Part>,
    said: String,
    _events: Vec<Subscription>,
}

impl EventEmitter<Left> for Card {}

impl Card {
    /// It takes the focus, and has it on **Cancel**. `access` has every agent
    /// that can use Macus now, also those that are in the project.
    pub fn new(
        question: Question,
        access: Vec<(Agent, Access)>,
        host: Host,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let agents = cx.focus_handle();
        let events = vec![cx.on_focus_in(&agents, window, |card, window, cx| {
            card.show_focused(Part::Agents, window, cx);
        })];
        let handle = || cx.focus_handle().tab_stop(true);
        let mut card = Self {
            question,
            access,
            host,
            stage: Stage::Asking,
            field: None,
            chosen: None,
            sent: None,
            newer: None,
            newer_access: None,
            news: None,
            settled: None,
            panel: cx.focus_handle(),
            cancel: handle(),
            main: handle(),
            close: handle(),
            choices: [handle(), handle(), handle()],
            agents,
            under_question: false,
            scroll: ScrollHandle::new(),
            scrolls: false,
            reveal: None,
            said: String::new(),
            _events: events,
        };
        card.field = match &card.question {
            Question::Open => Some(Self::field(String::new(), window, cx)),
            Question::Repository(project) => {
                let now = match &project.source {
                    Some(Source::Repository(now)) => address::read(now).unwrap_or_default(),
                    _ => "",
                };
                Some(Self::field(now.to_owned(), window, cx))
            }
            _ => None,
        };
        card.choose_first();
        card.focus_first(window, cx);
        card
    }

    fn field(text: String, window: &mut Window, cx: &mut Context<Self>) -> Field {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("acme/shop")
                .default_value(text)
        });
        let part = cx.focus_handle();
        let events = vec![
            cx.subscribe_in(&input, window, |card, input, event, window, cx| {
                // Return does nothing. Only the main button sends.
                let ours = card.field.as_ref().is_some_and(|f| f.input == *input);
                if ours && matches!(event, InputEvent::Change) {
                    card.typed(window, cx);
                }
            }),
            cx.on_focus_in(&part, window, |card, window, cx| {
                card.show_focused(Part::Field, window, cx);
            }),
            cx.on_focus_out(&part, window, |card, _, _, cx| card.left_field(cx)),
        ];
        Field {
            input,
            part,
            note: None,
            visited: false,
            _events: events,
        }
    }

    // What the window around it has to know

    /// Nothing was sent, or nothing came of it. The card can go without a word.
    pub(crate) fn is_asking(&self) -> bool {
        self.stage == Stage::Asking
    }

    /// The first answer of Macus is still to come.
    pub(crate) fn is_sending(&self) -> bool {
        self.stage == Stage::Sending
    }

    pub(crate) fn return_from_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.under_question = false;
        self.focus_first(window, cx);
    }

    // What the owner can choose

    /// The agents that can be chosen, in the order of the list.
    fn offered(&self) -> Vec<(Agent, Access)> {
        let has = |agent| match &self.question {
            Question::AddAgent(project) => project.agents.iter().any(|m| m.agent == agent),
            _ => false,
        };
        match self.question {
            Question::Open | Question::AddAgent(_) => {
                let access = self.access.iter().copied();
                access.filter(|(agent, _)| !has(*agent)).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Keep the choice if it can still be made.
    fn choose_first(&mut self) {
        let offered = self.offered();
        if !offered.iter().any(|(agent, _)| Some(*agent) == self.chosen) {
            self.chosen = offered.first().map(|(agent, _)| *agent);
        }
    }

    fn choose(&mut self, agent: Agent, cx: &mut Context<Self>) {
        if self.stage == Stage::Asking {
            self.chosen = Some(agent);
            self.reveal = Some(Part::Agents);
            cx.notify();
        }
    }

    /// There is somebody that the card can be for, or it is for nobody.
    fn has_agent(&self) -> bool {
        self.chosen.is_some() || !matches!(self.question, Question::Open | Question::AddAgent(_))
    }

    fn text(&self, cx: &gpui_kit::App) -> String {
        let field = self.field.as_ref();
        field.map_or_else(String::new, |field| {
            field.input.read(cx).value().to_string()
        })
    }

    /// The address that the owner typed, if Macus could take it and it is
    /// another one than now.
    fn address(&self, cx: &gpui_kit::App) -> Option<String> {
        let field = self.field.as_ref()?;
        let text = self.text(cx);
        let address = address::read(&text).ok()?;
        let usable = field.note.is_none() && !self.is_same(address);
        usable.then(|| address.to_owned())
    }

    fn is_same(&self, address: &str) -> bool {
        match &self.question {
            Question::Repository(Project {
                source: Some(Source::Repository(now)),
                ..
            }) => address::same(now, address),
            _ => false,
        }
    }

    /// None while there is nothing that it could do.
    fn main(&self, cx: &gpui_kit::App) -> Option<Main> {
        if !self.has_agent() {
            return Some(Main::Connect);
        }
        if let Some(Note::Exists(key)) = self.field.as_ref().and_then(|f| f.note.as_ref()) {
            return Some(Main::Show(key.clone()));
        }
        Some(Main::Send(match &self.question {
            Question::Open => Wish::Open {
                repository: self.address(cx)?,
                agent: self.chosen?,
            },
            Question::AddAgent(project) => Wish::AddAgent {
                project: project.into(),
                agent: self.chosen?,
            },
            Question::RemoveAgent(project, agent) => Wish::RemoveAgent {
                project: project.into(),
                agent: *agent,
            },
            Question::Repository(project) => Wish::Repository {
                project: project.into(),
                repository: self.address(cx)?,
            },
            Question::Close(project) => Wish::Close {
                project: project.into(),
            },
        }))
    }

    /// What stands below the field, and whether it is a mistake.
    fn below_field(&self, field: &Field, cx: &gpui_kit::App) -> (String, bool) {
        match &field.note {
            Some(Note::Link) => return (words::LINK.into(), true),
            Some(Note::Refused) => return (words::REFUSED.into(), true),
            Some(Note::Exists(key)) => return (words::exists(&key.name), true),
            None => {}
        }
        let text = self.text(cx);
        match address::read(&text) {
            Ok(address) if self.is_same(address) => (words::SAME.into(), false),
            // The owner has not finished yet.
            Err(Problem::Parts) if !field.visited => (words::hint(&self.question), false),
            Ok(_) | Err(Problem::Empty) => (words::hint(&self.question), false),
            Err(problem) => (words::problem(problem).into(), true),
        }
    }

    /// The field has another text. A link does not stay in it, nor in its
    /// history for Undo, and no word of it reaches anything else.
    fn typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let Some(field) = &mut self.field else { return };
        if address::read(&text) == Err(Problem::Link) {
            let focused = field.part.contains_focused(window, cx);
            let mut empty = Self::field(String::new(), window, cx);
            empty.note = Some(Note::Link);
            if focused {
                empty.input.update(cx, |input, cx| input.focus(window, cx));
            }
            self.field = Some(empty);
        } else if text.is_empty() && field.note == Some(Note::Link) {
            // The new field is empty from the start.
        } else {
            field.note = None;
        }
        self.reveal = Some(Part::Field);
        self.say_mistake(cx);
        cx.notify();
    }

    fn left_field(&mut self, cx: &mut Context<Self>) {
        let empty = self.text(cx).trim().is_empty();
        if let Some(field) = &mut self.field
            && !field.visited
            && !empty
        {
            field.visited = true;
            self.say_mistake(cx);
            cx.notify();
        }
    }

    /// Each mistake is announced when it begins, and not with every letter.
    fn say_mistake(&mut self, cx: &mut Context<Self>) {
        let below = self.field.as_ref().map(|field| self.below_field(field, cx));
        self.said = match below {
            Some((words, true)) => words,
            _ => String::new(),
        };
    }

    // The focus

    /// Where the focus starts. Return never changes anything from there.
    fn first(&self) -> &FocusHandle {
        match self.stage {
            Stage::Asking | Stage::Sending => &self.cancel,
            Stage::Over(_) => &self.close,
        }
    }

    fn focus_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scroll.set_offset(Default::default());
        self.reveal = None;
        if !self.under_question {
            let first = self.first().clone();
            window.focus(&first, cx);
        }
        cx.notify();
    }

    fn show_focused(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        if window.last_input_was_keyboard() {
            self.reveal = Some(part);
            cx.notify();
        }
    }

    // What the product knows

    /// Macus has this project now, or none any more. The card asks again if the
    /// owner would read something else in it.
    pub fn receive(
        &mut self,
        project: Option<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.question.project().is_none() {
            return;
        }
        match self.stage {
            Stage::Asking => self.take(project, window, cx),
            // What was sent gets its own result first.
            Stage::Sending | Stage::Over(Over::Unknown { .. }) => self.newer = Some(project),
            Stage::Over(_) => {}
        }
    }

    fn take(&mut self, project: Option<Project>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(old) = self.question.project() else {
            return;
        };
        let Some(project) = project else {
            return self.finish(Over::Gone, window, cx);
        };
        if project.id != old.id {
            return self.finish(Over::Replaced, window, cx);
        }
        if let Question::RemoveAgent(_, agent) = self.question
            && !project.agents.iter().any(|member| member.agent == agent)
        {
            return self.finish(Over::Left(agent), window, cx);
        }
        let before = self.reads();
        if let Some(old) = self.question.project_mut() {
            *old = project;
        }
        self.choose_first();
        if self.reads() != before {
            self.tell(News::Changed, window, cx);
        }
        cx.notify();
    }

    /// Every agent that has access to Macus now.
    pub fn receive_access(
        &mut self,
        access: Vec<(Agent, Access)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.stage != Stage::Asking {
            self.newer_access = Some(access);
            return;
        }
        let before = (self.chosen, self.chosen_access());
        self.access = access;
        self.choose_first();
        if let (Some(agent), _) = before
            && before != (self.chosen, self.chosen_access())
        {
            let news = match self.chosen == Some(agent) {
                true => News::Changed,
                false => News::NoAccess(agent),
            };
            self.tell(news, window, cx);
        }
        cx.notify();
    }

    fn chosen_access(&self) -> Option<Access> {
        let mut offered = self.offered().into_iter();
        offered.find_map(|(agent, access)| (Some(agent) == self.chosen).then_some(access))
    }

    /// What the owner agrees to.
    fn reads(&self) -> (words::Face, Option<String>) {
        let hint = self.field.as_ref().map(|_| words::hint(&self.question));
        (words::face(&self.question, self.chosen), hint)
    }

    /// The owner has to look again, from the start of the card.
    fn tell(&mut self, news: News, window: &mut Window, cx: &mut Context<Self>) {
        self.news = Some(news);
        self.said = words::news(news).said();
        self.settle_down(cx);
        self.focus_first(window, cx);
    }

    fn settle_down(&mut self, cx: &mut Context<Self>) {
        self.settled = Some(cx.background_executor().now() + SETTLE);
    }

    fn finish(&mut self, over: Over, window: &mut Window, cx: &mut Context<Self>) {
        self.stage = Stage::Over(over);
        self.news = None;
        let ending = self.ending(over);
        self.said = format!("{} {}", ending.title, ending.reason.said());
        self.focus_first(window, cx);
    }

    fn ending(&self, over: Over) -> words::Ending {
        let asked = match &self.sent {
            Some(Wish::Open { agent, .. } | Wish::AddAgent { agent, .. }) => Some(*agent),
            _ => None,
        };
        words::over(&self.question, asked, over)
    }

    // What the owner does

    /// The main button.
    fn go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage != Stage::Asking {
            return;
        }
        let now = cx.background_executor().now();
        if self.settled.is_some_and(|settled| now < settled) {
            return;
        }
        match self.main(cx) {
            Some(Main::Send(wish)) => self.send(wish, window, cx),
            Some(Main::Show(key)) => cx.emit(Left::ForProject(key)),
            Some(Main::Connect) => cx.emit(Left::ForAgents),
            None => {}
        }
    }

    fn send(&mut self, wish: Wish, window: &mut Window, cx: &mut Context<Self>) {
        self.stage = Stage::Sending;
        self.news = None;
        self.said = words::SENDING.into();
        self.sent = Some(wish.clone());
        let sent = (self.host.send)(wish);
        self.wait_for(sent, window, cx);
    }

    /// **Check again**. It sends nothing.
    fn check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Stage::Over(Over::Unknown { checking }) = &mut self.stage else {
            return;
        };
        let Some(sent) = self.sent.clone() else {
            return;
        };
        if std::mem::replace(checking, true) {
            return;
        }
        self.said = words::CHECKING.into();
        let checked = (self.host.check)(sent);
        self.wait_for(checked, window, cx);
    }

    /// It goes on after the card is closed.
    fn wait_for(&mut self, answer: Later<Outcome>, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |card, cx| {
            let outcome = answer.await;
            let _ = card.update_in(cx, |card, window, cx| card.settle(outcome, window, cx));
        })
        .detach();
        cx.notify();
    }

    fn settle(&mut self, outcome: Outcome, window: &mut Window, cx: &mut Context<Self>) {
        if outcome == Outcome::Unknown {
            return self.finish(Over::Unknown { checking: false }, window, cx);
        }
        // The buttons of the card that was over are gone.
        let was_over = matches!(self.stage, Stage::Over(_));
        self.stage = Stage::Asking;
        self.sent = None;
        self.said.clear();
        if was_over {
            self.focus_first(window, cx);
        }
        match outcome {
            Outcome::Done => return cx.emit(Left::Closed),
            Outcome::Opened(key) => return cx.emit(Left::ForProject(key)),
            Outcome::Exists(key) => self.answer_field(Note::Exists(key), window, cx),
            Outcome::Refused => self.answer_field(Note::Refused, window, cx),
            Outcome::NoAccess(agent) => {
                self.access.retain(|(other, _)| *other != agent);
                self.choose_first();
                self.tell(News::NoAccess(agent), window, cx);
            }
            Outcome::Changed(project) => {
                self.newer = None;
                self.take(Some(*project), window, cx);
                // The answer of Macus counts, also if the words are the same.
                if self.stage == Stage::Asking && self.news.is_none() {
                    self.tell(News::Changed, window, cx);
                }
            }
            Outcome::Gone => self.finish(Over::Gone, window, cx),
            // The owner knows why, and goes on where they were.
            Outcome::NotConfirmed => {}
            Outcome::NotSent => self.tell(News::NotSent, window, cx),
            Outcome::Unknown => unreachable!("handled above"),
        }
        if self.stage == Stage::Asking
            && let Some(newer) = self.newer.take()
        {
            self.take(newer, window, cx);
        }
        if let Some(newer) = self.newer_access.take() {
            self.receive_access(newer, window, cx);
        }
        cx.notify();
    }

    /// Macus said something about the address.
    fn answer_field(&mut self, note: Note, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = &mut self.field else {
            return self.tell(News::NotSent, window, cx);
        };
        let refused = note == Note::Refused;
        field.note = Some(note);
        if refused && !self.under_question {
            // To correct it.
            let input = field.input.clone();
            input.update(cx, |input, cx| input.focus(window, cx));
        }
        self.reveal = Some(Part::Field);
        self.say_mistake(cx);
        // The main button does something else now.
        self.settle_down(cx);
    }

    /// Without a yes. What was sent goes on.
    fn leave(&mut self, cx: &mut Context<Self>) {
        cx.emit(Left::Closed);
    }
}

impl Render for Card {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        self.draw(p, window, cx)
    }
}

#[cfg(test)]
mod tests;
