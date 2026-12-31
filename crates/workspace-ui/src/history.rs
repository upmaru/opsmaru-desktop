//! The requests recorded on this Mac, by day, with the details of the selected
//! one beside them. Omacus has the same page, with the filter on it, because
//! it has no title bar.
use super::*;
use crate::{
    page::{Ask, Drawn, Facts, PageView},
    parts::{Action, DetailsPanel, Fact, FactList, StateLabel},
    scroll::bring_into_view,
    status::Meaning,
};
use days::Day;
use gpui_kit::{
    ClipboardItem, EventEmitter, Focusable, FontFeatures, Keystroke, ScrollHandle, SharedString,
    Subscription, Task,
    component::{
        Icon,
        empty::Empty,
        input::{InputEvent, InputState},
    },
    point,
};
use jiff::tz::TimeZone;
use lines::{Line, Lines, Places};
use observation::{Access, AccessSource, Request, RequestFields, Requests};
use place::Place;
use std::{
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use theme::Material;
use titlebar::{Field, TitleBar};

mod actions;
mod days;
mod lines;

const FILTER: &str = "Filter requests";
const FILTER_PAUSE: Duration = Duration::from_millis(250);
const LOSS_LABEL: &str = "Records lost before this was recorded";
/// How often the page looks for another day or time zone.
const MINUTE: Duration = Duration::from_secs(60);

fn value(field: &Option<String>) -> &str {
    field.as_deref().unwrap_or("—")
}

/// The method and the path.
fn title(row: &RequestFields) -> String {
    format!("{} {}", value(&row.method), value(&row.path))
}

/// What the gateway or the reader says is missing. That is older than this
/// request, so it belongs below it. The words name the time, not the place.
fn loss(row: &RequestFields) -> Option<String> {
    let gap = row.sequence_gap.map(|n| format!("Sequence gap: {n}"));
    match (row.dropped_before, gap) {
        (Some(n), gap) => {
            let dropped = format!("{n} dropped before this was recorded");
            Some(gap.map_or(dropped.clone(), |gap| format!("{dropped} · {gap}")))
        }
        (None, gap) => gap.map(|gap| format!("{gap} before this was recorded")),
    }
}

/// All of the record in one line, for assistive technology.
fn spoken(row: &RequestFields) -> String {
    let rest = RequestFields {
        dropped_before: None,
        sequence_gap: None,
        ..row.clone()
    };
    let parts = [Some(rest.search_text()), loss(row)];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// How the request was answered, by the class of its status.
fn answer(row: &RequestFields) -> StateLabel {
    let Some(status) = row.status else {
        return StateLabel::new(Meaning::Neutral, "No status");
    };
    let meaning = match status {
        400.. => Meaning::Failed,
        _ => Meaning::Healthy,
    };
    StateLabel::new(meaning, status.to_string())
}

/// The parts of the record, for the details and to copy.
fn facts(row: &RequestFields) -> Vec<(&'static str, String)> {
    let mut facts = vec![
        ("Recorded", value(&row.time).to_owned()),
        ("Method", value(&row.method).to_owned()),
        ("Path", value(&row.path).to_owned()),
        ("Status", row.status.map_or("—".into(), |s| s.to_string())),
        ("Outcome", value(&row.outcome).to_owned()),
        ("Protocol", value(&row.protocol).to_owned()),
        ("Admitted as", value(&row.admitted_as).to_owned()),
    ];
    facts.extend(loss(row).map(|loss| ("Lost", loss)));
    facts
}

/// Requests as the page shows them, the newest first. The record has them the
/// other way round, and every position on the page is one in here.
#[derive(Clone)]
struct Newest(Requests);

impl Newest {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn get(&self, position: usize) -> Option<&Arc<Request>> {
        self.0.iter().nth_back(position)
    }

    fn iter(&self) -> impl Iterator<Item = &Arc<Request>> {
        self.0.iter().rev()
    }

    fn position(&self, id: &str) -> Option<usize> {
        self.iter().position(|row| row.fields().id == id)
    }
}

/// The requests that fit the filter, with their days.
struct Found {
    rows: Newest,
    days: Vec<Day>,
    query: SharedString,
    zone: TimeZone,
}

impl Found {
    fn new(rows: Requests, query: SharedString, zone: TimeZone) -> Self {
        Self {
            days: days::days(rows.iter().rev(), &zone),
            rows: Newest(rows),
            query,
            zone,
        }
    }
}

struct Controls {
    input: Entity<InputState>,
    /// Of the list.
    list: FocusHandle,
    copy: FocusHandle,
    rows: Newest,
    places: Places,
    /// What `rows` and `places` are for.
    query: SharedString,
    zone: TimeZone,
    selected: Option<usize>,
    scroll: ScrollHandle,
    /// Of the details.
    beside: ScrollHandle,
    /// The button in the details had the focus when they were drawn.
    on_copy: bool,
    #[cfg(test)]
    drawn: Rc<std::cell::RefCell<Vec<usize>>>,
    _changes: Subscription,
    /// The day ends, or the owner travels.
    _clock: Task<()>,
}

impl Controls {
    fn new(
        found: Found,
        now: fn() -> std::time::SystemTime,
        focus: bool,
        w: &mut Window,
        cx: &mut Context<History>,
    ) -> Self {
        let input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder(FILTER)
                .validate(|s, _| s.len() <= 256)
        });
        let changes = cx.subscribe(&input, |view, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && view.controls.as_ref().is_some_and(|c| c.input == input)
            {
                view.filter_changed(cx);
            }
        });
        let clock = cx.spawn(async move |view, cx| {
            let mut seen = None;
            loop {
                let Ok(zone) = view.read_with(cx, |view: &History, _| (view.zone)()) else {
                    return;
                };
                let next = Some((today(now, &zone), zone));
                if seen.is_some() && seen != next && view.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
                seen = next;
                cx.background_executor().timer(MINUTE).await;
            }
        });
        if focus {
            w.focus(&input.focus_handle(cx), cx);
        }
        Self {
            input,
            list: cx.focus_handle().tab_stop(true),
            copy: cx.focus_handle().tab_stop(true),
            places: Places::new(found.days, found.rows.len()),
            rows: found.rows,
            query: found.query,
            zone: found.zone,
            selected: None,
            scroll: ScrollHandle::new(),
            beside: ScrollHandle::new(),
            on_copy: false,
            #[cfg(test)]
            drawn: Rc::default(),
            _changes: changes,
            _clock: clock,
        }
    }

    /// Show these. The selected request stays the same one, if it is there.
    fn publish(&mut self, found: Found) {
        let same_filter = self.query == found.query;
        let offset = -self.scroll.offset().y.as_f32();
        let first = self.places.at(offset);
        let within = offset - self.places.top(first);
        let again = |old: usize| {
            let id = &self.rows.get(old)?.fields().id;
            match found
                .rows
                .get(old)
                .is_some_and(|row| row.fields().id == *id)
            {
                true => Some(old),
                false => found.rows.position(id),
            }
        };
        let selected = self.selected.and_then(again);
        // At the top, new requests appear above the others. Further down, they
        // do not move what the owner reads.
        let top = (same_filter && offset > 0.).then(|| again(first)).flatten();
        self.places = Places::new(found.days, found.rows.len());
        self.rows = found.rows;
        self.query = found.query;
        self.zone = found.zone;
        self.selected = selected;
        if let Some(top) = top {
            let y = self.places.top(top) + within;
            self.scroll.set_offset(point(px(0.), px(-y)));
        } else if !same_filter {
            self.scroll.set_offset(point(px(0.), px(0.)));
            if let Some(row) = selected {
                self.places.reveal(row, &self.scroll);
            }
        }
    }

    fn select(&mut self, row: usize) {
        if self.selected != Some(row) {
            self.beside.set_offset(point(px(0.), px(0.)));
        }
        self.selected = Some(row);
        self.places.reveal(row, &self.scroll);
    }

    fn selected(&self) -> Option<&RequestFields> {
        Some(self.rows.get(self.selected?)?.fields())
    }
}

fn today(now: fn() -> std::time::SystemTime, zone: &TimeZone) -> Option<jiff::civil::Date> {
    let now = jiff::Timestamp::try_from(now()).ok()?;
    Some(zone.to_datetime(now).date())
}

// Only announce a result count or cursor position in response to the user.
// Passive log traffic must not speak every append or read request data aloud.
#[derive(Default)]
enum Feedback {
    #[default]
    Source,
    Filter,
    Selection,
    Silent,
}

pub(super) struct History {
    facts: Rc<Facts>,
    /// The page holds focus for a filter that is not there yet: the owner has
    /// just opened the page, or the previous filter or list had focus. Ends
    /// when focus moves elsewhere.
    awaiting: bool,
    feedback: Feedback,
    filter_timer: Option<gpui_kit::Task<()>>,
    data: Access,
    controls: Option<Controls>,
    actions: Option<actions::Actions>,
    pending: Option<Arc<AtomicBool>>,
    /// Of this computer.
    zone: fn() -> TimeZone,
}

fn filter(rows: &Requests, query: &str, cancelled: &AtomicBool) -> Option<Requests> {
    let needle = query.to_lowercase();
    let mut matches = Vec::new();
    for row in rows.iter() {
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        if row.normalized_search_text().contains(&needle) {
            matches.push(row.clone());
        }
    }
    Some(matches.into())
}

/// Keyboard movement is the same in both lists.
fn next_row(
    key: &str,
    scroll: &ScrollHandle,
    selected: Option<usize>,
    len: usize,
) -> Option<usize> {
    let page = (scroll.bounds().size.height.as_f32() / lines::ROW) as usize;
    let page = page.saturating_sub(1).max(1);
    let last = len.checked_sub(1)?;
    Some(match (key, selected) {
        ("home", _) => 0,
        ("end", _) => last,
        ("up" | "down" | "pageup" | "pagedown", None) => 0,
        ("up", Some(row)) => row.saturating_sub(1),
        ("down", Some(row)) => (row + 1).min(last),
        ("pageup", Some(row)) => row.saturating_sub(page),
        ("pagedown", Some(row)) => (row + page).min(last),
        _ => return None,
    })
}

impl EventEmitter<Ask> for History {}

impl Drop for History {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn label(source: AccessSource) -> &'static str {
    match source {
        AccessSource::Checking => "Checking access",
        AccessSource::Saved => "Saved history",
        AccessSource::CatchingUp => "Catching up with local history",
        AccessSource::Live => "Live history",
        AccessSource::Unsafe => "Cannot verify local history",
        AccessSource::Denied => "Access denied",
    }
}

impl History {
    pub(super) fn new(facts: Rc<Facts>) -> Self {
        Self {
            facts,
            awaiting: false,
            feedback: Feedback::default(),
            filter_timer: None,
            data: Access::default(),
            controls: None,
            actions: None,
            pending: None,
            zone: TimeZone::system,
        }
    }

    /// Forget every request, and the filter.
    pub(super) fn clear(&mut self) {
        self.cancel();
        self.feedback = Feedback::default();
        self.filter_timer = None;
        self.data = Access::default();
        self.controls = None;
        self.actions = None;
    }

    pub(super) fn blocked(&self) -> bool {
        !matches!(
            self.data.source,
            AccessSource::Saved | AccessSource::CatchingUp | AccessSource::Live
        )
    }

    fn cancel(&mut self) {
        if let Some(ticket) = self.pending.take() {
            ticket.store(true, Ordering::Relaxed);
        }
    }

    /// The requests that the product sent for this page, while it is open.
    pub(super) fn update(&mut self, data: Option<Access>, cx: &mut Context<Self>) {
        let data = data.unwrap_or_default();
        let changed = !Arc::ptr_eq(&self.data.rows, &data.rows);
        if !self.data.context.same_reader(&data.context) {
            self.clear();
        }
        let source_changed = self.data.source != data.source;
        self.data = data;
        if self.blocked() {
            self.filter_timer = None;
            self.feedback = Feedback::Silent;
            self.cancel();
            self.data.rows = Arc::default();
            self.controls = None;
            self.actions = None;
            return;
        }
        if source_changed {
            // Give the source announcement room before the requested count,
            // even if the typing pause ended while the search was running.
            if self.filter_timer.is_some()
                || (matches!(self.feedback, Feedback::Filter) && self.pending.is_some())
            {
                self.schedule_filter_feedback(cx);
            }
            self.feedback = Feedback::Source;
        } else if changed && self.pending.is_none() {
            self.feedback = Feedback::Silent;
        }
        if changed {
            self.search(cx);
        }
    }

    fn filter_changed(&mut self, cx: &mut Context<Self>) {
        self.feedback = Feedback::Silent;
        self.schedule_filter_feedback(cx);
        self.search(cx);
    }

    // Orca coalesces rapid announcements. Delay only the spoken count.
    fn schedule_filter_feedback(&mut self, cx: &mut Context<Self>) {
        let delay = cx.background_executor().timer(FILTER_PAUSE);
        self.filter_timer = Some(cx.spawn(async move |view, cx| {
            delay.await;
            let _ = view.update(cx, |view, cx| {
                view.filter_timer = None;
                view.feedback = Feedback::Filter;
                cx.notify();
            });
        }));
    }

    fn search(&mut self, cx: &mut Context<Self>) {
        self.cancel();
        let Some(controls) = &mut self.controls else {
            return;
        };
        let query = controls.input.read(cx).value();
        let rows = self.data.rows.clone();
        let zone = (self.zone)();
        cx.notify();
        if query.is_empty() {
            controls.publish(Found::new(rows, query, zone));
            return;
        }
        let ticket = Arc::new(AtomicBool::new(false));
        self.pending = Some(ticket.clone());
        let cancel = ticket.clone();
        let job = cx.background_spawn(async move {
            let rows = filter(&rows, &query, &cancel)?;
            Some(Found::new(rows, query, zone))
        });
        cx.spawn(async move |view, cx| {
            if let Some(found) = job.await {
                let _ = view.update(cx, |view, cx| view.finish(&ticket, found, cx));
            }
        })
        .detach();
    }

    fn finish(&mut self, ticket: &Arc<AtomicBool>, found: Found, cx: &mut Context<Self>) {
        if self
            .pending
            .as_ref()
            .is_some_and(|t| Arc::ptr_eq(t, ticket))
        {
            self.pending = None;
            if let Some(controls) = &mut self.controls {
                controls.publish(found);
                cx.notify();
            }
        }
    }

    /// Close the details.
    fn deselect(&mut self, cx: &mut Context<Self>) -> bool {
        let closed = self.controls.as_mut().and_then(|c| c.selected.take());
        if closed.is_some() {
            self.feedback = Feedback::Silent;
            cx.notify();
        }
        closed.is_some()
    }

    fn clear_filter(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(c) = &self.controls else {
            return false;
        };
        if c.input.read(cx).value().is_empty() {
            return false;
        }
        c.input.update(cx, |input, cx| input.set_value("", w, cx));
        w.focus(&c.input.focus_handle(cx), cx);
        self.filter_changed(cx);
        true
    }

    /// The keys that choose a request. In the filter only the arrows do, since
    /// the others move its cursor.
    fn choose(&mut self, key: &str, w: &Window, cx: &mut Context<Self>) -> bool {
        let Some(c) = &mut self.controls else {
            return false;
        };
        let in_list = c.list.is_focused(w);
        if !in_list && !(matches!(key, "up" | "down") && c.input.focus_handle(cx).is_focused(w)) {
            return false;
        }
        let Some(row) = next_row(key, &c.scroll, c.selected, c.rows.len()) else {
            return c.rows.is_empty() && matches!(key, "up" | "down");
        };
        c.select(row);
        self.filter_timer = None;
        self.feedback = Feedback::Selection;
        cx.notify();
        true
    }

    /// A press on a request. It is named by its identifier, because the list
    /// can move below the pointer.
    fn press(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        let Some(c) = &mut self.controls else {
            return;
        };
        w.focus(&c.list, cx);
        if let Some(row) = c.rows.position(id) {
            c.select(row);
            self.filter_timer = None;
            self.feedback = Feedback::Selection;
        }
        cx.notify();
    }

    fn copy(&self, cx: &mut Context<Self>) {
        let Some(row) = self.controls.as_ref().and_then(Controls::selected) else {
            return;
        };
        let lines = facts(row).into_iter();
        let lines: Vec<_> = lines
            .map(|(name, value)| format!("{name}: {value}"))
            .collect();
        cx.write_to_clipboard(ClipboardItem::new_string(lines.join("\n")));
    }

    /// What the live region says. Without access it is also the page's only
    /// text.
    fn announcement(&self, w: &Window, cx: &App) -> String {
        let source = label(self.data.source).to_owned();
        let Some(controls) = &self.controls else {
            return source;
        };
        match self.feedback {
            Feedback::Source => source,
            Feedback::Filter if self.pending.is_none() => self.results(controls, cx),
            Feedback::Selection
                if controls.input.focus_handle(cx).is_focused(w) || controls.list.is_focused(w) =>
            {
                let count = controls.rows.len();
                controls.selected.map_or_else(String::new, |row| {
                    format!("Selected request {} of {count}", row + 1)
                })
            }
            _ => String::new(),
        }
    }

    fn results(&self, controls: &Controls, cx: &App) -> String {
        if self.pending.is_some() {
            return "Filtering…".into();
        }
        let count = match controls.rows.len() {
            1 => "1 request".into(),
            count => format!("{count} requests"),
        };
        match self.nothing(controls, cx) {
            Some(why) => format!("{count} · {why}"),
            None => count,
        }
    }

    /// Why no request is there, once that is known.
    fn nothing(&self, controls: &Controls, cx: &App) -> Option<&'static str> {
        let settled = self.pending.is_none() && controls.rows.is_empty();
        settled.then(|| match controls.input.read(cx).value().is_empty() {
            true => "No requests recorded",
            false => "No matching requests",
        })
    }

    /// None without access.
    fn panel(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::Div> {
        if self.blocked() {
            return None;
        }
        let awaiting = std::mem::take(&mut self.awaiting);
        let zone = (self.zone)();
        if self.controls.is_none() {
            let found = Found::new(self.data.rows.clone(), SharedString::default(), zone);
            self.controls = Some(Controls::new(found, self.facts.clock, awaiting, w, cx));
        } else if let Some(c) = &mut self.controls
            && c.zone != zone
        {
            // The same requests, on the days of the new time zone.
            let (rows, query) = (c.rows.0.clone(), c.query.clone());
            c.publish(Found::new(rows, query, zone));
        }
        let controls = self.controls.as_ref()?;
        let p = palette(cx);
        let status = self.results(controls, cx);
        // Why there are none is in the middle of the page.
        let count = status.split(" · ").next().unwrap_or_default();
        let summary = format!("{} · {count}", label(self.data.source));
        let summary = div()
            .id("history-status")
            .debug_selector(|| "history-status".into())
            .role(Role::Label)
            .aria_label(summary.clone())
            .flex_shrink_0()
            .px(px(theme::PAGE))
            .pt(px(8.))
            .text_size(px(theme::RECORD))
            .line_height(px(18.))
            .text_color(rgb(p.secondary))
            .child(summary);
        let filter = (!self.facts.is_macus()).then(|| {
            div()
                .flex()
                .px(px(theme::GUTTER))
                .py(px(theme::GAP))
                .child(Field::new(&controls.input, FILTER))
        });
        let content = match controls.rows.is_empty() {
            true => {
                let why = self.nothing(controls, cx);
                let why = why.map(|why| {
                    let label = div().id("history-nothing").role(Role::Label);
                    label.aria_label(why).child(why)
                });
                Empty::new().children(why).into_any_element()
            }
            false => self.list(controls, w, cx).into_any_element(),
        };
        let details = controls
            .selected()
            .map(|row| self.details(controls, row, w, cx));
        let page = div().flex().flex_1().min_w_0().min_h_0().child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .children(filter)
                .child(summary)
                .child(content),
        );
        let page = page.children(details);
        let on_copy = controls.copy.is_focused(w);
        if let Some(controls) = &mut self.controls {
            controls.on_copy = on_copy;
        }
        Some(page)
    }

    fn list(
        &self,
        controls: &Controls,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (rows, places) = (controls.rows.clone(), controls.places.clone());
        let (zone, selected) = (controls.zone.clone(), controls.selected);
        let today = today(self.facts.clock, &zone);
        let view = cx.entity().downgrade();
        #[cfg(test)]
        let drawn = controls.drawn.clone();
        #[cfg(test)]
        drawn.borrow_mut().clear();
        let days = places.clone();
        let lines = Lines::new(places, selected, move |line, _, cx| match line {
            Line::Day(day) => {
                heading(day, days::name(days.days()[day].date, today), cx).into_any_element()
            }
            Line::Row(at) => {
                #[cfg(test)]
                drawn.borrow_mut().push(at);
                let Some(request) = rows.get(at).cloned() else {
                    return div().into_any_element();
                };
                let (view, on) = (view.clone(), selected == Some(at));
                row(at, rows.len(), on, request.fields(), &zone, cx)
                    .on_click(move |_, w, cx| {
                        let id = &request.fields().id;
                        let _ = view.update(cx, |view, cx| view.press(id, w, cx));
                    })
                    .into_any_element()
            }
        });
        let ring = theme::focus_ring(&controls.list, w, cx);
        div()
            .debug_selector(|| "requests".into())
            .relative()
            .flex_1()
            .min_h_0()
            .min_w_0()
            // The rows end at the focus ring, which stays clear of the edge of
            // the window, whose corner is round.
            .m(px(EDGE))
            .child(
                div()
                    .id("requests")
                    .role(Role::ListBox)
                    .aria_label("Requests")
                    .track_focus(&controls.list)
                    .size_full()
                    .px(px(LIST - EDGE))
                    .pb(px(theme::GUTTER))
                    .overflow_y_scroll()
                    .track_scroll(&controls.scroll)
                    .child(lines),
            )
            .children(ring)
    }

    /// The whole record of the selected request.
    fn details(
        &self,
        controls: &Controls,
        row: &RequestFields,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut shown = Vec::new();
        shown.extend(days::full(row, &controls.zone).map(|time| Fact::new("Time", time)));
        // The title and the state have the others.
        let rest = facts(row).into_iter();
        let rest = rest.filter(|(name, _)| !["Method", "Path", "Status"].contains(name));
        shown.extend(rest.map(|(name, value)| match name {
            "Recorded" => Fact::new(name, value).record(),
            _ => Fact::new(name, value),
        }));
        let place = controls.selected.map_or(0, |row| row + 1);
        let words = format!("Selected {place} of {}", controls.rows.len());
        let copy = Action::new("copy-record", "Copy record", &controls.copy)
            .icon(icons::COPY)
            .on_press(cx.listener(|this, _, _, cx| this.copy(cx)));
        let arrived = controls.copy.is_focused(w) && !controls.on_copy;
        DetailsPanel::new(title(row), &controls.beside)
            .state(answer(row))
            .child(
                div()
                    .id("selected-request")
                    .role(Role::Group)
                    .aria_label(words)
                    .flex_shrink_0()
                    .child(FactList::new(shown)),
            )
            .button(
                div()
                    .relative()
                    .child(copy)
                    .when(arrived, |s| s.child(bring_into_view(&controls.beside))),
            )
    }
}

/// At both sides of the list. With the padding of a row, its text starts below
/// the title of the page.
const LIST: f32 = 10.;
/// Around the list.
const EDGE: f32 = 4.;
/// Room for a time such as 20:08:08.
const TIME: f32 = 54.;

fn heading(at: usize, name: SharedString, cx: &App) -> impl IntoElement + use<> {
    div()
        .id(("history-day", at))
        .debug_selector(|| format!("history-day-{at}"))
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(name.clone())
        .size_full()
        .px(px(10.))
        .pt(px(10.))
        .text_size(px(theme::SMALL))
        .line_height(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette(cx).secondary))
        .child(name)
}

fn row(
    at: usize,
    count: usize,
    on: bool,
    request: &RequestFields,
    zone: &TimeZone,
    cx: &App,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let p = palette(cx);
    let quiet = if on { p.text } else { p.secondary };
    let edge = on && theme::material(cx) == Material::Contrast;
    let lost = loss(request);
    let known = [&request.protocol, &request.admitted_as, &request.outcome];
    let mut known: Vec<_> = known.into_iter().flatten().cloned().collect();
    // Docker is admitted as docker.
    known.dedup();
    let marker = lost.is_some().then(|| {
        div()
            .id("history-loss")
            .debug_selector(|| format!("history-loss-{at}"))
            .role(Role::Image)
            .aria_label(LOSS_LABEL)
            .flex_shrink_0()
            .child(
                // The palette's warn colour, as for stale status.
                Icon::new(icons::WARNING)
                    .size(px(14.))
                    .text_color(rgb(p.stale.text)),
            )
    });
    let line = lost.into_iter().chain(known).collect::<Vec<_>>();
    div()
        .id(SharedString::from(format!("request {}", request.id)))
        .debug_selector(|| format!("history-row-{at}"))
        .role(Role::ListBoxOption)
        .aria_label(spoken(request))
        .aria_selected(on)
        .aria_position_in_set(at + 1)
        .aria_size_of_set(count)
        .when(on, |s| s.aria_active_descendant())
        .flex()
        .items_center()
        .gap(px(12.))
        .size_full()
        .px(px(10.))
        .rounded(px(10.))
        .cursor_default()
        .map(|s| match on {
            true => s.bg(rgb(p.selection)),
            false => s.hover(|s| s.bg(rgb(p.hover))),
        })
        .when(edge, |s| s.border_1().border_color(rgb(p.text)))
        .child(
            div()
                .debug_selector(|| format!("history-time-{at}"))
                .flex_shrink_0()
                .w(px(TIME))
                // Each digit is as wide as the others.
                .font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
                .text_size(px(theme::SMALL))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(quiet))
                .child(days::clock(request, zone)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .debug_selector(|| format!("history-title-{at}"))
                        .truncate()
                        .text_size(px(theme::CONTROL))
                        .line_height(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title(request)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(px(theme::RECORD))
                        .line_height(px(18.))
                        .text_color(rgb(quiet))
                        .children(marker)
                        .child(div().min_w_0().truncate().child(line.join(" · "))),
                ),
        )
        .child(answer(request))
}

impl PageView for History {
    fn receive(&mut self, facts: Rc<Facts>) {
        self.facts = facts;
    }

    fn title_bar(&mut self, cx: &mut Context<Self>) -> TitleBar {
        if let Some(actions) = &self.actions {
            let subtitle = if actions.active {
                "Agent requests on this Mac"
            } else {
                "Requests recorded on this Mac"
            };
            let bar = TitleBar::new("History")
                .subtitle(subtitle)
                .child(actions.switch(cx));
            if actions.active {
                return bar.child(actions.field());
            }
            return bar.children(self.controls.as_ref().map(|c| Field::new(&c.input, FILTER)));
        }
        let bar = TitleBar::new("History").subtitle("Requests recorded on this Mac");
        let filter = self.controls.as_ref().map(|c| Field::new(&c.input, FILTER));
        bar.children(filter)
    }

    fn draw(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Drawn {
        self.awaiting &= self.facts.entry.is_focused(w);
        let connection = self.facts.observation.connection();
        // Without access, the words are all that the page shows.
        if matches!(connection, Connection::Denied | Connection::Incompatible) {
            return Drawn::only(match self.facts.detail.is_empty() {
                true => diagnostic(connection).0,
                false => &self.facts.detail,
            });
        }
        if let Some(actions) = &mut self.actions
            && actions.active
        {
            let zone = (self.zone)();
            if self.controls.is_none() {
                // The gateway list also owns the clock for the day headings.
                let found = Found::new(
                    self.data.rows.clone(),
                    SharedString::default(),
                    zone.clone(),
                );
                self.controls = Some(Controls::new(found, self.facts.clock, false, w, cx));
            }
            if std::mem::take(&mut self.awaiting) {
                w.focus(&actions.focus(cx), cx);
            }
            return actions.draw(self.facts.clock, zone, w, cx);
        }
        let panel = self.panel(w, cx);
        let said = self.announcement(w, cx);
        match panel {
            Some(panel) => Drawn::new(panel, said),
            None => Drawn::only(said),
        }
    }

    /// The filter, the list, the button in the details and, while it has focus,
    /// a menu of the filter.
    fn focus_handles(&self, w: &Window, cx: &App) -> Vec<FocusHandle> {
        let mut handles = Vec::new();
        if let Some(actions) = &self.actions {
            handles.extend(actions.switch.iter().cloned());
            if actions.active {
                handles.extend(actions.handles(w, cx));
                return handles;
            }
        }
        let Some(c) = &self.controls else {
            return handles;
        };
        handles.push(c.input.focus_handle(cx));
        if !c.rows.is_empty() {
            handles.push(c.list.clone());
        }
        if c.selected.is_some() {
            handles.push(c.copy.clone());
        }
        if c.input.read(cx).has_selection_focus(w, cx) {
            handles.extend(w.focused(cx));
        }
        handles
    }

    /// Not the entry in the sidebar while the filter or the list is there.
    fn fallback(&self, _: &Window, cx: &App) -> Option<FocusHandle> {
        if let Some(actions) = &self.actions
            && actions.active
        {
            return Some(actions.focus(cx));
        }
        let c = self.controls.as_ref()?;
        Some(match c.rows.is_empty() {
            true => c.input.focus_handle(cx),
            false => c.list.clone(),
        })
    }

    fn closed(&mut self, _: &mut Context<Self>) {
        self.clear();
        self.awaiting = false;
    }

    fn hidden(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.clear();
    }

    fn await_focus(&mut self) {
        self.awaiting = true;
    }

    fn stay_away(&mut self) {
        self.awaiting = false;
    }

    /// Wherever the focus is, Escape closes the details first, then clears the
    /// filter, and then goes to Now.
    fn key_first(&mut self, key: &Keystroke, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(actions) = &mut self.actions
            && actions.active
        {
            return actions.key(key, w, cx);
        }
        match key.key.as_str() {
            "escape" => {
                if !self.deselect(cx) && !self.clear_filter(w, cx) {
                    cx.emit(Ask::Go(Place::Now));
                }
                true
            }
            name if !key.modifiers.modified() && self.choose(name, w, cx) => {
                w.prevent_default();
                true
            }
            _ => false,
        }
    }

    /// The list does.
    fn scrolls_itself(&self, _: &App) -> bool {
        true
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
