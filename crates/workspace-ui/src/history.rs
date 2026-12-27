use super::*;
use gpui_kit::Focusable;
use gpui_kit::{
    SharedString, Subscription,
    component::{
        FocusableExt, Icon, IconName,
        empty::Empty,
        input::{Input, InputEvent, InputState},
        kbd::Kbd,
        table::{Column, DataTable, TableDelegate, TableEvent, TableState},
    },
};
use observation::{Access, AccessSource, RequestFields, Requests};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

struct Results {
    rows: Requests,
    #[cfg(test)]
    rendered: usize,
}

// The gateway writes UTC with milliseconds, such as 2026-11-23T10:15:02.412Z:
// 24 record characters, about 187 px. The Time column holds the loss marker,
// its gap, that time and the cell padding. Only the column reserves the
// marker's space, so times without a marker keep their left edge.
const MARKER: f32 = 14.;
const MARKER_GAP: f32 = 4.;
const LOSS_LABEL: &str = "Records lost before this request";

const COLUMNS: [(&str, f32); 8] = [
    ("Time", 224.),
    ("Protocol", 96.),
    ("Method", 88.),
    ("Path", 258.),
    ("Status", 76.),
    ("Outcome", 122.),
    ("Admitted as", 156.),
    // Dropped records and a sequence gap together, with single-digit counts,
    // need 266 px and the cell padding.
    ("Loss", 284.),
];

fn cell(row: &RequestFields, column: usize) -> String {
    let field = match column {
        0 => &row.time,
        1 => &row.protocol,
        2 => &row.method,
        3 => &row.path,
        4 => return row.status.map_or_else(|| "—".into(), |s| s.to_string()),
        5 => &row.outcome,
        6 => &row.admitted_as,
        _ => {
            return match (row.dropped_before, row.sequence_gap) {
                (Some(d), Some(g)) => format!("{d} dropped before · Sequence gap: {g}"),
                (Some(d), None) => format!("{d} dropped before"),
                (None, Some(g)) => format!("Sequence gap: {g}"),
                _ => String::new(),
            };
        }
    };
    field.as_deref().unwrap_or("—").to_owned()
}

impl TableDelegate for Results {
    fn columns_count(&self, _: &App) -> usize {
        COLUMNS.len()
    }
    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }
    fn column(&self, i: usize, _: &App) -> Column {
        let (name, width) = COLUMNS[i];
        Column::new(name, name).width(px(width))
    }
    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        Some(cell(self.rows.get(row)?.fields(), col).into())
    }
    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        #[cfg(test)]
        {
            self.rendered += 1;
        }
        let r = self.rows[row].fields();
        let record = div()
            // The bundled record font, whatever the platform's monospace
            // default, so the Time column fits the same text everywhere.
            .font_family(crate::fonts::RECORDS)
            // Show record values and paths as written, without ligatures.
            .font_features(gpui_kit::FontFeatures::disable_ligatures())
            .text_size(px(theme::RECORD));
        if col != 0 {
            return record
                .debug_selector(|| format!("history-cell-{row}-{col}"))
                .truncate()
                .child(cell(r, col));
        }
        let loss = r.dropped_before.is_some() || r.sequence_gap.is_some();
        // The marker and the time share one line. A value longer than the
        // gateway writes ends in an ellipsis; the cell label keeps it whole.
        record
            .debug_selector(|| format!("history-time-{row}"))
            .flex()
            .items_center()
            .gap(px(MARKER_GAP))
            .when(loss, |d| {
                d.child(
                    div()
                        .id(("history-loss", row))
                        .debug_selector(|| format!("history-loss-{row}"))
                        .role(Role::Image)
                        .aria_label(LOSS_LABEL)
                        .flex_shrink_0()
                        .child(
                            // The palette's warn colour, as for stale status.
                            Icon::new(IconName::TriangleAlert)
                                .size(px(MARKER))
                                .text_color(rgb(palette(cx).stale.text)),
                        ),
                )
            })
            .child(
                div()
                    .debug_selector(|| format!("history-time-text-{row}"))
                    .min_w_0()
                    .truncate()
                    .child(cell(r, col)),
            )
    }
}

struct Controls {
    input: Entity<InputState>,
    table: Entity<TableState<Results>>,
    _changes: Subscription,
    _selection: Subscription,
}

impl Controls {
    fn new(rows: Requests, focus: bool, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("Filter requests")
                .validate(|s, _| s.len() <= 256)
        });
        let table = cx.new(|cx| {
            TableState::new(
                Results {
                    rows,
                    #[cfg(test)]
                    rendered: 0,
                },
                w,
                cx,
            )
            .loop_selection(false)
            .col_selectable(false)
        });
        let changes = cx.subscribe(&input, |view, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && view
                    .history
                    .controls
                    .as_ref()
                    .is_some_and(|c| c.input == input)
            {
                view.history.filter_changed(cx);
            }
        });
        let selection = cx.subscribe(&table, |_, _, event: &TableEvent, cx| {
            if matches!(event, TableEvent::SelectRow(_) | TableEvent::ClearSelection) {
                cx.notify();
            }
        });
        if focus {
            w.focus(&input.focus_handle(cx), cx);
        }
        Self {
            input,
            table,
            _changes: changes,
            _selection: selection,
        }
    }
    fn publish(&self, rows: Requests, cx: &mut Context<Workspace>) {
        self.table.update(cx, |state, cx| {
            // Kit selects by index. Reconcile against the selection at publication
            // time, since the user can navigate while filtering.
            let old = state.selected_row();
            let next = old.and_then(|i| {
                let request = state.delegate().rows.get(i)?.fields();
                if rows.get(i).is_some_and(|r| r.fields().id == request.id) {
                    Some(i)
                } else {
                    rows.iter().position(|r| r.fields().id == request.id)
                }
            });
            state.delegate_mut().rows = rows;
            if next != old {
                if let Some(i) = next {
                    state.set_selected_row(i, cx);
                } else {
                    state.clear_selection(cx);
                }
            }
            cx.notify();
        });
    }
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

#[derive(Default)]
pub(super) struct History {
    feedback: Feedback,
    filter_timer: Option<gpui_kit::Task<()>>,
    data: Access,
    controls: Option<Controls>,
    pending: Option<Arc<AtomicBool>>,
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

/// Kit's key label at the smallest text size allowed. Its own is smaller.
fn key(name: &'static str) -> impl IntoElement {
    div()
        .debug_selector(|| format!("key-{name}"))
        .child(Kbd::label(name).text_size(px(theme::SMALL)))
}

impl History {
    pub(super) fn blocked(&self) -> bool {
        !matches!(
            self.data.source,
            AccessSource::Saved | AccessSource::CatchingUp | AccessSource::Live
        )
    }

    /// Whether the filter and table exist.
    pub(super) fn shown(&self) -> bool {
        self.controls.is_some()
    }

    /// The filter, the table and, while it has focus, a menu of the filter.
    pub(super) fn focus_handles(&self, w: &Window, cx: &App) -> Vec<FocusHandle> {
        let Some(c) = &self.controls else {
            return Vec::new();
        };
        let mut handles = vec![c.input.focus_handle(cx), c.table.focus_handle(cx)];
        if c.input.read(cx).has_selection_focus(w, cx) {
            handles.extend(w.focused(cx));
        }
        handles
    }

    fn cancel(&mut self) {
        if let Some(ticket) = self.pending.take() {
            ticket.store(true, Ordering::Relaxed);
        }
    }

    pub(super) fn update(&mut self, data: Option<Access>, cx: &mut Context<Workspace>) {
        let data = data.unwrap_or_default();
        let changed = !Arc::ptr_eq(&self.data.rows, &data.rows);
        if !self.data.context.same_reader(&data.context) {
            *self = Self::default();
        }
        let source_changed = self.data.source != data.source;
        self.data = data;
        if self.blocked() {
            self.filter_timer = None;
            self.feedback = Feedback::Silent;
            self.cancel();
            self.data.rows = Arc::default();
            self.controls = None;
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

    fn filter_changed(&mut self, cx: &mut Context<Workspace>) {
        self.feedback = Feedback::Silent;
        self.schedule_filter_feedback(cx);
        self.search(cx);
    }

    // Orca coalesces rapid announcements. Delay only the spoken count.
    fn schedule_filter_feedback(&mut self, cx: &mut Context<Workspace>) {
        let delay = cx
            .background_executor()
            .timer(std::time::Duration::from_millis(250));
        self.filter_timer = Some(cx.spawn(async move |view, cx| {
            delay.await;
            let _ = view.update(cx, |view, cx| {
                view.history.filter_timer = None;
                view.history.feedback = Feedback::Filter;
                cx.notify();
            });
        }));
    }

    fn search(&mut self, cx: &mut Context<Workspace>) {
        self.cancel();
        let Some(controls) = &self.controls else {
            return;
        };
        let query = controls.input.read(cx).value();
        let rows = self.data.rows.clone();
        cx.notify();
        if query.is_empty() {
            controls.publish(rows, cx);
            return;
        }
        let ticket = Arc::new(AtomicBool::new(false));
        self.pending = Some(ticket.clone());
        let cancel = ticket.clone();
        let job = cx.background_spawn(async move { filter(&rows, &query, &cancel) });
        cx.spawn(async move |view, cx| {
            if let Some(rows) = job.await {
                let _ = view.update(cx, |view, cx| view.history.finish(&ticket, rows, cx));
            }
        })
        .detach();
    }

    fn finish(&mut self, ticket: &Arc<AtomicBool>, rows: Requests, cx: &mut Context<Workspace>) {
        if self
            .pending
            .as_ref()
            .is_some_and(|t| Arc::ptr_eq(t, ticket))
        {
            self.pending = None;
            if let Some(controls) = &self.controls {
                controls.publish(rows, cx);
                cx.notify();
            }
        }
    }

    pub(super) fn clear_filter(&mut self, w: &mut Window, cx: &mut Context<Workspace>) -> bool {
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

    pub(super) fn arrow(&mut self, key: &str, w: &mut Window, cx: &mut Context<Workspace>) -> bool {
        let Some(c) = &self.controls else {
            return false;
        };
        if !c.input.focus_handle(cx).is_focused(w) {
            return false;
        }
        c.table.update(cx, |state, cx| {
            let n = state.delegate().rows.len();
            if n == 0 {
                return;
            }
            self.filter_timer = None;
            self.feedback = Feedback::Selection;
            let index = match state.selected_row() {
                None => 0,
                Some(i) if key == "up" => i.saturating_sub(1),
                Some(i) => (i + 1).min(n - 1),
            };
            state.set_selected_row(index, cx);
            state.scroll_to_row(index, cx);
        });
        true
    }

    /// What the workspace's live region says on this page. Without access it
    /// is also the page's only text.
    pub(super) fn announcement(&self, w: &Window, cx: &App) -> String {
        let source = label(self.data.source).to_owned();
        let Some(controls) = &self.controls else {
            return source;
        };
        match self.feedback {
            Feedback::Source => source,
            Feedback::Filter if self.pending.is_none() => self.results(controls, cx),
            Feedback::Selection if controls.input.focus_handle(cx).is_focused(w) => {
                let table = controls.table.read(cx);
                table.selected_row().map_or_else(String::new, |i| {
                    let count = table.delegate().rows.len();
                    format!("Selected request {} of {count}", i + 1)
                })
            }
            _ => String::new(),
        }
    }

    fn results(&self, controls: &Controls, cx: &App) -> String {
        let count = controls.table.read(cx).delegate().rows.len();
        if self.pending.is_some() {
            "Filtering…".into()
        } else if count == 0 && controls.input.read(cx).value().is_empty() {
            "0 requests · No requests recorded".into()
        } else if count == 0 {
            "0 requests · No matching requests".into()
        } else if count == 1 {
            "1 request".into()
        } else {
            format!("{count} requests")
        }
    }

    /// None without access.
    pub(super) fn panel(
        &mut self,
        focus_filter: bool,
        macus: bool,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Option<gpui_kit::Div> {
        if self.blocked() {
            return None;
        }
        let p = palette(cx);
        let mut panel = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .map(|s| match macus {
                true => s.px(px(theme::PAGE)).pb(px(theme::PAGE)),
                false => s.p(px(theme::GUTTER)),
            })
            .gap(px(theme::GAP));
        if self.controls.is_none() {
            self.controls = Some(Controls::new(self.data.rows.clone(), focus_filter, w, cx));
        }
        let controls = self.controls.as_ref()?;
        let table = controls.table.read(cx);
        let count = table.delegate().rows.len();
        let ring = theme::focus_ring(&controls.table.focus_handle(cx), w, cx);
        let status = self.results(controls, cx);
        let summary = format!("{} · {status}", label(self.data.source));
        panel = panel
            .child(
                div()
                    .id("history-status")
                    .role(Role::Label)
                    .aria_label(summary.clone())
                    .child(summary),
            )
            .child(
                Input::new(&controls.input)
                    .aria_label("Filter requests")
                    .cleanable(true),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(theme::SMALL))
                    .text_color(rgb(p.secondary))
                    .child(key("↑ ↓"))
                    .child("Select request")
                    .child(key("Esc"))
                    .child("Clear filter, then return to Now"),
            );
        Some(if count == 0 {
            panel.child(Empty::new().child(status))
        } else {
            panel
                .when_some(table.selected_row(), |panel, i| {
                    let row = &table.delegate().rows[i];
                    let detail = format!("Selected {} · {}", i + 1, row.fields().search_text());
                    panel.child(
                        div()
                            .id("selected-request")
                            .role(Role::Group)
                            .aria_label(detail.clone())
                            .text_size(px(theme::RECORD))
                            .truncate()
                            .child(detail),
                    )
                })
                .child(
                    div()
                        .debug_selector(|| "requests".into())
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .overflow_hidden()
                        .child(
                            DataTable::new(&controls.table)
                                .accessibility_label("Requests")
                                // This container would clip Kit's ring.
                                .focus_ring(false)
                                .stripe(true),
                        )
                        .children(ring),
                )
        })
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
