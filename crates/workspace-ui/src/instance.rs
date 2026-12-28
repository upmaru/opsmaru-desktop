//! One open instance on the Instances page: a summary, its coding agents, its
//! processes and the details of the selected one. Nothing here changes a
//! process.
use super::*;
use access::known;
use gpui_kit::{
    Focusable, Pixels, ScrollHandle, ScrollStrategy, SharedString, Subscription, Task,
    assets::IconName,
    component::{
        FocusableExt, Sizable, Size,
        button::Button,
        table::{Column, DataTable, TableDelegate, TableEvent, TableState},
    },
    point,
};
use observation::{
    Details, Instance, InstanceKey, InstanceState, Masked, Missing, Opened, Process, ProcessKey,
    Reading, ReadingState, visible,
};
use panel::Tone;
use parts::{Notice, heading, notice, text};
use project::{Projects, beside::Beside};
use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

mod agents;

const COLUMNS: [(&str, f32); 5] = [
    ("Name", 188.),
    ("PID", 76.),
    ("CPU time", 108.),
    ("Memory", 88.),
    ("Started (UTC)", 144.),
];
/// Deeper processes keep the indent of this level. The row label has the rest.
const DEEPEST: usize = 8;
const INDENT: f32 = 12.;
/// The table keeps its header and a few rows when the window is small. The
/// page scrolls instead.
const TABLE: f32 = 128.;
/// About four lines of a command line.
const COMMAND: f32 = 76.;
pub(super) const MISSING: &str = "—";
const SCRIPT: &str =
    "While this view is open, Macus runs a small script inside the running instance to read it.";
const REDACTED: &str =
    "Values that look like passwords or tokens are hidden. Other secrets may still be visible.";
const REVEALED: &str = "Hidden values are showing. Other secrets may also be visible.";

/// A date and time without seconds, or a dash for a year of other than four
/// digits.
pub(super) fn utc(seconds: i64) -> String {
    let (day, second) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Count years from March, so that a leap day is the last day of one.
    let day = day.saturating_add(719_468);
    let era = day.div_euclid(146_097);
    let of_era = day.rem_euclid(146_097);
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let date = of_year - (153 * month + 2) / 5 + 1;
    let (month, next) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    let year = era * 400 + year + next;
    if !(1_000..10_000).contains(&year) {
        return MISSING.into();
    }
    let (hour, minute) = (second / 3_600, second / 60 % 60);
    format!("{year}-{month:02}-{date:02} {hour:02}:{minute:02}")
}

fn bytes(bytes: u64) -> String {
    let mut value = bytes as f64 / 1024.;
    let mut unit = "KiB";
    for next in ["MiB", "GiB", "TiB"] {
        // Rounding must not give 1024 of a unit.
        if value < 1023.5 {
            break;
        }
        value /= 1024.;
        unit = next;
    }
    let tenths = (value * 10.).round();
    if tenths >= 1_000. || tenths % 10. == 0. {
        format!("{value:.0} {unit}")
    } else {
        format!("{value:.1} {unit}")
    }
}

fn duration(seconds: f64) -> String {
    let seconds = seconds.max(0.);
    if seconds < 60. {
        // Rounding must not give 60 seconds.
        return format!("{:.1} s", (seconds * 10.).floor() / 10.);
    }
    let whole = seconds as u64;
    let (days, hours) = (whole / 86_400, whole / 3_600 % 24);
    let (minutes, seconds) = (whole / 60 % 60, whole % 60);
    if days > 0 {
        format!("{days} d {hours} h")
    } else if hours > 0 {
        format!("{hours} h {minutes} min")
    } else {
        format!("{minutes} min {seconds} s")
    }
}

/// With a comma between thousands.
pub(super) fn count(n: u64) -> String {
    let digits = n.to_string();
    let mut text = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

fn or_dash(text: &str) -> String {
    match text.trim() {
        "" => MISSING.into(),
        text => text.into(),
    }
}

/// Linux gives one letter.
fn activity(state: &str) -> String {
    match state {
        "R" => "Running",
        "S" => "Sleeping",
        "D" => "Waiting for input or output",
        "T" => "Stopped",
        "t" => "Stopped by a debugger",
        "Z" => "Ended, not yet collected",
        "I" => "Idle",
        "X" => "Dead",
        other => return or_dash(other),
    }
    .into()
}

fn cell(process: &Process, column: usize) -> String {
    match column {
        0 => or_dash(&process.name),
        1 => process.pid.to_string(),
        2 => duration(process.cpu_seconds),
        3 => bytes(process.memory),
        _ => process.started_at.map_or_else(|| MISSING.into(), utc),
    }
}

/// The name of a process's parent, whether or not it is one in the tree.
fn parent(reading: &Reading, process: &Process) -> String {
    if process.parent == 0 {
        return "None".into();
    }
    let pid = process.parent;
    let mut rows = reading.rows().iter().map(|row| &row.process);
    match rows.find(|other| other.pid == pid) {
        Some(parent) => format!("{} (PID {pid})", cell(parent, 0)),
        None => format!("PID {pid}, not listed"),
    }
}

/// The tree, always fully expanded. Command lines and working directories
/// must not appear in it.
pub(super) struct Processes(Arc<Reading>);

impl TableDelegate for Processes {
    fn columns_count(&self, _: &App) -> usize {
        COLUMNS.len()
    }
    fn rows_count(&self, _: &App) -> usize {
        self.0.rows().len()
    }
    fn column(&self, i: usize, _: &App) -> Column {
        let (name, width) = COLUMNS[i];
        Column::new(name, name).width(px(width))
    }
    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        Some(cell(&self.0.rows().get(row)?.process, col).into())
    }
    /// The place in the tree. Figures that change with each reading stay in
    /// the cells, so that a new reading does not repeat the selected row.
    fn row_label(&self, row: usize, _: &App) -> Option<SharedString> {
        let row = self.0.rows().get(row)?;
        let mut label = format!(
            "{}, PID {}, level {}",
            cell(&row.process, 0),
            row.process.pid,
            row.level + 1
        );
        if let Some(parent) = row.parent {
            let parent = &self.0.rows()[parent].process;
            label.push_str(&format!(", child of {}", cell(parent, 0)));
        }
        Some(label.into())
    }
    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let shown = &self.0.rows()[row];
        let indent = if col == 0 {
            INDENT * shown.level.min(DEEPEST) as f32
        } else {
            0.
        };
        // The outer element keeps the cell's edge, the inner one its text.
        div().pl(px(indent)).child(
            div()
                .font_family(crate::fonts::RECORDS)
                .font_features(gpui_kit::FontFeatures::disable_ligatures())
                .text_size(px(theme::RECORD))
                .debug_selector(|| format!("process-cell-{row}-{col}"))
                .truncate()
                .child(cell(&shown.process, col)),
        )
    }
}

/// A table whose rows are processes of a reading.
trait Follows: TableDelegate {
    fn reading(&self) -> &Arc<Reading>;
    fn replace(&mut self, reading: Arc<Reading>);
    /// The process in a row, or none past the last one.
    fn key(reading: &Reading, row: usize) -> Option<ProcessKey>;

    fn row(reading: &Reading, key: ProcessKey) -> Option<usize> {
        let mut keys = (0..).map_while(|row| Self::key(reading, row));
        keys.position(|other| other == key)
    }
}

impl Follows for Processes {
    fn reading(&self) -> &Arc<Reading> {
        &self.0
    }
    fn replace(&mut self, reading: Arc<Reading>) {
        self.0 = reading;
    }
    fn key(reading: &Reading, row: usize) -> Option<ProcessKey> {
        Some(reading.rows().get(row)?.process.key())
    }
}

/// Replace the reading. Kit selects and scrolls by position, so keep both on
/// the same processes.
fn publish<T: Follows>(
    state: &mut TableState<T>,
    reading: Arc<Reading>,
    cx: &mut Context<TableState<T>>,
) {
    let before = state.delegate().reading().clone();
    let moved = |i: usize| {
        let key = T::key(&before, i)?;
        if T::key(&reading, i) == Some(key) {
            Some(i)
        } else {
            T::row(&reading, key)
        }
    };
    let old = state.selected_row();
    let next = old.and_then(moved);
    // What the owner is reading: the selected row while it is in view, or
    // else the first row in view that is still there.
    let shown = state.visible_range().rows().clone();
    let place = old
        .filter(|i| shown.contains(i))
        .into_iter()
        .chain(shown.clone())
        .find_map(|i| Some((i, moved(i)?)));
    if let Some((from, to)) = place
        && from != to
    {
        let list = state.vertical_scroll_handle.0.borrow();
        let offset = list.base_handle.offset();
        let row = Size::default().table_row_height();
        let y = offset.y + row * (from as f32 - to as f32);
        list.base_handle.set_offset(point(offset.x, y.min(px(0.))));
    }
    state.delegate_mut().replace(reading);
    if next != old {
        match next {
            Some(i) => state.set_selected_row(i, cx),
            None => state.clear_selection(cx),
        }
    }
    cx.notify();
}

/// The process the owner selected. A new one starts with its values hidden.
struct Selected {
    key: ProcessKey,
    details: Details,
    command: Masked,
    directory: Option<Masked>,
    /// The owner chose to see the hidden values.
    shown: bool,
}

impl Selected {
    fn new(process: &Process) -> Self {
        Self {
            key: process.key(),
            details: process.details.clone(),
            command: process.details.command(),
            directory: process.details.directory(),
            shown: false,
        }
    }

    fn describes(&self, process: &Process) -> bool {
        self.key == process.key() && self.details == process.details
    }

    fn hides(&self) -> bool {
        self.command.hides() || self.directory.as_ref().is_some_and(Masked::hides)
    }

    /// Each as drawn and as assistive technology reads it.
    fn command(&self) -> (String, String) {
        if self.shown {
            let full = self.details.full_command();
            return (full.clone(), full);
        }
        (self.command.text().into(), self.command.spoken().into())
    }

    fn directory(&self) -> Option<(String, String)> {
        if self.shown {
            let full = self.details.full_directory()?;
            return Some((full.clone(), full));
        }
        let masked = self.directory.as_ref()?;
        Some((masked.text().into(), masked.spoken().into()))
    }

    /// The note below them.
    fn note(&self) -> &'static str {
        if self.shown { REVEALED } else { REDACTED }
    }
}

/// What the live region says. Neither readings nor values are ever in it.
#[derive(Clone, Copy, PartialEq)]
enum Feedback {
    State,
    Values { shown: bool },
    Silent,
}

pub(super) struct Open {
    key: InstanceKey,
    /// As in the list when the owner opened it, until the product answers.
    listed: Arc<Instance>,
    data: Option<Opened>,
    /// The product has answered about this instance. It stops when it closes
    /// the instance itself.
    answered: bool,
    agents: agents::Section,
    /// The Terminal tab.
    pub(super) shell: shell::Shell,
    table: Option<(Entity<TableState<Processes>>, [Subscription; 2])>,
    /// Where the table is among the parts of the page, as last drawn.
    table_item: usize,
    /// A new reading must not move what the owner reads.
    hold: bool,
    /// Unless the page is about to scroll to what has focus.
    shows_focus: bool,
    selected: Option<Selected>,
    /// The owner has just selected a process, so its details come into view.
    reveal: bool,
    back: FocusHandle,
    values: FocusHandle,
    command: FocusHandle,
    command_scroll: ScrollHandle,
    feedback: Feedback,
    /// The state last announced, and whether it is still the first. The first
    /// one also names the instance.
    said: Option<String>,
    first: bool,
}

impl Open {
    fn new(listed: Arc<Instance>, window: &mut Window, cx: &mut Context<Projects>) -> Self {
        let [back, values, command] = std::array::from_fn(|_| cx.focus_handle().tab_stop(true));
        // Focus must not go to a control that is scrolled out of view.
        cx.on_focus(&back, window, |this, _, cx| {
            this.scroll.set_offset(Default::default());
            cx.notify();
        })
        .detach();
        for handle in [&values, &command] {
            cx.on_focus(handle, window, |this, _, cx| {
                this.scroll.scroll_to_bottom();
                cx.notify();
            })
            .detach();
        }
        window.focus(&back, cx);
        Self {
            key: listed.key(),
            listed,
            data: None,
            answered: false,
            agents: Default::default(),
            shell: shell::Shell::new(window, cx),
            table: None,
            table_item: 0,
            hold: false,
            shows_focus: false,
            selected: None,
            reveal: false,
            back,
            values,
            command,
            command_scroll: ScrollHandle::new(),
            feedback: Feedback::State,
            said: None,
            first: true,
        }
    }

    pub(super) fn key(&self) -> &InstanceKey {
        &self.key
    }

    /// As in the last list that had it.
    pub(super) fn listed(&self) -> &Instance {
        &self.listed
    }

    pub(super) fn back(&self) -> &FocusHandle {
        &self.back
    }

    /// Of a live reading.
    pub(super) fn processes(&self) -> Option<u64> {
        let data = self.data.as_ref()?;
        let live = data.state == ReadingState::Live;
        data.reading.as_ref().filter(|_| live).map(|r| r.total())
    }

    pub(super) fn title(&self) -> String {
        or_dash(&visible(&self.key.1))
    }

    /// Whether the list reported the instance removed.
    pub(super) fn is_gone(&self) -> bool {
        let state = self.data.as_ref().map(|data| data.state);
        state == Some(ReadingState::Gone)
    }

    /// Nobody sees the instance. Drop what was read but keep it open.
    pub(super) fn hide(&mut self) {
        self.data = None;
        self.agents = Default::default();
        self.table = None;
        self.selected = None;
        self.feedback = Feedback::State;
    }

    /// Take the product's answer. False if it closed the instance.
    pub(super) fn follow(
        &mut self,
        list: Option<InstanceState>,
        opened: Option<Opened>,
        cx: &mut Context<Projects>,
    ) -> bool {
        use InstanceState::{Connecting, Failed, NotConnected, Removed};
        if matches!(list, Some(NotConnected | Connecting | Failed(_) | Removed)) {
            return false;
        }
        match opened {
            Some(opened) if opened.key == self.key => {
                self.answered = true;
                self.update(opened, cx);
                true
            }
            // Sent before the product knew of this instance.
            Some(_) => true,
            None => !self.answered || list.is_none(),
        }
    }

    fn update(&mut self, opened: Opened, cx: &mut Context<Projects>) {
        if let Some(instance) = &opened.instance {
            self.listed = instance.clone();
        }
        let reading = opened.reading.clone().filter(|r| !r.rows().is_empty());
        self.data = Some(opened);
        self.hold = true;
        self.agents.update(reading.as_ref(), cx);
        match (&self.table, reading) {
            (Some((table, _)), Some(reading)) => {
                if !Arc::ptr_eq(&table.read(cx).delegate().0, &reading) {
                    table.update(cx, |state, cx| publish(state, reading, cx));
                }
            }
            (_, None) => self.table = None,
            _ => {}
        }
        self.follow_selection(cx);
    }

    /// Show the details of the process that is selected now, and select it
    /// among the agents if it is one.
    fn follow_selection(&mut self, cx: &mut Context<Projects>) {
        self.show_selected(cx);
        self.agents.agree(self.selected.as_ref().map(|s| s.key), cx);
    }

    fn show_selected(&mut self, cx: &mut Context<Projects>) {
        let process = self.table.as_ref().and_then(|(table, _)| {
            let table = table.read(cx);
            let row = table.delegate().0.rows().get(table.selected_row()?)?;
            Some(row.process.clone())
        });
        if let (Some(selected), Some(process)) = (&self.selected, &process)
            && selected.describes(process)
        {
            return;
        }
        if self.selected.is_none() && process.is_none() {
            return;
        }
        // Values shown before are hidden again. That needs no words of its
        // own, but the next time they are shown does.
        if matches!(self.feedback, Feedback::Values { .. }) {
            self.feedback = Feedback::Silent;
        }
        self.command_scroll.set_offset(point(px(0.), px(0.)));
        let before = self.selected.as_ref().map(|selected| selected.key);
        self.selected = process.as_ref().map(Selected::new);
        if let (Some(process), Some((table, _))) = (&process, &self.table)
            && before != Some(process.key())
        {
            // The details take room from the table. Keep the row in view.
            let table = table.read(cx);
            if let Some(row) = table.selected_row() {
                let list = &table.vertical_scroll_handle;
                list.scroll_to_item(row, ScrollStrategy::Nearest);
            }
            self.reveal = true;
        }
        cx.notify();
    }

    fn toggle_values(&mut self) {
        if let Some(selected) = self.selected.as_mut().filter(|s| s.hides()) {
            selected.shown = !selected.shown;
            let shown = selected.shown;
            self.feedback = Feedback::Values { shown };
            self.command_scroll.set_offset(point(px(0.), px(0.)));
        }
    }

    pub(super) fn focus_handles(&self, cx: &App) -> Vec<FocusHandle> {
        let mut handles = vec![self.back.clone(), self.shell.tabs().clone()];
        if self.shell.shown() {
            handles.extend(self.shell.focus_handles(cx));
            return handles;
        }
        handles.extend(self.agents.focus_handle(cx));
        if let Some((table, _)) = &self.table {
            handles.push(table.focus_handle(cx));
        }
        if let Some(selected) = &self.selected {
            handles.push(self.command.clone());
            if selected.hides() {
                handles.push(self.values.clone());
            }
        }
        handles
    }

    /// Where focus goes when the control that had it is gone.
    pub(super) fn fallback(&self, cx: &App) -> FocusHandle {
        match &self.table {
            _ if self.shell.shown() => self.shell.fallback(cx),
            Some((table, _)) => table.focus_handle(cx),
            None => self.back.clone(),
        }
    }

    /// Bring a part of the page into view that has just got focus.
    fn show_focus(&mut self, item: usize, page: &ScrollHandle) {
        self.shows_focus = true;
        page.scroll_to_item(item);
    }

    /// Where the top of the process table must stay while what is above it
    /// changes: the owner has scrolled the page to read it or the details. In
    /// the agents they read those, until they scroll past their start.
    fn held(&mut self, page: &ScrollHandle, window: &Window, cx: &App) -> Option<Pixels> {
        let shows_focus = std::mem::take(&mut self.shows_focus);
        if !std::mem::take(&mut self.hold) || shows_focus || self.table.is_none() {
            return None;
        }
        let view = page.bounds().top() - page.offset().y;
        let table = page.bounds_for_item(self.table_item)?;
        let agents = page.bounds_for_item(agents::SECTION)?;
        let scrolled = page.offset().y < px(0.);
        let reads = agents.top() < view || (scrolled && !self.agents.is_focused(window, cx));
        reads.then(|| table.top() - view)
    }

    fn announcement(&mut self, state: String) -> String {
        if self.said.as_ref() != Some(&state) {
            self.first = self.said.is_none();
            self.said = Some(state.clone());
            self.feedback = Feedback::State;
        }
        match self.feedback {
            Feedback::State if self.first => {
                let project = or_dash(&visible(&self.key.0));
                format!("{} in project {project}. {state}", self.title())
            }
            Feedback::State => state,
            Feedback::Values { shown: true } => "Hidden values shown".into(),
            Feedback::Values { shown: false } => "Values hidden".into(),
            Feedback::Silent => String::new(),
        }
    }
}

/// The state in words. Without a current one from the product, a lost
/// connection explains itself.
pub(super) fn describe(
    data: &Opened,
    connection: Connection,
    status: &panel::Status,
    p: Palette,
) -> Notice {
    let failed: Tone = p.denied.into();
    let live = connection == Connection::Live;
    let mut state = data.state;
    // The runtime reports an outage before the instance does.
    if state == ReadingState::Live && !live {
        state = ReadingState::NotCurrent(Missing::Interrupted);
    }
    match state {
        ReadingState::Gone => notice(
            failed,
            IconName::CircleX,
            "This instance no longer exists",
            "It was deleted or renamed. A new instance with the same name can be opened from the list.",
        ),
        ReadingState::BadName => notice(
            failed,
            IconName::CircleX,
            "This instance cannot be watched",
            "The live channel of Macus does not accept this name.",
        ),
        _ if !live && data.reading.is_none() => {
            notice(status.tone, status.icon, status.connection, status.message)
        }
        ReadingState::Waiting => notice(
            p.live.into(),
            IconName::Info,
            "Waiting for the first reading",
            "Macus has not sent the processes yet.",
        ),
        ReadingState::Live => notice(
            p.current.into(),
            IconName::CircleCheck,
            "Live processes",
            "",
        ),
        ReadingState::NotRunning => {
            let status = data.instance.as_ref().map(|i| instances::cell(i, 3));
            let status = status.filter(|status| status != MISSING);
            let status = status.map_or_else(String::new, |s| format!("Its status is {s}. "));
            let body = format!("{status}Macus reads only running instances.");
            notice(
                Tone::neutral(p),
                IconName::Info,
                "The instance is not running",
                &body,
            )
        }
        ReadingState::NoShell => notice(
            failed,
            IconName::CircleX,
            "Macus cannot read the processes",
            "The image has no sh, which Macus needs. Processes can still be running in the instance.",
        ),
        ReadingState::NotCurrent(why) => {
            let title = if data.reading.is_some() {
                "Last known processes"
            } else {
                "No current reading"
            };
            notice(p.stale.into(), IconName::ClockAlert, title, reason(why))
        }
    }
}

pub(super) fn reason(why: Missing) -> &'static str {
    match why {
        Missing::AgentSilent => {
            "The virtual machine's agent does not answer. The machine may still be starting, or it has no Incus agent."
        }
        Missing::Closed => "Incus is closed to clients, for example during an upgrade.",
        Missing::TooLarge => "The process list is larger than Macus can read.",
        Missing::Busy => {
            "Macus already watches eight instances, the most it can. The app tries again."
        }
        Missing::Interrupted => "Reading was interrupted. The app tries again.",
        Missing::Incompatible => {
            "The versions of this app and Macus do not match. Check the installed versions."
        }
    }
}

/// Since when a reading is not current.
pub(super) fn not_current(since: SystemTime) -> Option<String> {
    let since = since.duration_since(UNIX_EPOCH).ok()?;
    Some(format!(
        "Not current since {} UTC.",
        utc(since.as_secs() as i64)
    ))
}

/// The summary: each fact's name and value.
pub(super) fn facts(
    listed: &Instance,
    current: bool,
    reading: Option<&Reading>,
) -> [(&'static str, String); 7] {
    let list = |column| instances::cell(listed, column);
    let mut status = list(3);
    if !current && status != MISSING {
        status.push_str(" (last known)");
    }
    let started = reading.and_then(Reading::started_at);
    let resources = reading.map(Reading::resources).unwrap_or_default();
    let percent = resources
        .cpu_percent
        .map(|percent| format!("{percent:.1}%"));
    let cpu = match (percent, resources.cpus) {
        (percent, None) => percent.unwrap_or_else(|| MISSING.into()),
        (percent, Some(cpus)) => {
            let unit = if cpus == 1 { "CPU" } else { "CPUs" };
            format!("{} of {cpus} {unit}", percent.as_deref().unwrap_or(MISSING))
        }
    };
    let used = resources.memory_used().map(bytes);
    let memory = match resources.memory_total {
        None => MISSING.into(),
        Some(total) => format!("{} of {}", used.as_deref().unwrap_or(MISSING), bytes(total)),
    };
    [
        ("Project", list(1)),
        ("Type", list(2)),
        ("Status", status),
        ("Image", list(4)),
        ("Started (UTC)", started.map_or_else(|| MISSING.into(), utc)),
        ("CPU", cpu),
        ("Memory", memory),
    ]
}

fn addresses(reading: Option<&Reading>) -> String {
    let Some(reading) = reading.filter(|r| !r.addresses().is_empty()) else {
        return MISSING.into();
    };
    let mut shown: Vec<_> = reading
        .addresses()
        .iter()
        .map(|address| match &address.interface {
            Some(interface) => format!("{} ({})", visible(&address.address), visible(interface)),
            None => visible(&address.address),
        })
        .collect();
    if reading.more_addresses() > 0 {
        shown.push(format!("{} more", count(reading.more_addresses() as u64)));
    }
    shown.join(", ")
}

/// How many processes there are, and whether all are listed.
fn total(reading: &Reading) -> String {
    let (listed, total) = (reading.rows().len() as u64, reading.total());
    match total {
        _ if total > listed => format!(
            "{} of {} processes. The rest are not listed.",
            count(listed),
            count(total)
        ),
        1 => "1 process".into(),
        _ => format!("{} processes", count(total)),
    }
}

fn record() -> gpui_kit::Div {
    div()
        .font_family(crate::fonts::RECORDS)
        .font_features(gpui_kit::FontFeatures::disable_ligatures())
        .text_size(px(theme::RECORD))
}

/// A small label above its value.
fn labeled(label: &'static str, value: impl IntoElement, p: Palette) -> gpui_kit::Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .child(
            div()
                .text_size(px(theme::SMALL))
                .text_color(rgb(p.secondary))
                .child(label),
        )
        .child(value)
}

fn fact(label: &'static str, value: String, p: Palette) -> impl IntoElement {
    let shown = div().text_size(px(theme::RECORD)).line_clamp(2);
    labeled(label, shown.child(value.clone()), p)
        .id(label)
        .debug_selector(|| format!("instance-{label}"))
        .role(Role::Group)
        .aria_label(format!("{label}: {value}"))
}

impl Projects {
    /// Open the instance in this row of the project.
    #[cfg(test)]
    pub(super) fn open_instance(
        &mut self,
        row: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(instance) = self.instances.row(row) {
            self.open_listed(instance, window, cx);
        }
    }

    /// Open an instance of the list and read it from now on.
    pub(super) fn open_listed(
        &mut self,
        instance: Arc<Instance>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(open) = self.instances.open() else {
            return;
        };
        self.scroll.set_offset(Default::default());
        let beside = self.instances.beside.take();
        self.follow_panel();
        self.instances.choose(&instance.project);
        cx.emit(project::Ask::Inside);
        let mut opened = Open::new(instance, window, cx);
        open(Some(opened.key().clone()));
        // The product goes on with the reading that the details showed.
        let same = beside.filter(|beside| beside.key() == opened.key());
        if let Some(data) = same.and_then(Beside::into_data) {
            opened.answered = true;
            opened.update(data, cx);
        }
        self.instances.opened = Some(opened);
        cx.notify();
    }

    /// Go back to the list. The page selects the same instance again and
    /// takes focus back, if it has rows.
    pub(super) fn close_instance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.asks_to_leave(shell::Leave::Back, window, cx) {
            return;
        }
        let Some(opened) = self.instances.close() else {
            return;
        };
        self.scroll.set_offset(Default::default());
        self.instances.come_back(&opened);
        window.focus(&self.entry, cx);
        cx.notify();
    }

    pub(super) fn instance_view(
        &mut self,
        status: &panel::Status,
        clock: fn() -> SystemTime,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(gpui_kit::AnyElement, String)> {
        self.instances.opened.as_ref()?;
        let p = palette(cx);
        let connection = self.connection;
        let current = self
            .instances
            .data
            .clone()
            .and_then(|data| known(connection, data))
            .is_some_and(|data| data.state == InstanceState::Current);
        let (buttons, action) = self.action_bar(cx);
        let tabs = self.instance_tabs(window, cx);
        let open = self.instances.opened.as_mut()?;
        // The way back is in the bar above.
        let controls = (tabs.is_some() || buttons.is_some()).then(|| {
            div()
                .flex()
                .flex_wrap()
                .flex_shrink_0()
                .items_center()
                .gap(px(theme::GAP))
                .children(tabs)
                .children(buttons)
        });
        // One part of the page, so that the others keep their places.
        let top = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(theme::GAP))
            .children(controls)
            .children(action);
        if open.shell.shown() {
            return self.terminal_view(top, window, cx);
        }
        let mut announcement = String::new();
        let mut body = None;
        let mut runs = false;
        // The first answer after opening or showing the view is on its way.
        if let Some(data) = open.data.clone() {
            let notice = describe(&data, connection, status, p);
            announcement = open.announcement(notice.words());
            runs = data.state != ReadingState::Gone;
            body = Some((data, notice));
        }
        let reading = open.data.as_ref().and_then(|data| data.reading.clone());
        let live = connection == Connection::Live
            && (open.data.as_ref()).is_some_and(|data| data.state == ReadingState::Live);
        let agents = open.agents_section(live, clock, window, cx);
        let current = current && open.data.as_ref().is_none_or(|data| data.listed);
        let facts = facts(&open.listed, current, reading.as_deref());
        let mut page = div()
            .id("instance-panel")
            .debug_selector(|| "instance-panel".into())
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
            .child(top)
            .child(
                div()
                    .debug_selector(|| "instance-summary".into())
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .gap_2()
                    .child(
                        div()
                            .grid()
                            .grid_cols(4)
                            .gap_x(px(theme::GAP))
                            .gap_y_2()
                            .children(facts.map(|(label, value)| fact(label, value, p))),
                    )
                    .child({
                        let addresses = addresses(reading.as_deref());
                        labeled("Addresses", record().child(addresses.clone()), p)
                            .id("Addresses")
                            .debug_selector(|| "instance-Addresses".into())
                            .role(Role::Group)
                            .aria_label(format!("Addresses: {addresses}"))
                    })
                    .when(runs, |s| {
                        // Low enough that the smallest window has room for the
                        // whole list of agents.
                        s.child(
                            text("instance-script", SCRIPT, p)
                                .text_size(px(theme::SMALL))
                                .line_height(px(16.)),
                        )
                    }),
            );
        if let Some((data, notice)) = body {
            let since = data
                .since
                .filter(|_| reading.is_some())
                .and_then(not_current);
            page = page.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(heading(&notice))
                            .children(
                                reading
                                    .as_ref()
                                    .map(|r| text("instance-count", &total(r), p)),
                            ),
                    )
                    .when(!notice.body.is_empty(), |s| {
                        let mut body = notice.body.clone();
                        if let Some(since) = since {
                            body = format!("{body} {since}");
                        }
                        s.child(text("instance-reason", &body, p))
                    }),
            );
        }
        let held = open.held(&self.scroll, window, cx);
        let mark = agents::SECTION + usize::from(agents.is_some());
        // A reading without processes has no agents either, and says so.
        page = page.children(agents);
        if let Some(reading) = reading.filter(|r| !r.rows().is_empty()) {
            // The page can scroll to one of its parts, but not to a place in
            // it. This part takes no room and marks the place to hold.
            let place = held.unwrap_or_default();
            let marker = div().h_0().flex_shrink_0().mt(-place);
            page = page.child(marker.mb(place - px(theme::GAP)));
            if held.is_some() {
                self.scroll.scroll_to_top_of_item(mark);
            }
            open.table_item = mark + 1;
            page = page
                .child(open.process_table(reading, window, cx))
                .children(open.details(window, p, cx));
            if std::mem::take(&mut open.reveal) {
                self.scroll.scroll_to_bottom();
            }
        }
        Some((page.into_any_element(), open.shell.beside(announcement, p)))
    }
}

impl Open {
    fn process_table(
        &mut self,
        reading: Arc<Reading>,
        window: &mut Window,
        cx: &mut Context<Projects>,
    ) -> impl IntoElement + use<> {
        let (table, _) = self.table.get_or_insert_with(|| {
            let table = cx.new(|cx| {
                TableState::new(Processes(reading), window, cx)
                    .loop_selection(false)
                    .col_selectable(false)
            });
            let selection = cx.subscribe(&table, |this, _, event: &TableEvent, cx| {
                if matches!(event, TableEvent::SelectRow(_) | TableEvent::ClearSelection)
                    && let Some(open) = &mut this.instances.opened
                {
                    open.follow_selection(cx);
                }
            });
            let focus = cx.on_focus(&table.focus_handle(cx), window, |this, _, cx| {
                if let Some(open) = &mut this.instances.opened {
                    open.show_focus(open.table_item, &this.scroll);
                }
                cx.notify();
            });
            (table, [selection, focus])
        });
        let ring = theme::focus_ring(&table.focus_handle(cx), window, cx);
        div()
            .debug_selector(|| "processes".into())
            .relative()
            .flex_1()
            .flex_shrink_0()
            .min_h(px(TABLE))
            .min_w_0()
            .overflow_hidden()
            .child(
                DataTable::new(table)
                    .accessibility_label("Processes")
                    // This container would clip Kit's ring.
                    .focus_ring(false)
                    .stripe(true),
            )
            .children(ring)
    }

    fn details(
        &self,
        window: &mut Window,
        p: Palette,
        cx: &mut Context<Projects>,
    ) -> Option<impl IntoElement + use<>> {
        let selected = self.selected.as_ref()?;
        let reading = self.data.as_ref()?.reading.as_ref()?;
        let process = &reading.find(selected.key)?.process;
        let name = cell(process, 0);
        let place = format!(
            "PID {} · State: {} · Parent: {}",
            process.pid,
            activity(&process.state),
            parent(reading, process)
        );
        let (directory, directory_label) = selected
            .directory()
            .unwrap_or_else(|| (MISSING.into(), MISSING.into()));
        let (command, command_label) = match selected.command() {
            (text, _) if text.is_empty() => {
                let none = "This process has no command line.";
                (none.to_owned(), none.to_owned())
            }
            given => given,
        };
        let label = if selected.shown {
            "Hide values"
        } else {
            "Show hidden values"
        };
        let button = selected.hides().then(|| {
            div()
                .debug_selector(|| "hidden-values".into())
                .flex_shrink_0()
                .child(
                    Button::new("hidden-values")
                        .label(label)
                        .small()
                        .outline()
                        .track_focus(&self.values)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(open) = &mut this.instances.opened {
                                open.toggle_values();
                                cx.notify();
                            }
                        })),
                )
        });
        let ring = theme::focus_ring(&self.command, window, cx);
        let scroll = self.command_scroll.clone();
        let cut = selected.details.may_be_cut().then(|| {
            text(
                "process-cut",
                "Macus sends at most 4 KiB of a command line, so the end may be missing.",
                p,
            )
            .text_size(px(theme::SMALL))
        });
        Some(
            panel::group("process-details", p).child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_x_2()
                            .child(
                                div()
                                    .id("process-name")
                                    .role(Role::Heading)
                                    .aria_level(3)
                                    .aria_label(name.clone())
                                    .max_w_full()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name),
                            )
                            .child(text("process-place", &place, p)),
                    )
                    .child(
                        labeled("Working directory", record().child(directory), p)
                            .id("process-directory")
                            .debug_selector(|| "process-directory".into())
                            .role(Role::Group)
                            .aria_label(format!("Working directory: {directory_label}")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(theme::SMALL))
                                    .text_color(rgb(p.secondary))
                                    .child("Command line"),
                            )
                            .children(button),
                    )
                    .child(
                        div()
                            .relative()
                            .debug_selector(|| "process-command".into())
                            .child(
                                record()
                                    .id("process-command")
                                    .role(Role::Group)
                                    .aria_label(format!("Command line: {command_label}"))
                                    .track_focus(&self.command)
                                    .max_h(px(COMMAND))
                                    .overflow_y_scroll()
                                    .track_scroll(&self.command_scroll)
                                    .on_key_down(move |event, _, cx| {
                                        if scroll_by_key(&scroll, event) {
                                            cx.stop_propagation();
                                            cx.refresh_windows();
                                        }
                                    })
                                    .px_2()
                                    .py_1()
                                    .rounded(px(theme::CONTROL_RADIUS))
                                    .border_1()
                                    .border_color(rgb(p.divider))
                                    .child(command),
                            )
                            .children(ring),
                    )
                    .children(cut)
                    .child(
                        text("process-redaction", selected.note(), p).text_size(px(theme::SMALL)),
                    ),
            ),
        )
    }
}

/// Scroll a focused box that has more text than it shows.
fn scroll_by_key(scroll: &ScrollHandle, event: &KeyDownEvent) -> bool {
    const LINE: f32 = 20.;
    let bottom = -scroll.max_offset().y;
    let page = scroll.bounds().size.height - px(LINE);
    let y = scroll.offset().y;
    let y = match event.keystroke.key.as_str() {
        "up" => y + px(LINE),
        "down" => y - px(LINE),
        "pageup" => y + page,
        "pagedown" => y - page,
        "home" => px(0.),
        "end" => bottom,
        _ => return false,
    };
    scroll.set_offset(point(px(0.), y.clamp(bottom, px(0.))));
    true
}

#[cfg(test)]
#[path = "instance_tests.rs"]
pub(crate) mod tests;
