//! The Instances page. The product supplies the list, the connect request and
//! the reading of an open instance. Only `actions` can change an instance.
use super::*;
use gpui_kit::{
    Focusable, SharedString, Subscription,
    assets::IconName,
    component::{
        Disableable, FocusableExt, Icon, Sizable,
        button::{Button, ButtonVariants},
        table::{Column, DataTable, TableDelegate, TableEvent, TableState},
    },
};
use observation::{
    ConnectFailure, INSTANCE_LIMIT, Instance, InstanceKey, InstanceRows, InstanceState, Instances,
    Outdated, visible,
};
use panel::Tone;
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

/// How to take the access of this app back.
pub(super) const UNDO: &str = "To undo it later, find Macus.app with incus config trust list and remove its fingerprint with incus config trust remove.";

/// What the page shows of a list on this connection. Without the gateway only
/// last known rows are worth showing, and nothing is current.
pub(super) fn known(connection: Connection, mut data: Instances) -> Option<Instances> {
    match (connection, data.state) {
        (Connection::Live, _) | (Connection::Stale, InstanceState::NotCurrent(_)) => Some(data),
        // The runtime reports an outage before the list does.
        (Connection::Stale, InstanceState::Current) => {
            data.state = InstanceState::NotCurrent(Outdated::Interrupted);
            Some(data)
        }
        _ => None,
    }
}

/// What the product does when the owner asks.
#[derive(Clone)]
pub(super) struct Actions {
    pub(super) connect: Rc<dyn Fn()>,
    pub(super) open: Rc<dyn Fn(Option<InstanceKey>)>,
}

/// The page's data and controls. Both go when the owner leaves the page.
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
    pub(super) fn new(cx: &mut Context<Workspace>) -> Self {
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

    /// The owner left the page, or may no longer see it.
    pub(super) fn clear(&mut self) {
        self.close();
        self.hide();
    }

    /// Nobody sees the page. An open instance stays open without its data.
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

    pub(super) fn come_back(&mut self, from: &instance::Open, cx: &mut Context<Workspace>) {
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
        cx: &mut Context<Workspace>,
    ) {
        if let Some(open) = &mut self.opened
            && !open.follow(list, opened, cx)
        {
            self.close();
        }
    }

    pub(super) fn update(&mut self, data: Option<Instances>, cx: &mut Context<Workspace>) {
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

/// A state in words. The icon and color repeat it.
pub(super) struct Notice {
    tone: Tone,
    icon: IconName,
    title: &'static str,
    pub(super) body: String,
}

impl Notice {
    /// For the live region.
    pub(super) fn words(&self) -> String {
        format!("{}. {}", self.title, self.body).trim().to_owned()
    }
}

pub(super) fn notice(tone: Tone, icon: IconName, title: &'static str, body: &str) -> Notice {
    let body = body.to_owned();
    Notice {
        tone,
        icon,
        title,
        body,
    }
}

pub(super) fn describe(data: &Instances, p: Palette) -> Notice {
    let stale: Tone = p.stale.into();
    match data.state {
        InstanceState::NotConnected => notice(
            Tone::neutral(p),
            IconName::Info,
            "Not connected to workloads",
            "Connect to list your containers and virtual machines here. Macus will trust a certificate made for this app on this Mac. The certificate gives full access to Incus. This app uses it to show instances, to create one, and to start, stop or restart one when you confirm.",
        ),
        InstanceState::Connecting => notice(
            p.live.into(),
            IconName::Info,
            "Connecting to workloads",
            "Asking Macus to trust this app.",
        ),
        InstanceState::Failed(why) => notice(
            p.denied.into(),
            IconName::CircleX,
            "Could not connect to workloads",
            failure(why),
        ),
        InstanceState::Removed => notice(
            p.denied.into(),
            IconName::CircleX,
            "Access to workloads was removed",
            "Macus no longer trusts this app, so it cannot list instances. The other pages still work.",
        ),
        InstanceState::Waiting => notice(
            p.live.into(),
            IconName::Info,
            "Waiting for the first list",
            "Macus has not sent the instances yet.",
        ),
        InstanceState::Current if data.rows.is_empty() => notice(
            p.current.into(),
            IconName::CircleCheck,
            "No instances",
            "There are no instances yet.",
        ),
        InstanceState::Current => notice(p.current.into(), IconName::CircleCheck, "Live list", ""),
        InstanceState::NotCurrent(why) if data.rows.is_empty() => {
            notice(stale, IconName::ClockAlert, "No current list", reason(why))
        }
        InstanceState::NotCurrent(why) => {
            notice(stale, IconName::ClockAlert, "Last known list", reason(why))
        }
    }
}

pub(super) fn reason(why: Outdated) -> &'static str {
    match why {
        Outdated::Closed => "Incus is closed to clients, for example during an upgrade.",
        Outdated::Unavailable => "Macus cannot read the instances right now.",
        Outdated::Interrupted => "The live list was interrupted.",
        Outdated::TooLarge => "The list is larger than this app can read.",
        Outdated::Incompatible => {
            "This app cannot read the list Macus sent. Check the installed versions."
        }
    }
}

fn failure(why: ConnectFailure) -> &'static str {
    match why {
        ConnectFailure::NotPackaged => {
            "Connecting needs the packaged Macus app. Open Macus from Applications and connect again."
        }
        ConnectFailure::HelperOutdated => {
            "The macus command in this app is too old to connect it. Update Macus and connect again."
        }
        ConnectFailure::Identity => {
            "This app's stored key or certificate cannot be used safely. It was not changed. Check the app-identity folder in Library/Application Support/Macus."
        }
        ConnectFailure::DockerOnly => {
            "Macus already trusts this app's certificate, but for Docker only. Remove it with incus config trust remove, then connect again."
        }
        ConnectFailure::Refused => {
            "Macus did not accept this app. Check that Macus is running, then connect again."
        }
    }
}

impl Workspace {
    /// The page for the current state, and what the live region says. Rows
    /// that change are never announced.
    pub(super) fn instances_panel(
        &mut self,
        status: &panel::Status,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (gpui_kit::AnyElement, String) {
        if let Some(view) = self.instance_view(status, window, cx) {
            return view;
        }
        if let Some(view) = self.creation_view(window, cx) {
            return view;
        }
        let p = palette(cx);
        let connection = self.observation.connection();
        let data = self.instances.data.clone();
        let data = data.and_then(|data| known(connection, data));
        let gone = data.is_none() && connection != Connection::Live;
        let notice = if gone {
            let body = format!("{} {}", status.message, self.detail);
            notice(status.tone, status.icon, status.connection, body.trim())
        } else {
            let Some(data) = &data else {
                // The first update after opening the page is on its way.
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
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.instances.can_connect()
                                && let Some(actions) = this.instances.actions.clone()
                            {
                                (actions.connect)();
                                cx.notify();
                            }
                        })),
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
        let waited = self.focus(Page::Instances).is_focused(window);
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

pub(super) fn heading(notice: &Notice) -> impl IntoElement + use<> {
    div()
        .id("instances-title")
        .debug_selector(|| "instances-title".into())
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(notice.title)
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_2()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(theme::HEADING))
        .child(
            div()
                .debug_selector(|| "instances-icon".into())
                .child(Icon::new(notice.icon).text_color(rgb(notice.tone.text))),
        )
        .child(notice.title)
}

pub(super) fn text(id: &'static str, text: &str, p: Palette) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::Group)
        .aria_label(text.to_owned())
        .min_w_0()
        .text_color(rgb(p.secondary))
        .child(text.to_owned())
}

#[cfg(test)]
#[path = "instances_tests.rs"]
mod tests;
