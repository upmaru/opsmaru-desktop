//! Draws the card.
use super::{Card, Form, Opening, Over, Place, Pressed, Stage, Step, picture, words};
use crate::{
    fonts, icons,
    parts::{Action, shadow},
    scroll::{bring_into_view, scroll_by_key},
    theme::{self, Material, Pair, Palette},
};
use gpui_kit::{
    AnyElement, App, Context, Div, FontFeatures, FontWeight, HighlightStyle, IntoElement,
    RenderOnce, Role, SharedString, Stateful, StyledText, TextStyle, Window,
    assets::IconName,
    base::A11yDisabledExt,
    canvas,
    component::{
        FocusTrapElement, Icon, Theme,
        input::{Escape, Input},
        live_region::LiveRegion,
    },
    div,
    prelude::*,
    px, rgb, rgba,
};
use words::{Course, Ending, Face, LineState, Reason, Terms, Tone};

const WIDTH: f32 = 540.;
const PANEL: f32 = 420.;
/// Beside what the card shows. The approved picture has the line around the
/// panel outside its 420, so the lines of its texts are 2 longer.
const SIDE: f32 = 24.;
const PANEL_SIDE: f32 = 23.;
/// Between the picture and the question.
const BESIDE: f32 = 16.;
const RADIUS: f32 = 24.;
/// Around the card in the window.
const AROUND: f32 = 20.;
/// Behind the card.
const VEIL: u32 = 0x0b122440;
/// A box and a point have their icon here, and their text after it.
const ICON: f32 = 16.;
/// The line and the space above what never scrolls, while the middle does.
const ABOVE: f32 = 12.;

/// `ask` and `ask-tint`, in Light and in Dark. Only this card needs them.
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

/// The colors of the exact request, which is dark in both themes.
#[derive(Clone, Copy)]
pub(super) struct Code {
    pub fill: u32,
    pub text: u32,
    /// For the name of the tool.
    pub muted: u32,
    /// For the name of a value.
    pub flag: u32,
}

/// `code`, `on-code`, `code-muted` and `code-flag`.
pub(super) const CODE: [Code; 2] = [
    Code {
        fill: 0x0f1630,
        text: 0xe8edfa,
        muted: 0xa3aecb,
        flag: 0x9fc2ff,
    },
    Code {
        fill: 0x080c15,
        text: 0xe2e9f7,
        muted: 0x97a4c0,
        flag: 0xd9a4f2,
    },
];

/// What the card draws with.
#[derive(Clone, Copy)]
struct Colors {
    p: Palette,
    ask: Pair,
    code: Code,
    /// With more contrast, a fill alone does not mark a box.
    edges: bool,
    /// The room for an amount and its normal together. The rest is for the
    /// name before them.
    amounts: f32,
}

impl Colors {
    fn new(p: Palette, place: Place, cx: &App) -> Self {
        let dark = usize::from(Theme::global(cx).mode.is_dark());
        Self {
            p,
            ask: ASK[dark],
            code: CODE[dark],
            edges: theme::material(cx) == Material::Contrast,
            amounts: match place {
                Place::Window => 300.,
                Place::MenuBar => 210.,
            },
        }
    }

    fn tone(self, tone: Tone) -> Pair {
        match tone {
            Tone::Ask => self.ask,
            Tone::Fine => self.p.current,
            Tone::Warning => self.p.stale,
            Tone::Plain => Pair {
                text: self.p.text,
                fill: self.p.sidebar,
            },
        }
    }
}

/// The colors of every box.
#[cfg(test)]
pub(super) fn tones(p: Palette, cx: &App) -> [Pair; 4] {
    let c = Colors::new(p, Place::Window, cx);
    [Tone::Ask, Tone::Fine, Tone::Warning, Tone::Plain].map(|tone| c.tone(tone))
}

/// The parts of the card, from top to bottom.
struct Parts {
    /// For assistive technology, with the first words of the card.
    name: String,
    head: AnyElement,
    middle: Vec<AnyElement>,
    third: Option<AnyElement>,
    foot: AnyElement,
}

impl Card {
    pub(super) fn draw(
        &mut self,
        p: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let c = Colors::new(p, self.place, cx);
        let parts = self.parts(c, window, cx);
        self.reveal = false;
        let scrolls = self.scrolls;
        let wide = self.place == Place::Window;
        let side = if wide { SIDE } else { PANEL_SIDE };
        let fixed = |part: Div| {
            part.flex_shrink_0().px(px(side)).when(scrolls, |s| {
                s.pt(px(ABOVE)).border_t_1().border_color(rgb(p.divider))
            })
        };
        let (above, below) = match parts.third {
            Some(third) => (
                Some(fixed(div().pb(px(16.))).child(third)),
                div().flex_shrink_0().px(px(side)),
            ),
            None => (None, fixed(div())),
        };
        let card = div()
            .id("request-card")
            .debug_selector(|| "request-card".into())
            .role(Role::Dialog)
            .aria_label(parts.name)
            .relative()
            .flex()
            .flex_col()
            .w(px(if wide { WIDTH } else { PANEL }))
            .max_w_full()
            .max_h_full()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(RADIUS))
            .border_1()
            .border_color(rgb(p.divider))
            .bg(rgb(p.surface))
            // GPUI blurs twice as far as the design's number says.
            .shadow(vec![shadow(24., 40., 0x0b122452)])
            .text_color(rgb(p.text))
            .text_size(px(theme::CONTROL))
            .line_height(px(20.))
            .occlude()
            // The press that opened the card, or that is held, presses nothing.
            .capture_key_down(
                cx.listener(|card, event: &gpui_kit::KeyDownEvent, window, cx| {
                    let just_returned = card.deny.is_focused(window)
                        && card
                            .deny_after
                            .is_some_and(|until| cx.background_executor().now() < until);
                    if (event.is_held || just_returned)
                        && matches!(event.keystroke.key.as_str(), "enter" | "space")
                    {
                        cx.stop_propagation();
                    }
                }),
            )
            // A field takes the key as an action.
            .capture_action(cx.listener(|card, _: &Escape, window, cx| {
                cx.stop_propagation();
                card.close(window, cx);
            }))
            .on_key_down(
                cx.listener(|card, event: &gpui_kit::KeyDownEvent, window, cx| {
                    let key = &event.keystroke;
                    if key.key == "escape" && !key.modifiers.modified() {
                        cx.stop_propagation();
                        card.close(window, cx);
                    } else if !card.is_typing(window, cx) && scroll_by_key(&card.scroll, event) {
                        cx.stop_propagation();
                        cx.notify();
                    }
                }),
            )
            .child(
                LiveRegion::new("request-news", self.said.clone())
                    .absolute()
                    .size_0()
                    .overflow_hidden(),
            )
            .child(
                div()
                    .id("request-middle")
                    .debug_selector(|| "request-middle".into())
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .px(px(side))
                    .pt(px(30.))
                    .pb(px(16.))
                    .gap(px(14.))
                    .child(parts.head)
                    .children(parts.middle),
            )
            .children(above)
            // GPUI keeps a pending mouse down by element ID across renders.
            .child(
                below
                    .id(("request-actions", self.action_key))
                    .pb(px(22.))
                    .child(parts.foot),
            )
            .child(self.measure(cx))
            .focus_trap("request-card", &self.panel);
        let place = div()
            .id("request")
            .debug_selector(|| "request".into())
            .flex()
            .flex_col()
            .items_center()
            .justify_center();
        match wide {
            // It takes the whole window, and a press beside it does nothing.
            true => place
                .absolute()
                .inset_0()
                .p(px(AROUND))
                .bg(rgba(VEIL))
                .occlude(),
            false => place.max_h_full().min_h_0(),
        }
        .child(card)
    }

    fn is_typing(&self, window: &Window, cx: &App) -> bool {
        let form = self.form.as_ref().filter(|_| self.second);
        form.is_some_and(|form| form.parts.iter().any(|p| p.contains_focused(window, cx)))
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

    fn parts(&self, c: Colors, window: &mut Window, cx: &mut Context<Self>) -> Parts {
        let at = self.moment();
        if let Stage::Opening(opening) = &self.stage {
            let course = words::course(opening, &at);
            return self.course(course, opening, c, cx);
        }
        let form = self.form.as_ref().filter(|_| self.second);
        if let (Some(form), Some(container)) = (form, self.request.container()) {
            let terms = words::terms(&self.request, container, form.proposal.offered(), &at);
            return self.second_step(terms, form, c, cx);
        }
        if let Stage::Over(why) = self.stage {
            let ending = words::over(&self.request, why, self.given.as_ref(), &at);
            let checking = match why {
                Over::Unknown { checking } => Some(checking),
                Over::Ended(_) | Over::Approved => None,
            };
            return self.over(ending, checking, c, cx);
        }
        match words::face(&self.request, self.place, self.news, &at) {
            Some(face) => self.first_step(face, c, window, cx),
            None => self.over(words::unreadable(&self.request, &at), None, c, cx),
        }
    }

    fn first_step(
        &self,
        face: Face,
        c: Colors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Parts {
        let busy = matches!(self.stage, Stage::Sending(_));
        let news = face.news.map(|news| reason("request-changed", news, c));
        let middle = news
            .into_iter()
            .chain(face.reason.map(|why| reason("request-reason", why, c)))
            .chain([points(face.points, c)])
            .chain(face.exact.map(|request| exact(request, c)));
        let third = face
            .third
            .map(|words| self.third(words, busy, c.p, window, cx));
        let approves = !matches!(self.request.wants, super::Wants::NoMoreProjects { .. });
        let main = self.pressed(
            Action::new("request-approve", face.main, &self.main).primary(),
            Pressed::Main,
            self.approval().filter(|_| approves),
        );
        let main = main.on_press(cx.listener(|card, _, window, cx| card.approve(window, cx)));
        let deny = self.pressed(
            Action::new("request-deny", words::DENY, &self.deny),
            Pressed::Deny,
            None,
        );
        let deny = deny.on_press(cx.listener(|card, _, window, cx| card.deny(window, cx)));
        Parts {
            name: format!("{} {}", face.question, face.about),
            middle: middle.collect(),
            head: self.head(face.picture, face.question, face.about, c),
            third,
            foot: foot(face.note, [deny, main], c.p),
        }
    }

    /// The picture, the question and one line about it.
    fn head(
        &self,
        picture: words::Picture,
        question: String,
        about: String,
        c: Colors,
    ) -> AnyElement {
        let drawn = words::with_names(&question, &self.request);
        // The panel is too narrow for most questions.
        let room = PANEL - 2. * (PANEL_SIDE + 1.) - picture::SIZE - BESIDE;
        let room = (self.place == Place::MenuBar).then_some(room);
        let said = about.clone();
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(BESIDE))
            .child(picture::draw(picture, c.ask, c.p))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .id("request-question")
                            .debug_selector(|| "request-question".into())
                            .role(Role::Heading)
                            .aria_level(2)
                            .aria_label(question)
                            .text_size(px(theme::TITLE))
                            .line_height(px(25.))
                            .font_weight(FontWeight::SEMIBOLD)
                            // The exact request has all of a long name.
                            .line_clamp(3)
                            .text_ellipsis()
                            .child(Question(drawn, room)),
                    )
                    .child(
                        // Its end says when the agent asked, so a long reason
                        // goes on in the next line.
                        paragraph("request-about", words::with_time(about))
                            .aria_label(said)
                            .text_color(rgb(c.p.secondary)),
                    ),
            )
            .into_any_element()
    }

    /// The mark of Touch ID, only if macOS asks for it.
    fn approval(&self) -> Option<IconName> {
        self.host.confirms.then_some(icons::APPROVE)
    }

    /// While an answer is on its way, no button does anything, and the one that
    /// was pressed says so.
    fn pressed(&self, button: Action, which: Pressed, icon: Option<IconName>) -> Action {
        let (busy, icon) = match self.stage {
            Stage::Sending(pressed) if pressed == which => (true, Some(icons::PROGRESS)),
            Stage::Sending(_) => (true, icon),
            _ => (false, icon),
        };
        let button = button.disabled(busy);
        match icon {
            Some(icon) => button.icon(icon),
            None => button,
        }
    }

    fn third(
        &self,
        [title, text]: [String; 2],
        busy: bool,
        p: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ring = theme::focus_ring(&self.third, window, cx)
            .map(|ring| ring.inset(px(-1.)).rounded(px(10.)));
        div()
            .id("request-third")
            .debug_selector(|| "request-third".into())
            .role(Role::Button)
            .aria_label(format!("{title} {text}"))
            .track_focus(&self.third)
            .relative()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(12.))
            .py(px(9.))
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(p.divider))
            .bg(rgb(p.surface))
            .cursor_default()
            .when(busy, |s| s.bg(rgb(p.sidebar)).text_color(rgb(p.secondary)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(small(text, p)),
            )
            .child(Icon::new(icons::NEXT).size(px(ICON)).flex_shrink_0())
            .children(ring)
            .when(!busy, |s| {
                s.hover(|s| s.bg(rgb(p.hover)))
                    .on_click(cx.listener(|card, _, window, cx| card.choose_third(window, cx)))
            })
            .a11y_disabled(busy)
            .into_any_element()
    }

    /// Nobody can answer here. **Check again** is there only if it says whether
    /// the app checks.
    fn over(
        &self,
        ending: Ending,
        checking: Option<bool>,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> Parts {
        let close = Action::new("request-close", words::CLOSE, &self.close)
            .on_press(cx.listener(|card, _, window, cx| card.close(window, cx)));
        let check = checking.map(|checking| {
            Action::new("request-check", words::CHECK, &self.main)
                .primary()
                .icon(if checking {
                    icons::PROGRESS
                } else {
                    icons::REFRESH
                })
                .disabled(checking)
                .on_press(cx.listener(|card, _, window, cx| card.check(window, cx)))
        });
        let picture = words::picture(&self.request.wants);
        let Ending {
            question,
            about,
            reason: why,
        } = ending;
        Parts {
            name: format!("{question} {}", why.said()),
            head: self.head(picture, question, about, c),
            middle: vec![reason("request-over", why, c)],
            third: None,
            foot: foot(String::new(), std::iter::once(close).chain(check), c.p),
        }
    }

    fn second_step(&self, terms: Terms, form: &Form, c: Colors, cx: &mut Context<Self>) -> Parts {
        let p = c.p;
        let busy = matches!(self.stage, Stage::Sending(_));
        let totals = form.totals(cx);
        let limits = div()
            .rounded(px(theme::CARD_RADIUS))
            .border_1()
            .border_color(rgb(p.divider))
            .px(px(14.))
            .children(terms.each.into_iter().enumerate().map(|(i, limit)| {
                let words::Limit { name, lines } = limit;
                let said = lines
                    .iter()
                    .flat_map(|(value, was)| [Some(value), was.as_ref()]);
                let said = Vec::from_iter(said.flatten().cloned()).join(". ");
                div()
                    .id(("limit", i))
                    .debug_selector(move || format!("limit-{name}"))
                    .role(Role::Group)
                    .aria_label(format!("{name}: {said}"))
                    .flex()
                    .py(px(7.))
                    .when(i > 0, |s| s.border_t_1().border_color(rgb(p.divider)))
                    .child(
                        div()
                            .flex_shrink_0()
                            .w(px(96.))
                            .pr(px(8.))
                            .text_color(rgb(p.secondary))
                            .child(name),
                    )
                    .child(div().flex_1().min_w_0().children(lines.into_iter().map(
                        |(value, was)| {
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_x(px(4.))
                                .child(div().min_w_0().child(value))
                                .children(was.map(|was| changed(was, c)))
                        },
                    )))
            }));
        let before = self.request.container().and_then(|c| c.normal());
        let fields = super::Field::ALL.into_iter().enumerate().map(|(i, field)| {
            let (name, unit) = (words::field(field), words::unit(field));
            let value = form.fields[i].read(cx).value();
            let value = form.proposal.read(field, &value);
            let wrong = value.err().map(|why| words::problem(field, why));
            let value = value.ok();
            let below = before.map(|before| words::before(field, value, before));
            let below_it = below.as_ref().map_or("", |(_, words)| words);
            let said = [unit, below_it, wrong.as_deref().unwrap_or_default()];
            let said = Vec::from_iter(said.into_iter().filter(|s| !s.is_empty())).join(", ");
            let label = match said.is_empty() {
                true => format!("{name} together"),
                false => format!("{name} together, {said}"),
            };
            let input = Input::new(&form.fields[i])
                .aria_label(label)
                .h(px(theme::ROW))
                .bg(rgb(p.canvas))
                .text_size(px(theme::CONTROL))
                .disabled(busy)
                .when(wrong.is_some(), |input| {
                    input.border_color(rgb(p.denied.text))
                })
                .when(!unit.is_empty(), |input| {
                    input.suffix(div().text_color(rgb(p.secondary)).child(unit))
                });
            div()
                .debug_selector(move || format!("total-{name}"))
                .track_focus(&form.parts[i])
                .flex_1()
                .min_w_0()
                .text_size(px(theme::SMALL))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(p.secondary))
                .child(name)
                .child(
                    div()
                        .my(px(4.))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(rgb(p.text))
                        .child(input),
                )
                .children(below.map(|(differs, words)| match differs {
                    true => changed(words, c),
                    false => div().child(words),
                }))
        });
        let (hint, wrong) = match &totals {
            Ok(totals) => (words::room(&form.proposal, *totals), false),
            Err((field, why)) => (words::problem(*field, *why), true),
        };
        let all = div()
            .relative()
            .children((self.reveal).then(|| bring_into_view(&self.scroll)))
            .child(title("request-all", terms.all))
            .child(div().flex().gap(px(10.)).children(fields))
            .child(
                paragraph("request-hint", hint)
                    .mt(px(8.))
                    .text_size(px(theme::RECORD))
                    .line_height(px(18.))
                    .text_color(rgb(if wrong { p.denied.text } else { p.secondary })),
            );
        let main = Action::new("request-approve", terms.main, &self.main).primary();
        let main = self
            .pressed(main, Pressed::Main, self.approval())
            .disabled(busy || totals.is_err());
        let main =
            main.on_press(cx.listener(|card, _, window, cx| card.approve_as_normal(window, cx)));
        let back = Action::new("request-back", words::BACK, &self.back)
            .disabled(busy)
            .on_press(cx.listener(|card, _, window, cx| card.go_back(window, cx)));
        Parts {
            name: format!("{} {}", terms.question, terms.about),
            head: self.head(
                words::Picture::Waiting,
                terms.question.into(),
                terms.about,
                c,
            ),
            middle: vec![
                paragraph("request-terms", terms.text).into_any_element(),
                div()
                    .flex_shrink_0()
                    .child(title("request-each", words::EACH.into()))
                    .child(limits)
                    .into_any_element(),
                all.flex_shrink_0().into_any_element(),
                reason("request-reason", terms.reason, c),
            ],
            third: None,
            foot: foot(terms.note, [back, main], p),
        }
    }

    /// The steps after the owner has approved a project.
    fn course(
        &self,
        course: Course,
        opening: &Opening,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> Parts {
        let p = c.p;
        let last = course.steps.len() - 1;
        let steps = course.steps.into_iter().enumerate().map(|(i, line)| {
            let (icon, color, said) = match line.state {
                LineState::Done => (icons::DONE, p.current.text, "done"),
                LineState::Going => (icons::PROGRESS, p.live.text, "under way"),
                LineState::Failed => (icons::FAILED, p.denied.text, "not finished"),
                LineState::Next => (icons::NEUTRAL, p.secondary, "not started"),
            };
            let text = line.text.unwrap_or_default();
            let words = [&line.title[..], said, &line.time, text];
            let words = words.into_iter().filter(|s| !s.is_empty());
            div()
                .id(("request-step", i))
                .debug_selector(move || format!("request-step-{i}"))
                .role(Role::ListItem)
                .aria_label(Vec::from_iter(words).join(", "))
                .relative()
                .flex()
                .gap(px(10.))
                // From one icon to the next.
                .when(i < last, |s| {
                    s.pb(px(14.)).child(
                        div()
                            .absolute()
                            .left(px(ICON / 2. - 0.5))
                            .top(px(21.))
                            .bottom(px(1.))
                            .w(px(1.))
                            .bg(rgb(p.divider)),
                    )
                })
                .child(div().w(px(20.)).flex_shrink_0().child(mark(icon, color)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(line.title)
                        .children(line.text.map(|text| small(text, p))),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(theme::SMALL))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(p.secondary))
                        .child(line.time),
                )
        });
        let steps = div()
            .id("request-steps")
            .role(Role::List)
            .aria_label("Steps")
            .flex()
            .flex_col()
            .flex_shrink_0()
            .children(steps);
        let close = if opening.step() == Step::Ready {
            Action::new("request-close", words::CLOSE, &self.close)
                .on_press(cx.listener(|card, _, window, cx| card.close(window, cx)))
        } else {
            Action::new("request-cancel", words::CANCEL, &self.cancel)
                .on_press(cx.listener(|card, _, window, cx| card.cancel(window, cx)))
        };
        let again = opening.stopped.map(|when| {
            let stop = (opening.step(), when);
            Action::new("request-again", words::AGAIN, &self.again)
                .primary()
                .icon(icons::REFRESH)
                .on_press(cx.listener(move |card, _, window, cx| card.go_on(stop, window, cx)))
        });
        Parts {
            name: format!("{}. {}", course.title, course.about),
            head: self.head(words::Picture::Place, course.title, course.about, c),
            middle: vec![steps.into_any_element()],
            third: None,
            foot: foot(course.note.into(), std::iter::once(close).chain(again), p),
        }
    }
}

fn mark(icon: IconName, color: u32) -> impl IntoElement {
    // In the middle of the first line.
    div()
        .flex_shrink_0()
        .h(px(20.))
        .flex()
        .items_center()
        .child(
            Icon::new(icon)
                .size(px(ICON))
                .flex_shrink_0()
                .text_color(rgb(color)),
        )
}

fn small(text: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .text_size(px(theme::RECORD))
        .line_height(px(18.))
        .text_color(rgb(p.secondary))
        .child(text.into())
}

/// What it was before.
fn changed(text: String, c: Colors) -> Div {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(c.ask.text))
        .child(text)
}

fn paragraph(id: &'static str, text: String) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::Paragraph)
        .aria_label(text.clone())
        .flex_shrink_0()
        .child(text)
}

/// Above a part of the second step.
fn title(id: &'static str, text: String) -> impl IntoElement {
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::Heading)
        .aria_level(3)
        .aria_label(text.clone())
        .mb(px(6.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

fn reason(id: &'static str, why: Reason, c: Colors) -> AnyElement {
    let (tone, p) = (c.tone(why.tone), c.p);
    let said = why.said();
    let items = why.items.into_iter().map(|item| {
        div()
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .text_color(rgb(tone.text))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(mark(item.icon, tone.text))
                    .child(div().flex_1().min_w_0().child(item.title)),
            )
            .when(!item.text.is_empty(), |s| {
                s.child(div().mt(px(2.)).pl(px(24.)).child(item.text))
            })
            .when(!item.rows.is_empty(), |s| {
                s.child(Comparison(item.rows, c.amounts, p))
            })
    });
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::Group)
        .aria_label(said)
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(10.))
        .px(px(14.))
        .py(px(12.))
        .rounded(px(theme::CARD_RADIUS))
        .bg(rgb(tone.fill))
        .when(c.edges, |s| s.border_1().border_color(rgb(p.control)))
        .children(items)
        .into_any_element()
}

/// How wide a text is in one line.
fn measured(text: &str, size: f32, weight: FontWeight, window: &Window) -> f32 {
    let style = TextStyle {
        font_weight: weight,
        ..window.text_style()
    };
    let runs = [style.to_run(text.len())];
    let line = text.to_owned().into();
    let system = window.text_system();
    f32::from(system.shape_line(line, px(size), &runs, None).width)
}

/// A question, in this room if the card is narrow.
#[derive(IntoElement)]
struct Question(String, Option<f32>);

impl RenderOnce for Question {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let Self(text, room) = self;
        let width = |text: &str| measured(text, theme::TITLE, FontWeight::SEMIBOLD, window);
        div().child(match room {
            Some(room) => even(text, room, width),
            None => text,
        })
    }
}

/// If a text needs two lines, they are about as long as each other, as in the
/// approved picture. A text that needs more goes on where it has no room.
pub(super) fn even(mut text: String, room: f32, width: impl Fn(&str) -> f32) -> String {
    if width(&text) <= room {
        return text;
    }
    let longer = |at: usize| width(&text[..at]).max(width(&text[at + 1..]));
    let spaces = text.match_indices(' ').map(|(at, _)| (at, longer(at)));
    let best = spaces.min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((at, _)) = best.filter(|(_, longer)| *longer <= room) {
        text.replace_range(at..=at, "\n");
    }
    text
}

/// Three columns: what it is about, what it wants, and what is normal. A long
/// text goes on in the next line, so nothing is cut, and the amounts stay below
/// each other.
#[derive(IntoElement)]
struct Comparison(Vec<words::Row>, f32, Palette);

impl RenderOnce for Comparison {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let Self(rows, room, p) = self;
        // As wide as the longest text of a column. If both have no room, each
        // gets at least half of it.
        let width = |texts: &mut dyn Iterator<Item = &String>, weight| {
            let widest = texts.map(|text| measured(text, theme::CONTROL, weight, window));
            widest.fold(0., f32::max).ceil()
        };
        let wants = width(&mut rows.iter().map(|row| &row.wants), FontWeight::SEMIBOLD);
        let normals = width(&mut rows.iter().map(|row| &row.normal), FontWeight::NORMAL);
        let half = room / 2.;
        let [wants, normals] = [
            wants.min(room - normals.min(half)),
            normals.min(room - wants.min(half)),
        ];
        let amount = |width, text| div().flex_shrink_0().w(px(width)).child(text);
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .mt(px(8.))
            .pl(px(24.))
            .children(rows.into_iter().enumerate().map(move |(i, row)| {
                div()
                    .debug_selector(move || format!("request-row-{i}"))
                    .flex()
                    .gap(px(16.))
                    .child(div().flex_1().min_w_0().child(row.name))
                    .child(amount(wants, row.wants).font_weight(FontWeight::SEMIBOLD))
                    .child(amount(normals, row.normal).text_color(rgb(p.secondary)))
            }))
    }
}

fn points(points: Vec<words::Point>, c: Colors) -> AnyElement {
    div()
        .id("request-points")
        .role(Role::List)
        .aria_label("What this means")
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(10.))
        .children(points.into_iter().enumerate().map(|(i, point)| {
            div()
                .id(("request-point", i))
                .debug_selector(move || format!("request-point-{i}"))
                .role(Role::ListItem)
                .aria_label(format!(
                    "{}. {}.",
                    point.title,
                    point.text.trim_end_matches('.')
                ))
                .flex()
                .gap(px(12.))
                .child(
                    div().flex_shrink_0().pt(px(2.)).child(
                        Icon::new(point.icon)
                            .size(px(18.))
                            .text_color(rgb(c.p.text)),
                    ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(point.title))
                        .child(small(point.text, c.p)),
                )
        }))
        .into_any_element()
}

/// The request as it was sent. A value that is too long goes on in the next
/// line, and nothing is left out.
fn exact(request: super::Exact, c: Colors) -> AnyElement {
    let tool = words::exact(&request.tool);
    let values = request.values.iter();
    let values = values.map(|(name, value)| {
        let shown = value.as_deref().map_or(words::HIDDEN.into(), words::exact);
        (words::exact(name), shown, value.is_none())
    });
    let values: Vec<_> = values.collect();
    let said = values
        .iter()
        .map(|(name, value, _)| format!(", {name} {value}"));
    let said = format!("Exact request: {tool}{}", String::from_iter(said));
    div()
        .id("request-exact")
        .debug_selector(|| "request-exact".into())
        .role(Role::Group)
        .aria_label(said)
        .flex_shrink_0()
        .px(px(14.))
        .py(px(10.))
        .rounded(px(10.))
        .bg(rgb(c.code.fill))
        .when(c.edges, |s| s.border_1().border_color(rgb(c.p.control)))
        .font_family(fonts::RECORDS)
        .font_features(FontFeatures::disable_ligatures())
        .text_size(px(theme::SMALL))
        .line_height(px(18.))
        .text_color(rgb(c.code.text))
        .child(div().text_color(rgb(c.code.muted)).child(tool))
        .child(
            div()
                .flex()
                .flex_wrap()
                // Two characters.
                .gap_x(px(14.))
                .children(values.into_iter().map(|(name, value, hidden)| {
                    let mark = |color: u32| HighlightStyle::color(rgb(color).into());
                    let mut marks = vec![(0..name.len(), mark(c.code.flag))];
                    let text = format!("{name} {value}");
                    // A value of several words has a line of its own.
                    let whole = value.contains(' ');
                    if hidden {
                        marks.push((name.len() + 1..text.len(), mark(c.code.muted)));
                    }
                    div()
                        .min_w_0()
                        .max_w_full()
                        .when(whole, |s| s.w_full())
                        .child(StyledText::new(text).with_highlights(marks))
                })),
        )
        .into_any_element()
}

fn foot(note: String, buttons: impl IntoIterator<Item = Action>, p: Palette) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(
            div()
                .id("request-note")
                .debug_selector(|| "request-note".into())
                .role(Role::Paragraph)
                .aria_label(note.clone())
                .flex_1()
                .min_w_0()
                .text_color(rgb(p.secondary))
                .child(note),
        )
        .children(buttons)
        .into_any_element()
}
