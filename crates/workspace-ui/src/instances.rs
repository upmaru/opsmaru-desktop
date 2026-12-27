//! The Instances page. The product supplies the list, the connect request and
//! the reading of an open instance. Only `actions` can change an instance.
use super::*;
use access::{UNDO, describe, known};
use gpui_kit::{
    Focusable, SharedString, Subscription,
    component::{
        Disableable, FocusableExt, Sizable,
        button::{Button, ButtonVariants},
        table::{Column, DataTable, TableDelegate, TableEvent, TableState},
    },
};
use observation::{
    INSTANCE_LIMIT, Instance, InstanceKey, InstanceRows, InstanceState, Instances, visible,
};
use parts::{Notice, heading, notice, text};
use project::Projects;
use std::{rc::Rc, sync::Arc};

const COLUMNS: [(&str, f32); 5] = [
    ("Name", 148.),
    ("Project", 144.),
    ("Type", 136.),
    ("Status", 88.),
    ("Image", 186.),
];
/// Room between the connect button and the outside of its focus ring.
const RING_GAP: f32 = 4.;
const CHANGES: &str =
    "Open an instance to start, stop or restart it. Use the incus command for other changes.";

pub(super) fn cell(instance: &Instance, column: usize) -> String {
    let text = match column {
        0 => &instance.name,
        1 => &instance.project,
        2 => match instance.kind.as_str() {
            "container" => return "Container".into(),
            "virtual-machine" => return "Virtual machine".into(),
            _ => &instance.kind,
        },
        3 => &instance.status,
        _ => instance.image.as_deref().unwrap_or_default(),
    };
    match visible(text) {
        text if text.trim().is_empty() => "—".into(),
        text => text,
    }
}

pub(super) struct Rows(InstanceRows);

impl TableDelegate for Rows {
    fn columns_count(&self, _: &App) -> usize {
        COLUMNS.len()
    }
    fn rows_count(&self, _: &App) -> usize {
        self.0.len()
    }
    fn column(&self, i: usize, _: &App) -> Column {
        let (name, width) = COLUMNS[i];
        Column::new(name, name).width(px(width))
    }
    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        Some(cell(self.0.get(row)?, col).into())
    }
    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div()
            .font_family(crate::fonts::RECORDS)
            .font_features(gpui_kit::FontFeatures::disable_ligatures())
            .text_size(px(theme::RECORD))
            .debug_selector(|| format!("instance-cell-{row}-{col}"))
            .truncate()
            .child(cell(&self.0[row], col))
    }
}

/// What the product does when the owner asks.
#[derive(Clone)]
pub(super) struct Actions {
    pub(super) connect: Rc<dyn Fn()>,
    pub(super) open: Rc<dyn Fn(Option<InstanceKey>)>,
}

/// The list, and the controls of its page. The controls go when the owner
/// leaves the page. The list goes when nobody sees the window.
pub(super) struct List {
    /// Present once the product offers the page.
    pub(super) actions: Option<Actions>,
    pub(super) data: Option<Instances>,
    /// The instance shown instead of the list.
    pub(super) opened: Option<instance::Open>,
    table: Option<(Entity<TableState<Rows>>, Subscription)>,
    connect_focus: FocusHandle,
    open_focus: FocusHandle,
    /// The owner has come back from an instance. Once there are rows, the
    /// table selects that instance if it still exists, and takes focus.
    returning: Option<Option<InstanceKey>>,
}

impl List {
    pub(super) fn new(cx: &mut Context<Projects>) -> Self {
        Self {
            actions: None,
            data: None,
            opened: None,
            table: None,
            connect_focus: cx.focus_handle().tab_stop(true),
            open_focus: cx.focus_handle().tab_stop(true),
            returning: None,
        }
    }

    /// The owner is on another page. An open instance closes.
    pub(super) fn leave(&mut self) {
        self.close();
        self.table = None;
        self.returning = None;
    }

    /// The owner may no longer see any of it.
    pub(super) fn clear(&mut self) {
        self.close();
        self.hide();
    }

    /// Nobody sees the window. An open instance stays open without its data.
    pub(super) fn hide(&mut self) {
        self.data = None;
        self.table = None;
        self.returning = None;
        if let Some(opened) = &mut self.opened {
            opened.hide();
        }
    }

    pub(super) fn open(&self) -> Option<Rc<dyn Fn(Option<InstanceKey>)>> {
        self.actions.as_ref().map(|actions| actions.open.clone())
    }

    /// Stop reading the open instance and show the list.
    pub(super) fn close(&mut self) -> Option<instance::Open> {
        let opened = self.opened.take()?;
        if let Some(open) = self.open() {
            open(None);
        }
        Some(opened)
    }

    pub(super) fn come_back(&mut self, from: &instance::Open, cx: &mut Context<Projects>) {
        // A new instance can have the name of one that is gone.
        let same = (!from.is_gone()).then(|| from.key().clone());
        if same.is_none()
            && let Some((table, _)) = &self.table
        {
            table.update(cx, |state, cx| state.clear_selection(cx));
        }
        self.returning = Some(same);
    }

    pub(super) fn row(&self, row: usize, cx: &App) -> Option<Arc<Instance>> {
        let (table, _) = self.table.as_ref()?;
        table.read(cx).delegate().0.get(row).cloned()
    }

    /// The selected row, if the table has focus.
    pub(super) fn focused_row(&self, window: &Window, cx: &App) -> Option<usize> {
        let (table, _) = self.table.as_ref()?;
        let focused = table.focus_handle(cx).is_focused(window);
        table.read(cx).selected_row().filter(|_| focused)
    }

    /// Pass on what the product says about the open instance.
    pub(super) fn follow(
        &mut self,
        list: Option<InstanceState>,
        opened: Option<observation::Opened>,
        cx: &mut Context<Projects>,
    ) {
        if let Some(open) = &mut self.opened
            && !open.follow(list, opened, cx)
        {
            self.close();
        }
    }

    pub(super) fn update(&mut self, data: Option<Instances>, cx: &mut Context<Projects>) {
        self.data = data;
        let rows = match &self.data {
            Some(data)
                if matches!(
                    data.state,
                    InstanceState::Current | InstanceState::NotCurrent(_)
                ) && !data.rows.is_empty() =>
            {
                data.rows.clone()
            }
            _ => {
                self.table = None;
                return;
            }
        };
        if let Some((table, _)) = &self.table
            && !Arc::ptr_eq(&table.read(cx).delegate().0, &rows)
        {
            table.update(cx, |state, cx| publish(state, rows, cx));
        }
    }

    pub(super) fn shows_rows(&self) -> bool {
        self.table.is_some() && self.opened.is_none()
    }

    /// Where focus goes when a control that had it is gone, if not to the
    /// page's own entry in the sidebar.
    pub(super) fn fallback(&self, cx: &App) -> Option<FocusHandle> {
        match (&self.opened, &self.table) {
            (Some(opened), _) => Some(opened.fallback(cx)),
            (None, Some((table, _))) => Some(table.focus_handle(cx)),
            _ => None,
        }
    }

    pub(super) fn focus_handles(&self, cx: &App) -> Vec<FocusHandle> {
        if let Some(opened) = &self.opened {
            return opened.focus_handles(cx);
        }
        let mut handles = Vec::new();
        if let Some((table, _)) = &self.table {
            handles.push(table.focus_handle(cx));
            if table.read(cx).selected_row().is_some() {
                handles.push(self.open_focus.clone());
            }
        }
        if self.can_connect() {
            handles.push(self.connect_focus.clone());
        }
        handles
    }

    pub(super) fn can_connect(&self) -> bool {
        self.data.as_ref().is_some_and(|data| {
            matches!(
                data.state,
                InstanceState::NotConnected | InstanceState::Failed(_) | InstanceState::Removed
            )
        })
    }
}

/// Kit selects by position. Keep the selection on the same instance.
fn publish(state: &mut TableState<Rows>, rows: InstanceRows, cx: &mut Context<TableState<Rows>>) {
    let old = state.selected_row();
    let next = old.and_then(|i| {
        let instance = state.delegate().0.get(i)?.clone();
        rows.iter().position(|row| row.same(&instance))
    });
    state.delegate_mut().0 = rows;
    if next != old {
        match next {
            Some(i) => state.set_selected_row(i, cx),
            None => state.clear_selection(cx),
        }
    }
    cx.notify();
}

impl Projects {
    /// The page for the current state, and what the live region says. Rows
    /// that change are never announced.
    pub(super) fn instances_panel(
        &mut self,
        facts: project::Facts,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (gpui_kit::AnyElement, String) {
        let status = facts.status;
        if let Some(view) = self.instance_view(status, facts.clock, window, cx) {
            return view;
        }
        if let Some(view) = self.creation_view(window, cx) {
            return view;
        }
        let p = palette(cx);
        let connection = self.connection;
        let data = self.instances.data.clone();
        let data = data.and_then(|data| known(connection, data));
        let gone = data.is_none() && connection != Connection::Live;
        let notice = if gone {
            let body = format!("{} {}", status.message, facts.detail);
            notice(status.tone, status.icon, status.connection, body.trim())
        } else {
            let Some(data) = &data else {
                // The first update since the window shows is on its way.
                return (div().flex_1().into_any_element(), String::new());
            };
            describe(data, p)
        };
        let announcement = notice.words();
        let rows = data
            .filter(|data| !gone && !data.rows.is_empty())
            .filter(|data| {
                matches!(
                    data.state,
                    InstanceState::Current | InstanceState::NotCurrent(_)
                )
            });
        let page = match rows {
            Some(data) => self.instance_table(&notice, &data, window, cx),
            None => self.instance_notice(&notice, !gone, window, cx),
        };
        (page, announcement)
    }

    fn instance_notice(
        &mut self,
        notice: &Notice,
        reachable: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        // No rows are shown, so the table and its selection go.
        self.instances.table = None;
        let p = palette(cx);
        let state = self.instances.data.as_ref().map(|data| data.state);
        // After a hidden window the list can still be on its way.
        if !matches!(
            state,
            None | Some(InstanceState::Waiting | InstanceState::NotCurrent(_))
        ) {
            self.instances.returning = None;
        }
        let action = self.action_line(None, None, cx);
        let creation = self.creation_line(cx);
        // The main button of the empty page.
        let empty = reachable && state == Some(InstanceState::Current);
        let create = self.create_button(empty, window, cx);
        // Without rows, the page still says how to make changes.
        let unlisted = reachable
            && matches!(
                state,
                Some(InstanceState::Waiting | InstanceState::NotCurrent(_))
            );
        let connecting = reachable && state == Some(InstanceState::Connecting);
        let ring = theme::focus_ring(&self.instances.connect_focus, window, cx);
        let button = (reachable && (connecting || self.instances.can_connect())).then(|| {
            div()
                .debug_selector(|| "connect-workloads".into())
                .relative()
                // The ring goes around the fill, on the surface behind it.
                .m(px(-RING_GAP))
                .p(px(RING_GAP))
                .children(ring)
                .child(
                    Button::new("connect-workloads")
                        .label("Connect to workloads")
                        .small()
                        .primary()
                        .loading(connecting)
                        .disabled(connecting)
                        .track_focus(&self.instances.connect_focus)
                        // A filled button has no border for Kit's ring to color.
                        .focus_ring(false)
                        .on_click(cx.listener(|this, _, _, cx| this.connect(cx))),
                )
        });
        let undo = (reachable && state == Some(InstanceState::NotConnected)).then_some(UNDO);
        div()
            .id("workspace-panel")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .p(px(theme::GUTTER))
            .gap(px(theme::GAP))
            .children(creation)
            .children(action)
            .child(
                panel::group("instances-state", p).child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap_2()
                        .child(heading(notice))
                        .child(text("instances-reason", &notice.body, p))
                        .children(undo.map(|undo| text("instances-undo", undo, p)))
                        .when(unlisted, |s| s.child(text("instances-changes", CHANGES, p)))
                        .children(button)
                        .children(create),
                ),
            )
            .into_any_element()
    }

    fn instance_table(
        &mut self,
        notice: &Notice,
        data: &Instances,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let p = palette(cx);
        let current = data.state == InstanceState::Current;
        let action = self.action_line(None, current.then_some(&data.rows), cx);
        let creation = self.creation_line(cx);
        let create = self.create_button(false, window, cx);
        let returning = self.instances.returning.take();
        // Going back put focus there. The owner may have moved it since.
        let waited = self.entry.is_focused(window);
        let (table, _) = self.instances.table.get_or_insert_with(|| {
            let rows = data.rows.clone();
            let table = cx.new(|cx| {
                TableState::new(Rows(rows), window, cx)
                    .loop_selection(false)
                    .col_selectable(false)
            });
            let selection =
                cx.subscribe_in(&table, window, |this, _, event: &TableEvent, window, cx| {
                    match event {
                        TableEvent::SelectRow(_) | TableEvent::ClearSelection => cx.notify(),
                        TableEvent::DoubleClickedRow(row) => this.open_instance(*row, window, cx),
                        _ => {}
                    }
                });
            (table, selection)
        });
        if let Some(instance) = returning {
            if waited {
                window.focus(&table.focus_handle(cx), cx);
            }
            let same = |row: &Arc<Instance>| instance.as_ref() == Some(&row.key());
            let row = data.rows.iter().position(same);
            if let Some(row) = row.filter(|row| table.read(cx).selected_row() != Some(*row)) {
                table.update(cx, |state, cx| {
                    state.set_selected_row(row, cx);
                    state.scroll_to_row(row, cx);
                });
            }
        }
        let ring = theme::focus_ring(&table.focus_handle(cx), window, cx);
        let count = match data.rows.len() {
            1 => "1 instance".to_owned(),
            n => format!("{n} instances"),
        };
        let selected = table.read(cx).selected_row().and_then(|i| {
            let instance = data.rows.get(i)?;
            let fields: Vec<_> = (0..COLUMNS.len()).map(|c| cell(instance, c)).collect();
            let open = format!("Open {} in project {}", fields[0], fields[1]);
            Some((i, format!("Selected {}", fields.join(" · ")), open))
        });
        let more = data
            .more
            .then(|| format!("Showing the first {INSTANCE_LIMIT} instances. There are more."));
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .p(px(theme::GUTTER))
            .gap(px(theme::GAP))
            .children(creation)
            .children(action)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(heading(notice))
                    .child(text("instances-count", &count, p)),
            )
            .when(!notice.body.is_empty(), |s| {
                s.child(text("instances-reason", &notice.body, p))
            })
            .children(more.map(|more| text("instances-more", &more, p)))
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_2()
                    .child(text("instances-changes", CHANGES, p).flex_1())
                    .children(create),
            )
            .children(selected.map(|(row, selected, open)| {
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("selected-instance")
                            .role(Role::Group)
                            .aria_label(selected.clone())
                            .flex_1()
                            .text_size(px(theme::RECORD))
                            .truncate()
                            .child(selected),
                    )
                    .child(
                        div()
                            .debug_selector(|| "open-instance".into())
                            .flex_shrink_0()
                            .child(
                                Button::new("open-instance")
                                    .label("Open")
                                    // Rows are not buttons for assistive
                                    // technology, so this names the row.
                                    .accessibility_label(open)
                                    .small()
                                    .outline()
                                    .track_focus(&self.instances.open_focus)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_instance(row, window, cx)
                                    })),
                            ),
                    )
            }))
            .child(
                div()
                    .debug_selector(|| "instances".into())
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_hidden()
                    .child(
                        DataTable::new(table)
                            .accessibility_label("Instances")
                            // This container would clip Kit's ring.
                            .focus_ring(false)
                            .stripe(true),
                    )
                    .children(ring),
            )
            .into_any_element()
    }
}

#[cfg(test)]
#[path = "instances_tests.rs"]
mod tests;
