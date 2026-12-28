//! The list of instances, and the page of one project with its part of that
//! list. The product supplies the list, the connect request and the reading of
//! an open instance. Only `actions` can change an instance.
use super::*;
use access::{describe, more};
use gpui_kit::{
    Div, Focusable, SharedString, Stateful, Subscription,
    component::{
        FocusableExt,
        table::{Column, DataTable, TableDelegate, TableEvent, TableState},
    },
};
use observation::{
    CREATION_PROJECT, Instance, InstanceKey, InstanceRows, InstanceState, Instances, is_dockers,
    visible,
};
use parts::{Notice, heading, notice, text};
use project::{
    Projects,
    beside::{Beside, Words},
    tiles::{self, Condition, Cursor, Grid, Look},
};
use std::{rc::Rc, sync::Arc};
use titlebar::{Control, Group};

/// Each with the field of [`cell`] that it shows. The bar names the project.
const COLUMNS: [(&str, usize, f32); 4] = [
    ("Name", 0, 148.),
    ("Type", 2, 136.),
    ("Status", STATUS, 116.),
    ("Image", 4, 186.),
];
/// The name is never narrower than this.
const NAME: f32 = 96.;
const STATUS: usize = 3;
const CHANGES: &str =
    "Select an instance to start, stop or restart it. Use the incus command for other changes.";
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

/// The columns with their widths. Beside the details, `room` is what is left,
/// and first the image and then the type give way. The name gets the rest.
fn columns(room: Option<f32>) -> Vec<(usize, f32)> {
    let mut shown: Vec<_> = COLUMNS.iter().map(|column| column.2).enumerate().collect();
    let Some(room) = room else {
        return shown;
    };
    let width = |shown: &[(usize, f32)]| shown.iter().map(|(_, width)| width).sum::<f32>();
    for gives in [3, 1] {
        if width(&shown) > room {
            shown.remove(gives);
        }
    }
    let rest = room - width(&shown);
    if rest < 0. || shown.len() < COLUMNS.len() {
        shown[0].1 = (shown[0].1 + rest).max(NAME);
    }
    shown
}

/// What the table shows.
#[derive(Clone)]
pub(super) struct Rows {
    /// By position in [`COLUMNS`].
    columns: Vec<(usize, f32)>,
    pub(super) all: InstanceRows,
    making: Option<InstanceKey>,
    /// The list is not current.
    past: bool,
}

impl Rows {
    fn of(data: &Instances, columns: Vec<(usize, f32)>) -> Self {
        Self {
            columns,
            all: data.rows.clone(),
            making: data.making.clone(),
            past: data.state != InstanceState::Current,
        }
    }

    fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.all, &other.all)
            && self.making == other.making
            && self.past == other.past
            && self.columns == other.columns
    }

    fn field(&self, column: usize) -> usize {
        COLUMNS[self.columns[column].0].1
    }

    fn condition(&self, instance: &Instance) -> Condition {
        let making = self.making.as_ref() == Some(&instance.key());
        Condition::of(instance, making, self.past)
    }
}

impl TableDelegate for Rows {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }
    fn rows_count(&self, _: &App) -> usize {
        self.all.len()
    }
    fn column(&self, i: usize, _: &App) -> Column {
        let (column, width) = self.columns[i];
        let (name, ..) = COLUMNS[column];
        Column::new(name, name).width(px(width))
    }
    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        let instance = self.all.get(row)?;
        Some(match self.field(col) {
            STATUS => self.condition(instance).spoken().into(),
            field => cell(instance, field).into(),
        })
    }
    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let instance = &self.all[row];
        let shown = div().debug_selector(|| format!("instance-cell-{row}-{col}"));
        match self.field(col) {
            STATUS => shown.flex().child(self.condition(instance).label()),
            field => shown
                .font_family(crate::fonts::RECORDS)
                .font_features(gpui_kit::FontFeatures::disable_ligatures())
                .text_size(px(theme::RECORD))
                .truncate()
                .child(cell(instance, field)),
        }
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
    /// The details beside the list, and what the product does with them.
    pub(super) beside: Option<Beside>,
    pub(super) on_select: Option<Rc<dyn Fn(Option<InstanceKey>)>>,
    /// Of **Open terminal** and **Open** in the details.
    pub(super) panel: [FocusHandle; 2],
    pub(super) words: Words,
    pub(super) look: Look,
    /// The page shows the instances, in either look.
    drawn: bool,
    /// The one selection of both looks.
    pub(super) cursor: Cursor,
    /// Bring the place of the cursor into view.
    pub(super) follow: bool,
    /// Of the tile where the cursor is.
    pub(super) tiles: FocusHandle,
    pub(super) grid: Grid,
    /// Only while the list shows.
    table: Option<(Entity<TableState<Rows>>, Subscription)>,
    /// Of the two that choose the look.
    looks: [FocusHandle; 2],
    /// The owner has come back from an instance, or came to see it. Once there
    /// are rows, the page selects that instance if it still exists, and takes
    /// focus.
    returning: Option<Option<InstanceKey>>,
    /// The owner went on in the sidebar before the list was back.
    away: bool,
}

impl List {
    pub(super) fn new(cx: &mut Context<Projects>) -> Self {
        let handle = || cx.focus_handle().tab_stop(true);
        Self {
            actions: None,
            data: None,
            project: CREATION_PROJECT.into(),
            names: Vec::new(),
            part: None,
            opened: None,
            beside: None,
            on_select: None,
            panel: [handle(), handle()],
            words: Default::default(),
            look: Look::default(),
            drawn: false,
            cursor: Cursor::default(),
            follow: false,
            tiles: handle(),
            grid: Grid::default(),
            table: None,
            looks: [handle(), handle()],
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
            self.put_away();
            self.put_aside();
            self.returning = None;
        }
    }

    /// The owner opened the page of its project to see this instance. The page
    /// selects it as if the owner came back from it.
    pub(super) fn show(&mut self, instance: &Instance) {
        self.choose(&instance.project);
        self.returning = Some(Some(instance.key()));
        self.away = false;
    }

    /// The instances no longer show, and nothing stays selected.
    fn put_away(&mut self) {
        self.drawn = false;
        self.table = None;
        self.cursor = Cursor::default();
        self.follow = false;
    }

    /// The instances that the page shows, in their order.
    pub(super) fn rows(&self) -> Option<InstanceRows> {
        let (_, part) = self.part.as_ref().filter(|_| self.drawn)?;
        Some(part.clone())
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
        self.put_aside();
        self.put_away();
        self.words = Default::default();
        self.returning = None;
    }

    /// The owner may no longer see any of it.
    pub(super) fn clear(&mut self) {
        self.close();
        self.put_aside();
        self.hide();
        self.names.clear();
    }

    /// Nobody sees the window. An open instance stays open without its data,
    /// and so does the selected one.
    /// The names of the projects stay, so that the sidebar is whole when the
    /// window shows again.
    pub(super) fn hide(&mut self) {
        self.data = None;
        self.part = None;
        self.put_away();
        self.returning = None;
        self.hide_beside();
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

    pub(super) fn come_back(&mut self, from: &instance::Open) {
        // A new instance can have the name of one that is gone.
        let same = (!from.is_gone()).then(|| from.key().clone());
        if same.is_none() {
            self.cursor.let_go();
        }
        self.returning = Some(same);
        self.away = false;
    }

    pub(super) fn row(&self, row: usize) -> Option<Arc<Instance>> {
        self.rows()?.get(row).cloned()
    }

    /// The rows of the table that are in view.
    #[cfg(test)]
    pub(super) fn seen(&self, cx: &App) -> std::ops::Range<usize> {
        let (table, _) = self.table.as_ref().expect("the list");
        table.read(cx).visible_range().rows().clone()
    }

    /// Where the focus is among the instances, in the look that shows.
    fn handle(&self, cx: &App) -> Option<FocusHandle> {
        match (self.drawn, self.look, &self.table) {
            (true, Look::Tiles, _) => Some(self.tiles.clone()),
            (true, Look::List, Some((table, _))) => Some(table.focus_handle(cx)),
            _ => None,
        }
    }

    /// The instance that Return opens. A tile shows that it has the focus. A
    /// row does only once it is selected.
    pub(super) fn focused(&self, window: &Window, cx: &App) -> Option<Arc<Instance>> {
        self.handle(cx).filter(|focus| focus.is_focused(window))?;
        match self.look {
            Look::Tiles => self.row(self.cursor.at()),
            Look::List => self.row(self.cursor.selected()?),
        }
    }

    /// Escape lets go of the selection before it leaves the page.
    pub(super) fn deselect(&mut self) -> bool {
        let had = self.beside().is_some() || self.drawn && self.cursor.selected().is_some();
        self.cursor.let_go();
        self.put_aside();
        had
    }

    /// Change the look at the same place: that of the selected instance, or of
    /// the first one in view.
    pub(super) fn show_as(&mut self, look: Look, cx: &App) {
        if self.look == look {
            return;
        }
        if self.cursor.selected().is_none()
            && let Some(rows) = self.rows()
        {
            let first = match &self.table {
                Some((table, _)) => table.read(cx).visible_range().rows().start,
                None => self.grid.first(),
            };
            self.cursor.go(first.min(rows.len() - 1), &rows, false);
        }
        self.look = look;
        self.table = None;
        self.follow = true;
    }

    /// Pass on what the product says about the open or the selected instance.
    pub(super) fn follow(
        &mut self,
        list: Option<InstanceState>,
        opened: Option<observation::Opened>,
        cx: &mut Context<Projects>,
    ) {
        use InstanceState::{Connecting, Failed, NotConnected, Removed};
        match list {
            Some(NotConnected | Connecting | Failed(_) | Removed) => _ = self.put_aside(),
            _ if self.opened.is_none() => return self.follow_beside(opened),
            _ => {}
        }
        if let Some(open) = &mut self.opened
            && !open.follow(list, opened, cx)
        {
            self.close();
        }
    }

    pub(super) fn update(&mut self, data: Option<Instances>) {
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
            None => {
                self.names.clear();
                self.part = None;
            }
        }
        let rows = all.map(|all| self.part_of(&all));
        let Some(rows) = rows else {
            self.put_away();
            return;
        };
        if rows.is_empty() {
            self.put_away();
        } else {
            self.cursor.settle(&rows);
        }
        let whole = |data: &Instances| data.state == InstanceState::Current && !data.more;
        let whole = self.data.as_ref().is_some_and(whole);
        self.follow_rows(&rows, whole);
    }

    pub(super) fn shows_rows(&self) -> bool {
        self.drawn && self.opened.is_none()
    }

    /// Where focus goes when a control that had it is gone, if not to the
    /// page's own entry in the sidebar.
    pub(super) fn fallback(&self, cx: &App) -> Option<FocusHandle> {
        match &self.opened {
            Some(opened) => Some(opened.fallback(cx)),
            None => self.handle(cx),
        }
    }

    pub(super) fn focus_handles(&self, cx: &App) -> Vec<FocusHandle> {
        if let Some(opened) = &self.opened {
            return opened.focus_handles(cx);
        }
        let mut handles = Vec::from_iter(self.handle(cx));
        if self.drawn {
            handles.extend(self.looks.clone());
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
        facts: &page::Facts,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (gpui_kit::AnyElement, String) {
        let status = panel::Status::new(&facts.observation, palette(cx));
        if let Some(view) = self.instance_view(&status, facts.clock, window, cx) {
            self.instances.words = Default::default();
            return view;
        }
        if let Some(view) = self.creation_view(window, cx) {
            self.instances.words = Default::default();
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
            true => self.instance_rows(&notice, &data, facts, window, cx),
            false => self.instance_notice(&notice, facts, cx),
        };
        self.with_panel(page, notice.words(), facts, window, cx)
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
        facts: &page::Facts,
        cx: &mut Context<Self>,
    ) -> Vec<gpui_kit::AnyElement> {
        let p = palette(cx);
        let project = self.instances.project().to_owned();
        let creation = (project == CREATION_PROJECT).then(|| self.creation_line(cx));
        let action = self.action_line(actions::Among::Project(&project), rows, cx);
        let dockers =
            is_dockers(&project).then(|| text("project-docker", DOCKERS, p).into_any_element());
        // An upgrade, or instances that nobody can reach now.
        let detail = facts.restricted.then(|| parts::restriction(&facts.detail));
        [creation.flatten(), action, detail, dockers]
            .into_iter()
            .flatten()
            .collect()
    }

    fn instance_notice(
        &mut self,
        notice: &Notice,
        facts: &page::Facts,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        // No rows are shown, so the selection goes.
        self.instances.put_away();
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

    /// Pictures or the list.
    pub(super) fn looks(&self, cx: &mut Context<Self>) -> Option<Group> {
        let list = &self.instances;
        let [tiles, rows] = &list.looks;
        let look = |id, icon, name, focus, look| {
            Control::icon(id, icon, name, focus)
                .on(list.look == look)
                .on_press(cx.listener(move |this, _, _, cx| {
                    if this.instances.look != look {
                        this.instances.show_as(look, cx);
                        this.scroll.set_offset(Default::default());
                        cx.notify();
                    }
                }))
        };
        list.shows_rows().then(|| {
            Group::new([
                look("show-tiles", icons::TILES, "Icons", tiles, Look::Tiles),
                look("show-list", icons::LIST, "List", rows, Look::List),
            ])
            .label("Show as")
        })
    }

    fn instance_rows(
        &mut self,
        notice: &Notice,
        data: &Instances,
        facts: &page::Facts,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let p = palette(cx);
        let current = data.state == InstanceState::Current;
        let news = self.project_news(current.then_some(&data.rows), facts, cx);
        let changes = (!is_dockers(self.instances.project())).then_some(CHANGES);
        let list = &mut self.instances;
        list.drawn = true;
        list.cursor.settle(&data.rows);
        let returning = list.returning.take();
        if let Some(Some(key)) = &returning
            && let Some(at) = data.rows.iter().position(|row| row.key() == *key)
        {
            // The page starts at its top again. The table kept its place.
            list.follow |= list.look == Look::Tiles || list.cursor.selected() != Some(at);
            list.cursor.go(at, &data.rows, true);
        }
        self.follow_selection(data, returning.is_none());
        let list = &mut self.instances;
        let follow = std::mem::take(&mut list.follow);
        let look = list.look;
        let shown = match look {
            Look::Tiles => self.tiles(data, follow, window, cx),
            Look::List => self.table(data, follow, window, cx),
        };
        // Going back put focus there. The owner may have moved it since.
        let waited = self.entry.is_focused(window) && !self.instances.away;
        if returning.is_some()
            && waited
            && let Some(focus) = self.instances.handle(cx)
        {
            window.focus(&focus, cx);
        }
        let more = data.more.then(more);
        // The bar says whose instances these are, and how many.
        let title = match current {
            true => panel::section("Instances").into_any_element(),
            false => heading(notice).into_any_element(),
        };
        let news = news.into_iter();
        // The first tiles stand as close to the title as in the design.
        let close = look == Look::Tiles && notice.body.is_empty() && more.is_none();
        let part = div()
            .id("workspace-panel")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px(px(theme::PAGE))
            .pt(px(8.))
            .children(news.map(|line| div().flex_shrink_0().pb(px(theme::GAP)).child(line)))
            .child(div().flex_shrink_0().line_height(px(20.)).child(title))
            .when(!notice.body.is_empty(), |s| {
                let reason = text("instances-reason", &notice.body, p);
                s.child(reason.flex_shrink_0().pt(px(4.)))
            })
            .children(more.map(|more| text("instances-more", &more, p).flex_shrink_0().pt(px(4.))))
            .map(|s| match look {
                Look::Tiles => s.overflow_y_scroll().track_scroll(&self.scroll),
                Look::List => s.gap(px(8.)),
            })
            .child(shown.when(close, |s| s.mt(px(-4.))));
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .child(part)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .gap(px(4.))
                    .px(px(theme::PAGE))
                    .pt(px(theme::GAP))
                    .pb(px(theme::GAP))
                    .children(changes.map(|changes| {
                        let changes = text("instances-changes", changes, p);
                        changes.text_size(px(theme::SMALL)).line_height(px(16.))
                    })),
            )
            .into_any_element()
    }

    /// The same instances as rows. Kit's table keeps a selection of its own,
    /// by position. It follows the one of the page.
    fn table(
        &mut self,
        data: &Instances,
        follow: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let beside = self.instances.beside.is_some();
        let rows = Rows::of(data, columns(beside.then(|| tiles::room(window, true))));
        let cursor = &self.instances.cursor;
        let (at, selected) = (cursor.at(), cursor.selected());
        let (table, _) = self.instances.table.get_or_insert_with(|| {
            let rows = rows.clone();
            let table = cx.new(|cx| {
                TableState::new(rows, window, cx)
                    .loop_selection(false)
                    .col_selectable(false)
            });
            let events = cx.subscribe_in(&table, window, |this, table, event, window, cx| {
                let state = table.read(cx);
                let all = state.delegate().all.clone();
                match event {
                    TableEvent::SelectRow(_) | TableEvent::ClearSelection => {
                        match state.selected_row() {
                            Some(row) => this.instances.cursor.go(row, &all, true),
                            None if this.instances.cursor.selected().is_some() => {
                                this.deselect();
                            }
                            None => {}
                        }
                        cx.notify();
                    }
                    TableEvent::DoubleClickedRow(row) => {
                        if let Some(instance) = all.get(*row) {
                            this.open_listed(instance.clone(), window, cx);
                        }
                    }
                    _ => {}
                }
            });
            (table, events)
        });
        table.update(cx, |state, cx| {
            if !state.delegate().is(&rows) {
                let moved = state.delegate().columns != rows.columns;
                *state.delegate_mut() = rows;
                if moved {
                    state.refresh(cx);
                }
                cx.notify();
            }
            if state.selected_row() != selected {
                match selected {
                    Some(row) => state.set_selected_row(row, cx),
                    None => state.clear_selection(cx),
                }
            }
            if follow {
                state.scroll_to_row(at, cx);
            }
        });
        let ring = theme::focus_ring(&table.focus_handle(cx), window, cx);
        div()
            .id("instances")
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
            .children(ring)
    }
}

#[cfg(test)]
#[path = "instances_tests.rs"]
pub(crate) mod tests;
