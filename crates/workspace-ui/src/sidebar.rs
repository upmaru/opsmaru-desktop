//! The sidebar of Macus: the places, the projects, the agents with access, and
//! this Mac below them. It is one stop for Tab. The arrow keys move inside it,
//! and Return opens the entry that has the focus.
use super::*;
use crate::{
    access::agent_name, place::Place, ready::Known, rows::Rows, scroll::bring_into_view,
    status::State,
};
use gpui_kit::{
    AnyElement, App, ScrollHandle, SharedString, Task, WeakEntity,
    accesskit::Toggled,
    assets::IconName,
    component::{Icon, WindowExt, tooltip::Tooltip},
};
use observation::pairing::{Agent, Standing};
use std::time::{Duration, SystemTime};

/// With the line at its right.
pub(super) const WIDTH: f32 = 220.;
const PADDING: f32 = 10.;
const GAP: f32 = 1.;
/// The longest wait before the clock is read again. A timer can stand still
/// while the Mac sleeps.
const CHECK: Duration = Duration::from_secs(600);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Entry {
    /// A page or a project. Instances have no entry.
    Go(Place),
    OpenProject(usize),
    Agent(Agent),
    ThisMac,
}

impl Entry {
    fn name(&self) -> SharedString {
        match self {
            Self::OpenProject(_) => "Open a project".into(),
            Self::Go(Place::Now) => "Now".into(),
            Self::Go(Place::Map) => "Map".into(),
            Self::Go(Place::History) => "History".into(),
            Self::Go(Place::Project(name)) => observation::visible(name).into(),
            Self::Go(Place::Details(instance) | Place::Instance(instance)) => {
                observation::visible(&instance.name).into()
            }
            Self::Go(Place::NewInstance) => "Create an instance".into(),
            Self::Agent(agent) => agent_name(*agent).into(),
            Self::ThisMac => this_mac().into(),
        }
    }

    fn icon(&self) -> IconName {
        match self {
            Self::OpenProject(_) => icons::ADD,
            Self::Go(Place::Now) => icons::NOW,
            Self::Go(Place::Map) => icons::MAP,
            Self::Go(Place::History) => icons::HISTORY,
            Self::Go(Place::Project(_)) => icons::PROJECT,
            Self::Go(Place::Details(_) | Place::Instance(_) | Place::NewInstance) => {
                icons::INSTANCE
            }
            Self::Agent(_) => icons::AGENT,
            Self::ThisMac => icons::THIS_MAC,
        }
    }

    /// Of the row. A project can have the name of anything else here.
    fn id(&self) -> SharedString {
        match self {
            Self::OpenProject(offer) => format!("open-project-{offer}").into(),
            Self::Go(Place::Now) => "go-now".into(),
            Self::Go(Place::Map) => "go-map".into(),
            Self::Go(Place::History) => "go-history".into(),
            Self::Go(Place::Project(name)) => format!("project-{name}").into(),
            Self::Go(Place::Details(_) | Place::Instance(_) | Place::NewInstance) => {
                "go-inside".into()
            }
            Self::Agent(agent) => format!("agent-{}", *agent as usize).into(),
            Self::ThisMac => "this-mac".into(),
        }
    }
}

pub(super) fn this_mac() -> &'static str {
    match cfg!(target_os = "macos") {
        true => "This Mac",
        false => "This device",
    }
}

/// What the sidebar keeps between drawings.
pub(super) struct Side {
    /// The one stop for Tab. The row at the cursor has it.
    pub(super) focus: FocusHandle,
    /// Where the arrow keys have moved. None is the entry that is open.
    cursor: Option<Entry>,
    scroll: ScrollHandle,
    /// Scroll to the cursor with the next drawing.
    follow: bool,
    /// Draws again when the access of an agent ends.
    expiry: Option<(SystemTime, Task<()>)>,
}

impl Side {
    pub(super) fn new(cx: &mut Context<Workspace>) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            cursor: None,
            scroll: Default::default(),
            follow: false,
            expiry: None,
        }
    }

    /// A fresh callback from the same source keeps the keyboard position.
    /// Button events use the offer ID captured at the time of the press.
    pub(super) fn refresh_plus(&mut self, offer: usize) {
        if let Some(Entry::OpenProject(previous)) = &mut self.cursor {
            *previous = offer;
        }
    }

    /// The owner went to another place. Its entry is the one to show.
    pub(super) fn moved(&mut self) {
        self.cursor = None;
        self.follow = true;
    }
}

/// What the rows have in common in one drawing.
#[derive(Clone)]
struct Look {
    view: WeakEntity<Workspace>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    open: Option<Entry>,
    cursor: Entry,
    requests: (usize, bool),
    follow: bool,
}

impl Look {
    fn row(&self, entry: Entry, window: &Window, cx: &App) -> gpui_kit::Stateful<gpui_kit::Div> {
        let p = palette(cx);
        let sidebar = theme::sidebar(cx);
        let open = self.open.as_ref() == Some(&entry);
        let here = self.cursor == entry;
        let (id, view) = (entry.id(), self.view.clone());
        let selector = id.to_string();
        let press = entry.clone();
        div()
            .id(id)
            .debug_selector(move || selector)
            .role(Role::Button)
            .relative()
            .flex()
            .flex_shrink_0()
            .items_center()
            .w_full()
            .min_h(px(theme::ROW))
            .gap(px(10.))
            .px(px(PADDING))
            .rounded(px(theme::CONTROL_RADIUS))
            .cursor_default()
            .text_size(px(theme::CONTROL))
            .line_height(px(20.))
            .text_color(rgb(p.text))
            // The open entry keeps its full fill under the pointer.
            .when(open, |s| {
                s.bg(sidebar.open).font_weight(FontWeight::SEMIBOLD)
            })
            .when(!open, |s| s.hover(|s| s.bg(sidebar.hover)))
            .when(here, |s| {
                s.track_focus(&self.focus)
                    .children(theme::focus_ring(&self.focus, window, cx))
                    .when(self.follow, |s| s.child(bring_into_view(&self.scroll)))
            })
            .on_click(move |_, window, cx| {
                let _ = view.update(cx, |view, cx| view.press_entry(press.clone(), window, cx));
            })
            .child(Icon::new(entry.icon()).size(px(16.)))
    }

    fn plus(&self, offer: usize, window: &Window, cx: &App) -> AnyElement {
        let entry = Entry::OpenProject(offer);
        let view = self.view.clone();
        let p = palette(cx);
        div()
            .id(entry.id())
            .debug_selector(|| "open-project".into())
            .role(Role::Button)
            .aria_label(entry.name())
            .relative()
            .flex()
            .size(px(24.))
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .text_color(rgb(p.text))
            .hover(|s| s.bg(theme::sidebar(cx).hover))
            .tooltip(|w, cx| Tooltip::new("Open a project").build(w, cx))
            .when(self.cursor == entry, |s| {
                s.track_focus(&self.focus)
                    .children(theme::focus_ring(&self.focus, window, cx))
                    .when(self.follow, |s| s.child(bring_into_view(&self.scroll)))
            })
            .on_click(move |_, window, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.press_entry(Entry::OpenProject(offer), window, cx)
                });
            })
            .child(Icon::new(entry.icon()).size(px(16.)))
            .into_any_element()
    }

    /// An entry that is only a name.
    fn named(&self, entry: Entry, window: &Window, cx: &App) -> AnyElement {
        let name = entry.name();
        let open = self.open.as_ref() == Some(&entry);
        let (count, current) = self.requests;
        let badge = (entry == Entry::Go(Place::Now) && count > 0).then(|| {
            let p = palette(cx);
            let tone = now::waiting::tone(cx);
            let (fill, text) = if current {
                (tone.text, tone.fill)
            } else {
                (p.hover, p.secondary)
            };
            let noun = if count == 1 { "request" } else { "requests" };
            let state = if current { "waiting" } else { "last known" };
            div()
                .id("waiting-count")
                .debug_selector(|| "waiting-count".into())
                .role(Role::Label)
                .aria_label(format!("{count} {state} {noun}"))
                .bg(rgb(fill))
                .text_color(rgb(text))
                .text_size(px(theme::SMALL))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(px(18.))
                .px(px(6.))
                .rounded_full()
                .child(count.to_string())
        });
        self.row(entry, window, cx)
            .aria_label(name.clone())
            .aria_toggled(Toggled::from(open))
            .child(div().flex_1().min_w_0().truncate().child(name))
            .children(badge)
            .into_any_element()
    }
}

fn title(name: &'static str, p: Palette) -> impl IntoElement {
    div()
        .id(name)
        .debug_selector(|| format!("sidebar-{name}"))
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(name)
        .flex_shrink_0()
        .pt(px(16.))
        .pb(px(4.))
        .px(px(PADDING))
        .text_size(px(theme::SMALL))
        .line_height(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(p.text))
        .child(name)
}

impl Workspace {
    /// The place that is open, also below Ready.
    pub(super) fn place(&self, cx: &App) -> Place {
        match self.page {
            Page::Now => Place::Now,
            Page::Map => Place::Map,
            Page::History => Place::History,
            Page::Instances => {
                Place::Project(self.projects.read(cx).instances.project().to_owned())
            }
        }
    }

    /// The names of the projects, also of those of agents without an instance.
    /// The open one stays while it is open, also when its last instance is gone.
    fn project_names(&self, cx: &App) -> Vec<String> {
        if !self.offers_instances {
            return Vec::new();
        }
        let projects = self.projects.read(cx);
        let list = &projects.instances;
        let mut names = list.names().to_vec();
        let open = (self.page == Page::Instances).then(|| list.project());
        let mut added = false;
        for name in projects.agent_names().chain(open) {
            if !names.iter().any(|known| known == name) {
                names.push(name.to_owned());
                added = true;
            }
        }
        if added {
            instances::sort_projects(&mut names);
        }
        names
    }

    /// The agents that can connect, as Macus reported it last.
    pub(super) fn agents_with_access(&self, cx: &App) -> Vec<(Agent, Standing)> {
        let Some(Known::Grants(grants)) = self.agents(cx) else {
            return Vec::new();
        };
        let now = (self.clock)();
        let all = Agent::ALL.map(|agent| (agent, grants.standing(agent, now)));
        let held = |(_, standing): &(_, Standing)| matches!(standing, Standing::HasAccess { .. });
        all.into_iter().filter(held).collect()
    }

    /// Everything in the sidebar, from top to bottom.
    fn entries(&self, cx: &App) -> Vec<Entry> {
        let pages = self.pages();
        let places = [Place::Now, Place::Map, Place::History].into_iter();
        let places = places.filter(|place| pages.contains(&place.page()));
        let projects = self.project_names(cx).into_iter().map(Place::Project);
        let agents = self.agents_with_access(cx).into_iter();
        places
            .map(Entry::Go)
            .chain(self.project_offer(cx).map(Entry::OpenProject))
            .chain(projects.map(Entry::Go))
            .chain(agents.map(|(agent, _)| Entry::Agent(agent)))
            .chain([Entry::ThisMac])
            .collect()
    }

    /// The entry of what the window shows. The page that connects an agent has
    /// one only for an agent that is in the sidebar.
    fn open_entry(&self, cx: &App) -> Option<Entry> {
        let entry = match (&self.cover, &self.ready) {
            (Some(_), Some(ready)) => Entry::Agent(ready.read(cx).agent()),
            _ => Entry::Go(self.place(cx)),
        };
        self.entries(cx).contains(&entry).then_some(entry)
    }

    pub(super) fn press_entry(
        &mut self,
        entry: Entry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // An open question comes first.
        if self.has_card() || window.has_active_dialog(cx) {
            return;
        }
        match entry {
            Entry::Go(place) => self.go(place, window, cx),
            Entry::OpenProject(offer) => self.open_project(offer, window, cx),
            Entry::Agent(agent) => self.manage_agent(agent, window, cx),
            Entry::ThisMac => {
                self.side.cursor = Some(Entry::ThisMac);
                window.focus(&self.side.focus, cx);
                self.open_settings(Some(settings::Tab::ThisMac), cx);
            }
        }
        cx.notify();
    }

    /// Move the cursor. The page stays until the owner presses Return.
    fn move_in_sidebar(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let entries = self.entries(cx);
        let last = entries.len() - 1;
        let cursor = self.side.cursor.clone().or_else(|| self.open_entry(cx));
        let at = cursor.and_then(|cursor| entries.iter().position(|entry| *entry == cursor));
        let at = at.unwrap_or(0);
        let to = match key {
            "up" => at.saturating_sub(1),
            "down" => (at + 1).min(last),
            "home" => 0,
            "end" => last,
            _ => return false,
        };
        self.side.cursor = Some(entries[to].clone());
        self.side.follow = true;
        if let Some(view) = self.view() {
            view.stay_away(cx);
        }
        cx.notify();
        true
    }

    /// Show an agent only as long as it has access, without asking Macus.
    fn follow_access(&mut self, cx: &mut Context<Self>) {
        let ends = self.agents_with_access(cx).into_iter();
        let ends = ends.filter_map(|(_, standing)| match standing {
            Standing::HasAccess { expires, .. } => Some(expires),
            _ => None,
        });
        let next = ends.min();
        if next == self.side.expiry.as_ref().map(|(at, _)| *at) {
            return;
        }
        self.side.expiry = next.map(|at| {
            let left = at.duration_since((self.clock)()).unwrap_or_default();
            let timer = cx.background_executor().timer(left.min(CHECK));
            let wait = cx.spawn(async move |this, cx| {
                timer.await;
                let _ = this.update(cx, |this, cx| {
                    this.side.expiry = None;
                    cx.notify();
                });
            });
            (at, wait)
        });
    }

    pub(super) fn sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        self.follow_access(cx);
        let entries = self.entries(cx);
        let focused = self.side.focus.is_focused(window);
        if !focused && !self.has_card() {
            self.side.cursor = None;
        }
        // The + is absent while hidden. Check it on the next visible drawing.
        if let Some(cursor) = &self.side.cursor
            && !entries.contains(cursor)
            && (self.visible || !matches!(cursor, Entry::OpenProject(_)))
        {
            self.side.cursor = Some(Entry::Go(Place::Now));
            self.side.follow = true;
        }
        let open = self.open_entry(cx);
        let cursor = self.side.cursor.clone().or_else(|| open.clone());
        let look = Look {
            view: cx.weak_entity(),
            focus: self.side.focus.clone(),
            scroll: self.side.scroll.clone(),
            open,
            requests: self.first.read(cx).request_count(),
            cursor: cursor.unwrap_or(Entry::Go(Place::Now)),
            follow: std::mem::take(&mut self.side.follow),
        };
        let mut places = Vec::new();
        let mut projects = Vec::new();
        let mut plus = None;
        let mut agents = Vec::new();
        for entry in entries {
            match entry {
                Entry::Go(Place::Project(_)) => projects.push(entry),
                Entry::OpenProject(offer) => plus = Some(look.plus(offer, window, cx)),
                Entry::Go(_) => places.push(look.named(entry, window, cx)),
                Entry::Agent(_) => agents.push(look.named(entry, window, cx)),
                Entry::ThisMac => {}
            }
        }
        let projects = (!projects.is_empty()).then(|| {
            let look = look.clone();
            let keep = projects.iter().position(|entry| *entry == look.cursor);
            Rows::new(projects.len(), theme::ROW, move |row, window, cx| {
                look.named(projects[row].clone(), window, cx)
            })
            .gap(GAP)
            .keep(keep)
        });
        let projects = match plus {
            Some(plus) => {
                let heading = div()
                    .relative()
                    .flex_shrink_0()
                    .child(title("Projects", p))
                    .child(div().absolute().right(px(6.)).bottom_0().child(plus));
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .flex_shrink_0()
                        .child(heading)
                        .children(projects),
                )
            }
            None => projects.map(|rows| pair((title("Projects", p), rows))),
        };
        let agents = (!agents.is_empty()).then_some(agents);
        // The native window buttons lie over the top of the sidebar.
        let top = match cfg!(target_os = "macos") && !self.embedded {
            true => theme::HEADER,
            false => PADDING,
        };
        div()
            .id("workspace-sidebar")
            .debug_selector(|| "workspace-sidebar".into())
            .role(Role::Navigation)
            .aria_label(name(self.observation.product()))
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(WIDTH))
            .h_full()
            .pt(px(top))
            .pb(px(PADDING))
            .bg(theme::sidebar(cx).fill)
            .border_r_1()
            .border_color(rgb(p.divider))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if !event.keystroke.modifiers.modified()
                    && this.move_in_sidebar(&event.keystroke.key, cx)
                {
                    cx.stop_propagation();
                }
            }))
            .child(
                div()
                    .id("sidebar-places")
                    .debug_selector(|| "sidebar-places".into())
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.side.scroll)
                    .px(px(PADDING))
                    .gap(px(GAP))
                    .children(places)
                    .children(projects)
                    .children(
                        agents
                            .map(|rows| (title("Agents", p), column(rows)))
                            .map(pair),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(PADDING))
                    .pt(px(GAP))
                    .child(self.this_mac_entry(&look, p, window, cx)),
            )
            .into_any_element()
    }

    /// The Mac with its one state. The details are in Settings.
    fn this_mac_entry(
        &self,
        look: &Look,
        p: Palette,
        window: &Window,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let state = State::of(&self.observation);
        let meaning = state.meaning();
        let icon = Icon::new(meaning.icon()).size(px(12.));
        // Only the icon takes the color. Words have to stay ink on glass.
        let color = meaning.tone(p).on_sidebar(p, &theme::sidebar(cx));
        look.row(Entry::ThisMac, window, cx)
            .aria_label(format!("{}, {}", this_mac(), state.word()))
            .min_h(px(44.))
            .rounded(px(10.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(this_mac()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .text_size(px(theme::SMALL))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(
                                div()
                                    .debug_selector(|| "this-mac-icon".into())
                                    .child(icon.text_color(rgb(color))),
                            )
                            .child(state.word()),
                    ),
            )
    }
}

fn column(rows: Vec<AnyElement>) -> gpui_kit::Div {
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(GAP))
        .children(rows)
}

fn pair((title, rows): (impl IntoElement, impl IntoElement)) -> gpui_kit::Div {
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .child(title)
        .child(rows)
}

#[cfg(test)]
#[path = "sidebar_tests.rs"]
pub(crate) mod tests;
