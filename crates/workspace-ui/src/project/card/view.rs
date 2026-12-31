//! Draws a card. It has the measures of the card with the request of an agent.
use super::{Card, Field, Main, Note, Over, Part, Stage, words};
use crate::{
    access::agent_name,
    card::{
        self, ICON, SIDE, WIDTH, paragraph,
        picture::{self, Picture},
        small, title,
    },
    fonts, icons,
    parts::Action,
    scroll::{bring_into_view, scroll_by_key},
    theme::{self, Material, Palette},
};
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, IntoElement, KeyDownEvent, Stateful, Window,
    base::{Radio, RadioGroup},
    component::{
        FocusTrapElement, Icon,
        input::{Escape, Input},
        live_region::LiveRegion,
    },
    div,
    prelude::*,
    px, rgb,
};
use observation::pairing::Agent;
use words::Point;

/// The parts of the card, from top to bottom.
struct Parts {
    /// For assistive technology, with the first words of the card.
    name: String,
    head: AnyElement,
    middle: Vec<AnyElement>,
    foot: AnyElement,
}

impl Card {
    pub(super) fn draw(
        &mut self,
        p: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        // With more contrast, a fill alone does not mark a box.
        let edges = theme::material(cx) == Material::Contrast;
        let parts = match self.stage {
            Stage::Over(over) => self.over(over, edges, p, cx),
            _ => self.asking(edges, p, window, cx),
        };
        self.reveal = None;
        let scrolls = self.scrolls;
        let card = card::sheet("project-card", WIDTH, p)
            .aria_label(parts.name)
            // The press that opened the card, or that is held, presses nothing.
            .capture_key_down(|event, _, cx| {
                if event.is_held && matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                }
            })
            // The field takes the key as an action.
            .capture_action(cx.listener(|card, _: &Escape, _, cx| {
                cx.stop_propagation();
                card.leave(cx);
            }))
            .on_key_down(cx.listener(|card, event: &KeyDownEvent, window, cx| {
                let key = &event.keystroke;
                if key.key == "escape" && !key.modifiers.modified() {
                    cx.stop_propagation();
                    card.leave(cx);
                } else if !card.is_typing(window, cx) && scroll_by_key(&card.scroll, event) {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(
                LiveRegion::new("project-card-news", self.said.clone())
                    .absolute()
                    .size_0()
                    .overflow_hidden(),
            )
            .child(
                card::middle("project-card-middle", SIDE, &self.scroll)
                    .child(parts.head)
                    .children(parts.middle),
            )
            .child(
                card::fixed(div(), SIDE, scrolls, p)
                    .pb(px(22.))
                    .child(parts.foot),
            )
            .child(card::measure(
                &self.scroll,
                scrolls,
                |card: &mut Self, now| card.scrolls = now,
                cx,
            ))
            .focus_trap("project-card", &self.panel);
        card::place("project-card-place", true).child(card)
    }

    fn is_typing(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        let field = self.field.as_ref();
        field.is_some_and(|field| field.part.contains_focused(window, cx))
    }

    fn asking(&self, edges: bool, p: Palette, window: &Window, cx: &mut Context<Self>) -> Parts {
        let face = words::face(&self.question, self.chosen);
        let busy = self.stage == Stage::Sending;
        let has_agent = self.has_agent();
        let news = self
            .news
            .map(|news| note("project-card-changed", words::news(news), edges, p));
        let warning = face
            .warning
            .map(|why| note("project-card-warning", why, edges, p));
        let field = self.field.as_ref().filter(|_| has_agent);
        let field = field.map(|field| self.field_part(field, busy, p, cx));
        let agents = self.agents_part(busy, p, window, cx);
        let points = (!face.points.is_empty()).then(|| points(face.points, p));
        let middle = (news.into_iter().chain(warning))
            .chain(field)
            .chain(agents)
            .chain(points);
        let (label, icon) = match self.main(cx) {
            Some(Main::Connect) => (words::CONNECT.into(), None),
            Some(Main::Show(_)) => (words::SHOW.into(), None),
            _ => {
                let asks = self.host.confirms && self.question.gives_access();
                (face.main, asks.then_some(icons::APPROVE))
            }
        };
        let icon = if busy { Some(icons::PROGRESS) } else { icon };
        let main = Action::new("project-card-main", label, &self.main)
            .primary()
            .disabled(busy || self.main(cx).is_none())
            .on_press(cx.listener(|card, _, window, cx| card.go(window, cx)));
        let main = match icon {
            Some(icon) => main.icon(icon),
            None => main,
        };
        let cancel = Action::new("project-card-cancel", words::CANCEL, &self.cancel)
            .disabled(busy)
            .on_press(cx.listener(|card, _, _, cx| card.leave(cx)));
        Parts {
            name: format!("{} {}", face.title, face.about),
            middle: middle.collect(),
            head: head(face.picture, face.title, face.about, p, cx),
            foot: foot([cancel, main]),
        }
    }

    fn over(&self, over: Over, edges: bool, p: Palette, cx: &mut Context<Self>) -> Parts {
        let words::Ending {
            title,
            about,
            reason,
        } = self.ending(over);
        let close = Action::new("project-card-close", words::CLOSE, &self.close)
            .on_press(cx.listener(|card, _, _, cx| card.leave(cx)));
        let check = match over {
            Over::Unknown { checking } => Some(
                Action::new("project-card-check", words::CHECK, &self.main)
                    .primary()
                    .icon(match checking {
                        true => icons::PROGRESS,
                        false => icons::REFRESH,
                    })
                    .disabled(checking)
                    .on_press(cx.listener(|card, _, window, cx| card.check(window, cx))),
            ),
            _ => None,
        };
        let picture = words::face(&self.question, self.chosen).picture;
        Parts {
            name: format!("{title} {}", reason.said()),
            head: head(picture, title, about, p, cx),
            middle: vec![note("project-card-over", reason, edges, p)],
            foot: foot(std::iter::once(close).chain(check)),
        }
    }

    fn field_part(
        &self,
        field: &Field,
        busy: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (below, wrong) = self.below_field(field, cx);
        // The link itself is gone, so the empty field is not wrong.
        let marked = wrong && field.note != Some(Note::Link);
        let reveal = self.reveal == Some(Part::Field);
        div()
            .debug_selector(|| "project-card-repository".into())
            .track_focus(&field.part)
            .relative()
            .flex_shrink_0()
            .when(reveal, |s| s.child(bring_into_view(&self.scroll)))
            .child(title("project-card-field-title", words::REPOSITORY))
            .child(
                Input::new(&field.input)
                    .aria_label(format!("{}. {below}", words::REPOSITORY))
                    // Its own height is only for several lines.
                    .min_h(px(theme::ROW))
                    .bg(rgb(p.canvas))
                    .font_family(fonts::RECORDS)
                    .text_size(px(theme::CONTROL))
                    .disabled(busy)
                    .when(marked, |input| input.border_color(rgb(p.denied.text))),
            )
            .child(
                paragraph("project-card-hint", below)
                    .mt(px(8.))
                    .text_size(px(theme::RECORD))
                    .line_height(px(18.))
                    .text_color(rgb(if wrong { p.denied.text } else { p.secondary })),
            )
            .into_any_element()
    }

    /// The agents as one control: Tab stops once, and the arrow keys choose.
    fn agents_part(
        &self,
        busy: bool,
        p: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let offered = self.offered();
        if offered.is_empty() {
            return None;
        }
        let count = offered.len();
        let rows = offered.into_iter().enumerate().map(|(i, (agent, access))| {
            let at = Agent::ALL.iter().position(|other| *other == agent);
            let focus = &self.choices[at.expect("every agent")];
            let (name, can) = (agent_name(agent), words::can(access));
            let chosen = self.chosen == Some(agent);
            let id = match agent {
                Agent::ClaudeCode => "choose-claude-code",
                Agent::Codex => "choose-codex",
                Agent::Other => "choose-other",
            };
            let second = if chosen { p.text } else { p.secondary };
            Radio::new(id)
                .debug_selector(move || id.into())
                .accessibility_label(format!("{name}. {can}"))
                .checked(chosen)
                .disabled(busy)
                .track_focus(focus)
                .set_position(i + 1, count)
                .on_change({
                    let choose = cx.listener(move |card, _: &(), _, cx| card.choose(agent, cx));
                    move |_, _, window, cx| choose(&(), window, cx)
                })
                .relative()
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(theme::CONTROL_RADIUS))
                .cursor_default()
                .map(|row| match chosen {
                    true => row.bg(rgb(p.selection)),
                    false if busy => row,
                    false => row.hover(|s| s.bg(rgb(p.hover))),
                })
                .child(Icon::new(icons::AGENT).size(px(ICON)).flex_shrink_0())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                        .child(small(can, p).text_color(rgb(second))),
                )
                .when(chosen, |row| {
                    row.child(Icon::new(icons::DONE).size(px(ICON)).flex_shrink_0())
                })
                .children(theme::focus_ring(focus, window, cx))
        });
        let rows: Vec<_> = rows.collect();
        let reveal = self.reveal == Some(Part::Agents);
        let part = div()
            .track_focus(&self.agents)
            .relative()
            .flex_shrink_0()
            .when(reveal, |s| s.child(bring_into_view(&self.scroll)))
            .child(title("project-card-agents-title", words::AGENT))
            .child(
                RadioGroup::new("project-card-agents")
                    .debug_selector(|| "project-card-agents".into())
                    .aria_label(words::AGENT)
                    .flex()
                    .flex_col()
                    .p(px(4.))
                    .rounded(px(theme::CARD_RADIUS))
                    .border_1()
                    .border_color(rgb(p.divider))
                    .children(rows),
            );
        Some(part.into_any_element())
    }
}

/// The picture, the question and one line about it.
fn head(
    picture: Picture,
    title: String,
    about: String,
    p: Palette,
    cx: &gpui_kit::App,
) -> AnyElement {
    let about = (!about.is_empty())
        .then(|| paragraph("project-card-about", about).text_color(rgb(p.secondary)));
    let question = card::question("project-card-title", title.clone()).child(title);
    card::head(picture::draw(picture, card::ask(cx), p), question, about).into_any_element()
}

/// What the owner has to know first, in a yellow box.
fn note(id: &'static str, why: Point, edges: bool, p: Palette) -> AnyElement {
    card::note(id, why.said(), p.stale, edges, p)
        .child(card::item(why.icon, why.title, why.text, p.stale))
        .into_any_element()
}

fn points(points: Vec<Point>, p: Palette) -> AnyElement {
    let points = points.into_iter().map(|point| card::Point {
        said: point.said(),
        icon: point.icon,
        title: point.title,
        text: point.text,
    });
    card::points(["project-card-points", "project-card-point"], points, p).into_any_element()
}

fn foot(buttons: impl IntoIterator<Item = Action>) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(10.))
        .children(buttons)
        .into_any_element()
}
