//! A notice has no preview. A press only tells the caller which ID to review.
use super::*;
use gpui_kit::component::Theme;
use std::{collections::HashSet, time::SystemTime};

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

    fn deadline(&self) -> String {
        jiff::Timestamp::try_from(self.ends).map_or_else(
            |_| "an unknown time".into(),
            |at| {
                at.to_zoned_datetime(TimeZone::system())
                    .strftime("%H:%M")
                    .to_string()
            },
        )
    }

    fn sentence(&self) -> String {
        let wants = match &self.asking {
            Asking::OpenProject => "to open a project".into(),
            Asking::JoinProject(name) => format!("to join the {} project", visible(name)),
            Asking::Container(name) => format!("a container in the {} project", visible(name)),
        };
        format!("It wants {wants}. The request ends at {}.", self.deadline())
    }
}

type Review = Rc<dyn Fn(&str, &mut Window, &mut App)>;

#[derive(Default)]
pub(super) struct Waiting {
    pub(super) rows: Vec<WaitingRequest>,
    pub(super) at: usize,
    review: Option<Review>,
    // IDs never reach the live region. Keep a batch until Now draws it.
    arrivals: Vec<String>,
    spoken: HashSet<String>,
    said: String,
}

impl Waiting {
    pub(super) fn silence(&mut self) {
        self.arrivals.clear();
        self.spoken.clear();
        self.said.clear();
    }
}

impl Workspace {
    /// Replace the list for this installation. An empty list removes it.
    /// A last known list has no actions. Only a fresh list enables them again.
    pub fn show_waiting(
        &mut self,
        rows: Vec<WaitingRequest>,
        current: bool,
        review: impl Fn(&str, &mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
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
            .update(cx, |now, cx| now.set_waiting(rows, review, cx));
        cx.notify();
    }
}

impl Now {
    pub(crate) fn forget_requests(&mut self) {
        self.waiting = Waiting::default();
    }

    pub(crate) fn requests_last_known(&mut self) {
        self.waiting.review = None;
        self.waiting.silence();
    }

    fn set_waiting(
        &mut self,
        mut rows: Vec<WaitingRequest>,
        review: Option<Review>,
        cx: &mut Context<Self>,
    ) {
        let waiting = &mut self.waiting;
        rows.sort_by(|a, b| a.ends.cmp(&b.ends).then_with(|| a.id.cmp(&b.id)));
        let mut ids = HashSet::new();
        rows.retain(|row| !row.id.is_empty() && ids.insert(row.id.clone()));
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
        if waiting.rows.first().map(|row| &row.id) != rows.first().map(|row| &row.id) {
            self.review = cx.focus_handle().tab_stop(true);
        }
        if review.is_some() {
            let known: HashSet<_> = waiting.rows.iter().map(|row| &row.id).collect();
            waiting.arrivals.retain(|id| ids.contains(id));
            if !waiting.spoken.is_subset(&ids) && rows.iter().all(|row| known.contains(&row.id)) {
                // Do not keep announcing an ended request on a page change.
                waiting.spoken.clear();
                waiting.said.clear();
            }
            waiting.arrivals.extend(
                rows.iter()
                    .filter(|row| !known.contains(&row.id))
                    .map(|row| row.id.clone()),
            );
        } else {
            waiting.silence();
        }
        waiting.at = at.unwrap_or(0);
        waiting.rows = rows;
        waiting.review = review;
    }

    pub(super) fn can_review(&self) -> bool {
        self.facts.is_ready() && self.waiting.review.is_some()
    }

    pub(super) fn saying(&self, p: Palette) -> Saying {
        let mut saying = Saying::new(&self.facts, p);
        if self.can_review()
            && saying.access.is_none()
            && saying.stale.is_none()
            && let Some(first) = self.waiting.rows.first()
        {
            saying.heading = first.heading();
            saying.sentence = first.sentence();
            saying.main = Some(Main::Review);
        }
        saying
    }

    // A single region serves the whole window. Give each new ID one line,
    // including when a batch arrives at once or two deadlines are identical.
    pub(super) fn announcement(&mut self, saying: &Saying, notices: Vec<String>) -> String {
        if self.waiting.rows.is_empty() {
            return saying.said(notices);
        }
        if !self.can_review() {
            return format!("{} Last known requests.", saying.said(notices));
        }
        let waiting = &mut self.waiting;
        if !waiting.arrivals.is_empty() {
            let fresh: HashSet<_> = waiting.arrivals.drain(..).collect();
            let mut words = Vec::new();
            for row in &waiting.rows {
                if fresh.contains(&row.id) {
                    words.push(format!("{}. {}", row.heading(), row.sentence()));
                }
            }
            let mut words = words.join(" ");
            if words == waiting.said {
                words = format!("Another request. {words}");
            }
            waiting.spoken = fresh;
            waiting.said = words;
        }
        let mut news = notices;
        if saying.main != Some(Main::Review) {
            news = vec![saying.said(news)];
        }
        if !waiting.said.is_empty() {
            news.push(waiting.said.clone());
        }
        news.join(" ")
    }

    pub(super) fn review_press(&self, id: &str, window: &mut Window, cx: &mut App) {
        if let Some(review) = &self.waiting.review
            && self.can_review()
            && self.waiting.rows.iter().any(|row| row.id == id)
        {
            review(id, window, cx);
        }
    }

    pub(super) fn request_list(
        &self,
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
            let id = row.id.clone();
            let title = row.title();
            let small = format!("{} · Ends at {}", agent_name(row.agent), row.deadline());
            let selector = format!("waiting-{index}");
            let label = if current { "Needs you" } else { "Last known" };
            let name = format!("{title}, {small}, {label}");
            let line = style
                .row(
                    index,
                    SharedString::from(selector.clone()),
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
                    if let Some(at) = this.waiting.rows.iter().position(|row| row.id == id) {
                        this.waiting.at = at;
                        this.review_press(&id, window, cx);
                        cx.notify();
                    }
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
pub(super) fn tone(cx: &App) -> theme::Pair {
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
