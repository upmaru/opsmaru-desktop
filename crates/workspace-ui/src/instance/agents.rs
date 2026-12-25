//! The coding agents of an open instance, in a table above its processes.
//! Both tables share one selected process. Nothing here says what an agent
//! does, because a process list cannot prove it.
use super::*;
use observation::{Agent, AgentRow};

const COLUMNS: [(&str, f32); 6] = [
    ("Agent", 104.),
    ("Folder", 182.),
    ("Age", 104.),
    ("CPU time", 108.),
    ("Memory", 88.),
    ("Processes below", 116.),
];
/// The table scrolls beyond these rows.
const ROWS: usize = 4;
/// Where the section is among the parts of the page.
pub(super) const SECTION: usize = 3;
const MINUTE: Duration = Duration::from_secs(60);
const CURRENT: &str = "Found by program name. A listed agent's process exists. The app cannot tell whether it is working or waiting.";
const LAST: &str = "Found by program name. A listed agent's process existed at the last reading. The app cannot tell whether it was working or waiting.";

/// How long ago something started, or a dash if its clock and this one differ.
fn age(started_at: Option<i64>, now: Option<i64>) -> String {
    let (Some(started_at), Some(now)) = (started_at, now) else {
        return MISSING.into();
    };
    let seconds = now.saturating_sub(started_at);
    if seconds < -60 {
        return MISSING.into();
    }
    let minutes = seconds / 60;
    let (days, hours) = (minutes / 1_440, minutes / 60 % 24);
    if minutes < 1 {
        "Under 1 min".into()
    } else if days > 0 {
        format!("{days} d {hours} h")
    } else if hours > 0 {
        format!("{hours} h {} min", minutes % 60)
    } else {
        format!("{minutes} min")
    }
}

/// The agents the app looks for, as in a sentence.
fn known_agents() -> String {
    let [first @ .., last] = &Agent::ALL.map(Agent::name);
    format!("{} and {last}", first.join(", "))
}

struct Agents {
    reading: Arc<Reading>,
    /// The time that ages count to, in seconds since 1970.
    now: Option<i64>,
}

impl Agents {
    fn get(&self, row: usize) -> Option<(&AgentRow, &Process)> {
        let agent = self.reading.agents().get(row)?;
        Some((agent, &self.reading.rows()[agent.row].process))
    }

    /// Each as drawn and as assistive technology reads it.
    fn cell(&self, row: usize, column: usize) -> Option<(String, String)> {
        let (agent, process) = self.get(row)?;
        let text = match column {
            0 => agent.agent.name().into(),
            1 => {
                let folder = agent.folder.as_ref();
                return Some(folder.map_or_else(
                    || (MISSING.into(), MISSING.into()),
                    |folder| (or_dash(folder.text()), or_dash(folder.spoken())),
                ));
            }
            2 => age(process.started_at, self.now),
            3 => duration(process.cpu_seconds),
            4 => bytes(process.memory),
            _ => count(agent.below as u64),
        };
        Some((text.clone(), text))
    }
}

impl Follows for Agents {
    fn reading(&self) -> &Arc<Reading> {
        &self.reading
    }
    fn replace(&mut self, reading: Arc<Reading>) {
        self.reading = reading;
    }
    fn key(reading: &Reading, row: usize) -> Option<ProcessKey> {
        let agent = reading.agents().get(row)?;
        Some(reading.rows()[agent.row].process.key())
    }
}

impl TableDelegate for Agents {
    fn columns_count(&self, _: &App) -> usize {
        COLUMNS.len()
    }
    fn rows_count(&self, _: &App) -> usize {
        self.reading.agents().len()
    }
    fn column(&self, i: usize, _: &App) -> Column {
        let (name, width) = COLUMNS[i];
        Column::new(name, name).width(px(width))
    }
    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        Some(self.cell(row, col)?.1.into())
    }
    /// Figures and the age stay in the cells, so that a new reading or minute
    /// does not repeat the selected row.
    fn row_label(&self, row: usize, _: &App) -> Option<SharedString> {
        let (agent, process) = self.get(row)?;
        let place = match &agent.folder {
            Some(folder) => format!(" in {}", or_dash(folder.spoken())),
            None => ", folder not known".into(),
        };
        let label = format!(
            "{}{place}, PID {}, agent {} of {}",
            agent.agent.name(),
            process.pid,
            row + 1,
            self.reading.agents().len()
        );
        Some(label.into())
    }
    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let text = self.cell(row, col).map(|(text, _)| text);
        let text = record()
            .debug_selector(|| format!("agent-cell-{row}-{col}"))
            .truncate()
            // The end of a folder names the project.
            .when(col == 1, |s| s.text_ellipsis_start())
            .children(text);
        div().child(text)
    }
}

type Table = Entity<TableState<Agents>>;

/// The section of the page. It has a table only while there are agents.
#[derive(Default)]
pub(super) struct Section {
    table: Option<(Table, [Subscription; 2])>,
    /// The agent selected here when both tables last agreed. The owner has
    /// changed the selection in this table if it differs.
    agreed: Option<ProcessKey>,
    now: Option<i64>,
    /// Ages grow while it runs.
    minutes: Option<Task<()>>,
}

impl Section {
    pub(super) fn focus_handle(&self, cx: &App) -> Option<FocusHandle> {
        let (table, _) = self.table.as_ref()?;
        Some(table.focus_handle(cx))
    }

    pub(super) fn is_focused(&self, window: &Window, cx: &App) -> bool {
        let handle = self.focus_handle(cx);
        handle.is_some_and(|handle| handle.is_focused(window))
    }

    pub(super) fn update(&mut self, reading: Option<&Arc<Reading>>, cx: &mut Context<Workspace>) {
        match (&self.table, reading.filter(|r| !r.agents().is_empty())) {
            (Some((table, _)), Some(reading)) => {
                if !Arc::ptr_eq(&table.read(cx).delegate().reading, reading) {
                    let reading = reading.clone();
                    table.update(cx, |state, cx| publish(state, reading, cx));
                }
            }
            (_, None) => self.table = None,
            _ => {}
        }
    }

    fn selected(&self, cx: &App) -> Option<ProcessKey> {
        let state = self.table.as_ref()?.0.read(cx);
        Agents::key(&state.delegate().reading, state.selected_row()?)
    }

    /// Select the process here too if it is an agent, or else nothing.
    pub(super) fn agree(&mut self, process: Option<ProcessKey>, cx: &mut Context<Workspace>) {
        let Some((table, _)) = &self.table else {
            self.agreed = None;
            return;
        };
        self.agreed = table.update(cx, |state, cx| {
            let row = process.and_then(|key| Agents::row(&state.delegate().reading, key));
            if row != state.selected_row() {
                match row {
                    Some(row) => {
                        state.set_selected_row(row, cx);
                        let list = &state.vertical_scroll_handle;
                        list.scroll_to_item(row, ScrollStrategy::Nearest);
                    }
                    None => state.clear_selection(cx),
                }
            }
            process.filter(|_| row.is_some())
        });
    }

    /// Set the time that ages count to. It stops with the reading.
    fn count_to(
        &mut self,
        current: bool,
        since: Option<SystemTime>,
        clock: fn() -> SystemTime,
        cx: &mut Context<Workspace>,
    ) {
        let time = if current { Some(clock()) } else { since };
        let seconds = |time: SystemTime| time.duration_since(UNIX_EPOCH).ok();
        // The connection can be lost before the instance says since when.
        // The time before that stays.
        if let Some(time) = time {
            self.now = seconds(time).map(|time| time.as_secs() as i64);
        }
        if !current || self.table.is_none() {
            self.minutes = None;
        } else if self.minutes.is_none() {
            self.minutes = Some(cx.spawn(async move |view, cx| {
                loop {
                    cx.background_executor().timer(MINUTE).await;
                    // Drawing the page counts anew.
                    if view.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
            }));
        }
    }
}

impl Open {
    /// The owner changed the selection among the agents. The tree follows and
    /// shows the agent with its children below it.
    fn follow_agents(&mut self, cx: &mut Context<Workspace>) {
        let key = self.agents.selected(cx);
        if key == self.agents.agreed {
            return;
        }
        self.agents.agreed = key;
        if let Some((table, _)) = &self.table {
            table.update(cx, |state, cx| {
                let row = key.and_then(|key| Processes::row(state.delegate().reading(), key));
                match row {
                    Some(row) => state.set_selected_row(row, cx),
                    None => state.clear_selection(cx),
                }
            });
        }
        self.follow_selection(cx);
        // The page stays where it is, so that the list stays in view.
        self.reveal = false;
        self.show_in_tree(cx);
    }

    fn show_in_tree(&self, cx: &mut Context<Workspace>) {
        if let Some((table, _)) = &self.table {
            table.update(cx, |state, cx| {
                if let Some(row) = state.selected_row() {
                    state.scroll_to_row(row, cx);
                }
            });
        }
    }

    /// Continue in the tree at the selected agent.
    pub(crate) fn go_to_process(&self, window: &mut Window, cx: &mut Context<Workspace>) {
        if self.agents.agreed.is_some()
            && let Some((table, _)) = &self.table
        {
            window.focus(&table.focus_handle(cx), cx);
            self.show_in_tree(cx);
        }
    }

    pub(crate) fn agents_focused(&self, window: &Window, cx: &App) -> bool {
        self.agents.is_focused(window, cx)
    }

    /// Escape among the agents clears a selection in the tree too, before it
    /// goes back to the list. True if there was one.
    pub(crate) fn clear_from_agents(
        &mut self,
        window: &Window,
        cx: &mut Context<Workspace>,
    ) -> bool {
        let clears = self.selected.is_some() && self.agents.is_focused(window, cx);
        if clears && let Some((table, _)) = &self.table {
            table.update(cx, |state, cx| state.clear_selection(cx));
        }
        clears
    }

    /// The section above the process tree, or none without a reading.
    pub(super) fn agents_section(
        &mut self,
        current: bool,
        clock: fn() -> SystemTime,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Option<impl IntoElement + use<>> {
        let data = self.data.as_ref();
        let since = data.and_then(|data| data.since);
        let reading = data.and_then(|data| data.reading.clone());
        let found = reading.as_ref().map_or(0, |r| r.agents().len());
        if let Some(reading) = reading.as_ref().filter(|_| found > 0) {
            self.agents_table(reading.clone(), window, cx);
        }
        self.agents.count_to(current, since, clock, cx);
        let reading = reading?;
        // An old reading cannot say that there are none now.
        if !current && found == 0 {
            return None;
        }
        let p = palette(cx);
        let title = match (found, current) {
            (0, _) => "No known agents",
            (_, true) => "Agents",
            (_, false) => "Last known agents",
        };
        let mut note = match (found, current) {
            (0, _) => format!(
                "The app looks for {}. Others are only in the process list.",
                known_agents()
            ),
            (_, true) => CURRENT.into(),
            (_, false) => LAST.into(),
        };
        let listed = reading.rows().len() as u64;
        if reading.total() > listed {
            let listed = count(listed);
            note.push_str(&format!(
                " Only the {listed} listed processes were checked."
            ));
        }
        let number = (found > 0).then(|| match found {
            1 => "1 agent".to_owned(),
            n => format!("{} agents", count(n as u64)),
        });
        let now = self.agents.now;
        let table = self.agents.table.as_ref().map(|(table, _)| {
            // The page is being drawn, and the table with it.
            table.update(cx, |state, _| state.delegate_mut().now = now);
            let ring = theme::focus_ring(&table.focus_handle(cx), window, cx);
            // The header, the rows and the border around them.
            let rows = (found.min(ROWS) + 1) as f32;
            let height = Size::default().table_row_height() * rows + px(2.);
            div()
                .debug_selector(|| "agents".into())
                .relative()
                .mt_1()
                .h(height)
                .flex_shrink_0()
                .min_w_0()
                .overflow_hidden()
                .child(
                    DataTable::new(table)
                        .accessibility_label("Agents")
                        // This container would clip Kit's ring.
                        .focus_ring(false)
                        .stripe(true),
                )
                .children(ring)
        });
        Some(
            div()
                .debug_selector(|| "agents-section".into())
                .flex()
                .flex_col()
                .flex_shrink_0()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .id("agents-title")
                                .role(Role::Heading)
                                .aria_level(3)
                                .aria_label(title)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .children(number.map(|number| text("agents-count", &number, p))),
                )
                .child(text("agents-note", &note, p).text_size(px(theme::SMALL)))
                .children(table),
        )
    }

    fn agents_table(
        &mut self,
        reading: Arc<Reading>,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        if self.agents.table.is_some() {
            return;
        }
        let table = cx.new(|cx| {
            TableState::new(Agents { reading, now: None }, window, cx)
                .loop_selection(false)
                .col_selectable(false)
        });
        let events = cx.subscribe_in(&table, window, |this, _, event: &TableEvent, window, cx| {
            let Some(open) = &mut this.instances.opened else {
                return;
            };
            match event {
                TableEvent::SelectRow(_) | TableEvent::ClearSelection => open.follow_agents(cx),
                TableEvent::DoubleClickedRow(_) => {
                    open.follow_agents(cx);
                    open.go_to_process(window, cx);
                }
                _ => {}
            }
        });
        let focus = cx.on_focus(&table.focus_handle(cx), window, |this, window, cx| {
            // A click leaves the page where it is.
            if window.last_input_was_keyboard()
                && let Some(open) = &mut this.instances.opened
            {
                open.show_focus(SECTION, &this.scroll);
                cx.notify();
            }
        });
        self.agents.table = Some((table, [events, focus]));
        // The selected process can have become an agent.
        self.agents.agree(self.selected.as_ref().map(|s| s.key), cx);
    }
}

#[cfg(test)]
#[path = "agents_tests.rs"]
mod tests;
