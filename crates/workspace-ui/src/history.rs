use super::*;
use gpui_kit::Focusable;
use gpui_kit::{
    SharedString, Subscription,
    component::{
        Theme,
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

const COLUMNS: [(&str, f32); 8] = [
    ("Time", 202.),
    ("Protocol", 96.),
    ("Method", 88.),
    ("Path", 258.),
    ("Status", 76.),
    ("Outcome", 122.),
    ("Admitted as", 156.),
    ("Loss", 264.),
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
        let loss = r.dropped_before.is_some() || r.sequence_gap.is_some();
        div()
            .truncate()
            .font_family(Theme::global(cx).mono_font_family.clone())
            .text_size(px(theme::RECORD))
            .when(row == 0 && col == 0, |d| {
                d.debug_selector(|| "history-first-cell".into())
            })
            .when(loss && col == 0, |d| d.child("⚠ "))
            .child(cell(r, col))
    }
}

struct Controls {
    input: Entity<InputState>,
    table: Entity<TableState<Results>>,
    _changes: Subscription,
    _selection: Subscription,
}

impl Controls {
    fn new(rows: Requests, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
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
                view.history.search(cx);
            }
        });
        let selection = cx.subscribe(&table, |_, _, event: &TableEvent, cx| {
            if matches!(event, TableEvent::SelectRow(_) | TableEvent::ClearSelection) {
                cx.notify();
            }
        });
        w.focus(&input.focus_handle(cx), cx);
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

#[derive(Default)]
pub(super) struct History {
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

impl History {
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

    pub(super) fn update(&mut self, data: Option<Access>, cx: &mut Context<Workspace>) {
        let data = data.unwrap_or_default();
        let changed = !Arc::ptr_eq(&self.data.rows, &data.rows);
        if !self.data.context.same_reader(&data.context) {
            *self = Self::default();
        }
        self.data = data;
        if self.blocked() {
            self.cancel();
            self.data.rows = Arc::default();
            self.controls = None;
            return;
        }
        if changed {
            self.search(cx);
        }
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
        self.search(cx);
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

    pub(super) fn panel(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> impl IntoElement + use<> {
        let p = palette(cx);
        let mut panel = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .p(px(theme::GUTTER))
            .gap(px(theme::GAP))
            .child(
                div()
                    .text_size(px(theme::TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Access history"),
            );
        if self.blocked() {
            let diagnostic = label(self.data.source);
            return panel.child(
                div()
                    .id("history-diagnostic")
                    .role(Role::Status)
                    .aria_label(diagnostic)
                    .child(diagnostic),
            );
        }
        let controls = self
            .controls
            .get_or_insert_with(|| Controls::new(self.data.rows.clone(), w, cx));
        let table = controls.table.read(cx);
        let count = table.delegate().rows.len();
        let status = if self.pending.is_some() {
            "Filtering…".into()
        } else if count == 0 && controls.input.read(cx).value().is_empty() {
            "0 requests · No requests recorded".into()
        } else if count == 0 {
            "0 requests · No matching requests".into()
        } else if count == 1 {
            "1 request".into()
        } else {
            format!("{count} requests")
        };
        let summary = format!("{} · {status}", label(self.data.source));
        panel = panel
            .child(
                div()
                    .id("history-status")
                    .role(Role::Status)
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
                    .text_sm()
                    .text_color(rgb(p.secondary))
                    .child(Kbd::label("↑ ↓"))
                    .child("Select request")
                    .child(Kbd::label("Esc"))
                    .child("Clear filter, then return to Overview"),
            );
        if count == 0 {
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
                    div().flex_1().min_h_0().min_w_0().overflow_hidden().child(
                        DataTable::new(&controls.table)
                            .accessibility_label("Requests")
                            .stripe(true),
                    ),
                )
        }
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
