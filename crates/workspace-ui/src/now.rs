//! Now, the first page of Macus: whether it works, what the owner can do, and
//! every instance and every agent with access. It says only what the app
//! knows.
use super::*;
use crate::{
    access::{UNDO, describe, reason},
    omacus::when,
    parts::{Action, NoticeLine, StateLabel, text},
    project::restriction,
    ready::{agent_name, day},
    rows::Rows,
    status::{Meaning, State},
    step::bring_into_view,
};
use gpui_kit::{
    AnyElement, App, Div, ElementId, SharedString, Stateful, WeakEntity,
    assets::IconName,
    component::{Icon, WindowExt},
    relative,
};
use jiff::tz::TimeZone;
use observation::{
    Instance, InstanceKey, InstanceRows, InstanceState, Stale,
    pairing::{Access, Agent, Standing},
    visible,
};
use std::{sync::Arc, time::SystemTime};

const CONNECT: &str = "Connect the app to see your instances.";
/// The height of one instance or agent.
const ROW: f32 = 50.;
/// Beside the heading and the lists.
const SIDE: f32 = 24.;
/// The lists stand side by side from this width of the page on.
const WIDE: f32 = 1000.;
/// The text beside the picture that comes here later.
const HELLO: f32 = 340.;
/// The sentence below the heading ends before the picture begins.
const SENTENCE: f32 = 236.;

/// What the page keeps between drawings.
pub(super) struct Page {
    /// Of the one main button, whatever it does.
    main: FocusHandle,
    /// **Connect an agent** in the bar, and in the list without agents.
    pub(super) connect_agent: FocusHandle,
    invite: FocusHandle,
    instances: FocusHandle,
    agents: FocusHandle,
    /// Where the arrow keys are in each list. The place helps when the
    /// instance is gone.
    instance: Option<(usize, InstanceKey)>,
    agent: Option<Agent>,
    /// Scroll to the row with the focus.
    follow: bool,
    /// Tells the adapter to try the connection now.
    pub(super) again: Option<Box<dyn Fn()>>,
}

impl Page {
    pub(super) fn new(cx: &mut Context<Workspace>) -> Self {
        let handle = || cx.focus_handle().tab_stop(true);
        Self {
            main: handle(),
            connect_agent: handle(),
            invite: handle(),
            instances: handle(),
            agents: handle(),
            instance: None,
            agent: None,
            follow: false,
            again: None,
        }
    }

    /// The owner opens the page, so its lists start at the top.
    pub(super) fn opened(&mut self) {
        self.instance = None;
        self.agent = None;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Main {
    /// To workloads. True while it is under way.
    Connect(bool),
    Create,
    Again,
}

/// What the page says and offers in one state.
struct Saying {
    heading: &'static str,
    /// The sentence can count instances. It is then not announced again with
    /// every change.
    sentence: String,
    counts: bool,
    main: Option<Main>,
    /// What access to workloads means, or why there is none.
    access: Option<parts::Notice>,
    /// The way back from the access.
    undo: bool,
    rows: InstanceRows,
    more: bool,
    /// The rows are last known. The words say since when.
    stale: Option<String>,
}

fn running(instance: &Instance) -> bool {
    matches!(instance.status.as_str(), "Running" | "Ready")
}

fn count(rows: &InstanceRows, more: bool) -> String {
    let all = rows.len();
    let some = rows.iter().filter(|row| running(row)).count();
    match (some, all) {
        (0, 1) => "Your one instance is not running.".into(),
        (1, 1) => "Your one instance is running.".into(),
        (0, _) if !more => format!("None of your {all} instances is running."),
        (some, _) => {
            let first = if more { "the first " } else { "" };
            let verb = if some == 1 { "is" } else { "are" };
            format!("{some} of {first}{all} instances {verb} running.")
        }
    }
}

/// The state of an instance in a word, with what it means.
fn state(instance: &Instance, making: bool, stale: Option<&str>) -> StateLabel {
    let word = visible(&instance.status);
    let word = match word.trim() {
        "" => "Unknown",
        word => word,
    };
    if let Some(at) = stale {
        return StateLabel::new(Meaning::Stale, format!("{word}{at}"));
    }
    if making {
        return StateLabel::new(Meaning::Progress, "Creating");
    }
    let meaning = match word {
        "Running" | "Ready" => Meaning::Healthy,
        "Starting" | "Stopping" | "Aborting" | "Freezing" | "Thawed" => Meaning::Progress,
        "Error" => Meaning::Failed,
        _ => Meaning::Neutral,
    };
    StateLabel::new(meaning, word.to_owned())
}

fn words(instance: &Instance, making: bool, stale: Option<&str>) -> String {
    let status = match (making && stale.is_none(), visible(&instance.status)) {
        (true, _) => "Creating".to_owned(),
        (false, status) if status.trim().is_empty() => "Unknown".to_owned(),
        (false, status) => status,
    };
    let (name, project) = (visible(&instance.name), visible(&instance.project));
    format!("{name}, {project}, {status}{}", stale.unwrap_or_default())
}

/// The access of an agent in one line.
fn allowed(standing: Standing) -> String {
    let Standing::HasAccess {
        access, expires, ..
    } = standing
    else {
        return String::new();
    };
    let can = match access {
        Access::LookOnly => "Can only look",
        Access::Changes => "Can make changes",
    };
    match day(expires, TimeZone::system()) {
        Some(day) => format!("{can}. Access ends {day}."),
        None => format!("{can}."),
    }
}

/// What the rows of one list have in common in a drawing.
#[derive(Clone)]
struct Look {
    focus: FocusHandle,
    scroll: gpui_kit::ScrollHandle,
    at: usize,
    follow: bool,
    grey: bool,
}

impl Look {
    #[allow(clippy::too_many_arguments)]
    fn row(
        &self,
        index: usize,
        id: impl Into<ElementId>,
        icon: IconName,
        title: SharedString,
        small: SharedString,
        label: Option<StateLabel>,
        window: &Window,
        cx: &App,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let ink = if self.grey { p.secondary } else { p.text };
        let cut = |text: SharedString| div().truncate().child(text);
        div()
            .id(id)
            .relative()
            .flex()
            .items_center()
            .w_full()
            .h(px(ROW))
            .gap(px(12.))
            .px(px(10.))
            .rounded(px(10.))
            .cursor_default()
            .role(Role::Button)
            .hover(|s| s.bg(rgb(p.hover)))
            .when(self.at == index, |s| {
                s.track_focus(&self.focus)
                    .children(
                        theme::focus_ring(&self.focus, window, cx).map(|r| r.rounded(px(10.))),
                    )
                    // Both lists scroll the same page, so only the one in use may move it.
                    .when(self.follow && self.focus.is_focused(window), |s| {
                        s.child(bring_into_view(&self.scroll))
                    })
            })
            .child(
                Icon::new(icon)
                    .size(px(16.))
                    .flex_shrink_0()
                    .text_color(rgb(ink)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        cut(title)
                            .text_size(px(theme::CONTROL))
                            .line_height(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(ink)),
                    )
                    .child(
                        cut(small)
                            .text_size(px(theme::RECORD))
                            .line_height(px(18.))
                            .text_color(rgb(p.secondary)),
                    ),
            )
            // A long state leaves half of the row to the name.
            .children(label.map(|label| {
                let half = div().flex().justify_end().flex_shrink_0();
                half.max_w(relative(0.5)).child(label)
            }))
    }
}

/// The name of a list, and the list.
fn list(id: &'static str, name: SharedString, p: Palette, rows: impl IntoElement) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::Group)
        .aria_label(name.clone())
        .flex()
        .flex_col()
        .flex_shrink_0()
        .min_w_0()
        .child(
            div()
                .id(SharedString::from(format!("{id}-title")))
                .debug_selector(|| format!("{id}-title"))
                .role(Role::Heading)
                .aria_level(2)
                .aria_label(name.clone())
                .px(px(10.))
                .pb(px(6.))
                .text_size(px(theme::SMALL))
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.secondary))
                .child(name),
        )
        .child(rows)
}

impl Workspace {
    /// Offer to try the connection again at once. It must not start, stop or
    /// change anything. Without this call there is no **Try Again**.
    pub fn offer_try_again(&mut self, again: impl Fn() + 'static, cx: &mut Context<Self>) {
        self.first.again = Some(Box::new(again));
        cx.notify();
    }

    fn saying(&self, status: &panel::Status, cx: &App) -> Saying {
        let state = State::of(&self.observation);
        let projects = self.projects.read(cx);
        let data = projects.list().filter(|_| self.offers_instances);
        let mut saying = Saying {
            heading: state.heading(),
            sentence: String::new(),
            counts: false,
            main: None,
            access: None,
            undo: false,
            rows: Default::default(),
            more: data.as_ref().is_some_and(|data| data.more),
            stale: None,
        };
        if state != State::Ready {
            let known = data.filter(|data| !data.rows.is_empty());
            match (known, self.observation.stale()) {
                (Some(data), Some(Stale::Lost(at))) => {
                    let at = self.lost_at(at);
                    saying.sentence = format!(
                        "This is what it looked like{at}. Work may still be going on inside."
                    );
                    saying.rows = data.rows;
                    saying.stale = Some(at);
                }
                // The app looks again after it ended the connection itself.
                (Some(data), Some(Stale::Rechecking)) => {
                    saying.sentence = self.told(status);
                    saying.rows = data.rows;
                    saying.stale = Some(String::new());
                }
                _ => saying.sentence = self.told(status),
            }
            let helps = matches!(state, State::Lost | State::Offline);
            saying.main = (helps && self.first.again.is_some()).then_some(Main::Again);
            return saying;
        }
        if !self.offers_instances {
            saying.sentence = self.told(status);
            return saying;
        }
        let state = data.as_ref().map(|data| data.state);
        let connecting = state == Some(InstanceState::Connecting);
        match (data, state) {
            (Some(data), Some(InstanceState::Current)) if data.rows.is_empty() => {
                saying.heading = "Nothing here yet";
                saying.sentence =
                    "Create an instance, or connect an agent and let it create one.".into();
                saying.main = projects.can_create().then_some(Main::Create);
            }
            (Some(data), Some(InstanceState::Current)) => {
                saying.sentence = count(&data.rows, data.more);
                saying.counts = true;
                saying.rows = data.rows;
            }
            (Some(data), Some(InstanceState::NotCurrent(why))) => {
                saying.sentence = reason(why).into();
                saying.rows = data.rows;
                saying.stale = Some(String::new());
            }
            (Some(data), Some(_)) if connecting || projects.instances.can_connect() => {
                saying.sentence = CONNECT.into();
                saying.access = Some(describe(&data, palette(cx)));
                saying.undo = data.state == InstanceState::NotConnected;
                saying.main = Some(Main::Connect(connecting));
            }
            _ => saying.sentence = "Waiting for your instances.".into(),
        }
        saying
    }

    /// What the state means, with what the product says about it.
    fn told(&self, status: &panel::Status) -> String {
        let explanation = self.explanation(status);
        // While Macus is ready, a line of its own says what is not.
        match self.is_ready() || self.detail.is_empty() {
            true => explanation.into(),
            false => format!("{explanation} {}.", self.detail.trim_end_matches('.')),
        }
    }

    /// " at 10:48". Empty if that is not known.
    fn lost_at(&self, at: SystemTime) -> String {
        let now = jiff::Timestamp::try_from((self.clock)()).ok();
        let now = now.map(|now| now.to_zoned_datetime(TimeZone::system()));
        now.map(|now| when(at, &now)).unwrap_or_default()
    }

    /// What can have the focus on the page.
    pub(super) fn first_handles(&self, cx: &App) -> Vec<FocusHandle> {
        let p = palette(cx);
        let saying = self.saying(&panel::Status::new(&self.observation, p), cx);
        let first = &self.first;
        let mut handles = self.projects.read(cx).line_handles();
        if saying.main.is_some() {
            handles.push(first.main.clone());
        }
        if self.can_connect_agent() {
            handles.push(first.connect_agent.clone());
        }
        if !saying.rows.is_empty() {
            handles.push(first.instances.clone());
        }
        match self.agents_with_access(cx).is_empty() {
            false => handles.push(first.agents.clone()),
            true if self.invites(cx) => handles.push(first.invite.clone()),
            true => {}
        }
        handles
    }

    /// Macus said that no agent has access.
    fn invites(&self, cx: &App) -> bool {
        matches!(self.agents(cx), Some(ready::Known::Grants(_)))
            && self.is_ready()
            && self.agents_with_access(cx).is_empty()
    }

    fn press_main(&mut self, main: Main, window: &mut Window, cx: &mut Context<Self>) {
        match main {
            Main::Connect(_) => self
                .projects
                .update(cx, |projects, cx| projects.connect(cx)),
            Main::Create => self
                .projects
                .update(cx, |projects, cx| projects.open_form(None, window, cx)),
            Main::Again => {
                if let Some(again) = &self.first.again {
                    again();
                }
            }
        }
    }

    fn open_row(&mut self, instance: Arc<Instance>, window: &mut Window, cx: &mut Context<Self>) {
        // An open question comes first.
        if !window.has_active_dialog(cx) {
            self.projects.update(cx, |projects, cx| {
                projects.open_listed(instance, window, cx)
            });
        }
    }

    /// Move in the list that has the focus.
    fn move_in_lists(&mut self, key: &str, window: &Window, cx: &mut Context<Self>) -> bool {
        let to = |at: usize, len: usize| match key {
            "up" => Some(at.saturating_sub(1)),
            "down" => Some((at + 1).min(len - 1)),
            "home" => Some(0),
            "end" => Some(len - 1),
            _ => None,
        };
        let moved = if self.first.instances.is_focused(window) {
            let data = self.projects.read(cx).list();
            let rows = data.map(|data| data.rows).unwrap_or_default();
            let at = self.at_instance(&rows);
            let to = (!rows.is_empty()).then(|| to(at, rows.len())).flatten();
            to.map(|to| self.first.instance = Some((to, rows[to].key())))
        } else if self.first.agents.is_focused(window) {
            let agents = self.agents_with_access(cx);
            let at = self.at_agent(&agents);
            let to = (!agents.is_empty()).then(|| to(at, agents.len())).flatten();
            to.map(|to| self.first.agent = Some(agents[to].0))
        } else {
            None
        };
        self.first.follow = moved.is_some();
        if moved.is_some() {
            cx.notify();
        }
        moved.is_some()
    }

    fn at_instance(&self, rows: &InstanceRows) -> usize {
        let Some((at, key)) = &self.first.instance else {
            return 0;
        };
        // Usually it has not moved.
        match rows.get(*at) {
            Some(row) if row.key() == *key => *at,
            _ => rows
                .iter()
                .position(|row| row.key() == *key)
                .unwrap_or((*at).min(rows.len().saturating_sub(1))),
        }
    }

    fn at_agent(&self, agents: &[(Agent, Standing)]) -> usize {
        let at = agents
            .iter()
            .position(|(agent, _)| Some(*agent) == self.first.agent);
        at.unwrap_or(0)
    }

    /// The page and what the live region says.
    pub(super) fn first_page(
        &mut self,
        status: &panel::Status,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, String) {
        let p = palette(cx);
        let saying = self.saying(status, cx);
        let follow = std::mem::take(&mut self.first.follow);
        // Rows can move. Remember where this one is now.
        let at = self.at_instance(&saying.rows);
        if let Some((place, _)) = &mut self.first.instance {
            *place = at;
        }
        let mut said = saying.heading.to_owned();
        if !saying.counts {
            said = format!("{said}. {}", saying.sentence);
        }
        if let Some(access) = &saying.access {
            said = format!("{said} {}", access.words());
        }
        let main = saying.main.map(|main| self.main_button(main, cx));
        let hello = div()
            .debug_selector(|| "hello".into())
            .flex()
            .flex_col()
            .flex_shrink_0()
            .items_start()
            .gap(px(6.))
            .max_w(px(HELLO))
            .mt(px(8.))
            .child(
                div()
                    .id("situation")
                    .debug_selector(|| "situation".into())
                    .role(Role::Heading)
                    .aria_level(1)
                    .aria_label(saying.heading)
                    .text_size(px(26.))
                    .line_height(px(31.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(saying.heading),
            )
            .child(
                div()
                    .id("situation-sentence")
                    .debug_selector(|| "situation-sentence".into())
                    .role(Role::Group)
                    .aria_label(saying.sentence.clone())
                    .max_w(px(SENTENCE))
                    .text_color(rgb(p.secondary))
                    .line_height(px(20.))
                    .child(saying.sentence.clone()),
            );
        // The button stands below what it does.
        let (hello, access) = match &saying.access {
            None => (
                hello.children(main.map(|main| div().mt(px(8.)).child(main))),
                None,
            ),
            Some(notice) => {
                let undo = saying.undo.then(|| text("instances-undo", UNDO, p));
                let card = panel::group("instances-state", p).child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap_2()
                        .child(parts::heading(notice))
                        .child(text("instances-reason", &notice.body, p))
                        .children(undo)
                        .children(main),
                );
                (
                    hello,
                    Some(div().max_w(px(640.)).flex_shrink_0().child(card)),
                )
            }
        };
        let page = div()
            .id("workspace-panel")
            .debug_selector(|| "now".into())
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(SIDE))
            .pb(px(theme::PAGE))
            .gap(px(theme::PAGE))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if !event.keystroke.modifiers.modified()
                    && this.move_in_lists(&event.keystroke.key, window, cx)
                {
                    cx.stop_propagation();
                }
            }))
            .child(hello)
            .children(access)
            .children(self.notices(cx))
            .children(self.lists(saying, follow, window, cx))
            .into_any_element();
        (page, said)
    }

    fn main_button(&self, main: Main, cx: &mut Context<Self>) -> AnyElement {
        let (id, label, disabled) = match main {
            Main::Connect(connecting) => ("connect-workloads", "Connect to workloads", connecting),
            Main::Create => ("create-instance", "Create instance", false),
            Main::Again => ("try-again", "Try Again", false),
        };
        let button = Action::new(id, label, &self.first.main)
            .primary()
            .disabled(disabled)
            .on_press(cx.listener(move |this, _, window, cx| this.press_main(main, window, cx)));
        match main {
            Main::Again => button.icon(icons::REFRESH),
            _ => button,
        }
        .into_any_element()
    }

    /// Each in one line. None covers the heading or a list.
    fn notices(&self, cx: &mut Context<Self>) -> Option<Div> {
        let location = self.check.location().and_then(|at| at.warning());
        let location = location.map(|warning| {
            let title = "Move Macus to Applications";
            NoticeLine::new("location-warning", Meaning::Stale, title, warning)
                .icon(icons::WARNING)
                .into_any_element()
        });
        let removal = self.removal().map(|message| {
            NoticeLine::new("removed", Meaning::Neutral, "This page is gone", message)
                .icon(icons::NOTE)
                .into_any_element()
        });
        let busy = self.is_ready() && self.restricted;
        let restriction = busy.then(|| restriction(&self.detail));
        let lines = self.projects.update(cx, |projects, cx| projects.lines(cx));
        let all: Vec<_> = [removal, location, restriction]
            .into_iter()
            .flatten()
            .chain(lines)
            .collect();
        (!all.is_empty()).then(|| {
            div()
                .debug_selector(|| "notices".into())
                .flex()
                .flex_col()
                .flex_shrink_0()
                .gap(px(theme::GAP))
                .children(all)
        })
    }

    fn lists(
        &self,
        saying: Saying,
        follow: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let p = palette(cx);
        let wide = window.viewport_size().width - px(sidebar::WIDTH) >= px(WIDE);
        let more = saying.more && !saying.rows.is_empty();
        let more = more.then(|| text("instances-more", &instances::more(), p).px(px(10.)));
        let instances = (!saying.rows.is_empty())
            .then(|| self.instance_list(saying, follow, cx).children(more));
        let agents = self.agent_list(follow, window, cx);
        if instances.is_none() && agents.is_none() {
            return None;
        }
        // Alone, a list takes the width that it has beside the other one.
        let column = |list| match wide {
            true => div().flex_1().min_w_0().child(list),
            false => div().w_full().flex_shrink_0().child(list),
        };
        let empty = |none: bool| (wide && none).then(|| div().flex_1());
        let (no_instances, no_agents) = (instances.is_none(), agents.is_none());
        Some(
            div()
                .debug_selector(|| "lists".into())
                .flex()
                .flex_shrink_0()
                .when(!wide, |s| s.flex_col().gap(px(theme::PAGE)))
                .when(wide, |s| s.items_start().gap(px(28.)))
                .children(instances.map(column))
                .children(agents.map(column))
                .children(empty(no_instances))
                .children(empty(no_agents)),
        )
    }

    fn instance_list(&self, saying: Saying, follow: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        let Saying { rows, stale, .. } = saying;
        let name = match &stale {
            Some(at) => format!("Last known{at}"),
            None => "Instances".into(),
        };
        let making = self.projects.read(cx).list().and_then(|data| data.making);
        let at = self.at_instance(&rows);
        let look = Look {
            focus: self.first.instances.clone(),
            scroll: self.scroll.clone(),
            at,
            follow,
            grey: stale.is_some(),
        };
        let view = cx.weak_entity();
        let drawn = Rows::new(rows.len(), ROW, move |index, window, cx| {
            let instance = rows[index].clone();
            let making = making.as_ref() == Some(&instance.key());
            let stale = stale.as_deref();
            let label = state(&instance, making, stale);
            let spoken = words(&instance, making, stale);
            let id = SharedString::from(format!("row-{}/{}", instance.project, instance.name));
            let selector = id.to_string();
            let (title, small) = (visible(&instance.name), visible(&instance.project));
            let icon = icons::INSTANCE;
            let row = look.row(
                index,
                id,
                icon,
                title.into(),
                small.into(),
                Some(label),
                window,
                cx,
            );
            let view: WeakEntity<Workspace> = view.clone();
            row.debug_selector(move || selector)
                .aria_label(spoken)
                .on_click(move |_, window, cx| {
                    let _ = view.update(cx, |view, cx| {
                        view.first.instance = Some((index, instance.key()));
                        view.open_row(instance.clone(), window, cx)
                    });
                })
                .into_any_element()
        })
        .keep(Some(at));
        list("instances", name.into(), p, drawn)
    }

    fn agent_list(
        &self,
        follow: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let p = palette(cx);
        let agents = self.agents_with_access(cx);
        if agents.is_empty() {
            return self.invites(cx).then(|| {
                let connect = Action::new("invite-agent", "Connect an agent", &self.first.invite)
                    .on_press(cx.listener(|this, _, window, cx| this.connect_agent(window, cx)));
                let none = div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(theme::GAP))
                    .px(px(10.))
                    .pt(px(6.))
                    .child(text("no-agents", "No agent has access yet.", p))
                    .child(connect);
                list("agents", "Agents".into(), p, none)
            });
        }
        let look = Look {
            focus: self.first.agents.clone(),
            scroll: self.scroll.clone(),
            at: self.at_agent(&agents),
            follow,
            grey: !self.is_ready(),
        };
        let rows = agents.iter().enumerate().map(|(index, (agent, standing))| {
            let (agent, name, access) = (*agent, agent_name(*agent), allowed(*standing));
            let id = SharedString::from(format!("row-agent-{}", agent as usize));
            let selector = id.to_string();
            let title = name.into();
            look.row(
                index,
                id,
                icons::AGENT,
                title,
                access.clone().into(),
                None,
                window,
                cx,
            )
            .debug_selector(move || selector)
            .aria_label(format!("{name}, {access}"))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.first.agent = Some(agent);
                this.manage_agent(agent, window, cx)
            }))
        });
        let rows = div().flex().flex_col().children(rows);
        Some(list("agents", "Agents".into(), p, rows))
    }
}

#[cfg(test)]
#[path = "now_tests.rs"]
mod tests;
