//! Draws a card. It has the measures of the card with the request of an agent.
use super::{Card, Field, Main, Note, Over, Part, Stage, words};
use crate::{
    access::agent_name,
    fonts, icons,
    parts::{Action, shadow},
    scene::{Kind, State, Tile},
    scroll::{bring_into_view, scroll_by_key},
    theme::{self, Material, Pair, Palette},
};
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, IntoElement, KeyDownEvent, PathBuilder, Role,
    SharedString, Stateful, Window,
    base::{Radio, RadioGroup},
    canvas,
    component::{
        FocusTrapElement, Icon, Theme,
        input::{Escape, Input},
        live_region::LiveRegion,
    },
    div, point,
    prelude::*,
    px, rgb, rgba,
};
use observation::pairing::Agent;
use words::{Picture, Point};

const WIDTH: f32 = 540.;
const RADIUS: f32 = 24.;
/// Around the card in the window.
const AROUND: f32 = 20.;
/// Behind the card.
const VEIL: u32 = 0x0b122440;
const ICON: f32 = 16.;
/// The line and the space above the buttons, while the middle scrolls.
const ABOVE: f32 = 12.;

/// `ask` and `ask-tint`, in Light and in Dark, for the empty place.
pub(super) const ASK: [Pair; 2] = [
    Pair {
        text: 0x8a2fb0,
        fill: 0xf8eafd,
    },
    Pair {
        text: 0xe0a8f7,
        fill: 0x3a1d4b,
    },
];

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
        let card = div()
            .id("project-card")
            .debug_selector(|| "project-card".into())
            .role(Role::Dialog)
            .aria_label(parts.name)
            .relative()
            .flex()
            .flex_col()
            .w(px(WIDTH))
            .max_w_full()
            .max_h_full()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(RADIUS))
            .border_1()
            .border_color(rgb(p.divider))
            .bg(rgb(p.surface))
            .shadow(vec![shadow(24., 40., 0x0b122452)])
            .text_color(rgb(p.text))
            .text_size(px(theme::CONTROL))
            .line_height(px(20.))
            .occlude()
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
                div()
                    .id("project-card-middle")
                    .debug_selector(|| "project-card-middle".into())
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .px(px(24.))
                    .pt(px(30.))
                    .pb(px(16.))
                    .gap(px(14.))
                    .child(parts.head)
                    .children(parts.middle),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(24.))
                    .pb(px(22.))
                    .when(scrolls, |s| {
                        s.pt(px(ABOVE)).border_t_1().border_color(rgb(p.divider))
                    })
                    .child(parts.foot),
            )
            .child(self.measure(cx))
            .focus_trap("project-card", &self.panel);
        div()
            .id("project-card-place")
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            // It takes the whole window, and a press beside it does nothing.
            .absolute()
            .inset_0()
            .p(px(AROUND))
            .bg(rgba(VEIL))
            .occlude()
            .child(card)
    }

    fn is_typing(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        let field = self.field.as_ref();
        field.is_some_and(|field| field.part.contains_focused(window, cx))
    }

    /// Notices whether the middle scrolls. The line and the space that this
    /// adds make the middle lower, and must not change the result.
    fn measure(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (scroll, scrolls) = (self.scroll.clone(), self.scrolls);
        let card = cx.entity().downgrade();
        canvas(
            move |_, window, cx| {
                let added = if scrolls { ABOVE + 1. } else { 0. };
                let now = f32::from(scroll.max_offset().y) > added + 0.5;
                if now != scrolls {
                    window.defer(cx, move |_, cx| {
                        _ = card.update(cx, |card, cx| {
                            card.scrolls = now;
                            cx.notify();
                        });
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_0()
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
                div()
                    .id("project-card-hint")
                    .debug_selector(|| "project-card-hint".into())
                    .role(Role::Paragraph)
                    .aria_label(below.clone())
                    .mt(px(8.))
                    .text_size(px(theme::RECORD))
                    .line_height(px(18.))
                    .text_color(rgb(if wrong { p.denied.text } else { p.secondary }))
                    .child(below),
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

/// Above a part of the card.
fn title(id: &'static str, text: &'static str) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Heading)
        .aria_level(3)
        .aria_label(text)
        .mb(px(6.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

fn small(text: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .text_size(px(theme::RECORD))
        .line_height(px(18.))
        .text_color(rgb(p.secondary))
        .child(text.into())
}

/// The picture, the question and one line about it.
fn head(
    picture: Picture,
    title: String,
    about: String,
    p: Palette,
    cx: &gpui_kit::App,
) -> AnyElement {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(16.))
        .child(draw_picture(picture, p, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .id("project-card-title")
                        .debug_selector(|| "project-card-title".into())
                        .role(Role::Heading)
                        .aria_level(2)
                        .aria_label(title.clone())
                        .text_size(px(theme::TITLE))
                        .line_height(px(25.))
                        .font_weight(FontWeight::SEMIBOLD)
                        // The page behind the card has all of a long name.
                        .line_clamp(3)
                        .text_ellipsis()
                        .child(title),
                )
                .when(!about.is_empty(), |s| {
                    s.child(
                        div()
                            .id("project-card-about")
                            .debug_selector(|| "project-card-about".into())
                            .role(Role::Paragraph)
                            .aria_label(about.clone())
                            .text_color(rgb(p.secondary))
                            .child(about),
                    )
                }),
        )
        .into_any_element()
}

/// What the owner has to know first, in a yellow box.
fn note(id: &'static str, why: Point, edges: bool, p: Palette) -> AnyElement {
    let tone = p.stale;
    let icon = Icon::new(why.icon).size(px(ICON)).flex_shrink_0();
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::Group)
        .aria_label(why.said())
        .flex_shrink_0()
        .px(px(14.))
        .py(px(12.))
        .rounded(px(theme::CARD_RADIUS))
        .bg(rgb(tone.fill))
        .when(edges, |s| s.border_1().border_color(rgb(p.control)))
        .child(
            div()
                .flex()
                .gap(px(8.))
                .text_color(rgb(tone.text))
                .font_weight(FontWeight::SEMIBOLD)
                // In the middle of the first line.
                .child(
                    div()
                        .flex_shrink_0()
                        .h(px(20.))
                        .flex()
                        .items_center()
                        .child(icon),
                )
                .child(div().flex_1().min_w_0().child(why.title)),
        )
        .child(div().mt(px(2.)).pl(px(24.)).child(why.text))
        .into_any_element()
}

fn points(points: Vec<Point>, p: Palette) -> AnyElement {
    div()
        .id("project-card-points")
        .role(Role::List)
        .aria_label("What this means")
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(10.))
        .children(points.into_iter().enumerate().map(|(i, point)| {
            let icon = Icon::new(point.icon).size(px(18.)).text_color(rgb(p.text));
            div()
                .id(("project-card-point", i))
                .debug_selector(move || format!("project-card-point-{i}"))
                .role(Role::ListItem)
                .aria_label(point.said())
                .flex()
                .gap(px(12.))
                .child(div().flex_shrink_0().pt(px(2.)).child(icon))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(point.title))
                        .child(small(point.text, p)),
                )
        }))
        .into_any_element()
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

/// The words of the card say what it shows, so it has no description. The
/// numbers are those of the picture on the card of a request.
fn draw_picture(picture: Picture, p: Palette, cx: &gpui_kit::App) -> impl IntoElement + use<> {
    const SIZE: f32 = 84.;
    const MARK: f32 = 24.;
    /// In the units of the scene: the width, and where an instance stands.
    const UNITS: f32 = 124.;
    const FOOT: [f32; 2] = [62., 74.];
    /// Half the width and depth of its base, the middle of the base above its
    /// foot, and its height.
    const HALF: [f32; 2] = [52., 27.6];
    const BASE: f32 = -8.;
    const HEIGHT: f32 = 60.;
    let scale = SIZE / UNITS;
    let ask = ASK[usize::from(Theme::global(cx).mode.is_dark())];
    let kind = match picture {
        Picture::Container => Kind::Container,
        Picture::Place => Kind::Other,
    };
    let [left, top] = [0, 1].map(|i| px((FOOT[i] - Tile::FOOT[i]) * scale));
    let tile = Tile::new(kind, State::Running).scale(scale);
    let over = match picture {
        // The app shows no logo of another company.
        Picture::Container => div()
            .absolute()
            .left(px((SIZE - MARK) / 2.))
            .top(px((FOOT[1] + BASE - HEIGHT / 2.) * scale - MARK / 2.))
            .child(
                Icon::new(icons::AGENT)
                    .size(px(MARK))
                    .text_color(rgb(p.text)),
            )
            .into_any_element(),
        Picture::Place => canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let [wide, deep] = HALF;
                let corners = [[0., -deep], [wide, 0.], [0., deep], [-wide, 0.]];
                let base = corners.map(|[x, y]| {
                    let at = [FOOT[0] + x, FOOT[1] + y + BASE].map(|at| px(at * scale));
                    bounds.origin + point(at[0], at[1])
                });
                let mut floor = PathBuilder::fill();
                floor.add_polygon(&base, true);
                if let Ok(floor) = floor.build() {
                    window.paint_path(floor, rgb(ask.fill));
                }
                let dash = px(5. * scale);
                let mut line = PathBuilder::stroke(px(1.6 * scale)).dash_array(&[dash, dash]);
                line.add_polygon(&base, true);
                if let Ok(line) = line.build() {
                    window.paint_path(line, rgb(ask.text));
                }
            },
        )
        .absolute()
        .size_full()
        .into_any_element(),
    };
    div()
        .relative()
        .flex_shrink_0()
        .size(px(SIZE))
        .child(div().absolute().left(left).top(top).child(tile))
        .child(over)
}
