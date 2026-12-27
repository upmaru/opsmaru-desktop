//! The list of instances, and the page of one project with its part of that
//! list. The product supplies the list, the connect request and the reading of
//! an open instance. Only `actions` can change an instance.
use super::*;
use access::describe;
use gpui_kit::{
    Focusable, SharedString, Subscription,
    component::{
        FocusableExt, Sizable,
        button::Button,
        table::{Column, DataTable, TableDelegate, TableEvent, TableState},
    },
};
use observation::{
    CREATION_PROJECT, INSTANCE_LIMIT, Instance, InstanceKey, InstanceRows, InstanceState,
    Instances, is_dockers, visible,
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
const CHANGES: &str =
    "Open an instance to start, stop or restart it. Use the incus command for other changes.";
const DOCKERS: &str = "Docker manages the instances of this project. Use the docker command to create, start, stop or remove them.";

/// By name, whatever the case. The projects that Docker manages come last.
pub(super) fn sort_projects(names: &mut [String]) {
    names.sort_by_cached_key(|name| (is_dockers(name), name.to_lowercase(), name.clone()));
}

/// The projects of the list. `default` always exists.
fn projects(rows: &InstanceRows) -> Vec<String> {
    let names: std::collections::BTreeSet<&str> = rows
        .iter()
        .map(|row| row.project.as_str())
        .chain([CREATION_PROJECT])
        .collect();
    let mut names: Vec<_> = names.into_iter().map(str::to_owned).collect();
    sort_projects(&mut names);
    names
}

/// The rows are the ones last sent or, after an outage, last known.
fn has_rows(data: &Instances) -> bool {
    matches!(
        data.state,
        InstanceState::Current | InstanceState::NotCurrent(_)
    )
}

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
    /// The project whose page is open, or was open last.
    project: String,
    /// Of every instance that the product sent.
    names: Vec<String>,
    /// The rows of the project, and the list they are from.
    part: Option<(InstanceRows, InstanceRows)>,
    /// The instance shown instead of the list.
    pub(super) opened: Option<instance::Open>,
    table: Option<(Entity<TableState<Rows>>, Subscription)>,
    open_focus: FocusHandle,
    /// The owner has come back from an instance. Once there are rows, the
    /// table selects that instance if it still exists, and takes focus.
    returning: Option<Option<InstanceKey>>,
    /// The owner went on in the sidebar before the list was back.
    away: bool,
}

impl List {
    pub(super) fn new(cx: &mut Context<Projects>) -> Self {
        Self {
            actions: None,
            data: None,
            project: CREATION_PROJECT.into(),
            names: Vec::new(),
            part: None,
            opened: None,
            table: None,
            open_focus: cx.focus_handle().tab_stop(true),
            returning: None,
            away: false,
        }
    }

    pub(super) fn project(&self) -> &str {
        &self.project
    }

    /// Of the projects, in the order that the sidebar shows them.
    pub(super) fn names(&self) -> &[String] {
        &self.names
    }

    /// The owner goes on elsewhere, so the list no longer takes the focus back.
    pub(super) fn stay_away(&mut self) {
        self.away = true;
    }

    /// The owner opened the page of this project.
    pub(super) fn choose(&mut self, project: &str) {
        if self.project != project {
            self.project = project.to_owned();
            self.part = None;
            self.table = None;
            self.returning = None;
        }
    }

    /// The instances of the project, from all of these.
    fn part_of(&mut self, all: &InstanceRows) -> InstanceRows {
        match &self.part {
            Some((from, part)) if Arc::ptr_eq(from, all) => part.clone(),
            _ => {
                let mine = |row: &&Arc<Instance>| row.project == self.project;
                let part: InstanceRows = all.iter().filter(mine).cloned().collect();
                self.part = Some((all.clone(), part.clone()));
                part
            }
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
        self.names.clear();
    }

    /// Nobody sees the window. An open instance stays open without its data.
    /// The names of the projects stay, so that the sidebar is whole when the
    /// window shows again.
    pub(super) fn hide(&mut self) {
        self.data = None;
        self.part = None;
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
        self.away = false;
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
        let old = std::mem::replace(&mut self.data, data);
        let all = self.data.as_ref().filter(|data| has_rows(data));
        let all = all.map(|data| data.rows.clone());
        match &all {
            Some(rows) => {
                let same = |old: &Instances| has_rows(old) && Arc::ptr_eq(&old.rows, rows);
                if self.names.is_empty() || !old.as_ref().is_some_and(same) {
                    self.names = projects(rows);
                }
            }
            None => self.names.clear(),
        }
        let rows = all.map(|all| self.part_of(&all));
        let Some(rows) = rows.filter(|rows| !rows.is_empty()) else {
            self.table = None;
            return;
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

/// Only as many instances are here as the app reads.
pub(super) fn more() -> String {
    format!("Showing the first {INSTANCE_LIMIT} instances of this Mac. There are more.")
}

fn none_here(p: Palette) -> Notice {
    notice(
        panel::Tone::neutral(p),
        icons::INSTANCE,
        "No instances",
        "There are no instances in this project.",
    )
}

impl Projects {
    /// The page of the project, or of what is open in it, and what the live
    /// region says. Rows that change are never announced.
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
        let Some(mut data) = self.list() else {
            if self.connection == Connection::Live {
                // The first update since the window shows is on its way.
                return (div().flex_1().into_any_element(), String::new());
            }
            let body = format!("{} {}", status.message, facts.detail);
            let notice = notice(status.tone, status.icon, status.connection, body.trim());
            let page = self.instance_notice(&notice, facts, cx);
            return (page, notice.words());
        };
        if has_rows(&data) {
            data.rows = self.instances.part_of(&data.rows);
        }
        let notice = match data.state {
            InstanceState::Current if data.rows.is_empty() => none_here(p),
            _ => describe(&data, p),
        };
        let page = match has_rows(&data) && !data.rows.is_empty() {
            true => self.instance_table(&notice, &data, facts, window, cx),
            false => self.instance_notice(&notice, facts, cx),
        };
        (page, notice.words())
    }

    /// The instances of the open project, if a list is there.
    pub(super) fn count(&mut self) -> Option<usize> {
        let data = self.list().filter(has_rows)?;
        Some(self.instances.part_of(&data.rows).len())
    }

    /// What every page of a project says above its instances: what became of a
    /// creation or an action here, and what goes on with Macus.
    fn project_news(
        &self,
        rows: Option<&InstanceRows>,
        facts: project::Facts,
        cx: &mut Context<Self>,
    ) -> Vec<gpui_kit::AnyElement> {
        let p = palette(cx);
        let project = self.instances.project().to_owned();
        let creation = (project == CREATION_PROJECT).then(|| self.creation_line(cx));
        let action = self.action_line(actions::Among::Project(&project), rows, cx);
        let dockers =
            is_dockers(&project).then(|| text("project-docker", DOCKERS, p).into_any_element());
        let detail = facts.news();
        [creation.flatten(), action, detail, dockers]
            .into_iter()
            .flatten()
            .collect()
    }

    fn instance_notice(
        &mut self,
        notice: &Notice,
        facts: project::Facts,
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
        let news = self.project_news(None, facts, cx);
        // The main button of the empty page.
        let live = self.connection == Connection::Live;
        let empty = live && state == Some(InstanceState::Current);
        let create = match empty && self.instances.project() == CREATION_PROJECT {
            true => self.create_button(cx),
            false => None,
        };
        div()
            .id("workspace-panel")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(theme::PAGE))
            .pb(px(theme::PAGE))
            .gap(px(theme::GAP))
            .children(news)
            .child(
                panel::group("instances-state", p).child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap_2()
                        .child(heading(notice))
                        .child(text("instances-reason", &notice.body, p))
                        .children(create),
                ),
            )
            .into_any_element()
    }

    fn instance_table(
        &mut self,
        notice: &Notice,
        data: &Instances,
        facts: project::Facts,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let p = palette(cx);
        let current = data.state == InstanceState::Current;
        let news = self.project_news(current.then_some(&data.rows), facts, cx);
        let changes = (!is_dockers(self.instances.project())).then_some(CHANGES);
        let returning = self.instances.returning.take();
        // Going back put focus there. The owner may have moved it since.
        let waited = self.entry.is_focused(window) && !self.instances.away;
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
        let selected = table.read(cx).selected_row().and_then(|i| {
            let instance = data.rows.get(i)?;
            let fields: Vec<_> = (0..COLUMNS.len()).map(|c| cell(instance, c)).collect();
            let open = format!("Open {} in project {}", fields[0], fields[1]);
            Some((i, format!("Selected {}", fields.join(" · ")), open))
        });
        let more = data.more.then(more);
        // The bar says whose instances these are, and how many.
        let title = match current {
            true => panel::section("Instances").into_any_element(),
            false => heading(notice).into_any_element(),
        };
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .px(px(theme::PAGE))
            .pb(px(theme::PAGE))
            .gap(px(theme::GAP))
            .children(news)
            .child(title)
            .when(!notice.body.is_empty(), |s| {
                s.child(text("instances-reason", &notice.body, p))
            })
            .children(more.map(|more| text("instances-more", &more, p)))
            .children(changes.map(|changes| text("instances-changes", changes, p)))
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
