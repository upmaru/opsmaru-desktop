//! The card that shows what an agent asks the owner: to open or join a project,
//! or to create a container. It has **Deny**, the main answer, and sometimes a
//! third choice, which leads to a second step with the limits that become
//! normal.
//!
//! The product supplies the request and sends the answer. The card sends an
//! answer once and never by itself. It shows no request that the product did
//! not give, and no result that the product did not report.
use crate::{setup::Later, theme::palette};
use gpui_kit::{
    Context, Entity, EventEmitter, FocusHandle, ScrollHandle, Subscription, Task, Window,
    component::input::{InputEvent, InputState},
    prelude::*,
};
use jiff::tz::TimeZone;
use std::{
    rc::Rc,
    time::{Duration, Instant, SystemTime},
};
use totals::{Field, Problem, Proposal};
pub use totals::{Image, Limits, Normal, Totals};

/// So long after a change a yes does not count.
const SETTLE: Duration = Duration::from_secs(1);
/// So long before the end the card says that it is near.
const NEAR: Duration = Duration::from_secs(60);

mod picture;
mod totals;
mod view;
mod words;

/// Where an agent says it works. Nothing checks it.
#[derive(Clone, PartialEq, Eq)]
pub enum Source {
    /// Its address, such as acme/shop.
    Repository(String),
    /// A folder without a repository, by its own name and never its path. It
    /// belongs to one agent.
    Folder(String),
}

/// Where an agent says it works, and the project for it.
#[derive(Clone, PartialEq, Eq)]
pub struct Claim {
    pub project: String,
    pub source: Source,
}

/// What a container may use. None is no limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub cpus: Option<u64>,
    /// In bytes.
    pub memory: Option<u64>,
    /// In bytes.
    pub disk: Option<u64>,
}

impl Size {
    fn limits(self) -> Option<Limits> {
        Some(Limits {
            cpus: self.cpus?,
            memory: self.memory?,
            disk: self.disk?,
        })
    }
}

impl From<Limits> for Size {
    fn from(limits: Limits) -> Self {
        Self {
            cpus: Some(limits.cpus),
            memory: Some(limits.memory),
            disk: Some(limits.disk),
        }
    }
}

/// Why Macus asks about a container.
#[derive(Clone, PartialEq, Eq)]
pub enum Why {
    /// These settings have a value that may be secret, so nobody sees it here.
    Hidden(Vec<String>),
    LittleMemory,
    LittleDisk,
    /// A reason that this app does not know, by its name.
    Unknown(String),
    /// These settings can let a container reach beyond itself.
    Restricted(Vec<String>),
    /// So many containers of the project have no limit.
    NoTotal(u64),
    /// Beyond this normal.
    Above(Normal),
    /// Nothing is normal yet.
    NoNormal,
}

/// A request for a container, with what the product knows about it.
#[derive(Clone, PartialEq, Eq)]
pub struct Container {
    pub project: String,
    pub name: String,
    /// In the words of the agent, such as "To preview the checkout page". It
    /// can be empty.
    pub purpose: String,
    pub image: Image,
    pub size: Size,
    /// It has no access to files of the owner, uses the network that all
    /// containers share, and publishes nothing.
    pub contained: bool,
    /// What the project has without it.
    pub now: Totals,
    /// When the owner opened the project, and for what.
    pub opened: Option<(SystemTime, Source)>,
    /// All reasons. With none it is inside the normal.
    pub why: Vec<Why>,
    /// What the product suggests as the normal. Without it, or if it does not
    /// belong to the rest of the request, there is no third choice.
    pub suggested: Option<Normal>,
}

impl Container {
    /// The normal that a new one takes the place of.
    fn normal(&self) -> Option<&Normal> {
        self.why.iter().find_map(|why| match why {
            Why::Above(normal) => Some(normal),
            _ => None,
        })
    }

    /// What the third choice leads to, if it is there. A normal never contains
    /// what is hidden, restricted or not known.
    fn proposal(&self) -> Option<Proposal> {
        let never =
            |why: &Why| matches!(why, Why::Hidden(_) | Why::Restricted(_) | Why::Unknown(_));
        let new = |why: &&Why| matches!(why, Why::Above(_) | Why::NoNormal);
        // One of both, and one normal at most.
        let one = self.why.iter().filter(new).count() == 1;
        if !self.contained || !one || self.why.iter().any(never) {
            return None;
        }
        Proposal::new(
            self.suggested.as_ref()?,
            self.normal(),
            &self.image,
            self.size.limits()?,
            self.now,
        )
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum Wants {
    OpenProject {
        claim: Claim,
    },
    /// No more projects fit, so the owner has to close one first.
    NoMoreProjects {
        claim: Claim,
        most: u64,
    },
    /// The owner closed it earlier.
    ReopenProject {
        claim: Claim,
        closed: SystemTime,
        /// How many are still in it.
        containers: u64,
    },
    /// The project of another agent. It has a repository, because nobody can
    /// ask for the folder of another agent.
    JoinProject {
        project: String,
        repository: String,
        owner: String,
        /// The names of those in it.
        containers: Vec<String>,
    },
    CreateContainer(Box<Container>),
    /// The product refused what Macus sent about it. Nobody can answer that, so
    /// the card says only who asked, when, and when it ends.
    Unreadable,
}

/// The request as the agent sent it, without secrets.
#[derive(Clone, PartialEq, Eq)]
pub struct Exact {
    pub tool: String,
    /// Each name with its value. None is a value that is hidden.
    pub values: Vec<(String, Option<String>)>,
}

/// What an agent asks. It has private text, so neither this nor its parts can
/// be printed.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    pub id: String,
    /// The name of the agent.
    pub agent: String,
    pub asked: SystemTime,
    /// From this moment on nobody can answer it.
    pub ends: SystemTime,
    pub wants: Wants,
    pub exact: Option<Exact>,
}

impl Request {
    fn container(&self) -> Option<&Container> {
        match &self.wants {
            Wants::CreateContainer(container) => Some(container),
            _ => None,
        }
    }

    /// What the third choice leads to. Its second step names the agent and the
    /// project, so nothing of both may be missing there.
    fn proposal(&self) -> Option<Proposal> {
        let container = self.container()?;
        let named = [&self.agent, &container.project];
        let named = named.into_iter().all(|name| words::shows_all(name));
        named.then(|| container.proposal())?
    }

    fn opening_project(&self) -> Option<&str> {
        match &self.wants {
            Wants::OpenProject { claim } | Wants::ReopenProject { claim, .. } => {
                Some(&claim.project)
            }
            Wants::JoinProject { project, .. } => Some(project),
            _ => None,
        }
    }

    fn owns(&self, opening: &Opening) -> bool {
        self.id == opening.request_id
            && self.agent == opening.agent
            && self.opening_project() == Some(opening.project.as_str())
            && (self.asked..self.ends).contains(&opening.approved)
    }

    /// Even a mistaken extra field must not survive a refused preview.
    fn for_display(mut self, refused: &[Normal]) -> Self {
        if !self.is_readable() {
            self.exact = None;
        } else if let Wants::CreateContainer(container) = &mut self.wants
            && container
                .suggested
                .as_ref()
                .is_some_and(|normal| refused.contains(normal))
        {
            container.suggested = None;
        }
        self
    }

    fn is_readable(&self) -> bool {
        !matches!(self.wants, Wants::Unreadable)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Deny,
    /// For a container, this once.
    Approve,
    /// And containers up to this are normal from now on.
    ApproveAsNormal(Normal),
}

/// What the product says about an answer.
#[derive(Clone, PartialEq, Eq)]
pub enum Outcome {
    /// It holds, and there is nothing more to show.
    Done,
    /// The project opens, which takes a moment.
    Opening(Opening),
    /// Nothing was approved, because this is the request now.
    Changed(Box<Request>),
    /// Nothing was approved. Suppress the source suggestion for this card,
    /// even if the owner edited its totals before sending it.
    NotNormal,
    /// A direct answer lost to an earlier end. A check reports the end it read.
    Ended(End),
    /// The owner did not confirm it with Touch ID or the password. Nothing was
    /// sent.
    NotConfirmed,
    /// It is certain that nothing arrived. The owner can answer again.
    NotSent,
    /// It was sent, and nobody knows what came of it.
    Unknown,
}

/// How a request ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Its time ran out.
    Time,
    /// The agent lost its access at this moment.
    NoAccess(SystemTime),
    /// A check can see which answer counted without knowing where it was given.
    Answered { approved: bool },
}

/// How far a project is.
#[derive(Clone, PartialEq, Eq)]
pub struct Opening {
    /// The request that was approved. Two requests can name the same project.
    pub request_id: String,
    pub project: String,
    pub agent: String,
    pub approved: SystemTime,
    /// The project is in Incus.
    pub made: Option<SystemTime>,
    /// The agent can use it, so the project is ready.
    pub access: Option<SystemTime>,
    /// The step that comes next has failed.
    pub stopped: Option<SystemTime>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    Making,
    Access,
    Ready,
}

impl Opening {
    /// A reply can carry the initial snapshot long after a later step.
    /// Only an explicit retry clears a stop at the same step.
    fn advances(&self, now: &Self) -> bool {
        self.approved == now.approved
            && now.step() != Step::Ready
            && (self.step(), self.stopped) > (now.step(), now.stopped)
    }

    /// The first step that is not done.
    fn step(&self) -> Step {
        match (self.made, self.access) {
            (None, _) => Step::Making,
            (_, None) => Step::Access,
            _ => Step::Ready,
        }
    }

    fn done(&self, step: Step) -> Option<SystemTime> {
        match step {
            Step::Making => self.made,
            Step::Access => self.made.and(self.access),
            Step::Ready => self.made.and(self.access),
        }
    }
}

/// The host's in-memory progress for one approval. Keep this between cards.
/// Feed new reports to [Self::follow] instead of replacing it with a snapshot.
#[derive(Clone)]
pub struct SavedOpening {
    latest: Opening,
    retrying: bool,
}

impl From<Opening> for SavedOpening {
    fn from(latest: Opening) -> Self {
        Self {
            latest,
            retrying: false,
        }
    }
}

impl SavedOpening {
    /// In [`Host::again`], mark the displayed stop as retried before dispatch.
    /// Only the first press on a matching failed step returns a stop to retry.
    pub fn retry(&mut self, request: &Request) -> Option<&Opening> {
        if self.retrying || self.latest.step() == Step::Ready || !request.owns(&self.latest) {
            return None;
        }
        self.latest.stopped?;
        self.retrying = true;
        Some(&self.latest)
    }

    /// Accept a later step or a newer stop of this exact approval, including
    /// while closed. Keep the old stop during a retry to reject stale reports.
    pub fn follow(&mut self, report: Opening) -> bool {
        if report.request_id != self.latest.request_id
            || report.project != self.latest.project
            || report.agent != self.latest.agent
            || !report.advances(&self.latest)
        {
            return false;
        }
        self.latest = report;
        self.retrying = false;
        true
    }
}

pub type Send = dyn Fn(&Request, Answer) -> Later<Outcome>;
pub type Check = dyn Fn(&Request) -> Later<Outcome>;

/// What the product supplies. `answer` and `check` may do nothing before their
/// result is first polled.
#[derive(Clone)]
pub struct Host {
    /// Send this once. The request is the one that the owner saw, and the
    /// product approves no other.
    pub answer: Rc<Send>,
    /// Ask what became of a request whose answer was not confirmed. This sends
    /// no answer.
    pub check: Rc<Check>,
    /// Retry the failed step once, without another approval. This callback
    /// receives only the request and returns no result. Use [`SavedOpening::retry`]
    /// on the matching displayed progress and report through [`Card::follow`], including
    /// failure to deliver the retry. A new failure at the same step needs a
    /// strictly later `stopped` even if the clock went back. Keep the exact
    /// approval time and advance `made` or `access` only on confirmed progress.
    pub again: Rc<dyn Fn(&Request)>,
    /// Stop opening a project.
    pub cancel: Rc<dyn Fn(&Request)>,
    /// macOS asks for Touch ID or the password before `answer` sends a yes.
    pub confirms: bool,
    pub clock: fn() -> SystemTime,
}

/// Where the card is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Over the window of the app.
    Window,
    /// In the panel of the menu bar. The second step is in the window.
    MenuBar,
}

/// The owner is done with the card, or goes on elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    /// Without an answer the request still waits.
    Closed,
    /// The third choice in the menu bar. Show the request in the window, with
    /// [`Card::show_normal`].
    ForWindow,
    /// To close one.
    ForProjects,
}

/// Why nobody can answer here any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Over {
    Ended(End),
    /// A notification of approval can still be followed by project progress.
    /// A definite result from the answer itself stays final.
    Approved,
    /// Nobody knows whether the answer arrived.
    Unknown {
        checking: bool,
    },
}

/// What the card says about a request that still waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum News {
    /// Only the normal is another one.
    Normal,
    Changed,
    NotNormal,
    NotSent,
}

/// The button that was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pressed {
    Deny,
    Main,
}

enum Stage {
    Waiting,
    Sending(Pressed),
    Over(Over),
    Opening(Opening),
    /// The host can keep the entity alive after the view has gone.
    Closed,
}

/// The second step.
struct Form {
    proposal: Proposal,
    fields: [Entity<InputState>; 4],
    /// Around each field.
    parts: [FocusHandle; 4],
    _events: Vec<Subscription>,
}

impl Form {
    fn texts(&self, cx: &gpui_kit::App) -> [String; 4] {
        std::array::from_fn(|i| self.fields[i].read(cx).value().to_string())
    }

    fn totals(&self, cx: &gpui_kit::App) -> Result<Totals, (Field, Problem)> {
        let texts = self.texts(cx);
        self.proposal
            .totals(std::array::from_fn(|i| texts[i].as_str()))
    }
}

pub struct Card {
    request: Request,
    host: Host,
    zone: TimeZone,
    place: Place,
    stage: Stage,
    /// The last time that the product was asked to send or to check an answer.
    /// The result of an earlier one no longer counts.
    attempt: u64,
    /// A newer version that came before the result of an answer.
    newer: Option<Request>,
    /// Suggestions refused for this request must stay gone on a stale refresh.
    refused: Vec<Normal>,
    /// The end of the request, if it came before the result of an answer.
    ended: Option<End>,
    /// Matching progress that arrived while an answer or its check was pending.
    progress: Option<Opening>,
    /// The last stop the owner retried on this approval.
    retried: Option<(Step, SystemTime)>,
    /// A press stays with the request version, step or failure where it began.
    action_key: usize,
    news: Option<News>,
    /// A press before this moment may be for what stood here before.
    settled: Option<Instant>,
    /// After an answer or check either choice can move under the pointer.
    answer_after: Option<Instant>,
    /// Return can land on Deny after another button disappears.
    deny_after: Option<Instant>,
    /// What the owner answered, and when, unless it is certain that it does not
    /// count.
    given: Option<(Answer, SystemTime)>,
    /// It keeps what was typed after **Back**.
    form: Option<Form>,
    /// The form is open.
    second: bool,
    /// Tab stays inside.
    panel: FocusHandle,
    /// While deciding whether to quit, the shell question owns all keys.
    pub(crate) under_question: bool,
    deny: FocusHandle,
    main: FocusHandle,
    third: FocusHandle,
    back: FocusHandle,
    close: FocusHandle,
    cancel: FocusHandle,
    again: FocusHandle,
    /// Had the focus before the card, and gets it back.
    before: Option<FocusHandle>,
    scroll: ScrollHandle,
    /// The middle is higher than its room.
    scrolls: bool,
    /// The keyboard has just reached a field, or a number has changed. All
    /// fields come into view, with the line that says what is wrong.
    reveal: bool,
    said: String,
    /// Waits for the end of the request.
    time: Option<Task<()>>,
}

impl EventEmitter<Left> for Card {}

impl Card {
    /// A new request starts on **Deny**, or **Close** if it cannot be answered.
    /// The focus returns to where it was once the owner is done with the card.
    pub fn new(
        request: Request,
        host: Host,
        place: Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::start(request, host, place, Stage::Waiting, window, cx)
    }

    /// A project approved in time can still be opening after its deadline.
    /// Call this before creating a card. A mismatch returns no entity and
    /// leaves focus alone. Never offer a new answer for saved progress.
    /// Pass the host's [`SavedOpening`] across retries. A bare [`Opening`]
    /// starts with no retry in flight.
    pub fn resume(
        request: Request,
        saved: impl Into<SavedOpening>,
        host: Host,
        place: Place,
        window: &mut Window,
        cx: &mut gpui_kit::App,
    ) -> Option<Entity<Self>> {
        let SavedOpening {
            latest: mut opening,
            retrying,
        } = saved.into();
        if !request.owns(&opening) {
            return None;
        }
        let retried = if retrying {
            Some((opening.step(), opening.stopped.take()?))
        } else {
            None
        };
        Some(cx.new(|cx| {
            let mut card = Self::start(request, host, place, Stage::Opening(opening), window, cx);
            card.retried = retried;
            card
        }))
    }

    fn start(
        request: Request,
        host: Host,
        place: Place,
        stage: Stage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let handle = || cx.focus_handle().tab_stop(true);
        let mut card = Self {
            request: request.for_display(&[]),
            host,
            zone: TimeZone::system(),
            place,
            stage,
            attempt: 0,
            newer: None,
            refused: Vec::new(),
            ended: None,
            progress: None,
            retried: None,
            action_key: 0,
            news: None,
            settled: None,
            answer_after: None,
            deny_after: None,
            given: None,
            form: None,
            second: false,
            deny: handle(),
            main: handle(),
            third: handle(),
            back: handle(),
            close: handle(),
            cancel: handle(),
            again: handle(),
            panel: cx.focus_handle(),
            under_question: false,
            scroll: ScrollHandle::new(),
            scrolls: false,
            reveal: false,
            said: String::new(),
            time: None,
            before: window.focused(cx),
        };
        if matches!(card.stage, Stage::Opening(_)) {
            card.settled = Some(cx.background_executor().now() + SETTLE);
            card.say_course();
        } else {
            card.follow_time(window, cx);
        }
        card.focus_first(window, cx);
        card
    }

    fn has_ended(&self) -> bool {
        (self.host.clock)() >= self.request.ends
    }

    /// Pending answers and their results outlive the waiting list entry.
    /// Once time has run out the card itself shows the end.
    pub(crate) fn needs_notice(&self) -> bool {
        matches!(self.stage, Stage::Waiting) && !self.has_ended()
    }

    pub(crate) fn return_from_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.under_question = false;
        window.focus(self.first(), cx);
        cx.notify();
    }

    fn moment(&self) -> words::Moment {
        words::Moment {
            now: (self.host.clock)(),
            zone: self.zone.clone(),
        }
    }

    /// Notice the end of the request while the card is open.
    fn follow_time(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.stage, Stage::Waiting) && self.has_ended() {
            return self.finish(Over::Ended(End::Time), window, cx);
        }
        let left = self.request.ends.duration_since((self.host.clock)());
        let left = left.unwrap_or_default();
        let (wait, near) = match left.checked_sub(NEAR) {
            Some(wait) if !wait.is_zero() => (wait, true),
            _ => (left, false),
        };
        // The clock of the Mac can be set, so look again at the end.
        let wait = wait.max(Duration::from_secs(1));
        let ends = self.request.ends;
        self.time = Some(cx.spawn_in(window, async move |card, cx| {
            cx.background_executor().timer(wait).await;
            let _ = card.update_in(cx, |card, window, cx| {
                let left = ends.duration_since((card.host.clock)());
                let waits = matches!(card.stage, Stage::Waiting);
                let answers = waits && card.request.is_readable();
                if near && answers && left.is_ok_and(|left| left <= NEAR) {
                    card.said = words::NEAR.into();
                    cx.notify();
                }
                if waits {
                    card.follow_time(window, cx);
                }
            });
        }));
    }

    /// Where the focus starts. Return never approves from there.
    fn first(&self) -> &FocusHandle {
        match self.stage {
            Stage::Waiting | Stage::Sending(_) if self.second => &self.back,
            Stage::Waiting if !self.request.is_readable() => &self.close,
            Stage::Waiting | Stage::Sending(_) => &self.deny,
            Stage::Opening(ref now) if now.step() != Step::Ready => &self.cancel,
            Stage::Over(_) | Stage::Opening(_) | Stage::Closed => &self.close,
        }
    }

    fn focus_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scroll.set_offset(Default::default());
        self.reveal = false;
        if !self.under_question {
            window.focus(self.first(), cx);
        }
        cx.notify();
    }

    fn return_to_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.deny_after = Some(cx.background_executor().now() + SETTLE);
        self.focus_first(window, cx);
    }

    /// The product has a newer version of this request.
    pub fn receive(&mut self, request: Request, window: &mut Window, cx: &mut Context<Self>) {
        if request.id != self.request.id {
            return;
        }
        let request = request.for_display(&self.refused);
        match self.stage {
            Stage::Waiting if request != self.request => self.change(request, window, cx),
            // What was sent gets its own result first.
            Stage::Sending(_) | Stage::Over(Over::Unknown { .. }) => {
                self.newer = Some(request);
            }
            _ => {}
        }
    }

    fn change(&mut self, request: Request, window: &mut Window, cx: &mut Context<Self>) {
        let normal = |request: &Request| request.container()?.normal().cloned();
        let (before, now) = (normal(&self.request), normal(&request));
        self.request = request;
        self.action_key += 1;
        // What came before this is older.
        self.newer = None;
        self.stage = Stage::Waiting;
        self.form = None;
        self.second = false;
        self.settled = Some(cx.background_executor().now() + SETTLE);
        self.tell(match now.is_some() && now != before {
            true => News::Normal,
            false => News::Changed,
        });
        if !self.request.is_readable() {
            let ending = words::unreadable(&self.request, &self.moment());
            self.said = format!("{}. {}", ending.question, ending.reason.said());
        }
        self.return_to_form(window, cx);
        self.follow_time(window, cx);
    }

    /// The product knows more about a project that the owner has approved.
    /// Use [Self::resume] to start a new card with saved progress.
    pub fn follow(&mut self, opening: Opening, window: &mut Window, cx: &mut Context<Self>) {
        if !self.request.owns(&opening) {
            return;
        }
        match &mut self.stage {
            Stage::Opening(now) if opening.advances(now) => {
                if let Some((step, when)) = self.retried
                    && opening.step() == step
                    && opening.stopped.is_some_and(|stop| stop <= when)
                {
                    return;
                }
                // Either button can move under the pointer when Try again
                // appears or disappears, regardless of keyboard focus.
                let moved = now.stopped.is_some() != opening.stopped.is_some();
                // advances already compared both the step and the stop time.
                if opening.stopped.is_some() {
                    self.action_key += 1;
                }
                let lost = (opening.stopped.is_none() && self.again.is_focused(window))
                    || (opening.step() == Step::Ready && self.cancel.is_focused(window));
                *now = opening;
                self.say_course();
                if moved {
                    self.settled = Some(cx.background_executor().now() + SETTLE);
                }
                if lost {
                    let first = self.first().clone();
                    window.focus(&first, cx);
                }
                cx.notify();
            }
            Stage::Over(Over::Unknown { checking: false })
                if matches!(self.given, Some((Answer::Approve, _))) =>
            {
                self.open(opening, window, cx);
            }
            // Even a denial might never be sent. Another client can approve
            // the same project while we wait to find out.
            Stage::Sending(_) | Stage::Over(Over::Unknown { .. }) => {
                if self
                    .progress
                    .as_ref()
                    .is_none_or(|now| opening.advances(now))
                {
                    self.progress = Some(opening);
                }
            }
            Stage::Waiting | Stage::Over(Over::Approved) => self.open(opening, window, cx),
            _ => {}
        }
    }

    fn open(&mut self, opening: Opening, window: &mut Window, cx: &mut Context<Self>) {
        // A second press on Approve, Check again or Close can land on Cancel.
        self.settled = Some(cx.background_executor().now() + SETTLE);
        self.time = None;
        self.newer = None;
        self.given = None;
        self.stage = Stage::Opening(opening);
        self.second = false;
        self.news = None;
        self.say_course();
        self.focus_first(window, cx);
    }

    /// This request ended. The first notice counts, even if the answer
    /// from this card still has no known result.
    pub fn end(&mut self, id: &str, end: End, window: &mut Window, cx: &mut Context<Self>) {
        if id != self.request.id {
            return;
        }
        match self.stage {
            // What was sent gets its own result first.
            _ if self.expects_result() => {
                self.ended.get_or_insert(end);
            }
            Stage::Waiting | Stage::Over(Over::Unknown { .. }) => {
                self.report_end(end, window, cx);
            }
            _ => {}
        }
    }

    /// The product sends an answer now, or checks one.
    fn expects_result(&self) -> bool {
        matches!(
            self.stage,
            Stage::Sending(_) | Stage::Over(Over::Unknown { checking: true })
        )
    }

    fn say_course(&mut self) {
        if let Stage::Opening(opening) = &self.stage {
            let course = words::course(opening, &self.moment());
            let at = course.steps.iter().rev();
            let at = at
                .filter(|line| line.state != words::LineState::Next)
                .map(|line| match line.text {
                    Some(text) => format!("{}. {text}", line.title),
                    None => format!("{}.", line.title),
                })
                .next();
            self.said = format!("{}. {}", course.title, at.unwrap_or_default());
        }
    }

    fn tell(&mut self, news: News) {
        self.news = Some(news);
        self.said = words::news(news).said();
    }

    fn report_end(&mut self, end: End, window: &mut Window, cx: &mut Context<Self>) {
        let why = match end {
            End::Answered { approved: true } if !matches!(self.given, Some((Answer::Deny, _))) => {
                Over::Approved
            }
            _ => Over::Ended(end),
        };
        self.finish(why, window, cx);
    }

    fn finish(&mut self, why: Over, window: &mut Window, cx: &mut Context<Self>) {
        self.time = None;
        if matches!(why, Over::Ended(_) | Over::Approved) {
            self.newer = None;
            self.progress = None;
            self.form = None;
        }
        self.stage = Stage::Over(why);
        self.second = false;
        self.news = None;
        let given = self.given.as_ref();
        let ending = words::over(&self.request, why, given, &self.moment());
        self.said = format!("{} {}", ending.question, ending.reason.said());
        self.focus_first(window, cx);
    }

    /// Whether the owner can answer. The time can have run out just now.
    fn can_answer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !matches!(self.stage, Stage::Waiting) {
            return false;
        }
        if self.has_ended() {
            self.finish(Over::Ended(End::Time), window, cx);
            return false;
        }
        self.request.is_readable()
    }

    fn settling(&self, cx: &Context<Self>) -> bool {
        self.settled
            .is_some_and(|until| cx.background_executor().now() < until)
    }

    /// The main button can now lead to projects instead of sending an answer.
    fn just_returned(&self, cx: &Context<Self>) -> bool {
        self.answer_after
            .is_some_and(|until| cx.background_executor().now() < until)
    }

    fn send(
        &mut self,
        pressed: Pressed,
        answer: Answer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_answer(window, cx) {
            return;
        }
        if self.just_returned(cx) || (answer != Answer::Deny && self.settling(cx)) {
            return;
        }
        // The outcome decides whether to start waiting for the deadline again.
        self.time = None;
        self.stage = Stage::Sending(pressed);
        self.news = None;
        self.given = Some((answer.clone(), (self.host.clock)()));
        self.said = words::SENDING.into();
        let sent = (self.host.answer)(&self.request, answer);
        self.expect(sent, window, cx);
    }

    /// Wait for the result. The product goes on after the card is closed.
    fn expect(&mut self, result: Later<Outcome>, window: &mut Window, cx: &mut Context<Self>) {
        self.attempt += 1;
        let attempt = self.attempt;
        cx.spawn_in(window, async move |card, cx| {
            let outcome = result.await;
            let _ = card.update_in(cx, |card, window, cx| {
                card.settle(attempt, outcome, window, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn settle(
        &mut self,
        attempt: u64,
        outcome: Outcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if attempt != self.attempt || !self.expects_result() {
            return;
        }
        // A denial cannot open a project. A check reads the request itself
        // and can find an approval elsewhere unless a negative end is known.
        let checking = matches!(self.stage, Stage::Over(Over::Unknown { checking: true }));
        let checked_denial = checking
            && matches!(self.given, Some((Answer::Deny, _)))
            && matches!(self.ended, None | Some(End::Answered { approved: true }));
        // A reply for another request cannot establish what became of ours.
        // In particular it cannot override an end that arrived meanwhile.
        let outcome = match &outcome {
            Outcome::Changed(request) if request.id != self.request.id => Outcome::Unknown,
            Outcome::Opening(opening)
                if !self.request.owns(opening)
                    || !(matches!(self.given, Some((Answer::Approve, _))) || checked_denial) =>
            {
                Outcome::Unknown
            }
            _ => outcome,
        };
        // A checked container decision is final for both approval choices.
        // A project approval notice alone, unlike an Opening result, cannot
        // supersede a negative end. The check can find approval elsewhere
        // after an uncertain denial, on either side of matching progress.
        let mut ended = self.ended.take();
        let own = match outcome {
            Outcome::Ended(end @ End::Answered { approved: true })
                if checking && self.request.opening_project().is_some() =>
            {
                ended.get_or_insert(end);
                false
            }
            Outcome::Done | Outcome::Opening(_) | Outcome::Ended(_) => true,
            _ => false,
        };
        // A check reads the request, without an identifier for the answer.
        // Compare with the decision that actually won, including a denial
        // that took precedence over a checked project approval.
        let decision = match outcome {
            Outcome::Ended(end) if own => Some(end),
            Outcome::Ended(_) => ended,
            _ => None,
        };
        let may_be_ours = checking
            && matches!((decision, &self.given),
                (Some(End::Answered { approved }), Some((answer, _)))
                    if approved == matches!(answer, Answer::Approve | Answer::ApproveAsNormal(_))
            );
        if !matches!(outcome, Outcome::Unknown) && !may_be_ours {
            self.given = None;
        }
        if !own {
            if matches!(ended, None | Some(End::Answered { approved: true }))
                && !matches!(self.given, Some((Answer::Deny, _)))
                && let Some(progress) = self.progress.take()
            {
                return self.open(progress, window, cx);
            }
            if let Some(end) = ended {
                return self.report_end(end, window, cx);
            }
        }
        // Either choice can replace the button just pressed. Direct cancellation
        // keeps the same step unless a changed request was queued during confirmation.
        let changed = self
            .newer
            .as_ref()
            .is_some_and(|next| next != &self.request);
        if matches!(
            outcome,
            Outcome::Changed(_) | Outcome::NotNormal | Outcome::NotSent
        ) || ((checking || changed) && matches!(outcome, Outcome::NotConfirmed))
        {
            self.answer_after = Some(cx.background_executor().now() + SETTLE);
        }
        match outcome {
            Outcome::Done => self.close(window, cx),
            Outcome::Opening(opening) => {
                let latest = self
                    .progress
                    .take()
                    .filter(|p| p.advances(&opening))
                    .unwrap_or(opening);
                self.open(latest, window, cx);
            }
            Outcome::Changed(request) => {
                self.change(request.for_display(&self.refused), window, cx);
            }
            Outcome::Ended(end) => self.finish(Over::Ended(end), window, cx),
            Outcome::Unknown => {
                self.finish(Over::Unknown { checking: false }, window, cx);
            }
            // The owner knows why, and goes on where they were.
            Outcome::NotConfirmed => {
                self.said.clear();
                self.wait_again(window, cx);
            }
            Outcome::NotNormal => {
                // Queued and later refreshes both go through receive.
                if let Wants::CreateContainer(container) = &mut self.request.wants
                    && let Some(suggestion) = container.suggested.take()
                {
                    self.refused.push(suggestion);
                }
                self.form = None;
                self.wait_after(News::NotNormal, window, cx);
            }
            Outcome::NotSent => self.wait_after(News::NotSent, window, cx),
        }
    }

    /// Back to the first step, which has the message and **Deny**.
    fn wait_after(&mut self, news: News, window: &mut Window, cx: &mut Context<Self>) {
        self.second = false;
        self.tell(news);
        self.wait_again(window, cx);
    }

    fn wait_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stage = Stage::Waiting;
        self.return_to_form(window, cx);
        self.follow_time(window, cx);
        if let Some(newer) = self.newer.take() {
            self.receive(newer, window, cx);
        }
        cx.notify();
    }

    /// **Check again**. It sends no answer.
    fn check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Stage::Over(Over::Unknown { checking }) = &mut self.stage else {
            return;
        };
        if std::mem::replace(checking, true) {
            return;
        }
        self.said = words::CHECKING.into();
        let checked = (self.host.check)(&self.request);
        self.expect(checked, window, cx);
    }

    fn deny(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.send(Pressed::Deny, Answer::Deny, window, cx);
    }

    /// The main button of the first step.
    fn approve(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Wants::NoMoreProjects { .. } = self.request.wants {
            if self.can_answer(window, cx) && !self.just_returned(cx) {
                self.leave(Left::ForProjects, window, cx);
            }
            return;
        }
        self.send(Pressed::Main, Answer::Approve, window, cx);
    }

    /// The main button of the second step.
    fn approve_as_normal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.form.as_ref().filter(|_| self.second) else {
            return;
        };
        if let Ok(totals) = form.totals(cx) {
            let normal = form.proposal.normal(totals);
            self.send(Pressed::Main, Answer::ApproveAsNormal(normal), window, cx);
        }
    }

    /// The third choice.
    fn choose_third(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.place {
            Place::MenuBar => {
                if self.can_answer(window, cx) && self.request.proposal().is_some() {
                    self.leave(Left::ForWindow, window, cx);
                }
            }
            Place::Window => self.show_normal(window, cx),
        }
    }

    /// Open the second step, if this request has one. In the window only.
    pub fn show_normal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.place != Place::Window || !self.can_answer(window, cx) {
            return;
        }
        let Some(proposal) = self.request.proposal() else {
            return;
        };
        if self.form.is_none() {
            self.form = Some(Self::form(proposal, window, cx));
        }
        self.action_key += 1;
        self.second = true;
        self.news = None;
        self.said.clear();
        self.focus_first(window, cx);
    }

    fn form(proposal: Proposal, window: &mut Window, cx: &mut Context<Self>) -> Form {
        let offered = proposal.offered().totals;
        let fields = Field::ALL.map(|field| {
            let value = field.shown(offered.get(field)).to_string();
            cx.new(|cx| InputState::new(window, cx).default_value(value))
        });
        let parts: [FocusHandle; 4] = std::array::from_fn(|_| cx.focus_handle());
        let mut events = Vec::new();
        for (index, field) in fields.iter().enumerate() {
            events.push(cx.subscribe(field, |card, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    card.typed(cx);
                }
            }));
            events.push(
                cx.on_focus_in(&parts[index], window, move |card, window, cx| {
                    if window.last_input_was_keyboard() {
                        card.reveal = true;
                        cx.notify();
                    }
                }),
            );
        }
        Form {
            proposal,
            fields,
            parts,
            _events: events,
        }
    }

    /// Say what is wrong, or what fits.
    fn typed(&mut self, cx: &mut Context<Self>) {
        // Hidden fields keep their edits for a retry, but a late event must
        // not replace an announcement about the result.
        if !self.second || !matches!(self.stage, Stage::Waiting) {
            return;
        }
        if let Some(form) = &self.form {
            self.said = match form.totals(cx) {
                Ok(totals) => words::room(&form.proposal, totals),
                Err((field, why)) => words::problem(field, why),
            };
            self.reveal = true;
        }
        cx.notify();
    }

    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.stage, Stage::Waiting) {
            self.action_key += 1;
            self.second = false;
            self.said.clear();
            self.return_to_form(window, cx);
        }
    }

    /// **Try again** after a step has failed.
    fn go_on(&mut self, stop: (Step, SystemTime), window: &mut Window, cx: &mut Context<Self>) {
        if !self.settling(cx)
            && let Stage::Opening(opening) = &mut self.stage
            && opening.step() == stop.0
            && opening.stopped == Some(stop.1)
        {
            opening.stopped = None;
            self.retried = Some(stop);
            self.settled = Some(cx.background_executor().now() + SETTLE);
            (self.host.again)(&self.request);
            self.say_course();
            self.focus_first(window, cx);
        }
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.settling(cx)
            && let Stage::Opening(opening) = &self.stage
            && opening.step() != Step::Ready
        {
            (self.host.cancel)(&self.request);
            self.close(window, cx);
        }
    }

    /// Stop updating the view. A detached answer still runs to completion.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.stage, Stage::Closed) {
            self.time = None;
            self.stage = Stage::Closed;
            self.request.wants = Wants::Unreadable;
            self.request.exact = None;
            self.request.id.clear();
            self.request.agent.clear();
            self.newer = None;
            self.refused.clear();
            self.ended = None;
            self.progress = None;
            self.retried = None;
            self.given = None;
            self.form = None;
            self.said.clear();
            self.leave(Left::Closed, window, cx);
            cx.notify();
        }
    }

    /// The focus returns, unless it is already elsewhere. A host that keeps the
    /// place itself hears of this after it, and can still choose another.
    fn leave(&mut self, left: Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.panel.contains_focused(window, cx) {
            match self.before.take() {
                Some(before) => window.focus(&before, cx),
                None => window.blur(cx),
            }
        }
        cx.emit(left);
    }
}

impl Render for Card {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if matches!(self.stage, Stage::Closed) {
            return gpui_kit::div().into_any_element();
        }
        let p = palette(cx);
        self.draw(p, window, cx).into_any_element()
    }
}

#[cfg(test)]
#[path = "request/tests.rs"]
pub(crate) mod tests;
