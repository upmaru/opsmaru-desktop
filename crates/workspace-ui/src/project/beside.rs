//! The details of the selected instance, beside the tiles or the list. They
//! follow the one selection of the page and end with it. The product reads the
//! instance once the selection rests. An action asks here before anything is
//! sent.
use super::*;
use crate::{
    actions::{Dialog, Offer},
    parts::{Action, DetailsPanel, Fact, FactList, Notice, notice, text},
    scroll::bring_into_view,
    status::Meaning,
};
use gpui_kit::{MouseButton, MouseDownEvent, assets::IconName, component::Icon};
use observation::{InstanceRows, Missing, NoShell, ReadingState};
use std::{collections::BTreeMap, sync::Arc};
use tiles::Condition;

/// What the bar of the memory adds to its row. Without a bar the room stays,
/// so that the first reading moves no button.
const BAR: f32 = 12.;

/// The instance whose details show.
pub(crate) struct Beside {
    key: InstanceKey,
    /// As in the last list that had it.
    listed: Arc<Instance>,
    /// What the product says about it.
    data: Option<Opened>,
    /// It was removed. The details stay until the owner goes on.
    gone: bool,
    /// The owner selected it with the last press, or with a key after that.
    fresh: bool,
    scroll: ScrollHandle,
    /// The button that had the focus when this was drawn, and what was asked.
    focused: Option<(FocusHandle, String)>,
}

impl Beside {
    fn new(listed: Arc<Instance>, fresh: bool) -> Self {
        Self {
            key: listed.key(),
            listed,
            data: None,
            gone: false,
            fresh,
            scroll: ScrollHandle::new(),
            focused: None,
        }
    }

    pub(crate) fn key(&self) -> &InstanceKey {
        &self.key
    }

    pub(crate) fn listed(&self) -> &Instance {
        &self.listed
    }

    pub(crate) fn is_gone(&self) -> bool {
        self.gone
    }

    /// For the page of the same instance, which goes on with it.
    pub(crate) fn into_data(self) -> Option<Opened> {
        self.data.filter(|_| !self.gone)
    }

    /// Of a live reading.
    pub(crate) fn processes(&self) -> Option<u64> {
        let data = self.data.as_ref()?;
        let live = data.state == ReadingState::Live;
        data.reading.as_ref().filter(|_| live).map(|r| r.total())
    }

    /// What the product says, or will say first.
    fn state(&self) -> Opened {
        self.data.clone().unwrap_or_else(|| Opened {
            key: self.key.clone(),
            state: match self.listed.status.as_str() {
                "Running" => ReadingState::Waiting,
                _ => ReadingState::NotRunning,
            },
            instance: Some(self.listed.clone()),
            listed: true,
            reading: None,
            since: None,
        })
    }
}

/// Says each thing about the details once, between what the page says. It is
/// silent when that no longer holds, so that the page is not said again.
#[derive(Default)]
pub(crate) struct Words {
    page: String,
    step: Option<String>,
    said: String,
}

impl Words {
    fn say(&mut self, page: String, step: Option<String>) -> String {
        if step.is_some() && self.step != step {
            self.said = step.clone().unwrap_or_default();
        } else if self.page != page {
            self.said = page.clone();
        } else if self.step != step {
            self.said.clear();
        }
        (self.page, self.step) = (page, step);
        self.said.clone()
    }

    /// The details spoke last.
    pub(crate) fn speaks(&self) -> bool {
        self.step.as_ref() == Some(&self.said)
    }
}

impl instances::List {
    /// The details, while the page shows them.
    pub(crate) fn beside(&self) -> Option<&Beside> {
        let beside = self.beside.as_ref()?;
        (self.shows_rows() || beside.gone).then_some(beside)
    }

    /// Tell the product whose details show.
    fn select(&self, instance: Option<InstanceKey>) {
        if let Some(select) = &self.on_select {
            select(instance);
        }
    }

    /// Close the details, if they are open. The reading ends.
    pub(crate) fn put_aside(&mut self) -> bool {
        let had = self.beside.take().is_some();
        if had {
            self.select(None);
        }
        had
    }

    /// Follow the instance in these rows of the project. `whole` if they are
    /// current and all of them.
    pub(crate) fn follow_rows(&mut self, rows: &InstanceRows, whole: bool) {
        let Some(beside) = self.beside.as_mut().filter(|beside| !beside.gone) else {
            return;
        };
        let at = match self.cursor.selected() {
            // The owner can have gone on already.
            Some(at) if rows.get(at).is_none_or(|row| row.key() != beside.key) => return,
            Some(at) => Some(at),
            // The window was hidden, or the instance is gone.
            None => rows.iter().position(|row| row.key() == beside.key),
        };
        match at {
            Some(at) => {
                beside.listed = rows[at].clone();
                self.cursor.go(at, rows, true);
            }
            None => beside.gone = whole,
        }
    }

    /// Take what the product says about the instance.
    pub(crate) fn follow_beside(&mut self, opened: Option<Opened>) {
        let Some(beside) = &mut self.beside else {
            return;
        };
        // An answer about another one was sent before the product knew of this.
        let Some(opened) = opened.filter(|opened| opened.key == beside.key) else {
            return;
        };
        if let Some(instance) = &opened.instance {
            beside.listed = instance.clone();
        }
        if opened.state == ReadingState::Gone {
            beside.gone = true;
            self.cursor.let_go();
        }
        beside.data = Some(opened);
    }

    /// Nobody sees the window. Drop what was read, but keep the selection.
    pub(crate) fn hide_beside(&mut self) {
        if let Some(beside) = &mut self.beside {
            beside.data = None;
        }
    }
}

impl Projects {
    /// Show the details of the instance that is selected now. `fresh` if the
    /// owner selected it, and did not come back to it.
    pub(crate) fn follow_selection(&mut self, data: &Instances, fresh: bool) {
        let whole = data.state == InstanceState::Current && !data.more;
        let list = &mut self.instances;
        list.follow_rows(&data.rows, whole);
        let row = list.cursor.selected().and_then(|at| data.rows.get(at));
        let Some(row) = row else {
            return;
        };
        let shown = |beside: &Beside| !beside.gone && beside.key == row.key();
        if !list.beside.as_ref().is_some_and(shown) {
            list.beside = Some(Beside::new(row.clone(), fresh));
            list.select(Some(row.key()));
            self.follow_panel();
        }
    }

    /// A confirmation in the details goes with them. Nothing is sent.
    pub(crate) fn follow_panel(&mut self) {
        let beside = self.instances.beside.as_ref();
        let key = beside.filter(|b| !b.gone).map(|beside| &beside.key);
        let stays = |dialog: &Dialog| !dialog.is_inline() || key == Some(&dialog.key);
        if !self.board.dialog.as_ref().is_none_or(stays) {
            self.withdraw_action();
        }
    }

    /// Escape lets go of the selection, and the details close.
    pub(crate) fn deselect(&mut self) -> bool {
        let had = self.instances.deselect();
        self.follow_panel();
        had
    }

    /// The second press of a double click is for the instance that the first
    /// one selected. The details opened between them and moved the others.
    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(beside) = &mut self.instances.beside else {
            return;
        };
        if event.button != MouseButton::Left {
            return;
        }
        let fresh = std::mem::take(&mut beside.fresh);
        if event.click_count == 2 && fresh && !beside.gone {
            let instance = beside.listed.clone();
            cx.stop_propagation();
            self.open_listed(instance, window, cx);
        }
    }

    /// The buttons that the details show, in their order.
    pub(crate) fn panel_handles(&self) -> Vec<FocusHandle> {
        let Some(beside) = self.instances.beside() else {
            return Vec::new();
        };
        if let Some(dialog) = self.board.inline() {
            return dialog.handles().to_vec();
        }
        if beside.gone {
            return Vec::new();
        }
        let [terminal, open] = &self.instances.panel;
        let terminal = self.shells.offered.then(|| terminal.clone());
        terminal.into_iter().chain([open.clone()]).collect()
    }

    /// The page with the details of the instance or of the project at its
    /// right, and what the live region says.
    pub(crate) fn with_panel(
        &mut self,
        page: AnyElement,
        said: String,
        facts: &Facts,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, String) {
        let (page, said) = self.with_agents(page, said, facts, window, cx);
        let panel = self.panel(facts, window, cx);
        let (panel, step) = match panel.or_else(|| self.project_details(window, cx)) {
            Some((panel, step)) => (Some(panel), step),
            None => (None, None),
        };
        let said = self.instances.words.say(said, step);
        let page = div()
            .id("project-page")
            .flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .capture_any_mouse_down(cx.listener(Self::press))
            .child(page)
            .children(panel);
        (page.into_any_element(), said)
    }

    /// The details, and what is new about them for the live region.
    fn panel(
        &mut self,
        facts: &Facts,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<(AnyElement, Option<String>)> {
        let p = palette(cx);
        let list = self
            .list()
            .map_or(InstanceState::Waiting, |list| list.state);
        let handles = self.handles(cx);
        let beside = self.instances.beside()?;
        let (listed, gone) = (beside.listed.clone(), beside.gone);
        let scroll = beside.scroll.clone();
        // A button that has just got the focus comes into view, also when the
        // words above it have changed.
        let asked = self.board.inline().and_then(|dialog| self.asked(dialog));
        let focused = handles.into_iter().find(|h| h.is_focused(window));
        let focused = focused.map(|focus| (focus, asked.unwrap_or_default()));
        let reveal = focused.clone().filter(|_| beside.focused != focused);
        let reveal = reveal.map(|(focus, _)| focus);
        let place = |focus: &FocusHandle, action: Action| {
            div()
                .relative()
                .flex_shrink_0()
                .max_w_full()
                .child(action)
                .when(reveal.as_ref() == Some(focus), |s| {
                    s.child(bring_into_view(&scroll))
                })
                .into_any_element()
        };

        let name = instances::cell(&listed, 0);
        let data = beside.state();
        let status = panel::Status::new(&facts.observation, p);
        let state = match gone {
            true => Some(notice(
                p.denied.into(),
                Meaning::Failed.icon(),
                "This instance no longer exists",
                "It was deleted or renamed. A new instance with the same name can be opened from the list.",
            )),
            false => reading_notice(&data, self.connection, &status, p),
        };
        let mut panel = DetailsPanel::new(name.clone(), &scroll);
        if !gone {
            let past = list != InstanceState::Current;
            let condition = Condition::of(&listed, self.is_making(&listed), past);
            panel = panel
                .state(condition.label())
                .child(facts_list(&listed, &data));
        }

        let question = self.question(&place, p, cx);
        // Without a question of its own the list says why it is not current.
        let mut step = (list == InstanceState::Current)
            .then_some(state.as_ref())
            .flatten()
            .filter(|_| gone || is_trouble(data.state))
            .map(|state| format!("{name}. {}", state.words()));
        if let Some((question, words)) = question {
            step = words;
            panel = panel.child(question);
        } else {
            if !gone {
                // The words below the buttons say it.
                let stopped =
                    data.state == ReadingState::NotRunning && self.connection == Connection::Live;
                panel = panel.child(self.panel_buttons(&listed, (list, stopped), &place, p, cx));
            }
            panel = panel.children(state.map(|state| {
                let since = data.since.filter(|_| data.reading.is_some());
                let since = since.and_then(instance::not_current);
                let lines = [Some(state.body.clone()), since].into_iter().flatten();
                let title = state.title();
                note("panel-reading", state.tone, state.icon, title, lines, p)
            }));
        }
        if let Some(beside) = &mut self.instances.beside {
            beside.focused = focused;
        }
        Some((panel.into_any_element(), step))
    }

    /// **Open terminal**, **Open** and the actions, with why they cannot be
    /// used and what became of the last one. `stopped` if the details already
    /// say that the instance is not running.
    fn panel_buttons(
        &self,
        listed: &Arc<Instance>,
        (list, stopped): (InstanceState, bool),
        place: &impl Fn(&FocusHandle, Action) -> AnyElement,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let who = actions::who(&listed.key(), true);
        let [terminal, open] = &self.instances.panel;
        let no_shell = self.no_shell().filter(|_| self.shells.offered);
        let to_terminal = self.shells.offered.then(|| {
            let instance = listed.clone();
            // The button itself has the reason for assistive technology.
            let name = match &no_shell {
                Some((_, why)) => format!("Open terminal of {who}. {why}"),
                None => format!("Open terminal of {who}"),
            };
            let action = Action::new("open-terminal", "Open terminal", terminal)
                .name(name)
                .icon(icons::TERMINAL)
                .disabled(no_shell.is_some())
                .on_press(cx.listener(move |this, _, window, cx| {
                    this.open_terminal(instance.clone(), window, cx)
                }));
            place(terminal, action)
        });
        let instance = listed.clone();
        let to_page = Action::new("open-instance", "Open", open)
            .name(format!("Open {who}"))
            .on_press(cx.listener(move |this, _, window, cx| {
                this.open_listed(instance.clone(), window, cx)
            }));
        let Offer { buttons, why, line } = self.panel_offer(cx);
        // The same reason shows once.
        let no_shell = no_shell.filter(|(shell, _)| match shell {
            NoShell::NotRunning => !stopped,
            shell => !why
                .as_ref()
                .is_some_and(|why| actions::explains(why, *shell, list)),
        });
        let reason = |id, why: &str| {
            text(id, why, p)
                .text_size(px(theme::RECORD))
                .line_height(px(18.))
        };
        let buttons = buttons
            .into_iter()
            .map(|(focus, action)| place(&focus, action));
        let row = || div().flex().flex_shrink_0().flex_wrap().gap(px(8.));
        let line = line.map(|(line, buttons)| {
            let message = line.message.as_ref();
            let message = message.map(|message| format!("Incus says: {}", message.text()));
            let lines = [Some(line.body), message].into_iter().flatten();
            div()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .gap(px(8.))
                .child(note(
                    "action-line",
                    line.tone,
                    line.icon,
                    &line.title,
                    lines,
                    p,
                ))
                .when(!buttons.is_empty(), |s| {
                    let buttons = buttons.into_iter();
                    s.child(row().children(buttons.map(|(focus, action)| place(&focus, action))))
                })
        });
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(12.))
            .child(
                row()
                    .children(to_terminal)
                    .child(place(open, to_page))
                    .children(buttons),
            )
            .children(
                no_shell.map(|(_, why)| reason("terminal-reason", &format!("No terminal. {why}"))),
            )
            .children(why.map(|why| reason("action-reason", &why)))
            .children(line)
            .into_any_element()
    }

    /// The confirmation in place of the buttons, and its words once there is
    /// something to decide or to know.
    fn question(
        &self,
        place: &impl Fn(&FocusHandle, Action) -> AnyElement,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Option<(AnyElement, Option<String>)> {
        let dialog = self.board.inline()?;
        let (shown, buttons) = self.inline_question(dialog, cx)?;
        let spoken = (!shown.spoken.is_empty())
            .then(|| format!("{} {}", shown.title, shown.spoken.replace('\n', " ")));
        let lines = shown.body.lines().map(|line| div().child(line.to_owned()));
        let question = div()
            .id("confirmation")
            .debug_selector(|| "confirmation".into())
            .role(Role::Group)
            .aria_label(shown.title.clone())
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(12.))
            .child(
                div()
                    .id("confirmation-title")
                    .role(Role::Heading)
                    .aria_level(3)
                    .aria_label(shown.title.clone())
                    .text_size(px(theme::CONTROL))
                    .line_height(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(shown.title.clone()),
            )
            .child(
                div()
                    .id("confirmation-body")
                    .role(Role::Group)
                    .aria_label(shown.body.clone())
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .text_size(px(theme::RECORD))
                    .line_height(px(18.))
                    .text_color(rgb(p.secondary))
                    .children(lines),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .children(buttons.map(|(focus, action)| place(&focus, action))),
            );
        Some((question.into_any_element(), spoken))
    }
}

/// Something to know about a state that the tile or row does not say.
fn is_trouble(state: ReadingState) -> bool {
    use ReadingState::{BadName, Gone, NoShell, NotCurrent};
    matches!(state, BadName | Gone | NoShell | NotCurrent(_))
}

/// Why the values are missing or not current, or none for a live reading. The
/// details show no processes, so they do not speak of them.
fn reading_notice(
    data: &Opened,
    connection: Connection,
    status: &panel::Status,
    p: Palette,
) -> Option<Notice> {
    let live = connection == Connection::Live;
    let given = instance::describe(data, connection, status, p);
    let again = |title, body: &str| notice(given.tone, given.icon, title, body);
    Some(match data.state {
        ReadingState::Live if live => return None,
        ReadingState::Waiting if live => again("Waiting for the first reading", ""),
        ReadingState::Live | ReadingState::NotCurrent(_) if data.reading.is_some() => {
            let why = match data.state {
                ReadingState::NotCurrent(why) => why,
                _ => Missing::Interrupted,
            };
            again("Last known values", instance::reason(why))
        }
        _ => given,
    })
}

fn facts_list(listed: &Instance, data: &Opened) -> impl IntoElement + use<> {
    let reading = data.reading.as_deref();
    let [kind, image, _, cpu, memory] = instance::facts(listed, reading);
    let first = reading.and_then(|reading| reading.addresses().first());
    let address = first.map(|address| {
        let first = visible(&address.address);
        let reading = reading.map_or(0, |r| r.addresses().len() - 1 + r.more_addresses());
        match reading {
            0 => first,
            more => format!("{first}, {} more", instance::count(more as u64)),
        }
    });
    let agents = reading.map(|reading| {
        let mut found = BTreeMap::new();
        for row in reading.agents() {
            *found.entry(row.agent.name()).or_insert(0) += 1;
        }
        let found = found.into_iter().map(|(name, count)| match count {
            1 => name.to_owned(),
            count => format!("{name} ({count})"),
        });
        match found.collect::<Vec<_>>() {
            found if found.is_empty() => "None found".to_owned(),
            found => found.join(", "),
        }
    });
    let missing = || instance::MISSING.to_owned();
    let share = reading.and_then(instance::memory_share);
    let used = Fact::new(memory.0, memory.1);
    let list = FactList::new([
        Fact::new(kind.0, kind.1),
        Fact::new(image.0, image.1),
        Fact::new("Address", address.unwrap_or_else(missing)).record(),
        Fact::new(cpu.0, cpu.1),
        match share {
            Some(share) => used.share(share),
            None => used,
        },
        Fact::new("Agents", agents.unwrap_or_else(missing)),
    ]);
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .when(share.is_none(), |s| s.pb(px(BAR)))
        .child(list)
}

/// Something to know, below the buttons or on the page of the instance.
pub(crate) fn note(
    id: &'static str,
    tone: panel::Tone,
    icon: IconName,
    title: &str,
    lines: impl IntoIterator<Item = String>,
    p: Palette,
) -> AnyElement {
    let lines: Vec<_> = lines.into_iter().filter(|line| !line.is_empty()).collect();
    let words = actions::sentences([format!("{title}.")].into_iter().chain(lines.clone()));
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::Group)
        .aria_label(words)
        .flex()
        .flex_shrink_0()
        .gap(px(8.))
        .text_size(px(theme::RECORD))
        .line_height(px(18.))
        .child(
            Icon::new(icon)
                .size(px(16.))
                .mt(px(1.))
                .flex_shrink_0()
                .text_color(rgb(tone.text)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.to_owned()),
                )
                .children(
                    lines
                        .into_iter()
                        .map(|line| div().text_color(rgb(p.secondary)).child(line)),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
#[path = "beside_tests.rs"]
mod tests;
