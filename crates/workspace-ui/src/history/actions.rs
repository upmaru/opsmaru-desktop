//! The owner's record of project and container requests. Only finished
//! requests enter this list. In particular, a refusal has no pending request
//! to open, approve or count.
use super::*;
use crate::access::agent_name;
use jiff::Timestamp;
use observation::pairing::Agent;
use std::time::SystemTime;

#[cfg(test)]
mod tests;
mod view;

const FILTER: &str = "Search history";
const GAP: &str = "Earlier actions are missing before this entry";
const ABOUT: &str =
    "This shows what agents asked Macus to do. Other activity on your Mac isn’t listed.";

/// Both readings, as reported to the operator. A single reading isn't enough
/// to show either. Nothing in History calculates the remaining capacity.
#[derive(Clone, Copy, Debug)]
struct Memory {
    wanted: u64,
    left: u64,
}

#[derive(Clone, Copy, Debug)]
enum Outcome {
    Refused(Option<Memory>),
    Denied,
    Blocked,
    Expired,
    Approved,
    Failed,
    Done,
}

impl Outcome {
    fn state(self) -> (Meaning, &'static str) {
        match self {
            Self::Refused(_) => (Meaning::Failed, "Refused"),
            Self::Denied | Self::Blocked => (Meaning::Failed, "Denied"),
            Self::Expired => (Meaning::Stale, "Expired"),
            Self::Approved => (Meaning::Neutral, "Approved"),
            Self::Failed => (Meaning::Failed, "Failed"),
            Self::Done => (Meaning::Healthy, "Done"),
        }
    }

    fn answer(self) -> &'static str {
        match self {
            Self::Refused(_) => "Refused, nobody was asked",
            Self::Denied => "You denied it",
            Self::Blocked => "Your settings don’t allow it",
            Self::Expired => "Time ran out",
            Self::Approved => "You approved. No result yet",
            Self::Failed => "You approved, but it failed",
            Self::Done => "You approved. It succeeded",
        }
    }

    fn line(self, who: &str) -> String {
        match self {
            Self::Refused(Some(Memory { wanted, left })) => format!(
                "{who} wanted {wanted} GiB of memory, but {left} GiB are left. Nobody was asked."
            ),
            Self::Refused(None) => {
                format!("{who} asked. There was no room. Nobody was asked.")
            }
            _ => format!("{who} asked. {}.", self.answer()),
        }
    }
}

/// A question, before attaching its outcome. A request without a project can
/// still appear here, including a request to open one for the first time.
pub struct Asked {
    id: String,
    agent: Agent,
    at: Timestamp,
    title: String,
}

impl Asked {
    fn finish(self, at: SystemTime, outcome: Outcome) -> Record {
        let ended = Timestamp::try_from(at).expect("a time in the review scene");
        Record {
            asked: self,
            ended,
            outcome,
            gap: false,
        }
    }

    /// The two operator readings, in GiB, or neither.
    pub fn refused(self, readings: Option<(u64, u64)>) -> Record {
        let memory = readings.map(|(wanted, left)| Memory { wanted, left });
        Record {
            ended: self.at,
            asked: self,
            outcome: Outcome::Refused(memory),
            gap: false,
        }
    }

    pub fn denied(self, at: SystemTime) -> Record {
        self.finish(at, Outcome::Denied)
    }

    pub fn blocked(self, at: SystemTime) -> Record {
        self.finish(at, Outcome::Blocked)
    }

    pub fn expired(self, at: SystemTime) -> Record {
        self.finish(at, Outcome::Expired)
    }

    /// Only use this for an approval by the owner. Approval alone does not
    /// establish that a project opened or a container was created.
    pub fn approved(self, at: SystemTime) -> Record {
        self.finish(at, Outcome::Approved)
    }

    pub fn failed_after_approval(self, at: SystemTime) -> Record {
        self.finish(at, Outcome::Failed)
    }

    pub fn completed_after_approval(self, at: SystemTime) -> Record {
        self.finish(at, Outcome::Done)
    }
}

pub struct Record {
    asked: Asked,
    ended: Timestamp,
    outcome: Outcome,
    gap: bool,
}

impl Record {
    pub fn gap_before(mut self) -> Self {
        self.gap = true;
        self
    }

    fn line(&self) -> String {
        let line = self.outcome.line(agent_name(self.asked.agent));
        if self.gap {
            format!("{GAP}. {line}")
        } else {
            line
        }
    }

    fn facts(&self) -> Vec<(&'static str, String)> {
        let mut facts = Vec::new();
        if let Outcome::Refused(amounts) = self.outcome {
            if let Some(Memory { wanted, left }) = amounts {
                facts.push(("Wanted", format!("{wanted} GiB of memory")));
                facts.push(("Left", format!("{left} GiB for agents")));
            } else {
                facts.push(("Reason", "There was no room".into()));
            }
            facts.push((
                "What helps",
                "Stop or delete a container, or give Macus more memory".into(),
            ));
        }
        if self.gap {
            facts.push(("Missing", GAP.into()));
        }
        facts.push(("Record", self.asked.id.clone()));
        facts
    }

    fn summary(&self) -> String {
        format!(
            "{} · {} · {} · {} · {}",
            self.asked.title,
            self.outcome.state().1,
            self.line(),
            self.ended,
            self.asked.id
        )
    }
}

impl Workspace {
    /// The review app supplies invented titles, with the project only when
    /// known. No action history is read from a product here.
    pub fn agent_request(id: &str, agent: Agent, at: SystemTime, title: &str) -> Asked {
        Asked {
            id: id.into(),
            agent,
            at: Timestamp::try_from(at).expect("a time in the review scene"),
            title: title.into(),
        }
    }

    /// A snapshot for the design review. Newest first. The optional new entry
    /// is held back until the owner chooses Read again.
    pub fn rehearse_history(
        &mut self,
        update: observation::Update,
        records: Vec<Record>,
        selected: Option<&str>,
        more: Option<Record>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_macus() || !self.visible {
            return;
        }
        self.select(Page::History, window, cx);
        self.receive(update, cx);
        if self.page != Page::History || !self.is_macus() {
            return;
        }
        self.history.update(cx, |history, cx| {
            if !history.blocked() {
                history.actions = Some(Actions::new(
                    records,
                    selected,
                    more,
                    (history.zone)(),
                    window,
                    cx,
                ));
                cx.notify();
            }
        });
    }
}

/// Cache search text once. Rows outside the viewport have no elements.
struct Entry {
    record: Record,
    search: String,
}

impl From<Record> for Entry {
    fn from(record: Record) -> Self {
        Self {
            search: record.summary().to_lowercase(),
            record,
        }
    }
}

pub(super) struct Actions {
    pub(super) active: bool,
    pub(super) switch: [FocusHandle; 2],
    rows: Rc<[Rc<Entry>]>,
    more: Option<Record>,
    read: FocusHandle,
    input: Entity<InputState>,
    _changes: Subscription,
    list: FocusHandle,
    scroll: ScrollHandle,
    places: Places,
    zone: TimeZone,
    shown: Rc<[usize]>,
    selected: Option<usize>,
    beside: ScrollHandle,
    copy: FocusHandle,
    on_copy: bool,
}

impl Actions {
    fn new(
        records: Vec<Record>,
        selected: Option<&str>,
        more: Option<Record>,
        zone: TimeZone,
        window: &mut Window,
        cx: &mut Context<History>,
    ) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(FILTER)
                .validate(|s, _| s.len() <= 256)
        });
        let changes = cx.subscribe(&input, |view, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(actions) = &mut view.actions
                && actions.input == input
            {
                actions.filter(cx);
                cx.notify();
            }
        });
        let focus = || cx.focus_handle().tab_stop(true);
        let mut actions = Self {
            active: true,
            switch: [focus(), focus()],
            rows: records.into_iter().map(Entry::from).map(Rc::new).collect(),
            more,
            read: focus(),
            input,
            _changes: changes,
            list: focus(),
            scroll: ScrollHandle::new(),
            places: Places::default(),
            zone,
            shown: Rc::default(),
            selected: None,
            beside: ScrollHandle::new(),
            copy: focus(),
            on_copy: false,
        };
        actions.filter(cx);
        actions.selected = selected.and_then(|id| actions.position(id));
        actions
    }

    fn position(&self, id: &str) -> Option<usize> {
        self.shown
            .iter()
            .position(|&i| self.rows[i].record.asked.id == id)
    }

    fn selected(&self) -> Option<&Record> {
        Some(&self.rows[*self.shown.get(self.selected?)?].record)
    }

    fn filter(&mut self, cx: &App) {
        let selected = self.selected().map(|r| r.asked.id.clone());
        let query = self.input.read(cx).value().to_lowercase();
        self.shown = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| row.search.contains(&query).then_some(i))
            .collect();
        self.days();
        self.selected = selected.and_then(|id| self.position(&id));
        self.scroll.set_offset(Default::default());
        if let Some(row) = self.selected {
            self.places.reveal(row, &self.scroll);
        }
    }

    fn days(&mut self) {
        let mut days: Vec<Day> = Vec::new();
        for (first, &index) in self.shown.iter().enumerate() {
            let date = Some(self.zone.to_datetime(self.rows[index].record.ended).date());
            if days.last().is_none_or(|day| day.date != date) {
                days.push(Day { date, first });
            }
        }
        self.places = Places::new(days, self.shown.len());
    }

    fn select(&mut self, at: usize) {
        if self.selected != Some(at) {
            self.beside.set_offset(Default::default());
        }
        self.selected = Some(at);
        self.places.reveal(at, &self.scroll);
    }

    fn read_again(&mut self, w: &mut Window, cx: &mut App) {
        if let Some(record) = self.more.take() {
            let selected = self.selected().map(|r| r.asked.id.clone());
            let mut rows = Vec::with_capacity(self.rows.len() + 1);
            rows.push(Rc::new(Entry::from(record)));
            rows.extend(self.rows.iter().cloned());
            self.rows = rows.into();
            self.selected = None;
            self.filter(cx);
            if let Some(row) = selected.and_then(|id| self.position(&id)) {
                self.select(row);
            }
            w.focus(&self.input.focus_handle(cx), cx);
        }
    }
}
