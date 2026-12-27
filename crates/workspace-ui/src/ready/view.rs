//! Draws Ready.
use super::{Done, Known, News, Press, Ready, Shown, words};
use crate::{
    access, fonts,
    panel::{group, section},
    scroll::RING_GAP,
    step::{Primary, bar, column, frame, page, paragraph, title},
    theme::{self, Palette},
};
use gpui_kit::{
    AnyElement, Context, Div, FontFeatures, FontWeight, Role, Window,
    assets::IconName,
    base::{Tab, Tabs},
    component::{
        FocusableExt, Icon, Sizable, alert::Alert, button::Button, spinner::Spinner, switch::Switch,
    },
    div,
    prelude::*,
    px, rgb,
};
use observation::pairing::{Access, Agent, Standing};

impl Ready {
    pub(super) fn draw(&mut self, p: Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let standing = self.standing(self.agent);
        let command = (self.host.command)(self.agent);
        let stable = self.location.stable();
        let shown = Shown {
            copy: stable && standing.is_some() && command.is_some(),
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
        };
        self.focus_again(window, cx);
        self.keep_focus(shown, window, cx);
        self.follow_focus(window, cx);
        let (heading, sentence) = match self.first {
            true => (
                "Macus is ready",
                "Connect an agent, so that it can use your containers and virtual machines. You can do this later from the Help menu.",
            ),
            false => (
                "Connect an agent",
                "An agent on this Mac can use your containers and virtual machines through Macus.",
            ),
        };
        let content = match (self.location.warning(), &self.known, standing) {
            (Some(warning), ..) => column().child(
                div()
                    .id("location-warning")
                    .debug_selector(|| "location-warning".into())
                    .role(Role::Group)
                    .aria_label(warning)
                    .child(Alert::warning("location-alert", warning).small()),
            ),
            (None, Known::Not(why), _) => {
                column().child(self.not_known(access::trouble(*why), p, window, cx))
            }
            (None, _, Some(standing)) => column()
                .child(self.standing_group(standing, p, window, cx))
                .child(self.command_group(command, p, window, cx))
                .child(section("First request"))
                .child(first_request(self.agent, p)),
            (None, _, None) => column().child(
                group("agent-reading", p).child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(Spinner::new().small())
                        .child(paragraph(
                            "agent-reading-text",
                            "Asking Macus what your agents may do.",
                            p,
                        )),
                ),
            ),
        };
        let done = Primary {
            id: "ready-done",
            label: if self.first { "Open Macus" } else { "Done" },
            loading: false,
            disabled: false,
        }
        .draw(
            &self.done,
            |_, _, cx: &mut Context<Self>| cx.emit(Done),
            window,
            cx,
        );
        let step = frame("ready", self.said.clone())
            .bg(rgb(p.canvas))
            .child(page(
                &self.scroll,
                column()
                    .child(
                        div()
                            .relative()
                            .children(self.in_view(&self.page, window))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(title("ready-title", heading, &self.page))
                            .child(paragraph("ready-sentence", sentence, p)),
                    )
                    .when(stable, |s| s.child(self.agents(p, window, cx)))
                    .child(content),
            ))
            .child(bar(p, [done]));
        self.reveal = None;
        step
    }

    fn agents(&self, p: Palette, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ring = window.last_input_was_keyboard();
        let tab = |agent: Agent| {
            let label = access::agent_name(agent);
            let selected = self.agent == agent;
            Tab::new(label)
                .debug_selector(move || format!("agent-{}", agent as usize))
                .accessibility_label(label)
                .selected(selected)
                .set_position(agent as usize + 1, Agent::ALL.len())
                .h(px(24.))
                .px_2()
                .rounded(px(theme::CONTROL_RADIUS))
                .border_2()
                .border_color(gpui_kit::transparent_black())
                .cursor_pointer()
                .map(|tab| match selected {
                    true => tab
                        .bg(rgb(p.selection))
                        .text_color(rgb(p.text))
                        .font_weight(FontWeight::SEMIBOLD),
                    false => tab
                        .text_color(rgb(p.secondary))
                        .hover(|style| style.bg(rgb(p.hover))),
                })
                .when(ring, |tab| {
                    tab.focus(|style| style.border_color(rgb(p.focus)))
                })
                .on_click(cx.listener(move |this, _, _, cx| this.select(agent, cx)))
                .child(label)
        };
        let tabs = Tabs::new("agents")
            .debug_selector(|| "agents".into())
            .aria_label("Agent")
            .track_focus(&self.tabs)
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_1()
            .children(Agent::ALL.map(tab));
        div()
            .relative()
            .children(self.in_view(&self.tabs, window))
            .child(tabs)
    }

    fn not_known(
        &self,
        why: &'static str,
        p: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let again = Primary {
            id: "ready-again",
            label: "Try Again",
            loading: self.asked.is_some(),
            disabled: false,
        }
        .draw(
            &self.again,
            |this: &mut Self, w, cx| this.press(Press::Read { again: true }, w, cx),
            window,
            cx,
        );
        group("agent-access", p).child(
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_2()
                .child(heading(
                    "Access not known",
                    IconName::CircleX,
                    p.denied.text,
                    None,
                ))
                .child(paragraph("agent-trouble", why, p))
                .child(again),
        )
    }

    /// What the agent may do now, and the switch for it.
    fn standing_group(
        &self,
        standing: Standing,
        p: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (icon, color) = match standing {
            Standing::NoAccess => (IconName::Info, p.secondary),
            Standing::HasAccess { .. } => (IconName::CircleCheck, p.current.text),
            Standing::Elsewhere(_) => (IconName::CircleX, p.denied.text),
            Standing::Ended => (IconName::ClockAlert, p.stale.text),
        };
        let access = self.access(self.agent);
        let changing = self.is_asking(|press| matches!(press, Press::Change(_)));
        let removing = self.is_asking(|press| press == Press::Remove);
        let repeating = self.is_asking(|press| matches!(press, Press::Repeat(_)));
        let name = format!("{}. {}", words::SWITCH, words::CHANGES);
        let ring = self.switch.contains_focused(window, cx) && window.last_input_was_keyboard();
        let switch = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .debug_selector(|| "allow-changes".into())
                            .track_focus(&self.switch)
                            .relative()
                            .m(px(-RING_GAP))
                            .p(px(RING_GAP))
                            .children(self.in_view(&self.switch, window))
                            .when(ring, |s| s.child(theme::ring(cx)))
                            .child(
                                // One switch for each agent, so that it does not
                                // slide when another tab opens.
                                Switch::new(("allow-changes", self.agent as usize))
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
                                    })),
                            ),
                    )
                    .when(changing, |s| s.child(Spinner::new().small())),
            )
            .child(paragraph("allow-changes-text", words::CHANGES, p));
        let remove = matches!(
            standing,
            Standing::HasAccess { .. } | Standing::Elsewhere(_)
        )
        .then(|| {
            div()
                .debug_selector(|| "remove-access".into())
                .relative()
                .children(self.in_view(&self.remove, window))
                .child(
                    Button::new("remove-access")
                        .label("Remove Access")
                        .small()
                        .outline()
                        .loading(removing)
                        .track_focus(&self.remove)
                        .on_click(cx.listener(|this, _, w, cx| this.press(Press::Remove, w, cx))),
                )
        });
        let repeat = matches!(
            standing,
            Standing::HasAccess {
                earlier: Some(_),
                ..
            }
        )
        .then(|| {
            div()
                .debug_selector(|| "repeat-access".into())
                .relative()
                .children(self.in_view(&self.repeat, window))
                .child(
                    Button::new("repeat-access")
                        .label("Try Again")
                        .small()
                        .outline()
                        .loading(repeating)
                        .track_focus(&self.repeat)
                        .on_click(cx.listener(|this, _, w, cx| this.repeat(w, cx))),
                )
        });
        let buttons = remove
            .is_some()
            .then(|| div().flex().gap_2().children(repeat).children(remove));
        group("agent-access", p).child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(heading(
                    access::standing(standing),
                    icon,
                    color,
                    Some((words::detail(self.agent, standing), p)),
                ))
                .children(words::warning(standing).map(|text| {
                    div()
                        .id("earlier-token")
                        .debug_selector(|| "earlier-token".into())
                        .role(Role::Group)
                        .aria_label(text.clone())
                        .child(Alert::warning("earlier-alert", text).small())
                }))
                .child(switch)
                .when(access == Access::LookOnly, |s| {
                    s.child(paragraph("look-only-text", words::LOOK_ONLY, p))
                })
                .children(buttons),
        )
    }

    fn command_group(
        &self,
        command: Option<String>,
        p: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let news = self
            .news
            .filter(|(agent, _)| *agent == self.agent)
            .map(|(_, news)| news);
        let copied = matches!(news, Some(News::Copied { .. }));
        let copying = self.is_asking(|press| press == Press::Copy);
        let body = match command {
            None => paragraph("agent-no-command", words::NO_COMMAND, p).into_any_element(),
            Some(command) => div()
                .flex()
                .items_start()
                .gap(px(theme::GAP))
                .child(
                    div()
                        .id("agent-command")
                        .debug_selector(|| "agent-command".into())
                        .role(Role::Group)
                        .aria_label(format!("Command: {command}"))
                        .flex_1()
                        .min_w_0()
                        .whitespace_normal()
                        .font_family(fonts::RECORDS)
                        .font_features(FontFeatures::disable_ligatures())
                        .text_size(px(theme::RECORD))
                        .child(command),
                )
                .child(
                    div()
                        .debug_selector(|| "copy-command".into())
                        .relative()
                        .children(self.in_view(&self.copy, window))
                        .flex_shrink_0()
                        .child(
                            Button::new("copy-command")
                                .label(if copied { "Copied" } else { "Copy" })
                                .accessibility_label(format!(
                                    "Copy the command for {}",
                                    access::agent_name(self.agent)
                                ))
                                .icon(if copied {
                                    IconName::Check
                                } else {
                                    IconName::Copy
                                })
                                .outline()
                                .loading(copying)
                                .track_focus(&self.copy)
                                .on_click(
                                    cx.listener(|this, _, w, cx| this.press(Press::Copy, w, cx)),
                                ),
                        ),
                )
                .into_any_element(),
        };
        column()
            .children(news.map(|news| {
                let text = words::news(self.agent, news);
                let alert = match news {
                    News::Failed(_) => Alert::error("agent-news-alert", text.clone()),
                    _ => Alert::info("agent-news-alert", text.clone()),
                };
                div()
                    .id("agent-news")
                    .debug_selector(|| "agent-news".into())
                    .role(Role::Group)
                    .aria_label(text)
                    .child(alert.small())
            }))
            .child(section("Command"))
            .child(group("agent-command-group", p).child(
                div().flex().flex_col().gap_2().child(body).child(paragraph(
                    "agent-version",
                    words::version(self.agent),
                    p,
                )),
            ))
    }
}

fn first_request(agent: Agent, p: Palette) -> impl IntoElement {
    group("agent-request", p).child(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(paragraph("agent-paste", words::paste(agent), p))
            .child(
                div()
                    .id("agent-ask")
                    .debug_selector(|| "agent-ask".into())
                    .role(Role::Paragraph)
                    .aria_label(words::REQUEST)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(words::REQUEST),
            ),
    )
}

/// A state in words. The icon and color repeat it.
fn heading(
    text: &'static str,
    icon: IconName,
    color: u32,
    detail: Option<(String, Palette)>,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .id("agent-standing")
                .debug_selector(|| "agent-standing".into())
                .role(Role::Heading)
                .aria_level(2)
                .aria_label(text)
                .flex()
                .items_center()
                .gap_2()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(theme::HEADING))
                .child(Icon::new(icon).text_color(rgb(color)))
                .child(text),
        )
        .children(detail.map(|(detail, p)| paragraph("agent-detail", detail, p)))
        .into_any_element()
}
