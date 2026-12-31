//! Draws Ready.
use super::{Done, Known, News, Press, Ready, Shown, words};
use crate::{
    access, fonts, icons,
    parts::Action,
    scene,
    step::{self, CARD, Words, card, note},
    theme::{self, Material, Pair, Palette},
};
use gpui_kit::{
    AnyElement, Context, Div, FontFeatures, FontWeight, Pixels, Role, Size, Window,
    assets::IconName,
    base::{A11yDisabledExt, Tab, Tabs},
    component::{FocusableExt, Icon, Theme, switch::Switch, tooltip::Tooltip},
    div,
    prelude::*,
    px, rgb, rgba,
};
use observation::pairing::{Access, Agent, Standing};

/// `on-code` and `code`, in Light and in Dark. Only this page needs them.
pub(super) const CODE: [Pair; 2] = [
    Pair {
        text: 0xe8edfa,
        fill: 0x0f1630,
    },
    Pair {
        text: 0xe2e9f7,
        fill: 0x080c15,
    },
];
/// Under the pointer, over `code`.
const CODE_HOVER: u32 = 0xffffff1f;
/// As high as what usually follows the tabs, so that the picture stays as it is
/// when Macus answers.
const ASKING: f32 = 305.;

impl Ready {
    pub(super) fn draw(&mut self, p: Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let shown = self.shown();
        self.focus_again(window, cx);
        self.keep_focus(shown, window, cx);
        self.follow_focus(window, cx);
        // In the first run it is as translucent as the sidebar, or as solid.
        // Beside the sidebar it is a page like the others.
        let fill = match self.first {
            true => theme::sidebar(cx).fill,
            false => rgb(p.canvas),
        };
        step::frame("ready", self.said.clone(), fill, p)
            .child(step::fitted(cx.entity(), Self::page))
    }

    fn shown(&self) -> Shown {
        let standing = self.standing(self.agent);
        let stable = self.location.stable();
        let command = || (self.host.command)(self.agent).is_some();
        Shown {
            copy: stable && standing.is_some() && command(),
            repeat: matches!(
                standing,
                Some(Standing::HasAccess {
                    earlier: Some(_),
                    ..
                })
            ),
            remove: matches!(
                standing,
                Some(Standing::HasAccess { .. } | Standing::Elsewhere(_))
            ),
            again: stable && matches!(self.known, Known::Not(_)),
        }
    }

    fn page(
        &mut self,
        room: Size<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Nothing is ready while Macus does not answer or the app has to move.
        let works = self.location.stable() && !matches!(self.known, Known::Not(_));
        let picture = works.then_some(scene::Step::Ready);
        let scroll = self.scroll.clone();
        let page = step::stage(self, room, picture, &scroll, window, cx, |this, w, cx| {
            Words {
                text: this.text(theme::palette(cx), w, cx).into_any_element(),
                buttons: Some(this.buttons(cx).into_any_element()),
            }
        });
        self.reveal = None;
        page
    }

    fn text(&self, p: Palette, window: &Window, cx: &mut Context<Self>) -> Div {
        let heading = match self.first {
            true => words::FIRST,
            false => words::LATER,
        };
        let page = div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .relative()
                    .children(self.in_view(&self.page, window))
                    .child(step::headline("ready-title", heading, &self.page)),
            );
        if let Some(warning) = self.location.warning() {
            return page.child(wide().pt(px(8.)).child(alert(
                "location-warning",
                warning,
                (icons::WARNING, p.stale.text),
                p,
            )));
        }
        let standing = self.standing(self.agent);
        let tabs = self.agents(p, window, cx);
        let page = page.children(self.lead(p)).child(tabs);
        match (&self.known, standing) {
            (Known::Not(why), _) => {
                let why = note("agent-trouble", access::trouble(*why), p).into_any_element();
                page.child(wide().child(card(p).child(step::state(
                    "agent-standing",
                    (icons::FAILED, p.denied.text),
                    "Access not known",
                    Some(why),
                    None,
                ))))
            }
            (_, None) => page.child(div().h(px(ASKING))),
            (_, Some(standing)) => {
                // Without a command there is nothing to start.
                let then = self.shown().copy.then(|| {
                    let (ask, terminal) = words::first_request(
                        self.agent,
                        standing,
                        self.access(self.agent),
                        self.route.words(self.agent),
                        self.open_project.is_some(),
                    );
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(2.))
                        .child(step::small("agent-version", words::version(self.agent)))
                        .child(match ask.split_once('\n') {
                            Some((lead, request)) => div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .child(step::sentence("agent-ask", lead.to_owned()))
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(step::sentence("agent-request", request.to_owned())),
                                )
                                .into_any_element(),
                            None => step::sentence("agent-ask", ask).into_any_element(),
                        })
                        .children(terminal.map(|text| step::small("agent-terminal", text)))
                });
                page.child(self.command(p, window, cx))
                    .children(then)
                    .child(wide().child(self.access_card(standing, p, window, cx)))
            }
        }
    }

    /// What to do here, or what came of the last press.
    fn lead(&self, p: Palette) -> Option<AnyElement> {
        let line = |icon, color, id, text| {
            div()
                .flex()
                .items_center()
                .gap(px(step::MARK_GAP))
                .child(mark(icon, color))
                .child(step::sentence(id, text))
                .into_any_element()
        };
        let news = self.news.filter(|(agent, _)| *agent == self.agent);
        Some(match (&self.known, news) {
            // The card says why.
            (Known::Not(_), _) => return None,
            (Known::Reading, _) => line(
                icons::PROGRESS,
                p.live.text,
                "agent-reading-text",
                words::ASKING.into(),
            ),
            (_, Some((agent, news @ News::Failed(_)))) => {
                let mark = (icons::FAILED, p.denied.text);
                let text = words::news(agent, news, self.route.words(agent));
                wide()
                    .child(alert("agent-news", &text, mark, p))
                    .into_any_element()
            }
            (_, Some((agent, news))) => line(
                icons::DONE,
                p.current.text,
                "agent-news",
                words::news(agent, news, self.route.words(agent)),
            ),
            // There is nothing to run.
            _ if (self.host.command)(self.agent).is_none() => return None,
            _ => step::sentence("ready-sentence", words::run(self.agent)).into_any_element(),
        })
    }

    fn buttons(&self, cx: &mut Context<Self>) -> Div {
        let again = self.shown().again.then(|| {
            let asking = self.asked.is_some();
            let again = Action::new("ready-again", "Try Again", &self.again)
                .primary()
                .disabled(asking)
                .on_press(
                    cx.listener(|this, _, w, cx| this.press(Press::Read { again: true }, w, cx)),
                );
            match asking {
                true => again.icon(icons::PROGRESS),
                false => again,
            }
        });
        let project = self.offer_project().then(|| {
            Action::new("agent-open-project", "Open a project…", &self.project)
                .disabled(self.asked.is_some())
                .on_press(cx.listener(|this, _, _, cx| this.choose_project(cx)))
        });
        let label = if self.first { "Open Macus" } else { "Done" };
        let done = Action::new("ready-done", label, &self.done)
            .on_press(cx.listener(|_, _, _, cx| cx.emit(Done)));
        let done = match again {
            Some(_) => done,
            None => done.primary(),
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap(px(8.))
                    .children(again)
                    .child(done)
                    .children(project),
            )
            .when(self.first, |s| {
                s.child(step::small("ready-more", words::MORE))
            })
    }

    /// One shape with a segment for each agent.
    fn agents(&self, p: Palette, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ring = window.last_input_was_keyboard();
        let last = Agent::ALL.len() - 1;
        let tab = |agent: Agent| {
            let label = access::agent_name(agent);
            let selected = self.agent == agent;
            let at = agent as usize;
            let tab = Tab::new(label)
                .debug_selector(move || format!("agent-{at}"))
                .accessibility_label(label)
                .selected(selected)
                .set_position(at + 1, Agent::ALL.len())
                .h(px(28.))
                .px(px(9.))
                .rounded(px(theme::CONTROL_RADIUS - 2.))
                .border_2()
                .border_color(gpui_kit::transparent_black())
                .cursor_default()
                .text_color(rgb(p.text))
                .text_size(px(theme::RECORD))
                .map(|tab| match selected {
                    true => tab.font_weight(FontWeight::SEMIBOLD),
                    false => tab
                        .font_weight(FontWeight::MEDIUM)
                        .hover(|style| style.bg(rgb(p.hover))),
                })
                .when(ring, |tab| {
                    tab.focus(|style| style.border_color(rgb(p.focus)))
                })
                .on_click(cx.listener(move |this, _, _, cx| this.select(agent, cx)))
                .child(label);
            // The fill keeps the ring clear of the lines around it, which are
            // too close to its color. The ends fit in the round border.
            let round = px(theme::CONTROL_RADIUS - 1.);
            div()
                .p(px(1.))
                .when(at == 0, |cell| cell.rounded_l(round))
                .when(at == last, |cell| cell.rounded_r(round))
                .bg(rgb(if selected { p.selection } else { p.surface }))
                .child(tab)
        };
        let line = || div().w(px(1.)).h(px(30.)).bg(rgb(p.control));
        let tabs = Agent::ALL.into_iter().flat_map(|agent| {
            let before = (agent as usize > 0).then(|| line().into_any_element());
            before.into_iter().chain([tab(agent).into_any_element()])
        });
        let tabs = Tabs::new("agents")
            .debug_selector(|| "agents".into())
            .aria_label("Agent")
            .track_focus(&self.tabs)
            .flex()
            .flex_shrink_0()
            .items_center()
            .rounded(px(theme::CONTROL_RADIUS))
            .border_1()
            .border_color(rgb(p.control))
            .children(tabs);
        div()
            .relative()
            .children(self.in_view(&self.tabs, window))
            .child(tabs)
    }

    /// The command, with **Copy** in the same dark box as in the approved
    /// design.
    fn command(&self, p: Palette, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(command) = (self.host.command)(self.agent) else {
            let mark = (icons::NOTE, p.live.text);
            return wide()
                .child(alert("agent-no-command", words::NO_COMMAND, mark, p))
                .into_any_element();
        };
        let news = self.news.filter(|(agent, _)| *agent == self.agent);
        let copied = matches!(news, Some((_, News::Copied { .. })));
        let copying = self.is_asking(|press| press == Press::Copy);
        let icon = match (copying, copied) {
            (true, _) => icons::PROGRESS,
            (_, true) => icons::DONE,
            _ => icons::COPY,
        };
        let code = CODE[usize::from(Theme::global(cx).mode.is_dark())];
        let contrast = theme::material(cx) == Material::Contrast;
        let name = format!("Copy the command for {}", access::agent_name(self.agent));
        // The focus color is too close to the box, so the ring goes around it.
        let ring = theme::focus_ring(&self.copy, window, cx).map(|ring| {
            // From inside the border, which only comes with more contrast.
            let clear = if contrast { -5. } else { -4. };
            ring.inset(px(clear))
                .rounded(px(theme::CONTROL_RADIUS + 4.))
        });
        let copy = div()
            .id("copy-command")
            .debug_selector(|| "copy-command".into())
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .size(px(theme::ROW))
            .rounded(px(theme::CONTROL_RADIUS))
            .cursor_default()
            .role(Role::Button)
            .aria_label(name)
            .track_focus(&self.copy)
            .child(Icon::new(icon).size(px(16.)).text_color(rgb(code.text)))
            .when(!copying, |copy| {
                copy.hover(|style| style.bg(rgba(CODE_HOVER)))
                    .tooltip(|w, cx| Tooltip::new(words::COPY).build(w, cx))
                    .on_click(cx.listener(|this, _, w, cx| this.press(Press::Copy, w, cx)))
            })
            .a11y_disabled(copying);
        wide()
            .child(
                div()
                    .debug_selector(|| "command-box".into())
                    .relative()
                    .children(self.in_view(&self.copy, window))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .p(px(4.))
                    .pl(px(12.))
                    .rounded(px(theme::CONTROL_RADIUS))
                    .bg(rgb(code.fill))
                    .when(contrast, |s| s.border_1().border_color(rgb(p.control)))
                    .child(
                        div()
                            .id("agent-command")
                            .debug_selector(|| "agent-command".into())
                            .role(Role::Group)
                            .aria_label(format!("Command: {command}"))
                            .flex_1()
                            .min_w_0()
                            .py(px(4.))
                            .whitespace_normal()
                            .font_family(fonts::RECORDS)
                            .font_features(FontFeatures::disable_ligatures())
                            .text_size(px(theme::RECORD))
                            .line_height(px(20.))
                            .text_color(rgb(code.text))
                            .child(command),
                    )
                    .child(copy)
                    .children(ring),
            )
            .into_any_element()
    }

    /// What the agent may do now, and the switch for it.
    fn access_card(
        &self,
        standing: Standing,
        p: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = self.route.words(self.agent);
        let state = match standing {
            Standing::NoAccess => (icons::NEUTRAL, p.secondary),
            Standing::HasAccess { .. }
                if words
                    .projects
                    .is_some_and(|projects| projects.confirmed().next().is_none()) =>
            {
                match words.projects {
                    Some(super::Projects::Known(rows)) if rows.is_empty() => {
                        (icons::NEUTRAL, p.secondary)
                    }
                    _ => (icons::STALE, p.stale.text),
                }
            }
            Standing::HasAccess { .. } => (icons::DONE, p.current.text),
            Standing::Elsewhere(_) => (icons::FAILED, p.denied.text),
            Standing::Ended => (icons::STALE, p.stale.text),
        };
        let next = self.access(self.agent);
        let mut detail = words::detail(self.agent, standing, next, words);
        if let Some(projects @ super::Projects::Known(rows)) = words.projects
            && matches!(standing, Standing::HasAccess { .. })
            && !rows.is_empty()
            && (next == Access::Changes || projects.confirmed().next().is_some())
        {
            detail = format!("{} {detail}", projects.message(next));
        }
        let detail = note("agent-detail", detail, p);
        let state = step::state(
            "agent-standing",
            state,
            words.standing(standing),
            Some(detail.into_any_element()),
            self.access_buttons(window, cx),
        );
        let warning = words::warning(standing, words)
            .map(|text| row("earlier-token", &text, (icons::WARNING, p.stale.text)).pb(px(6.)));
        card(p)
            .debug_selector(|| "agent-access".into())
            .child(state)
            .children(warning)
            .child(self.allow(p, window, cx))
    }

    /// The switch, and what it changes.
    fn allow(&self, p: Palette, window: &Window, cx: &mut Context<Self>) -> Div {
        let access = self.access(self.agent);
        let changing = self.is_asking(|press| matches!(press, Press::Change(_)));
        let ring = self.switch.contains_focused(window, cx) && window.last_input_was_keyboard();
        let words = self.route.words(self.agent);
        let direct = words.projects.is_none();
        let changes = access == Access::Changes;
        let description = if direct || changes {
            words.changes()
        } else {
            words.look_only()
        };
        let name = format!("{}. {}", words::SWITCH, description);
        // One switch for each agent, so that it does not slide when another tab
        // opens.
        let switch = Switch::new(("allow-changes", self.agent as usize))
            .label(words::SWITCH)
            // Kit's switch has no description.
            .accessibility_label(name)
            .checked(access == Access::Changes)
            // It hardly differs from the track when off.
            .focus_ring(false)
            .on_change(cx.listener(|this, on: &bool, w, cx| {
                let to = match on {
                    true => Access::Changes,
                    false => Access::LookOnly,
                };
                this.switch(to, w, cx);
            }));
        let room = px(crate::scroll::RING_GAP);
        div()
            .border_t_1()
            .border_color(rgb(p.divider))
            .pt(px(8.))
            .pb(px(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(step::MARK_GAP))
                    .child(
                        div()
                            .debug_selector(|| "allow-changes".into())
                            .track_focus(&self.switch)
                            .relative()
                            .m(-room)
                            .p(room)
                            .font_weight(FontWeight::SEMIBOLD)
                            .children(self.in_view(&self.switch, window))
                            .when(ring, |s| s.child(theme::ring(cx)))
                            .child(switch),
                    )
                    .when(changing, |s| {
                        s.child(mark(icons::PROGRESS, p.live.text)).child(note(
                            "allow-changing",
                            words::CHANGING,
                            p,
                        ))
                    }),
            )
            .child(
                div()
                    .pl(px(step::INDENT))
                    .pt(px(4.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    // Keep both original paragraphs on the direct route.
                    .when(direct || changes, |s| {
                        s.child(note("allow-changes-text", words.changes(), p))
                    })
                    .when(direct || !changes, |s| {
                        s.child(note("look-only-text", words.look_only(), p))
                    }),
            )
    }

    /// Beside the state that they change.
    fn access_buttons(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let shown = self.shown();
        let button = |id, label, focus, busy: bool| {
            let button = Action::new(id, label, focus).disabled(busy);
            match busy {
                true => button.icon(icons::PROGRESS),
                false => button,
            }
        };
        let repeat = shown.repeat.then(|| {
            let busy = self.is_asking(|press| matches!(press, Press::Repeat(_)));
            div()
                .relative()
                .children(self.in_view(&self.repeat, window))
                .child(
                    button("repeat-access", "Try Again", &self.repeat, busy)
                        .on_press(cx.listener(|this, _, w, cx| this.repeat(w, cx))),
                )
        });
        let remove = shown.remove.then(|| {
            let busy = self.is_asking(|press| press == Press::Remove);
            div()
                .relative()
                .children(self.in_view(&self.remove, window))
                .child(
                    button("remove-access", "Remove Access", &self.remove, busy)
                        .on_press(cx.listener(|this, _, w, cx| this.press(Press::Remove, w, cx))),
                )
        });
        (repeat.is_some() || remove.is_some()).then(|| {
            div()
                .flex()
                .flex_shrink_0()
                .gap(px(8.))
                .children(repeat)
                .children(remove)
                .into_any_element()
        })
    }
}

/// As wide as a card.
fn wide() -> Div {
    div().w_full().max_w(px(CARD))
}

/// Something that the owner should read, on a card of its own.
fn alert(id: &'static str, text: &str, mark: (IconName, u32), p: Palette) -> Div {
    card(p).child(row(id, text, mark).py(px(4.)))
}

/// A line in a card, with an icon where the others have one.
fn row(id: &'static str, text: &str, (icon, color): (IconName, u32)) -> Div {
    div()
        .flex()
        .gap(px(step::MARK_GAP))
        .child(
            div()
                .w(px(step::INDENT - step::MARK_GAP))
                .pt(px(2.))
                .flex()
                .flex_shrink_0()
                .justify_center()
                .child(mark(icon, color)),
        )
        .child(
            div()
                .id(id)
                .debug_selector(|| id.into())
                .role(Role::Group)
                .aria_label(text.to_owned())
                .flex_1()
                .min_w_0()
                .child(text.to_owned()),
        )
}

/// It never turns. Nothing here moves by itself.
fn mark(icon: IconName, color: u32) -> Icon {
    Icon::new(icon)
        .size(px(16.))
        .flex_shrink_0()
        .text_color(rgb(color))
}
