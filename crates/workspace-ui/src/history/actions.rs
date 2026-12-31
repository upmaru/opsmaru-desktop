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

const LIMIT: usize = 50_000;
const FILTER: &str = "Search history";
const GAP: &str = "Earlier actions are missing before this entry";
const HIDDEN_GAP: &str = "Some earlier actions are missing. Clear the search to see where.";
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
            Self::Done => "You approved",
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
            format!("{line} · {GAP}")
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
    search: std::sync::OnceLock<String>,
}

impl From<Record> for Entry {
    fn from(record: Record) -> Self {
        Self {
            search: Default::default(),
            record,
        }
    }
}

type Entries = Arc<[Arc<Entry>]>;

/// A complete, immutable answer. The positions address the same snapshot
/// throughout a search, even if Read again replaces it while the worker runs.
struct Matches {
    query: String,
    shown: Entries,
    days: Vec<Day>,
    hidden_gap: bool,
    selected: Option<usize>,
}

fn matching(
    rows: &Entries,
    query: &str,
    zone: &TimeZone,
    selected_id: Option<&str>,
    cancelled: &AtomicBool,
) -> Option<Matches> {
    let needle = query.to_lowercase();
    let mut days: Vec<Day> = Vec::new();
    let mut shown = Vec::new();
    let mut hidden_gap = false;
    let mut selected = None;
    for row in rows.iter() {
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        if !needle.is_empty()
            && !row
                .search
                .get_or_init(|| row.record.summary().to_lowercase())
                .contains(&needle)
        {
            hidden_gap |= row.record.gap;
            continue;
        }
        let date = Some(zone.to_datetime(row.record.ended).date());
        if days.last().is_none_or(|day| day.date != date) {
            days.push(Day {
                date,
                first: shown.len(),
            });
        }
        if selected_id == Some(row.record.asked.id.as_str()) {
            selected = Some(shown.len());
        }
        shown.push(row.clone());
    }
    Some(Matches {
        query: query.into(),
        shown: shown.into(),
        days,
        hidden_gap,
        selected,
    })
}

pub(super) struct Actions {
    pub(super) active: bool,
    pub(super) switch: [FocusHandle; 2],
    rows: Entries,
    pending: Option<Arc<AtomicBool>>,
    feedback: Feedback,
    filter_timer: Option<Task<()>>,
    hidden_gap: bool,
    more: Option<Record>,
    read: FocusHandle,
    input: Entity<InputState>,
    _changes: Subscription,
    list: FocusHandle,
    scroll: ScrollHandle,
    places: Places,
    zone: TimeZone,
    /// The search that produced the list still on screen.
    query: String,
    shown: Entries,
    selected: Option<usize>,
    beside: ScrollHandle,
    copy: FocusHandle,
    on_copy: bool,
}

impl Drop for Actions {
    fn drop(&mut self) {
        self.cancel();
    }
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
                actions.filter_changed(cx);
                cx.notify();
            }
        });
        let focus = || cx.focus_handle().tab_stop(true);
        let rows: Entries = records
            .into_iter()
            .take(LIMIT)
            .map(Entry::from)
            .map(Arc::new)
            .collect();
        let initial = matching(&rows, "", &zone, selected, &AtomicBool::new(false))
            .expect("the first snapshot cannot be cancelled");
        Self {
            active: true,
            switch: [focus(), focus()],
            rows,
            pending: None,
            feedback: Feedback::Source,
            filter_timer: None,
            hidden_gap: false,
            more,
            read: focus(),
            input,
            _changes: changes,
            list: focus(),
            scroll: ScrollHandle::new(),
            places: Places::new(initial.days, initial.shown.len()),
            zone,
            query: initial.query,
            shown: initial.shown,
            selected: initial.selected,
            beside: ScrollHandle::new(),
            copy: focus(),
            on_copy: false,
        }
    }

    fn position(&self, id: &str) -> Option<usize> {
        self.shown.iter().position(|row| row.record.asked.id == id)
    }

    fn selected(&self) -> Option<&Record> {
        Some(&self.shown.get(self.selected?)?.record)
    }

    fn cancel(&mut self) {
        if let Some(ticket) = self.pending.take() {
            ticket.store(true, Ordering::Relaxed);
        }
    }

    // Like Gateway requests, filter immediately but wait for a typing pause
    // and the matching snapshot before announcing the count.
    fn filter_changed(&mut self, cx: &mut Context<History>) {
        self.feedback = Feedback::Silent;
        let delay = cx.background_executor().timer(FILTER_PAUSE);
        self.filter_timer = Some(cx.spawn(async move |view, cx| {
            delay.await;
            let _ = view.update(cx, |history, cx| {
                if let Some(actions) = &mut history.actions {
                    actions.filter_timer = None;
                    actions.feedback = Feedback::Filter;
                    cx.notify();
                }
            });
        }));
        self.filter(cx);
    }

    fn filter(&mut self, cx: &mut Context<History>) {
        self.cancel();
        let ticket = Arc::new(AtomicBool::new(false));
        self.pending = Some(ticket.clone());
        let cancel = ticket.clone();
        let query = self.input.read(cx).value();
        let rows = self.rows.clone();
        let zone = self.zone.clone();
        let selected = self.selected().map(|r| r.asked.id.clone());
        let job = cx.background_spawn(async move {
            let found = matching(&rows, &query, &zone, selected.as_deref(), &cancel)?;
            Some((selected, found))
        });
        cx.spawn(async move |view, cx| {
            if let Some((searched_id, found)) = job.await {
                let _ = view.update(cx, |view, cx| {
                    if let Some(actions) = &mut view.actions
                        && actions.publish(&ticket, searched_id, found)
                    {
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    /// Even a search that finished before cancellation must not publish into
    /// a new query or a new reader. Follow the selection at publication time.
    fn publish(
        &mut self,
        ticket: &Arc<AtomicBool>,
        searched_id: Option<String>,
        found: Matches,
    ) -> bool {
        if !self
            .pending
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(ticket, active))
        {
            return false;
        }
        self.pending = None;
        let selected = self.selected().map(|r| r.asked.id.clone());
        let places = Places::new(found.days, found.shown.len());
        let changed = self.query != found.query;
        if changed {
            self.scroll.set_offset(Default::default());
        } else {
            self.keep_place(&found.shown, &places);
        }
        self.query = found.query;
        self.shown = found.shown;
        self.places = places;
        self.hidden_gap = found.hidden_gap;
        self.selected = if searched_id == selected {
            found.selected
        } else {
            // Only a change of selection during a search needs a second lookup.
            selected.and_then(|id| self.position(&id))
        };
        if changed && let Some(row) = self.selected {
            self.places.reveal(row, &self.scroll);
        }
        true
    }

    /// Read the viewport at publication. The owner can keep scrolling while
    /// the search runs. At the top, let the new entry appear first.
    fn keep_place(&self, shown: &Entries, places: &Places) {
        let offset = -self.scroll.offset().y.as_f32();
        if offset <= 0. {
            return;
        }
        let first = self.places.at(offset);
        let Some(row) = self.shown.get(first) else {
            return;
        };
        // Read again prepends one entry, which may not match. Only two
        // positions are possible. If the row left, let the list clamp.
        for at in [first, first + 1] {
            if shown
                .get(at)
                .is_some_and(|r| r.record.asked.id == row.record.asked.id)
            {
                // Negative when the heading above the row is still visible.
                let within = offset - self.places.top(first);
                let y = places.top(at) + within;
                self.scroll.set_offset(point(px(0.), px(-y.max(0.))));
                return;
            }
        }
    }

    fn select(&mut self, at: usize) {
        if self.selected != Some(at) {
            self.beside.set_offset(Default::default());
        }
        self.selected = Some(at);
        self.filter_timer = None;
        self.feedback = Feedback::Selection;
        self.places.reveal(at, &self.scroll);
    }

    fn read_again(&mut self, w: &mut Window, cx: &mut Context<History>) {
        if let Some(record) = self.more.take() {
            // The oldest record must also leave the displayed snapshot.
            if self.rows.len() == LIMIT
                && self
                    .shown
                    .last()
                    .is_some_and(|row| Arc::ptr_eq(row, &self.rows[LIMIT - 1]))
            {
                let kept = self.shown.len() - 1;
                self.shown = self.shown[..kept].into();
                let mut days = self.places.days().to_vec();
                days.retain(|day| day.first < kept);
                self.places = Places::new(days, kept);
                self.selected = self.selected.filter(|&i| i < kept);
            }
            self.rows = std::iter::once(Arc::new(Entry::from(record)))
                .chain(self.rows.iter().take(LIMIT - 1).cloned())
                .collect();
            self.filter(cx);
            w.focus(&self.input.focus_handle(cx), cx);
        }
    }
}
