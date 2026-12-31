//! A notice has no preview. A press only tells the caller which ID to review.
use super::*;
use gpui_kit::component::Theme;
use jiff::{ToSpan, ZonedDateTime};
use std::{
    collections::HashSet,
    time::{Duration, SystemTime},
};

#[derive(Clone, PartialEq, Eq)]
pub enum Asking {
    OpenProject,
    JoinProject(String),
    Container(String),
}

#[derive(Clone, PartialEq, Eq)]
pub struct WaitingRequest {
    pub id: String,
    pub agent: Agent,
    pub asking: Asking,
    pub ends: SystemTime,
}

impl WaitingRequest {
    fn heading(&self) -> &'static str {
        match self.agent {
            Agent::ClaudeCode => "Claude Code is at the gate",
            Agent::Codex => "Codex is at the gate",
            Agent::Other => "Another MCP client is at the gate",
        }
    }

    fn title(&self) -> String {
        match &self.asking {
            Asking::OpenProject => "Open a project".into(),
            Asking::JoinProject(name) => format!("Join the {} project", visible(name)),
            Asking::Container(name) => {
                format!("Create a container in the {} project", visible(name))
            }
        }
    }

    fn deadline(&self, now: Option<&ZonedDateTime>) -> String {
        let (Some(now), Ok(at)) = (now, jiff::Timestamp::try_from(self.ends)) else {
            return "an unknown time".into();
        };
        let local = at.to_zoned_datetime(now.time_zone().clone());
        let time = local.strftime("%H:%M");
        if local.date() == now.date() {
            return time.to_string();
        }
        if now.date().checked_add(1.day()).ok() == Some(local.date()) {
            return format!("{time} tomorrow");
        }
        let format = if local.year() == now.year() {
            "%-d %B"
        } else {
            "%-d %B %Y"
        };
        format!("{time} on {}", local.strftime(format))
    }

    fn sentence(&self, now: Option<&ZonedDateTime>) -> String {
        let wants = match &self.asking {
            Asking::OpenProject => "to open a project".into(),
            Asking::JoinProject(name) => format!("to join the {} project", visible(name)),
            Asking::Container(name) => format!("a container in the {} project", visible(name)),
        };
        format!(
            "It wants {wants}. The request ends at {}.",
            self.deadline(now)
        )
    }
}

type Review = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// A click belongs to the page on which the owner pressed. Another host
/// can use the same ID, and an event can arrive before the next drawing.
#[derive(Clone)]
pub(super) struct Target {
    source: usize,
    id: String,
}

#[derive(Default)]
pub(super) struct Waiting {
    pub(super) rows: Vec<WaitingRequest>,
    pub(super) at: usize,
    review: Option<Review>,
    // GPUI remembers pending presses by element ID. Change this number
    // when the targets change, keeping request IDs out of the element tree.
    pub(super) source: usize,
    deadline: Option<gpui_kit::Task<()>>,
    activation: Option<gpui_kit::Subscription>,
    /// Only active IDs already announced from a current reading.
    spoken: HashSet<String>,
    /// Now draws before the frame knows whether Find will cover it.
    pending: Vec<String>,
    /// The previous status without and with the most recent arrivals.
    status: Option<String>,
    rows_changed: bool,
    sidebar: bool,
    calendar: Option<(jiff::civil::Date, TimeZone)>,
    said: String,
}

// "Tomorrow" changes at the next local day, even when no request has ended.
fn next_delay(now: SystemTime, end: SystemTime, zone: TimeZone) -> std::time::Duration {
    let midnight = jiff::Timestamp::try_from(now)
        .and_then(|at| at.to_zoned_datetime(zone.clone()).date().tomorrow())
        .and_then(|date| date.to_zoned_datetime(zone))
        .and_then(|next| SystemTime::try_from(next.timestamp()));
    let next = midnight.ok().filter(|at| *at > now).unwrap_or(end);
    next.min(end).duration_since(now).unwrap_or_default()
}

impl Waiting {
    pub(super) fn target(&self, row: &WaitingRequest) -> Target {
        Target {
            source: self.source,
            id: row.id.clone(),
        }
    }

    pub(super) fn silence(&mut self) {
        self.source += 1;
        self.interrupt();
    }

    fn interrupt(&mut self) {
        self.pending.clear();
        self.status = None;
        self.said.clear();
    }
}

impl Workspace {
    /// Replace the list for this installation. An empty list removes it.
    /// A last known list has no actions. Only a fresh list enables them again.
    /// The callback survives a hidden window. Keep only notice metadata
    /// there and obtain a preview only on a new, explicit press.
    pub fn show_waiting(
        &mut self,
        rows: Vec<WaitingRequest>,
        current: bool,
        review: impl Fn(&str, &mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        // A removal already on its way can land while the window is hidden.
        if !self.is_macus()
            || matches!(
                self.observation.connection(),
                Connection::Denied | Connection::Incompatible
            )
        {
            return;
        }
        let review = (current && self.is_ready()).then(|| Rc::new(review) as Review);
        self.first
            .update(cx, |now, cx| now.set_waiting(rows, review, self.clock, cx));
        self.check_review(cx);
        cx.notify();
    }
}

impl Now {
    pub(crate) fn current_request(&self, id: &str) -> Option<&WaitingRequest> {
        self.waiting.review.as_ref()?;
        self.waiting.rows.iter().find(|row| row.id == id)
    }

    pub(crate) fn request_count(&self) -> (usize, bool) {
        (self.waiting.rows.len(), self.waiting.review.is_some())
    }

    /// The agents that ask for a container in this project, one for each
    /// request. None if the list is not current.
    pub(crate) fn askers(&self, project: &str) -> Option<Vec<Agent>> {
        self.waiting.review.as_ref()?;
        let rows = self.waiting.rows.iter();
        let asks = |row: &&WaitingRequest| match &row.asking {
            Asking::Container(name) => name == project,
            _ => false,
        };
        Some(rows.filter(asks).map(|row| row.agent).collect())
    }

    // The terminal and other pages keep focus. Share the set of spoken IDs
    // with Now, so navigating there doesn't read the same arrivals again.
    pub(crate) fn sidebar_announcement(
        &mut self,
        status: &str,
        clock: fn() -> SystemTime,
    ) -> String {
        if self.waiting.rows.is_empty() || self.waiting.review.is_none() {
            return status.to_owned();
        }
        let now = jiff::Timestamp::try_from(clock())
            .ok()
            .map(|t| t.to_zoned_datetime(TimeZone::system()));
        self.arrivals(status.to_owned(), now.as_ref(), true)
    }

    pub(crate) fn hide_requests(&mut self) {
        self.waiting.silence();
    }

    pub(crate) fn confirm_arrivals(&mut self) {
        self.waiting.spoken.extend(self.waiting.pending.drain(..));
    }

    /// Another live region has taken over. Keep the IDs already announced
    /// but never replay the previous status on return.
    pub(crate) fn interrupt_arrivals(&mut self) -> bool {
        let pending = !self.waiting.pending.is_empty();
        self.waiting.interrupt();
        pending
    }

    pub(crate) fn forget_requests(&mut self) {
        self.waiting = Waiting {
            source: self.waiting.source + 1,
            ..Waiting::default()
        };
    }

    pub(crate) fn requests_last_known(&mut self) {
        self.waiting.review = None;
        self.waiting.silence();
    }

    fn set_waiting(
        &mut self,
        mut rows: Vec<WaitingRequest>,
        review: Option<Review>,
        clock: fn() -> SystemTime,
        cx: &mut Context<Self>,
    ) {
        let waiting = &mut self.waiting;
        rows.sort_by(|a, b| a.ends.cmp(&b.ends).then_with(|| a.id.cmp(&b.id)));
        let mut ids = HashSet::new();
        let now = clock();
        rows.retain(|row| row.ends > now && !row.id.is_empty() && ids.insert(row.id.clone()));
        if rows.is_empty() {
            self.forget_requests();
            return;
        }
        // Keep a focused row attached to its ID. A key still held down must
        // not open the next request in place of the one that just ended.
        let previous = waiting.rows.get(waiting.at);
        let at = previous.and_then(|old| rows.iter().position(|row| row.id == old.id));
        if at.is_none() {
            self.requests = cx.focus_handle().tab_stop(true);
        }
        if waiting.rows != rows {
            waiting.source += 1;
            // The same ID can have new details. Retire the old words
            // without treating that request as a new arrival.
            waiting.spoken.retain(|id| ids.contains(id));
            waiting.rows_changed = true;
        }
        if review.is_none() {
            waiting.silence();
        }
        waiting.at = at.unwrap_or(0);
        waiting.rows = rows;
        waiting.review = review;

        // A late or disconnected source may never deliver an end event.
        let zone = TimeZone::system();
        let mut delay = next_delay(now, waiting.rows[0].ends, zone.clone());
        let due = now + delay;
        waiting.deadline = Some(cx.spawn(async move |this, cx| {
            // Wall time can jump even in a window that stays active. Check
            // once a minute without rebuilding the list or redrawing it.
            let mut previous = now;
            loop {
                cx.background_executor()
                    .timer(delay.min(Duration::from_secs(60)))
                    .await;
                let at = clock();
                if at >= due || at < previous || TimeZone::system() != zone {
                    break;
                }
                // A paused clock must not turn a short wait into a busy loop.
                delay = due.duration_since(at).unwrap_or_default();
                if at == previous {
                    delay = delay.max(Duration::from_secs(1));
                }
                previous = at;
            }
            let _ = this.update(cx, |this, cx| {
                this.refresh_waiting(clock, cx);
                cx.notify();
            });
        }));
    }

    fn refresh_waiting(&mut self, clock: fn() -> SystemTime, cx: &mut Context<Self>) {
        let rows = self.waiting.rows.clone();
        self.set_waiting(rows, self.waiting.review.clone(), clock, cx);
    }

    // A timer can pause while the computer sleeps. Reset it on activation
    // and drop expired rows on the first drawing even if focus never left.
    pub(crate) fn check_waiting(
        &mut self,
        clock: fn() -> SystemTime,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(first) = self.waiting.rows.first() else {
            return;
        };
        self.waiting.activation.get_or_insert_with(|| {
            cx.observe_window_activation(window, move |this, window, cx| {
                if window.is_window_active() {
                    this.refresh_waiting(clock, cx);
                    cx.notify();
                }
            })
        });
        if first.ends <= clock() {
            self.refresh_waiting(clock, cx);
        }
    }

    pub(super) fn can_review(&self) -> bool {
        self.facts.is_ready() && self.waiting.review.is_some()
    }

    /// Read the clock and local zone once per drawing, even across midnight.
    pub(super) fn request_time(&self) -> Option<ZonedDateTime> {
        self.waiting.rows.first()?;
        let now = jiff::Timestamp::try_from((self.facts.clock)()).ok()?;
        Some(now.to_zoned_datetime(TimeZone::system()))
    }

    pub(super) fn saying(&self, p: Palette, now: Option<&ZonedDateTime>) -> Saying {
        let mut saying = Saying::new(&self.facts, p);
        if self.can_review()
            && saying.access.is_none()
            && saying.stale.is_none()
            && let Some(first) = self.waiting.rows.first()
        {
            saying.heading = first.heading();
            saying.sentence = first.sentence(now);
            saying.main = Some(Main::Review);
        }
        saying
    }

    // A single region serves the whole window. Give each new ID one line,
    // including when a batch arrives at once or two deadlines are identical.
    pub(super) fn announcement(
        &mut self,
        saying: &Saying,
        notices: Vec<String>,
        now: Option<&ZonedDateTime>,
    ) -> String {
        if self.waiting.rows.is_empty() {
            self.waiting.status = Some(notices.join(" "));
            return saying.said(notices);
        }
        if !self.can_review() {
            return format!("{} Last known requests.", saying.said(notices));
        }
        let status = match saying.main {
            Some(Main::Review) => notices.join(" "),
            _ => saying.said(notices),
        };
        self.arrivals(status, now, false)
    }

    fn arrivals(&mut self, status: String, now: Option<&ZonedDateTime>, sidebar: bool) -> String {
        let waiting = &mut self.waiting;
        // A relative deadline can change while the list stays the same.
        let calendar = now.map(|now| (now.date(), now.time_zone().clone()));
        let mut arrivals = Vec::new();
        for row in &waiting.rows {
            if !waiting.spoken.contains(&row.id) {
                waiting.pending.push(row.id.clone());
                arrivals.push(format!("{}. {}", row.heading(), row.sentence(now)));
            }
        }
        // Keep the live region stable across redraws. When some other
        // notice changes, announce only that change.
        let status_changed = waiting.status.as_ref() != Some(&status);
        if !arrivals.is_empty() {
            if sidebar {
                let count = waiting.rows.len();
                let noun = if count == 1 { "request" } else { "requests" };
                arrivals.insert(0, format!("{count} waiting {noun}."));
            }
            if status_changed && !status.is_empty() {
                arrivals.insert(0, status.clone());
            }
            let words = arrivals.join(" ");
            waiting.said = if words == waiting.said {
                format!("Another request. {words}")
            } else {
                words
            };
        } else if waiting.sidebar != sidebar
            || waiting.rows_changed
            || waiting.calendar != calendar
            || status_changed
        {
            // On return, or after the last notice goes, the Review button
            // is still available. Leave the details to the first announcement.
            if !sidebar && status.is_empty() {
                waiting.said = "Review request available.".into();
            } else {
                waiting.said.clone_from(&status);
            }
        }
        waiting.sidebar = sidebar;
        waiting.rows_changed = false;
        waiting.calendar = calendar;
        waiting.status = Some(status);
        waiting.said.clone()
    }

    fn review_at(&self, target: &Target) -> Option<usize> {
        if target.source != self.waiting.source || !self.can_review() {
            return None;
        }
        let now = (self.facts.clock)();
        self.waiting
            .rows
            .iter()
            .position(|row| row.id == target.id && row.ends > now)
    }

    pub(super) fn review_press(
        &mut self,
        target: &Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.review_at(target) else {
            cx.notify();
            return;
        };
        self.waiting.at = at;
        // The caller may immediately replace the list. Release Now first and
        // check again in case the page or installation changed in between.
        let view = cx.weak_entity();
        let target = target.clone();
        window.defer(cx, move |window, cx| {
            let Some(view) = view.upgrade() else {
                return;
            };
            let now = view.read(cx);
            if window.is_visible()
                && now.review_at(&target).is_some()
                && let Some(review) = now.waiting.review.clone()
            {
                review(&target.id, window, cx);
            } else {
                view.update(cx, |_, cx| cx.notify());
            }
        });
    }

    pub(super) fn request_list(
        &self,
        now: Option<&ZonedDateTime>,
        follow: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        if self.waiting.rows.is_empty() {
            return None;
        }
        let current = self.can_review();
        let style = Style {
            focus: self.requests.clone(),
            scroll: self.facts.scroll.clone(),
            at: if current { self.waiting.at } else { usize::MAX },
            follow,
            grey: !current,
        };
        let rows = self.waiting.rows.iter().enumerate().map(|(index, row)| {
            let target = self.waiting.target(row);
            let title = row.title();
            let small = format!("{} · Ends at {}", agent_name(row.agent), row.deadline(now));
            let selector = format!("waiting-{index}");
            let label = if current { "Needs you" } else { "Last known" };
            let name = format!("{title}, {small}, {label}");
            let line = style
                .row(
                    index,
                    SharedString::from(format!("{selector}-{}", self.waiting.source)),
                    icons::AGENT,
                    title.into(),
                    small.into(),
                    None,
                    window,
                    cx,
                )
                .debug_selector(move || selector)
                .aria_label(name);
            if !current {
                return line
                    .role(Role::Group)
                    .child(StateLabel::new(Meaning::Stale, label));
            }
            let ask = tone(cx);
            let tag = div()
                .flex()
                .items_center()
                .gap_1()
                .px(px(8.))
                .py(px(4.))
                .rounded(px(10.))
                .flex_shrink_0()
                .text_size(px(theme::SMALL))
                .text_color(rgb(ask.text))
                .bg(rgb(ask.fill))
                .child(Icon::new(icons::ASK).size(px(13.)))
                .child(label);
            line.child(tag)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.review_press(&target, window, cx);
                    cx.notify();
                }))
        });
        let name = if current {
            "In progress"
        } else {
            "In progress, last known"
        };
        Some(list(
            "in-progress",
            name.into(),
            palette(cx),
            div().flex().flex_col().children(rows),
        ))
    }
}

// The same ask and ask-tint colors as the request card.
pub(crate) fn tone(cx: &App) -> theme::Pair {
    if Theme::global(cx).mode.is_dark() {
        theme::Pair {
            text: 0xe0a8f7,
            fill: 0x3a1d4b,
        }
    } else {
        theme::Pair {
            text: 0x8a2fb0,
            fill: 0xf8eafd,
        }
    }
}

#[cfg(test)]
#[path = "waiting_tests.rs"]
mod tests;
