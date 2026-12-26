//! Draws the pages of the first run.
use super::{Answer, Asked, Copying, Leave, Screen, Setup, estimate, words};
use crate::{
    mark,
    panel::{fact, group, section},
    theme::{self, Palette},
};
use gpui_kit::{
    AnyElement, Context, Div, FocusHandle, FontWeight, Role, Window,
    assets::IconName,
    component::{
        Disableable, FocusableExt, Icon, Sizable, alert::Alert, button::Button,
        button::ButtonVariants, description_list::DescriptionList, live_region::LiveRegion,
        progress::Progress as Bar, spinner::Spinner,
    },
    div,
    prelude::*,
    px, rgb,
};
use observation::setup::{Plan, Progress, Run, Stage, Step, StepState};

/// The width of the text, however wide the window.
const COLUMN: f32 = 600.;
const RING_GAP: f32 = 4.;
/// The mark before each step.
const ICON: f32 = 14.;
const ICON_GAP: f32 = 8.;
/// Removes services whose copy of Macus is gone.
const REMOVE: &str = "macus services remove --stale";

type Press = fn(&mut Setup, &mut Window, &mut Context<Setup>);

impl Setup {
    pub(super) fn draw(
        &mut self,
        p: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let announcement = self.announcement();
        let content = match self.screen.clone() {
            Screen::Welcome => return self.welcome(announcement, p, window, cx),
            Screen::Review { plan, changed } => review(&plan, changed, p),
            Screen::Answered(answer) => answered(&answer, p),
            Screen::Run(run) => match run.progress {
                Progress::Going => self.going(&run, p),
                Progress::Ready => column(),
                Progress::Failed(_) | Progress::Interrupted(_) => failed(&run, p),
            },
            Screen::NotStarted(_) | Screen::Silent => column().child(advice(p)),
        };
        let heading = self.heading();
        let sentence = self.sentence();
        let actions = self.actions(p, window, cx);
        self.frame(announcement, cx)
            .child(
                div()
                    .id("setup-scroll")
                    .flex()
                    .flex_col()
                    .items_center()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .px(px(theme::GUTTER))
                    .pb(px(theme::GUTTER))
                    .child(
                        column()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(self.title(heading))
                                    .child(paragraph("setup-sentence", sentence.into_owned(), p)),
                            )
                            .child(content),
                    ),
            )
            .children(actions)
            .into_any_element()
    }

    /// The page, below the strip that moves the window.
    fn frame(&self, announcement: String, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(|| "setup".into())
            .size_full()
            .flex()
            .flex_col()
            .text_size(px(theme::CONTROL))
            .on_key_down(cx.listener(|this, event, _, cx| this.scroll_by_key(event, cx)))
            .child(
                LiveRegion::new("setup-status", announcement)
                    .absolute()
                    .size_0()
                    .overflow_hidden(),
            )
            .child(div().flex_shrink_0().h(px(theme::HEADER)))
    }

    /// Has the focus when a page opens, so that a screen reader starts here.
    fn title(&self, heading: &'static str) -> impl IntoElement + use<> {
        div()
            .id("setup-title")
            .debug_selector(|| "setup-title".into())
            .track_focus(&self.page)
            .role(Role::Heading)
            .aria_level(1)
            .aria_label(heading)
            .text_size(px(theme::TITLE))
            .line_height(px(26.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(heading)
    }

    fn welcome(
        &self,
        announcement: String,
        p: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let checking = self.asked.is_some();
        let action = match self.host.location.warning() {
            Some(warning) => div()
                .id("location-warning")
                .debug_selector(|| "location-warning".into())
                .role(Role::Group)
                .aria_label(warning)
                .max_w(px(COLUMN))
                .text_left()
                .child(Alert::warning("location-alert", warning).small())
                .into_any_element(),
            None => div()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .child(primary(
                    "get-started",
                    if checking {
                        "Checking this Mac"
                    } else {
                        "Get Started"
                    },
                    checking,
                    &self.main,
                    Self::check,
                    window,
                    cx,
                ))
                .child(
                    div()
                        .text_size(px(theme::SMALL))
                        .text_color(rgb(p.secondary))
                        .child("This only looks at your Mac. You see what setup will do before it changes anything."),
                )
                .into_any_element(),
        };
        self.frame(announcement, cx)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .items_center()
                    .justify_center()
                    .text_center()
                    .px(px(theme::GUTTER))
                    // The same as the strip above, so that this is the middle.
                    .pb(px(theme::HEADER))
                    .gap(px(theme::GUTTER))
                    .child(mark::sized(WELCOME_MARK))
                    .child(
                        column()
                            .items_center()
                            .gap_1()
                            .child(self.title(self.heading()))
                            .child(paragraph("setup-sentence", self.sentence().into_owned(), p)),
                    )
                    .child(action),
            )
            .into_any_element()
    }

    fn going(&mut self, run: &Run, p: Palette) -> Div {
        let (done, left) = self.progress(run);
        let percent = (done * 100.).floor() as f32;
        let now = run.elapsed((self.clock)());
        let small = || {
            div()
                .text_size(px(theme::SMALL))
                .text_color(rgb(p.secondary))
        };
        column()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        Bar::new("setup-progress")
                            .value(percent)
                            .accessibility_label("Setup progress"),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(
                                small()
                                    .debug_selector(|| "setup-left".into())
                                    .child(left.unwrap_or_default()),
                            )
                            .child(small().child(format!("{percent} %"))),
                    ),
            )
            .child(steps(run, now, Self::current(run), None, p))
    }

    fn actions(
        &self,
        p: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let asked = self.asked.as_ref().map(|(asked, _)| *asked);
        let published = self.host.standing.published;
        // The main button, then whether diagnostics can be copied and whether
        // the owner can go on without setup.
        let (main, copy, skip): (Option<(&str, &str, Press)>, bool, bool) = match &self.screen {
            Screen::Welcome => return None,
            Screen::Review { .. } => (Some(("set-up", "Set Up", Self::start)), false, false),
            Screen::Answered(Answer::Homebrew(_) | Answer::Other(_)) => {
                (Some(("continue", "Continue", Self::go_on)), false, false)
            }
            Screen::Answered(_) => (Some(CHECK), false, published),
            Screen::Run(run) => match run.progress {
                Progress::Going => return None,
                Progress::Ready => (Some(("continue", "Continue", Self::go_on)), false, false),
                Progress::Failed(_) | Progress::Interrupted(_) => (
                    Some(("try-again", "Try Again", Self::start)),
                    true,
                    published,
                ),
            },
            Screen::NotStarted(_) | Screen::Silent => (Some(CHECK), true, published),
        };
        let main = main.map(|(id, label, press)| {
            let label = match asked {
                Some(Asked::Check) => "Checking this Mac",
                Some(Asked::Start) => "Starting setup",
                None => label,
            };
            primary(id, label, asked.is_some(), &self.main, press, window, cx)
        });
        let going = matches!(self.copying, Copying::Going(_));
        let copy = copy.then(|| {
            let (label, icon) = match self.copying {
                Copying::No => ("Copy Diagnostics", IconName::Copy),
                Copying::Going(_) => ("Collecting diagnostics", IconName::Copy),
                Copying::Done => ("Diagnostics copied", IconName::Check),
            };
            div().debug_selector(|| "copy-diagnostics".into()).child(
                Button::new("copy-diagnostics")
                    .label(label)
                    .icon(icon)
                    .outline()
                    .loading(going)
                    .track_focus(&self.copy)
                    .on_click(cx.listener(|this, _, w, cx| this.copy(w, cx))),
            )
        });
        let skip = skip.then(|| {
            div().debug_selector(|| "continue".into()).child(
                Button::new("continue")
                    .label("Continue")
                    .outline()
                    .track_focus(&self.skip)
                    .on_click(cx.listener(|this, _, w, cx| this.go_on(w, cx))),
            )
        });
        Some(
            div()
                .flex()
                .justify_center()
                .flex_shrink_0()
                .border_t_1()
                .border_color(rgb(p.divider))
                .px(px(theme::GUTTER))
                .py(px(theme::GAP))
                .child(
                    div()
                        .w_full()
                        .max_w(px(COLUMN))
                        .flex()
                        .items_center()
                        .gap_2()
                        .children(main)
                        .children(copy)
                        .children(skip),
                ),
        )
    }

    fn go_on(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(Leave::Continue);
    }
}

const CHECK: (&str, &str, Press) = ("check-again", "Check Again", Setup::check);
const WELCOME_MARK: f32 = 72.;

fn column() -> Div {
    div()
        .w_full()
        .max_w(px(COLUMN))
        .flex()
        .flex_col()
        .gap(px(theme::GAP))
}

fn paragraph(id: &'static str, text: String, p: Palette) -> impl IntoElement {
    div()
        .id(id)
        .debug_selector(|| id.to_owned())
        .role(Role::Paragraph)
        .aria_label(text.clone())
        .text_color(rgb(p.secondary))
        .whitespace_normal()
        .child(text)
}

fn primary(
    id: &'static str,
    label: &'static str,
    waiting: bool,
    focus: &FocusHandle,
    press: Press,
    window: &mut Window,
    cx: &mut Context<Setup>,
) -> impl IntoElement + use<> {
    div()
        .debug_selector(|| id.to_owned())
        .relative()
        // The ring goes around the fill, on the page behind it.
        .m(px(-RING_GAP))
        .p(px(RING_GAP))
        .children(theme::focus_ring(focus, window, cx))
        .child(
            Button::new(id)
                .label(label)
                .primary()
                .loading(waiting)
                .disabled(waiting)
                .track_focus(focus)
                // A filled button has no border for Kit's ring to color.
                .focus_ring(false)
                .on_click(cx.listener(move |this, _, w, cx| press(this, w, cx))),
        )
}

fn review(plan: &Plan, changed: bool, p: Palette) -> Div {
    let download = match plan.download {
        Some(bytes) => estimate::size(bytes),
        None => "Already on this Mac".into(),
    };
    let facts = [
        ("Download", download),
        ("Processors", plan.processors.to_string()),
        ("Memory", estimate::memory(plan.memory_mib)),
        ("Disk", format!("{} GB", plan.disk_gib)),
        ("Folder", plan.folder.clone()),
    ];
    let facts = facts.into_iter().fold(
        DescriptionList::horizontal()
            .columns(1)
            .bordered(false)
            .label_width(px(110.)),
        |list, (name, value)| list.item(name, fact(name, &value), 1),
    );
    let steps = Stage::ALL.into_iter().map(|stage| {
        let skipped = plan.skipped.contains(&stage);
        let title = words::title(stage);
        let state = if skipped {
            StepState::AlreadyDone
        } else {
            StepState::Pending
        };
        row(
            stage,
            format!("{title}{}", if skipped { ", already done" } else { "" }),
        )
        .child(icon(state, p))
        .child(div().flex_1().min_w_0().child(title))
        .when(skipped, |row| row.child(aside("Already done".into(), p)))
    });
    column()
        .when(changed, |column| {
            column.child(
                div()
                    .id("plan-changed")
                    .role(Role::Group)
                    .aria_label(words::CHANGED)
                    .child(Alert::info("plan-alert", words::CHANGED).small()),
            )
        })
        .child(group("setup-plan", p).child(facts))
        .child(section("Steps"))
        .child(
            group("setup-steps", p).child(
                div()
                    .id("steps")
                    .role(Role::List)
                    .aria_label("Steps")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(steps),
            ),
        )
}

fn answered(answer: &Answer, p: Palette) -> Div {
    let path = match answer {
        Answer::Homebrew(path) | Answer::Other(path) | Answer::Missing(path) => Some(path),
        _ => None,
    };
    column()
        .when_some(path, |column, path| {
            column.child(
                group("setup-copy", p).child(
                    DescriptionList::horizontal()
                        .columns(1)
                        .bordered(false)
                        .label_width(px(110.))
                        .item("Copy", fact("Copy", path), 1),
                ),
            )
        })
        .when(matches!(answer, Answer::Missing(_)), |column| {
            column.child(
                group("setup-command", p).child(
                    div()
                        .id("command")
                        .role(Role::Group)
                        .aria_label(format!("Command: {REMOVE}"))
                        .font_family(crate::fonts::RECORDS)
                        .font_features(gpui_kit::FontFeatures::disable_ligatures())
                        .text_size(px(theme::RECORD))
                        .child(REMOVE),
                ),
            )
        })
}

fn failed(run: &Run, p: Palette) -> Div {
    let (Progress::Failed(why) | Progress::Interrupted(why)) = &run.progress else {
        return column();
    };
    let now = run.elapsed(run.started);
    let why = why.as_ref().map(|why| why.text().to_owned());
    let at = Setup::current(run);
    // A failure that belongs to no step stands on its own.
    let alone = run.failed().is_none();
    column()
        .when_some(why.clone().filter(|_| alone), |column, why| {
            column.child(problem(why, p))
        })
        .child(steps(run, now, at, why.filter(|_| !alone), p))
        .child(advice(p))
}

/// The message of Macus, as it is.
fn problem(why: String, p: Palette) -> impl IntoElement {
    div()
        .id("setup-problem")
        .debug_selector(|| "setup-problem".into())
        .role(Role::Paragraph)
        .aria_label(why.clone())
        .rounded(px(theme::CONTROL_RADIUS))
        .bg(rgb(p.denied.fill))
        .text_color(rgb(p.denied.text))
        .px_3()
        .py_2()
        .whitespace_normal()
        .child(why)
}

fn advice(p: Palette) -> impl IntoElement {
    paragraph(
        "setup-advice",
        "Copy Diagnostics copies the status of Macus and the end of its setup log. It sends nothing. Read the text before you share it.".into(),
        p,
    )
}

/// `at` is the step to show in full, and `why` is the message of its failure.
fn steps(
    run: &Run,
    now: u64,
    at: Option<Stage>,
    why: Option<String>,
    p: Palette,
) -> impl IntoElement {
    let going = run.progress == Progress::Going;
    let rows = run.steps().map(|(stage, step)| {
        let title = words::title(stage);
        let open = at == Some(stage) && (going || step.state == StepState::Failed);
        // A run that was interrupted no longer works on its step.
        let state = match step.state {
            StepState::Active if !going => StepState::Failed,
            state => state,
        };
        let status = status(step, state, now, going);
        let label = match &status {
            Some(status) => format!("{title}, {}, {status}", spoken(state)),
            None => format!("{title}, {}", spoken(state)),
        };
        let body = open && going;
        row(stage, label)
            .flex_col()
            .items_stretch()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(ICON_GAP))
                    .child(icon(state, p))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .when(open, |title| title.font_weight(FontWeight::SEMIBOLD))
                            .when(state == StepState::Pending, |title| {
                                title.text_color(rgb(p.secondary))
                            })
                            .child(title),
                    )
                    .children(status.map(|status| aside(status, p))),
            )
            .when(body, |row| {
                row.child(
                    below()
                        .text_color(rgb(p.secondary))
                        .child(words::explanation(stage)),
                )
                .children(detail(stage, step, now, p).map(|detail| below().child(detail)))
            })
            .when_some(why.clone().filter(|_| open), |row, why| {
                row.child(below().child(problem(why, p)))
            })
    });
    group("setup-steps", p).child(
        div()
            .id("steps")
            .role(Role::List)
            .aria_label("Steps")
            .flex()
            .flex_col()
            .gap_1()
            .children(rows),
    )
}

fn row(stage: Stage, label: String) -> gpui_kit::Stateful<Div> {
    div()
        .id(("step", stage as usize))
        .debug_selector(|| format!("step-{}", stage as usize))
        .role(Role::ListItem)
        .aria_label(label)
        .flex()
        .items_center()
        .gap_2()
}

/// What belongs to a step, below its title.
fn below() -> Div {
    div().pl(px(ICON + ICON_GAP))
}

fn aside(text: String, p: Palette) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .text_size(px(theme::SMALL))
        .line_height(px(20.))
        .text_color(rgb(p.secondary))
        .child(text)
}

fn spoken(state: StepState) -> &'static str {
    match state {
        StepState::Pending => "not started",
        StepState::Active => "under way",
        StepState::Done => "done",
        StepState::AlreadyDone => "no work needed",
        StepState::Failed => "not finished",
    }
}

/// How long the step took, or has taken so far.
fn status(step: &Step, state: StepState, now: u64, going: bool) -> Option<String> {
    match state {
        StepState::Pending | StepState::Failed => None,
        StepState::AlreadyDone => Some("Already done".into()),
        // Finished steps collapse to their titles after a failure.
        StepState::Done if !going => None,
        StepState::Active | StepState::Done => step.seconds(now).map(estimate::duration),
    }
}

fn icon(state: StepState, p: Palette) -> AnyElement {
    let (icon, color) = match state {
        StepState::Pending => (IconName::Circle, p.secondary),
        StepState::Active => {
            return Spinner::new()
                .with_size(px(ICON))
                .color(rgb(p.live.text).into())
                .into_any_element();
        }
        StepState::Done | StepState::AlreadyDone => (IconName::CircleCheck, p.current.text),
        StepState::Failed => (IconName::CircleX, p.denied.text),
    };
    Icon::new(icon)
        .with_size(px(ICON))
        .text_color(rgb(color))
        .into_any_element()
}

/// The download's own bar and numbers, or what the first boot is doing.
fn detail(stage: Stage, step: &Step, now: u64, p: Palette) -> Option<AnyElement> {
    let small = |text: String| {
        div()
            .text_size(px(theme::SMALL))
            .text_color(rgb(p.secondary))
            .child(text)
    };
    if let Some(phase) = step.phase {
        return Some(small(words::phase(phase).into()).into_any_element());
    }
    let bytes = step.bytes.filter(|_| stage == Stage::Download)?;
    let mut text = format!(
        "{} of {}",
        estimate::size(bytes.done),
        estimate::size(bytes.total)
    );
    if bytes.is_complete() {
        text = format!("{}. Checking and unpacking", estimate::size(bytes.total));
    } else if let Some(speed) = bytes.speed(now) {
        let left = (bytes.total - bytes.done) as f64 / speed as f64;
        text.push_str(&format!(
            " · {} a second · {}",
            estimate::size(speed),
            estimate::time_left(left)
        ));
    }
    let percent = (bytes.done as f64 / bytes.total as f64 * 100.).floor() as f32;
    Some(
        div()
            .debug_selector(|| "download".into())
            .flex()
            .flex_col()
            .gap_1()
            .pt_1()
            .child(
                Bar::new("download-progress")
                    .small()
                    .value(percent)
                    .accessibility_label("Download progress"),
            )
            .child(small(text))
            .into_any_element(),
    )
}
