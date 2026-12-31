//! Now, the first page of Macus: whether it works, what the owner can do, and
//! every instance and every agent with access. It says only what the app
//! knows.
use super::*;
use crate::{
    access::{self, UNDO, agent_name, day},
    page::{Ask, Drawn, Facts, PageView},
    parts::{Action, NoticeLine, StateLabel, restriction, text},
    place::Place,
    rows::Rows,
    scene::Scene,
    scroll::bring_into_view,
    status::Meaning,
};
use gpui_kit::{
    AnyElement, App, Div, ElementId, EventEmitter, SharedString, Stateful, WeakEntity,
    assets::IconName,
    component::{Icon, WindowExt},
    relative,
};
use jiff::tz::TimeZone;
use look::{Look, Thing};
use observation::{
    Instance, InstanceKey, InstanceRows,
    pairing::{Access, Agent, Standing},
    visible,
};
use ring::{Laid, Ring};
use saying::{Main, Saying};
use std::{rc::Rc, sync::Arc};
use titlebar::{Control, Group, TitleBar};

mod look;
mod ring;
mod saying;
mod waiting;
pub use waiting::{Asking, WaitingRequest};

/// The height of one instance or agent.
const ROW: f32 = 50.;
/// The title of a list and the space below it.
const TITLE: f32 = 22.;
/// The title of the line of `parts::restriction`.
const RESTRICTED: &str = "Not everything works right now";
/// Beside the heading and the lists.
const SIDE: f32 = 24.;
/// The lists stand side by side from this width of the page on, and the
/// heading beside the ring.
const WIDE: f32 = Scene::WIDE;
/// The text beside the picture.
const HELLO: f32 = 340.;
/// The sentence below the heading ends before the ring begins.
const SENTENCE: f32 = 236.;
/// The same above the picture.
const ABOVE: f32 = 640.;
/// Between the top of the picture and the bar, as in the approved design. The
/// picture is empty there.
const LIFT: f32 = 2.;
/// The lists begin this much before the end of the picture beside a heading.
/// Only the label of an agent is there, and nothing of a list below it.
const TUCK: f32 = 6.;

pub(super) struct Now {
    facts: Rc<Facts>,
    /// What became of an action or a creation, as the page of projects says
    /// it. The page of projects also knows what can have the focus in it.
    lines: Vec<AnyElement>,
    /// Of the main button, one for each thing it can do. Another button in its
    /// place does not get the focus, so a key that is still held or pressed
    /// again never does something that the owner did not choose.
    connect: FocusHandle,
    create: FocusHandle,
    again: FocusHandle,
    review: FocusHandle,
    requests: FocusHandle,
    waiting: waiting::Waiting,
    /// **Connect an agent** in the bar.
    connect_agent: FocusHandle,
    /// The same in the list without agents.
    invite: FocusHandle,
    instances: FocusHandle,
    agents: FocusHandle,
    /// Where the arrow keys are in each list. The place helps when the
    /// instance is gone.
    instance: Option<(usize, InstanceKey)>,
    agent: Option<Agent>,
    /// Scroll to what has the focus.
    follow: bool,
    /// What had it in the last drawing.
    had: Option<FocusHandle>,
    ring: Ring,
    laid: Rc<Laid>,
    /// The small panel, while it is open.
    look: Option<Look>,
    close: FocusHandle,
    /// The button of the panel that leads on.
    go_on: FocusHandle,
}

impl EventEmitter<Ask> for Now {}

/// The state of an instance in a word.
fn word(instance: &Instance, making: bool) -> String {
    if making {
        return "Creating".into();
    }
    match visible(&instance.status).trim() {
        "" => "Unknown".into(),
        word => word.into(),
    }
}

/// The same with what it means.
fn state(instance: &Instance, making: bool, stale: Option<&str>) -> StateLabel {
    if let Some(at) = stale {
        let word = word(instance, false);
        return StateLabel::new(Meaning::Stale, format!("{word}{at}"));
    }
    let word = word(instance, making);
    let meaning = match &*word {
        "Running" | "Ready" => Meaning::Healthy,
        "Creating" | "Starting" | "Stopping" | "Aborting" | "Freezing" | "Thawed" => {
            Meaning::Progress
        }
        "Error" => Meaning::Failed,
        _ => Meaning::Neutral,
    };
    StateLabel::new(meaning, word)
}

fn words(instance: &Instance, making: bool, stale: Option<&str>) -> String {
    let status = word(instance, making && stale.is_none());
    let (name, project) = (visible(&instance.name), visible(&instance.project));
    // The icon and the grey say it to the eye.
    let when = match stale {
        Some("") => ", last known",
        when => when.unwrap_or_default(),
    };
    format!("{name}, {project}, {status}{when}")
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
struct Style {
    focus: FocusHandle,
    scroll: gpui_kit::ScrollHandle,
    at: usize,
    follow: bool,
    grey: bool,
}

impl Style {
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
                .pb(px(TITLE - 16.))
                .text_size(px(theme::SMALL))
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.secondary))
                .child(name),
        )
        .child(rows)
}

impl Now {
    pub(super) fn new(facts: Rc<Facts>, cx: &mut Context<Self>) -> Self {
        let handle = || cx.focus_handle().tab_stop(true);
        Self {
            facts,
            lines: Vec::new(),
            connect: handle(),
            create: handle(),
            again: handle(),
            review: handle(),
            requests: handle(),
            waiting: Default::default(),
            connect_agent: handle(),
            invite: handle(),
            instances: handle(),
            agents: handle(),
            instance: None,
            agent: None,
            follow: false,
            had: None,
            ring: Ring::default(),
            laid: Rc::default(),
            look: None,
            close: handle(),
            go_on: handle(),
        }
    }

    /// For the next drawing.
    pub(super) fn take_lines(&mut self, lines: Vec<AnyElement>) {
        self.lines = lines;
    }

    /// Macus said that no agent has access.
    fn invites(&self) -> bool {
        self.facts.agents_known && self.facts.is_ready() && self.facts.agents.is_empty()
    }

    /// Of everything on the page that can have it.
    fn all_focus(&self) -> impl Iterator<Item = &FocusHandle> {
        let buttons = [&self.connect, &self.create, &self.again, &self.invite];
        buttons
            .into_iter()
            .chain([&self.review, &self.requests, &self.instances, &self.agents])
    }

    fn main_focus(&self, main: Main) -> &FocusHandle {
        match main {
            Main::Connect(_) => &self.connect,
            Main::Create => &self.create,
            Main::Again => &self.again,
            Main::Review => &self.review,
        }
    }

    fn press_main(
        &mut self,
        main: Main,
        review: Option<&waiting::Target>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.emit(match main {
            Main::Connect(_) => Ask::Connect,
            Main::Create => Ask::Go(Place::NewInstance),
            Main::Again => Ask::TryAgain,
            Main::Review => {
                if let Some(target) = review {
                    self.review_press(target, window, cx);
                }
                return;
            }
        });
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
        let moved = if self.requests.is_focused(window) && self.can_review() {
            to(self.waiting.at, self.waiting.rows.len()).map(|at| self.waiting.at = at)
        } else if self.instances.is_focused(window) {
            let data = self.facts.instances.as_ref();
            let rows = data.map(|data| data.rows.clone()).unwrap_or_default();
            let at = self.at_instance(&rows);
            let to = (!rows.is_empty()).then(|| to(at, rows.len())).flatten();
            to.map(|to| self.instance = Some((to, rows[to].key())))
        } else if self.agents.is_focused(window) {
            let agents = &self.facts.agents;
            let at = self.at_agent();
            let to = (!agents.is_empty()).then(|| to(at, agents.len())).flatten();
            let agent = to.map(|to| agents[to].0);
            agent.map(|agent| self.agent = Some(agent))
        } else {
            None
        };
        self.follow = moved.is_some();
        if moved.is_some() {
            cx.notify();
        }
        moved.is_some()
    }

    fn at_instance(&self, rows: &InstanceRows) -> usize {
        let Some((at, key)) = &self.instance else {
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

    fn at_agent(&self) -> usize {
        let mut agents = self.facts.agents.iter();
        let at = agents.position(|(agent, _)| Some(*agent) == self.agent);
        at.unwrap_or(0)
    }

    /// The page and what the live region says.
    fn page(&mut self, window: &Window, cx: &mut Context<Self>) -> (Div, String) {
        let p = palette(cx);
        let now = self.request_time();
        let saying = self.saying(p, now.as_ref());
        self.keep_look(window);
        // Tab goes on to a list that is below the picture and out of view.
        let has = self.all_focus().find(|handle| handle.is_focused(window));
        let has = has.cloned();
        let follow = std::mem::take(&mut self.follow) || has.is_some() && has != self.had;
        // It comes back to the same place when the panel closes.
        if self.look.is_none() {
            self.had = has;
        }
        // Rows can move. Remember where this one is now.
        let at = self.at_instance(&saying.rows);
        if let Some((place, _)) = &mut self.instance {
            *place = at;
        }
        let (notices, news) = self.notices();
        let said = self.announcement(&saying, news, now.as_ref());
        let main = saying.main.map(|main| {
            let button = self.main_button(main, cx);
            let button = self.seen(button, self.main_focus(main), follow, window);
            if main == Main::Review {
                button
                    .id(("review", self.waiting.source))
                    .into_any_element()
            } else {
                button.into_any_element()
            }
        });
        let width = window.viewport_size().width - px(sidebar::WIDTH);
        // A card or a long sentence needs the place of the ring.
        let beside =
            width >= px(WIDE) && saying.access.is_none() && ring::fits_beside(&saying, window);
        let mut scene = self.ring.scene(&self.facts, &saying);
        if saying.main == Some(Main::Review)
            && let Some(first) = self.waiting.rows.first()
        {
            let connected = self
                .facts
                .agents
                .iter()
                .position(|(agent, _)| *agent == first.agent);
            scene = scene.waiting(
                connected,
                agent_name(first.agent),
                saying.heading,
                matches!(first.asking, Asking::Container(_)),
                waiting::tone(cx),
            );
        }
        let agents = scene.agent_places().max(self.facts.agents.len());
        let picture = scene
            .beside(beside)
            .on_more(cx.listener(Self::show_list))
            .on_press(&self.laid.spots, {
                let view = cx.weak_entity();
                move |item, window, cx| {
                    let _ = view.update(cx, |view, cx| view.look_in_picture(item, window, cx));
                }
            });
        let (most, sentence) = match beside {
            true => (HELLO, SENTENCE),
            false => (ABOVE, ABOVE),
        };
        let hello = div()
            .debug_selector(|| "hello".into())
            .relative()
            .child(ring::note(&self.laid, |laid| &laid.hello))
            .flex()
            .flex_col()
            .flex_shrink_0()
            .items_start()
            .gap(px(6.))
            .max_w(px(most))
            .child(
                div()
                    .id("situation")
                    .debug_selector(|| "situation".into())
                    .role(Role::Heading)
                    .aria_level(1)
                    .aria_label(saying.heading)
                    .text_size(px(ring::HEADING[0]))
                    .line_height(px(ring::HEADING[1]))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(saying.heading),
            )
            .child(
                div()
                    .id("situation-sentence")
                    .debug_selector(|| "situation-sentence".into())
                    .role(Role::Group)
                    .aria_label(saying.sentence.clone())
                    .max_w(px(sentence))
                    .text_color(rgb(p.secondary))
                    .line_height(px(ring::LINE))
                    .child(saying.sentence.clone()),
            );
        // The button stands below what it does.
        let (hello, access) = match &saying.access {
            None => (
                hello.children(main.map(|main| div().mt(px(8.)).child(main))),
                None,
            ),
            Some(notice) => {
                let allows = saying.allows.as_ref();
                let allows = allows.map(|allows| text("instances-allows", allows, p));
                let undo = saying.undo.then(|| text("instances-undo", UNDO, p));
                let card = panel::group("instances-state", p).child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap_2()
                        .child(parts::heading(notice))
                        .child(text("instances-reason", &notice.body, p))
                        .children(allows)
                        .children(undo)
                        .children(main),
                );
                (
                    hello,
                    Some(div().max_w(px(640.)).flex_shrink_0().child(card)),
                )
            }
        };
        let height = match beside {
            true => Scene::height_beside(agents),
            false => Scene::height(f32::from(width).min(Scene::WIDTH), agents),
        };
        // It takes the whole width of the page, and stays in the middle.
        let picture = div()
            .debug_selector(|| "picture".into())
            .relative()
            .w_full()
            .max_w(px(Scene::WIDTH))
            .h(px(height))
            .child(ring::note(&self.laid, |laid| &laid.picture))
            .child(picture);
        let picture = div().flex().flex_shrink_0().justify_center().child(picture);
        let first = match beside {
            true => {
                let picture = picture.absolute().top(px(-LIFT));
                vec![
                    div()
                        .relative()
                        .flex_shrink_0()
                        .h(px(height - LIFT - TUCK - theme::PAGE))
                        .child(hello.absolute().left_0().top(px(8.)))
                        .child(picture.left(px(-SIDE)).right(px(-SIDE))),
                ]
                .into_iter()
                .chain(notices.map(|notices| notices.mt(px(TUCK))))
                .collect::<Vec<_>>()
            }
            // The button comes before the picture, also in a small window.
            false => [Some(hello.mt(px(8.))), access, notices]
                .into_iter()
                .flatten()
                .chain([picture.mx(px(-SIDE))])
                .collect(),
        };
        let page = div()
            .id("workspace-panel")
            .debug_selector(|| "now".into())
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.facts.scroll)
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
            .children(first)
            .children(self.request_list(now.as_ref(), follow, window, cx))
            .children(self.lists(&saying, follow, window, cx));
        let look = self.small_panel(&saying, cx);
        let page = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .pt(px(theme::HEADER))
            .child(ring::dots(&self.laid, beside, p))
            .child(page)
            .children(look);
        (page, said)
    }

    /// A button that the page scrolls to when it gets the focus.
    fn seen(&self, button: AnyElement, focus: &FocusHandle, follow: bool, window: &Window) -> Div {
        let follow = follow && focus.is_focused(window);
        let button = div().relative().child(button);
        button.when(follow, |s| s.child(bring_into_view(&self.facts.scroll)))
    }

    fn main_button(&self, main: Main, cx: &mut Context<Self>) -> AnyElement {
        let (id, label, disabled) = match main {
            Main::Connect(connecting) => ("connect-workloads", "Connect to workloads", connecting),
            Main::Create => ("create-instance", "Create instance", false),
            Main::Again => ("try-again", "Try Again", false),
            Main::Review => ("review-request", "Review request", false),
        };
        let review = self
            .waiting
            .rows
            .first()
            .map(|row| self.waiting.target(row));
        let button = Action::new(id, label, self.main_focus(main))
            .primary()
            .disabled(disabled)
            .on_press(cx.listener(move |this, _, window, cx| {
                this.press_main(main, review.as_ref(), window, cx)
            }));
        match main {
            Main::Again => button.icon(icons::REFRESH),
            _ => button,
        }
        .into_any_element()
    }

    /// Each in one line, and what the live region says of them. None covers the
    /// heading or a list. The page of projects says its own lines itself.
    fn notices(&mut self) -> (Option<Div>, Vec<String>) {
        let facts = &self.facts;
        let removal = facts.removal.clone().map(|why| {
            let title = "This page is gone";
            ("removed", Meaning::Neutral, icons::NOTE, title, why)
        });
        let location = facts.location.map(|why| {
            let title = "Move Macus to Applications";
            (
                "location-warning",
                Meaning::Stale,
                icons::WARNING,
                title,
                why.into(),
            )
        });
        let (mut all, mut news) = (Vec::new(), Vec::new());
        for (id, meaning, icon, title, body) in removal.into_iter().chain(location) {
            news.push(format!("{title}. {body}"));
            let line = NoticeLine::new(id, meaning, title, body).icon(icon);
            all.push(line.into_any_element());
        }
        if facts.is_ready() && facts.restricted {
            news.push(format!(
                "{RESTRICTED}. {}.",
                facts.detail.trim_end_matches('.')
            ));
            all.push(restriction(&facts.detail));
        }
        all.append(&mut self.lines);
        let all = (!all.is_empty()).then(|| {
            div()
                .debug_selector(|| "notices".into())
                .flex()
                .flex_col()
                .flex_shrink_0()
                .gap(px(theme::GAP))
                .children(all)
        });
        (all, news)
    }

    fn lists(
        &self,
        saying: &Saying,
        follow: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let p = palette(cx);
        let wide = window.viewport_size().width - px(sidebar::WIDTH) >= px(WIDE);
        let more = saying.more && !saying.rows.is_empty();
        let more = more.then(|| text("instances-more", &access::more(), p).px(px(10.)));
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

    fn instance_list(
        &self,
        saying: &Saying,
        follow: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let (rows, stale) = (saying.rows.clone(), saying.stale.clone());
        let name = match &stale {
            Some(at) => format!("Last known{at}"),
            None => "Instances".into(),
        };
        let making = self.facts.instances.as_ref();
        let making = making.and_then(|data| data.making.clone());
        let at = self.at_instance(&rows);
        let style = Style {
            focus: self.instances.clone(),
            scroll: self.facts.scroll.clone(),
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
            let row = style.row(
                index,
                id,
                icon,
                title.into(),
                small.into(),
                Some(label),
                window,
                cx,
            );
            let view: WeakEntity<Self> = view.clone();
            row.debug_selector(move || selector)
                .aria_label(spoken)
                .on_click(move |_, window, cx| {
                    let _ = view.update(cx, |view, cx| {
                        view.instance = Some((index, instance.key()));
                        view.look_in_list(Thing::Instance(instance.key()), window, cx);
                    });
                })
                .into_any_element()
        })
        .keep(Some(at));
        list("instances", name.into(), p, drawn)
            .relative()
            .child(ring::note(&self.laid, |laid| &laid.list))
    }

    fn agent_list(
        &self,
        follow: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let p = palette(cx);
        let agents = &self.facts.agents;
        if agents.is_empty() {
            return self.invites().then(|| {
                let connect = Action::new("invite-agent", "Connect an agent", &self.invite)
                    .on_press(cx.listener(|_, _, _, cx| cx.emit(Ask::ConnectAgent)));
                let connect = connect.into_any_element();
                let connect = self.seen(connect, &self.invite, follow, window);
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
        let style = Style {
            focus: self.agents.clone(),
            scroll: self.facts.scroll.clone(),
            at: self.at_agent(),
            follow,
            grey: !self.facts.is_ready(),
        };
        let rows = agents.iter().enumerate().map(|(index, (agent, standing))| {
            let (agent, name, access) = (*agent, agent_name(*agent), allowed(*standing));
            let id = SharedString::from(format!("row-agent-{}", agent as usize));
            let selector = id.to_string();
            let title = name.into();
            style
                .row(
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
                    this.agent = Some(agent);
                    this.look_in_list(Thing::Agent(agent), window, cx);
                }))
        });
        let rows = div().flex().flex_col().children(rows);
        // The grey of old data is never the only sign.
        let name = match self.facts.is_ready() {
            true => "Agents",
            false => "Agents, last known",
        };
        let list = list("agents", name.into(), p, rows).relative();
        Some(list.child(ring::note(&self.laid, |laid| &laid.agents)))
    }
}

impl PageView for Now {
    fn receive(&mut self, facts: Rc<Facts>) {
        self.facts = facts;
    }

    fn title_bar(&mut self, cx: &mut Context<Self>) -> TitleBar {
        let connect = self.facts.can.connect_agent.then(|| {
            let name = "Connect an agent";
            let plus = Control::icon("connect-agent", icons::ADD, name, &self.connect_agent);
            Group::new([plus.on_press(cx.listener(|_, _, _, cx| cx.emit(Ask::ConnectAgent)))])
        });
        TitleBar::untitled().children(connect)
    }

    fn draw(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Drawn {
        self.check_waiting(window, cx);
        let (page, said) = self.page(window, cx);
        // The dots begin at the top of the window.
        Drawn::new(page, said).behind()
    }

    fn focus_handles(&self, _: &Window, cx: &App) -> Vec<FocusHandle> {
        let saying = self.saying(palette(cx), self.request_time().as_ref());
        let main = saying.main.map(|main| self.main_focus(main).clone());
        let mut handles = Vec::from_iter(main);
        if self.facts.can.connect_agent {
            handles.push(self.connect_agent.clone());
        }
        if self.can_review() {
            handles.push(self.requests.clone());
        }
        if !saying.rows.is_empty() {
            handles.push(self.instances.clone());
        }
        match self.facts.agents.is_empty() {
            false => handles.push(self.agents.clone()),
            true if self.invites() => handles.push(self.invite.clone()),
            true => {}
        }
        if let Some(look) = &self.look {
            handles.extend(self.look_handles(look));
        }
        handles
    }

    /// Of a button in the small panel, or of the whole panel.
    fn fallback(&self, _: &Window, _: &App) -> Option<FocusHandle> {
        let look = self.look.as_ref()?;
        if !self.look_handles(look).is_empty() {
            return Some(self.close.clone());
        }
        self.list_of(look)
    }

    /// Escape closes the small panel also while something else has the focus.
    fn key(&mut self, key: &gpui_kit::Keystroke, _: &mut Window, cx: &mut Context<Self>) -> bool {
        let closes = key.key == "escape" && !key.modifiers.modified();
        let closes = closes && self.look.take().is_some();
        if closes {
            cx.notify();
        }
        closes
    }

    /// Its lists start at the top again.
    fn closed(&mut self, _: &mut Context<Self>) {
        self.instance = None;
        self.agent = None;
        self.look = None;
        self.ring.forget();
        self.waiting.silence();
    }
}

#[cfg(test)]
#[path = "now_tests.rs"]
mod tests;
