//! The agents below the instances, and the details of the project beside them.
use super::*;
use crate::{
    fonts,
    parts::{Action, DetailsPanel, Fact, FactList, StateLabel, text},
    scroll::bring_into_view,
    status::Meaning,
};
use beside::note;
use gpui_kit::{
    Div, FontFeatures, SharedString, Stateful, assets::IconName, base::A11yDisabledExt,
    component::Icon,
};

/// Between two parts of the page.
const PART: f32 = 28.;

/// Below this width of the page, the button of an agent stands below its words.
const NARROW: f32 = 340.;

impl Projects {
    /// A control that has just got the focus comes into view.
    fn arrived(&self, change: Change, window: &Window) -> bool {
        let focus = self.agents.handle(change);
        focus.is_focused(window) && self.agents.focused.as_ref() != Some(focus)
    }

    /// Remember who has the focus, once everything is drawn.
    pub(in crate::project) fn note_agent_focus(&mut self, window: &Window) {
        let handles = self.agent_handles();
        self.agents.focused = handles.into_iter().find(|h| h.is_focused(window));
    }

    fn agent_button(
        &self,
        (id, label): (&'static str, &'static str),
        name: String,
        change: Change,
        scroll: &ScrollHandle,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let offered = self.offers().contains(&change);
        let key = self.for_agents().filter(|_| offered)?.id.clone();
        let action = Action::new(id, label, self.agents.handle(change))
            .name(name)
            .disabled(!self.can(change))
            .on_press(cx.listener(move |this, _, _, _| this.wish(&key, change)));
        let button = div()
            .id(("agent-control", self.agents.turn))
            .relative()
            .flex_shrink_0()
            .max_w_full()
            .child(action)
            .when(self.arrived(change, window), |s| {
                s.child(bring_into_view(scroll))
            });
        Some(button.into_any_element())
    }

    /// What waits for the owner, after so many tiles, and the room that it
    /// needs below them.
    pub(in crate::project) fn waiting_after(
        &self,
        count: usize,
        columns: usize,
        cx: &App,
    ) -> (Vec<Stateful<Div>>, f32) {
        let Some(project) = self.for_agents() else {
            return (Vec::new(), 0.);
        };
        let past = !self.is_known(project);
        waiting::after(count, columns, &project.waiting, past, cx)
    }

    /// The agents and what waits are as Macus has them now.
    fn is_known(&self, project: &AgentProject) -> bool {
        !matches!(self.age(project), Age::LastKnown | Age::Returned)
    }

    /// What waits, below the list, which has no pictures.
    fn waiting_rows(&self, project: &AgentProject, cx: &App) -> Vec<AnyElement> {
        let p = palette(cx);
        let past = !self.is_known(project);
        let ask = waiting::tone(past, cx);
        let names = project.waiting.iter().enumerate();
        let rows = names.map(|(index, name)| {
            let name = visible(name);
            let words = words::waiting(&name, past);
            let icon = (icons::INSTANCE, ask.text);
            let label = waiting::label(ask, past).into_any_element();
            row(icon, name, words::NOT_MADE.into(), Some(label), p.text, p)
                .id(("waiting", index))
                .debug_selector(move || format!("waiting-{index}"))
                .role(Role::Group)
                .aria_label(words)
                .into_any_element()
        });
        rows.collect()
    }

    /// The agents of the open project, in the part of the page that scrolls.
    pub(in crate::project) fn agents_part(
        &self,
        scroll: &ScrollHandle,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let project = self.for_agents()?;
        let p = palette(cx);
        let known = self.is_known(project);
        let shown = visible(&project.name);
        // The words keep the width that a small window has.
        let narrow = tiles::room(window, true) < NARROW;
        let rows = project.members.iter().map(|member| {
            let name = agent_name(member.agent);
            let (id, button) = match member.agent {
                Agent::ClaudeCode => ("agent-claude-code", "remove-claude-code"),
                Agent::Codex => ("agent-codex", "remove-codex"),
                Agent::Other => ("agent-other", "remove-other"),
            };
            let waits = member.access.is_none() && known && !project.gone;
            let icon = match waits {
                true => (icons::PROGRESS, p.live.text),
                false => (icons::AGENT, p.text),
            };
            let words = words::member(member, project);
            let button = self.agent_button(
                (button, "Remove…"),
                format!("Remove {name} from {shown}"),
                Change::RemoveAgent(member.agent),
                scroll,
                window,
                cx,
            );
            let (beside, below) = match narrow {
                true => (None, button),
                false => (button, None),
            };
            row(icon, name, words.clone(), below, p.text, p)
                .id(id)
                .debug_selector(move || id.into())
                .role(Role::Group)
                .aria_label(format!("{name}. {words}"))
                .children(beside)
        });
        let rows: Vec<_> = rows.collect();
        let nobody = rows.is_empty().then(|| {
            text("agents-nobody", words::NOBODY, p)
                .px(px(10.))
                .py(px(6.))
        });
        let part = div()
            .debug_selector(|| "agents".into())
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(8.))
            .child(div().line_height(px(20.)).child(panel::section("Agents")))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(rows)
                    .children(nobody)
                    .children(self.add_row(project, scroll, window, cx)),
            );
        Some(part.into_any_element())
    }

    /// The last row, which is a button as a whole.
    fn add_row(
        &self,
        project: &AgentProject,
        scroll: &ScrollHandle,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.offers().contains(&Change::AddAgent) {
            return None;
        }
        let p = palette(cx);
        let agents = self.facts.agents.iter();
        let others = agents.filter(|(agent, _)| !project.has(*agent)).count();
        let below = words::others(self.facts.agents_known.then_some(others));
        let focus = &self.agents.controls.add;
        let can = self.can(Change::AddAgent);
        let title = if can { p.text } else { p.secondary };
        let key = project.id.clone();
        let row = row(
            (icons::ADD, title),
            words::ADD,
            below.into(),
            None,
            title,
            p,
        )
        .id(("add-agent", self.agents.turn))
        .debug_selector(|| "add-agent".into())
        .relative()
        .rounded(px(theme::CONTROL_RADIUS))
        .cursor_default()
        .role(Role::Button)
        .aria_label(format!("{} {below}", words::ADD))
        .track_focus(focus)
        .children(theme::focus_ring(focus, window, cx))
        .when(self.arrived(Change::AddAgent, window), |s| {
            s.child(bring_into_view(scroll))
        })
        .when(can, |s| {
            s.hover(|s| s.bg(rgb(p.hover)))
                .on_click(cx.listener(move |this, _, _, _| this.wish(&key, Change::AddAgent)))
        })
        .a11y_disabled(!can);
        Some(row.into_any_element())
    }

    /// The page of a project that agents have, around what the list shows of
    /// it. The tiles have the agents below them already.
    pub(in crate::project) fn with_agents(
        &self,
        page: AnyElement,
        said: String,
        facts: &Facts,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, String) {
        let Some(project) = self.for_agents() else {
            return (page, said);
        };
        if !self.instances.shows_rows() {
            return self.without_rows(said, facts, window, cx);
        }
        if self.instances.look == tiles::Look::Tiles {
            return (page, said);
        }
        let waiting = self.waiting_rows(project, cx);
        let agents = self.agents_part(&self.agents.below, window, cx);
        let most = window.viewport_size().height * 0.4;
        let below = div()
            .id("agents-below")
            .flex()
            .flex_col()
            .flex_shrink_0()
            .max_h(most)
            .overflow_y_scroll()
            .track_scroll(&self.agents.below)
            .px(px(theme::PAGE))
            .pb(px(theme::GAP))
            .children(waiting)
            .children(agents);
        let page = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(page)
            .child(below);
        (page.into_any_element(), said)
    }

    /// The page of a project that is gone, whatever the list still has of it.
    pub(in crate::project) fn gone_page(
        &mut self,
        facts: &Facts,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, String) {
        self.put_rows_away();
        self.with_panel(div().into_any_element(), String::new(), facts, window, cx)
    }

    /// The page while there is no instance to show: the project is empty or
    /// gone, or the list is not there.
    fn without_rows(
        &self,
        said: String,
        facts: &Facts,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, String) {
        let p = palette(cx);
        let project = self.for_agents().expect("a project of agents");
        let command = project.command.as_deref().filter(|_| project.gone);
        let command = command.map(visible);
        let list = self.list();
        let title = match list.filter(|list| list.state != InstanceState::Current) {
            _ if project.gone => {
                let why = words::gone(command.as_deref());
                parts::notice(p.denied.into(), icons::FAILED, words::GONE, why)
            }
            Some(list) => access::describe(&list, p),
            None => parts::notice(
                panel::Tone::neutral(p),
                icons::INSTANCE,
                "No instances",
                "There are no instances in this project.",
            ),
        };
        // Without the command. What was announced is kept for longer.
        let said = match project.gone {
            true => title.words(),
            false => said,
        };
        let command = command.map(|command| {
            div()
                .id("project-command")
                .debug_selector(|| "project-command".into())
                .role(Role::Group)
                .aria_label(format!("Command: {command}"))
                .max_w_full()
                .px(px(12.))
                .py(px(6.))
                .rounded(px(theme::CONTROL_RADIUS))
                .bg(rgb(p.sidebar))
                .border_1()
                .border_color(rgb(p.divider))
                .font_family(fonts::RECORDS)
                .font_features(FontFeatures::disable_ligatures())
                .text_size(px(theme::RECORD))
                .line_height(px(20.))
                .child(command)
        });
        let among = actions::Among::Project(&project.name);
        let news = self.action_line(among, None, cx);
        let detail = facts.restricted.then(|| parts::restriction(&facts.detail));
        let past = !self.is_known(project);
        let names = project.waiting.iter().filter(|_| !project.gone);
        let waiting = names.enumerate();
        let waiting = waiting.map(|(index, name)| waiting::tile(index, name, past, cx));
        let waiting: Vec<_> = waiting.collect();
        let waiting = (!waiting.is_empty()).then(|| {
            div()
                .flex()
                .flex_wrap()
                .flex_shrink_0()
                .gap(px(tiles::BESIDE))
                .children(waiting)
        });
        let page = div()
            .id("workspace-panel")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(theme::PAGE))
            .pt(px(8.))
            .pb(px(theme::PAGE))
            .gap(px(PART))
            .children(news)
            .children(detail)
            .child(
                div()
                    .debug_selector(|| "project-without-rows".into())
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .items_start()
                    .gap(px(8.))
                    .child(parts::heading(&title))
                    .child(text("instances-reason", &title.body, p))
                    .children(command),
            )
            .children(waiting)
            .children(self.agents_part(&self.scroll, window, cx));
        (page.into_any_element(), said)
    }

    /// The facts of the project and its buttons, while no instance is selected,
    /// and what is new about them for the live region.
    pub(in crate::project) fn project_details(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<(AnyElement, Option<String>)> {
        let project = self.for_agents()?;
        let p = palette(cx);
        let (gone, age) = (project.gone, self.age(project));
        let name = visible(&project.name);
        let state = match (gone, age) {
            (true, _) => StateLabel::new(Meaning::Failed, "Gone from Incus"),
            (false, Age::LastKnown | Age::Returned) => StateLabel::new(Meaning::Stale, "Open"),
            (false, _) => StateLabel::new(Meaning::Healthy, "Open"),
        };
        let mut facts = Vec::new();
        if !gone {
            facts.push(Fact::new("Containers", words::containers(project)));
            let memory = project.total(|normal| normal.totals.memory);
            let disk = project.total(|normal| normal.totals.disk);
            for (field, (value, share)) in [
                ("Memory", words::amount(project.uses, |u| u.memory, memory)),
                ("Disk", words::amount(project.uses, |u| u.disk, disk)),
            ] {
                let fact = Fact::new(field, value);
                facts.push(match share {
                    Some(share) => fact.share(share),
                    None => fact,
                });
            }
            facts.push(Fact::new("Approval", words::APPROVAL));
        }
        let source = (!project.own).then(|| source_row(words::source(project), p));
        let line = source.is_some() && !facts.is_empty();
        let facts = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .children(source)
            .when(!facts.is_empty(), |s| {
                s.child(
                    div()
                        .flex_shrink_0()
                        .when(line, |s| s.border_t_1().border_color(rgb(p.divider)))
                        .child(FactList::new(facts)),
                )
                .child(
                    text("project-may-use", words::MAY_USE, p)
                        .pt(px(4.))
                        .text_size(px(theme::SMALL))
                        .line_height(px(16.)),
                )
            });
        let own = project.own.then(|| {
            let [title, body] = words::OWN;
            let tone = panel::Tone::neutral(p);
            note("project-own", tone, icons::NOTE, title, [body.into()], p)
        });
        let old = match age {
            Age::Current => None,
            Age::MayBeOld => Some(("project-old", words::OLD)),
            Age::LastKnown => Some(("project-last-known", words::LAST)),
            Age::Returned => Some(("project-returned", words::RETURNED)),
            Age::Unread => Some(("project-unread", words::UNREAD)),
        };
        let step = old.map(|(_, [title, body])| format!("{name}. {title}. {body}"));
        let old = old.map(|(id, [title, body])| {
            let tone = p.stale.into();
            note(id, tone, icons::STALE, title, [body.into()], p)
        });
        let scroll = &self.agents.scroll;
        let mut button = |id, label, name, change| {
            self.agent_button((id, label), name, change, scroll, window, cx)
        };
        let buttons = [
            button(
                "read-project",
                "Read again",
                format!("Read {name} again"),
                Change::Read,
            ),
            button(
                "change-repository",
                "Change repository…",
                format!("Change the repository of {name}"),
                Change::Repository,
            ),
            button(
                "close-project",
                "Close project…",
                format!("Close the project {name}"),
                Change::Close,
            ),
        ];
        let panel = DetailsPanel::new(name.clone(), scroll)
            .state(state)
            .child(facts)
            .children(own)
            .children(old);
        let buttons = buttons.into_iter().flatten();
        let panel = buttons.fold(panel, |panel, button| panel.button(button));
        Some((panel.into_any_element(), step))
    }
}

/// An agent, or the way to add one, as large as other lines of a page.
fn row(
    (icon, color): (IconName, u32),
    title: impl Into<SharedString>,
    body: String,
    below: Option<AnyElement>,
    ink: u32,
    p: Palette,
) -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(12.))
        .w_full()
        .min_h(px(48.))
        .px(px(10.))
        .py(px(6.))
        .child(
            Icon::new(icon)
                .size(px(16.))
                .flex_shrink_0()
                .text_color(rgb(color)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(theme::CONTROL))
                        .line_height(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(ink))
                        .child(title.into()),
                )
                .child(
                    div()
                        .text_size(px(theme::RECORD))
                        .line_height(px(18.))
                        .text_color(rgb(p.secondary))
                        .child(body),
                )
                .children(below.map(|below| div().flex().pt(px(6.)).child(below))),
        )
}

/// The first of the facts. Below the value stands who says so.
fn source_row([field, value, said]: [String; 3], p: Palette) -> impl IntoElement {
    let words = [format!("{field}: {value}"), said.clone()];
    let words = words.into_iter().filter(|part| !part.is_empty());
    let selector: SharedString = field.clone().into();
    div()
        .id("project-source")
        .debug_selector(move || format!("fact-{selector}"))
        .role(Role::Group)
        .aria_label(words.collect::<Vec<_>>().join(". "))
        .flex()
        .flex_shrink_0()
        .pb(px(7.))
        .text_size(px(theme::CONTROL))
        .line_height(px(20.))
        .child(
            div()
                .flex_shrink_0()
                .w(px(96.))
                .pr_2()
                .text_color(rgb(p.secondary))
                .child(field),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .font_family(fonts::RECORDS)
                        .font_features(FontFeatures::disable_ligatures())
                        .text_size(px(theme::RECORD))
                        .child(value),
                )
                .when(!said.is_empty(), |s| {
                    s.child(
                        div()
                            .text_size(px(theme::RECORD))
                            .line_height(px(18.))
                            .text_color(rgb(p.secondary))
                            .child(said),
                    )
                }),
        )
}
