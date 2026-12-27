//! Draws the pages of the first run.
use super::{Answer, Asked, Copying, Leave, Screen, Setup, estimate, words};
use crate::{
    fonts, icons,
    parts::{Action, Fact, FactList},
    scene,
    status::Meaning,
    step::{self, Words, card},
    theme::{self, Palette},
};
use gpui_kit::{
    AnyElement, Context, Div, FontFeatures, FontWeight, Pixels, Role, Size, Window,
    assets::IconName,
    component::{Icon, live_region::LiveRegion},
    div,
    prelude::*,
    px, rgb,
};
use observation::setup::{Plan, Progress, Run, Stage, Step, StepState};

/// The mark before each step.
const ICON: f32 = 14.;
const ICON_GAP: f32 = 8.;
/// The bar for the whole setup.
const BAR: f32 = 320.;
/// A card on its own.
const CARD: f32 = 560.;
/// The two cards of the review. A folder needs more room than a step.
const FIGURES: f32 = 380.;
const PLANNED: f32 = 324.;
/// Removes services whose copy of Macus is gone.
const REMOVE: &str = "macus services remove --stale";

type Press = fn(&mut Setup, &mut Window, &mut Context<Setup>);

impl Setup {
    pub(super) fn draw(&mut self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .debug_selector(|| "setup".into())
            .relative()
            .size_full()
            // As translucent as the sidebar, or as solid.
            .bg(theme::sidebar(cx).fill)
            .text_color(rgb(p.text))
            .text_size(px(theme::CONTROL))
            .on_key_down(cx.listener(|this, event, _, cx| this.scroll_by_key(event, cx)))
            .child(
                LiveRegion::new("setup-status", self.announcement())
                    .absolute()
                    .size_0()
                    .overflow_hidden(),
            )
            .child(step::fitted(cx.entity(), Self::page))
    }

    fn page(
        &mut self,
        room: Size<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (picture, scroll) = (self.picture(), self.scroll.clone());
        step::stage(self, room, picture, &scroll, window, cx, |this, cx| Words {
            text: this.text(theme::palette(cx)).into_any_element(),
            buttons: this.buttons(cx).map(IntoElement::into_any_element),
        })
    }

    /// Failures and other answers need the room for their words.
    fn picture(&self) -> Option<scene::Step> {
        match &self.screen {
            Screen::Welcome | Screen::Review { .. } => Some(scene::Step::Welcome),
            Screen::Run(run) => match run.progress {
                Progress::Going => Some(scene::Step::SettingUp),
                Progress::Ready => Some(scene::Step::Ready),
                Progress::Failed(_) | Progress::Interrupted(_) => None,
            },
            Screen::Answered(_) | Screen::NotStarted(_) | Screen::Silent => None,
        }
    }

    fn text(&mut self, p: Palette) -> Div {
        let content = match self.screen.clone() {
            Screen::Welcome => None,
            Screen::Review { plan, changed } => Some(review(&plan, changed, p)),
            Screen::Answered(answer) => answered(&answer, p),
            Screen::Run(run) => match run.progress {
                Progress::Going => Some(self.going(&run, p)),
                Progress::Ready => Some(column().child(marks(&run, p))),
                Progress::Failed(_) | Progress::Interrupted(_) => Some(failed(&run, p)),
            },
            Screen::NotStarted(_) | Screen::Silent => Some(column().child(advice())),
        };
        let explanation = match &self.screen {
            // The list of steps has it too.
            Screen::Run(run) if run.progress == Progress::Going && !self.every_step => {
                Self::current(run)
            }
            _ => None,
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .child(step::headline("setup-title", self.heading(), &self.page))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .children(explanation.map(|stage| {
                        step::sentence("setup-explanation", words::explanation(stage))
                    }))
                    .child(step::sentence("setup-sentence", self.sentence())),
            )
            .children(content.map(|content| content.pt(px(8.))))
    }

    fn going(&mut self, run: &Run, p: Palette) -> Div {
        let (done, left) = self.progress(run);
        let percent = (done * 100.).floor() as f32;
        let now = run.elapsed((self.clock)());
        // The list says the rest beside the step.
        let detail = Self::current(run)
            .filter(|_| !self.every_step)
            .and_then(|stage| detail(stage, run.step(stage), now));
        let numbers: Vec<_> = [Some(format!("{percent}%")), detail, left]
            .into_iter()
            .flatten()
            .collect();
        column()
            .gap(px(8.))
            .child(div().w(px(BAR)).pb(px(2.)).child(step::progress(
                "setup-progress",
                "Setup progress",
                percent,
                p,
            )))
            .child(marks(run, p))
            .child(step::small("setup-left", numbers.join(" · ")))
            .when(self.every_step, |column| {
                column.child(steps(run, now, Self::current(run), None, p))
            })
    }

    fn buttons(&self, cx: &mut Context<Self>) -> Option<Div> {
        let asked = self.asked.as_ref().map(|(asked, _)| *asked);
        let published = self.host.standing.published;
        // The main button, then whether diagnostics can be copied and whether
        // the owner can go on without setup.
        let (main, copy, skip): (Option<(&str, &str, Press)>, bool, bool) = match &self.screen {
            Screen::Welcome => match self.host.location.warning() {
                Some(warning) => return Some(moved(warning, theme::palette(cx))),
                None => (
                    Some(("get-started", words::BEGIN, Self::check)),
                    false,
                    false,
                ),
            },
            Screen::Review { .. } => (Some(("set-up", "Set Up", Self::start)), false, false),
            Screen::Answered(Answer::Homebrew(_) | Answer::Other(_)) => {
                (Some(("continue", "Continue", Self::go_on)), false, false)
            }
            Screen::Answered(_) => (Some(CHECK), false, published),
            Screen::Run(run) => match run.progress {
                Progress::Going => (None, false, false),
                Progress::Ready => (Some(("continue", "Continue", Self::go_on)), false, false),
                Progress::Failed(_) | Progress::Interrupted(_) => (
                    Some(("try-again", "Try Again", Self::start)),
                    true,
                    published,
                ),
            },
            Screen::NotStarted(_) | Screen::Silent => (Some(CHECK), true, published),
        };
        let row = div().flex().flex_wrap().justify_center().gap(px(8.));
        let Some((id, label, press)) = main else {
            let label = if self.every_step {
                "Hide all steps"
            } else {
                "Show all steps"
            };
            return Some(
                row.child(
                    Action::new("every-step", label, &self.main)
                        .on_press(cx.listener(|this, _, _, cx| this.toggle_steps(cx))),
                ),
            );
        };
        let label = match asked {
            Some(Asked::Check) => "Checking this Mac",
            Some(Asked::Start) => "Starting setup",
            None => label,
        };
        let main = Action::new(id, label, &self.main)
            .primary()
            .disabled(asked.is_some())
            .on_press(cx.listener(move |this, _, w, cx| press(this, w, cx)));
        let main = match asked {
            Some(_) => main.icon(icons::PROGRESS),
            None => main,
        };
        let copy = copy.then(|| {
            let (label, icon) = match self.copying {
                Copying::No => ("Copy Diagnostics", icons::COPY),
                Copying::Going(_) => ("Collecting diagnostics", icons::PROGRESS),
                Copying::Done => ("Diagnostics copied", icons::DONE),
            };
            Action::new("copy-diagnostics", label, &self.copy)
                .icon(icon)
                .disabled(matches!(self.copying, Copying::Going(_)))
                .on_press(cx.listener(|this, _, w, cx| this.copy(w, cx)))
        });
        let skip = skip.then(|| {
            Action::new("continue", "Continue", &self.skip)
                .on_press(cx.listener(|this, _, w, cx| this.go_on(w, cx)))
        });
        let row = row.child(main).children(copy).children(skip);
        Some(
            column()
                .gap(px(8.))
                .child(row)
                .when(self.screen == Screen::Welcome, |column| {
                    column.child(step::small("setup-promise", words::PROMISE))
                }),
        )
    }

    fn go_on(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(Leave::Continue);
    }
}

const CHECK: (&str, &str, Press) = ("check-again", "Check Again", Setup::check);

fn column() -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(theme::GAP))
}

/// In place of the button of Welcome.
fn moved(warning: &'static str, p: Palette) -> Div {
    card(p).w_full().max_w(px(CARD)).child(
        div()
            .id("location-warning")
            .debug_selector(|| "location-warning".into())
            .role(Role::Group)
            .aria_label(warning)
            .flex()
            .gap(px(12.))
            .py(px(4.))
            .child(
                div().pt(px(2.)).child(
                    Icon::new(icons::WARNING)
                        .size(px(16.))
                        .text_color(rgb(p.stale.text)),
                ),
            )
            .child(div().flex_1().min_w_0().child(warning)),
    )
}

/// Every figure and every step beside each other, so that both are in view.
fn review(plan: &Plan, changed: bool, p: Palette) -> Div {
    let download = match plan.download {
        Some(bytes) => estimate::size(bytes),
        None => "Already on this Mac".into(),
    };
    let facts = FactList::new([
        Fact::new("Download", download),
        Fact::new("Processors", plan.processors.to_string()),
        Fact::new("Memory", estimate::memory(plan.memory_mib)),
        Fact::new("Disk", format!("{} GB", plan.disk_gib)),
        Fact::new("Folder", plan.folder.clone()).record(),
    ]);
    let steps = Stage::ALL.into_iter().map(|stage| {
        let skipped = plan.skipped.contains(&stage);
        let title = words::title(stage);
        let label = format!("{title}{}", if skipped { ", already done" } else { "" });
        let icon = if skipped {
            mark(Meaning::Healthy, p)
        } else {
            // Nothing runs yet, so this is a list and says no state.
            colored(IconName::Circle, p.secondary)
        };
        row(stage, label)
            .child(icon)
            .child(div().flex_1().min_w_0().child(title))
            .when(skipped, |row| row.child(aside("Already done".into(), p)))
    });
    column()
        .when(changed, |column| {
            column.child(
                card(p).max_w(px(step::CARDS)).child(
                    div()
                        .id("plan-changed")
                        .debug_selector(|| "plan-changed".into())
                        .role(Role::Group)
                        .aria_label(words::CHANGED)
                        .flex()
                        .items_center()
                        .gap(px(ICON_GAP))
                        .child(colored(icons::NOTE, p.live.text))
                        .child(words::CHANGED),
                ),
            )
        })
        .child(
            div()
                .w_full()
                .max_w(px(step::CARDS))
                .flex()
                .justify_center()
                .gap(px(theme::GUTTER))
                .child(
                    card(p)
                        .debug_selector(|| "setup-plan".into())
                        .w(px(FIGURES))
                        .child(facts),
                )
                .child(
                    card(p)
                        .debug_selector(|| "setup-steps".into())
                        .w(px(PLANNED))
                        .flex()
                        .flex_col()
                        // As high as the figures, also when the folder wraps.
                        .child(list(2., steps).flex_1().justify_between()),
                ),
        )
}

fn answered(answer: &Answer, p: Palette) -> Option<Div> {
    let (Answer::Homebrew(path) | Answer::Other(path) | Answer::Missing(path)) = answer else {
        return None;
    };
    let copy = card(p)
        .debug_selector(|| "setup-copy".into())
        .w_full()
        .max_w(px(CARD))
        .child(FactList::new([Fact::new("Copy", path.clone()).record()]));
    let command = matches!(answer, Answer::Missing(_)).then(|| {
        card(p).w_full().max_w(px(CARD)).child(
            div()
                .id("command")
                .debug_selector(|| "command".into())
                .role(Role::Group)
                .aria_label(format!("Command: {REMOVE}"))
                .py(px(7.))
                .font_family(fonts::RECORDS)
                .font_features(FontFeatures::disable_ligatures())
                .text_size(px(theme::RECORD))
                .child(REMOVE),
        )
    });
    Some(column().child(copy).children(command))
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
        .child(marks(run, p))
        .when_some(why.clone().filter(|_| alone), |column, why| {
            column.child(div().w_full().max_w(px(CARD)).child(problem(why, p)))
        })
        .child(steps(run, now, at, why.filter(|_| !alone), p))
        .child(advice())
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
        .px(px(12.))
        .py(px(8.))
        .whitespace_normal()
        .child(why)
}

fn advice() -> impl IntoElement {
    step::small("setup-advice", words::ADVICE)
}

/// The steps in five groups. The word and the icon of each say how it stands.
fn marks(run: &Run, p: Palette) -> impl IntoElement {
    let at = Setup::current(run);
    let marks = words::MARKS.into_iter().map(|group| {
        let state = group_state(run, group.stages);
        let word = group.word(state, at);
        div()
            .id(group.name)
            .role(Role::Group)
            .aria_label(format!("{word}, {}", spoken(state)))
            .flex()
            .items_center()
            .gap(px(5.))
            .child(match state {
                // Only a color of a state is legible on glass.
                StepState::Pending => colored(icons::NEUTRAL, p.text),
                state => mark(meaning(state), p),
            })
            .child(word)
    });
    div()
        .debug_selector(|| "marks".into())
        .flex()
        .flex_wrap()
        .justify_center()
        .gap_x(px(16.))
        .gap_y(px(6.))
        .text_size(px(theme::SMALL))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .children(marks)
}

/// Complete only when every step is, and failed as soon as one is.
fn group_state(run: &Run, stages: &[Stage]) -> StepState {
    let going = run.progress == Progress::Going;
    let is = |state| stages.iter().any(|stage| run.step(*stage).state == state);
    let begun = is(StepState::Active) || stages.iter().any(|stage| run.is_over(*stage));
    let next = Setup::current(run).is_some_and(|stage| stages.contains(&stage));
    // The last step is not always reported as done before the run ends.
    let ready = run.progress == Progress::Ready;
    if ready || stages.iter().all(|stage| run.is_over(*stage)) {
        StepState::Done
    } else if is(StepState::Failed) || !going && next {
        StepState::Failed
    } else if going && (begun || next) {
        StepState::Active
    } else {
        StepState::Pending
    }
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
        row(stage, label)
            .flex_col()
            .items_stretch()
            .gap(px(0.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(ICON_GAP))
                    .child(match state {
                        StepState::Pending => colored(icons::NEUTRAL, p.secondary),
                        state => mark(meaning(state), p),
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .when(open, |title| title.font_weight(FontWeight::SEMIBOLD))
                            .child(title),
                    )
                    .children(status.map(|status| aside(status, p))),
            )
            // Finished steps collapse to their titles after a failure.
            .when(going, |row| {
                row.child(
                    below()
                        .id(("explanation", stage as usize))
                        .role(Role::Paragraph)
                        .aria_label(words::explanation(stage))
                        .text_size(px(theme::RECORD))
                        .line_height(px(18.))
                        .text_color(rgb(p.secondary))
                        .child(words::explanation(stage)),
                )
            })
            .children(
                (open && going)
                    .then(|| detail(stage, step, now))
                    .flatten()
                    .map(|text| match time_left(step, now) {
                        Some(left) => format!("{text} · {left}"),
                        None => text,
                    })
                    .map(|text| below().child(numbers(text, step, p))),
            )
            .when_some(why.clone().filter(|_| open), |row, why| {
                row.child(below().pt(px(4.)).child(problem(why, p)))
            })
    });
    card(p)
        .debug_selector(|| "setup-steps".into())
        .w_full()
        .max_w(px(CARD))
        // After a failure the page has more to say.
        .child(list(if going { 4. } else { 2. }, rows).py(px(4.)))
}

fn list(gap: f32, rows: impl IntoIterator<Item = impl IntoElement>) -> gpui_kit::Stateful<Div> {
    div()
        .id("steps")
        .role(Role::List)
        .aria_label("Steps")
        .flex()
        .flex_col()
        .gap(px(gap))
        .children(rows)
}

fn row(stage: Stage, label: String) -> gpui_kit::Stateful<Div> {
    div()
        .id(("step", stage as usize))
        .debug_selector(|| format!("step-{}", stage as usize))
        .role(Role::ListItem)
        .aria_label(label)
        .flex()
        .items_center()
        .gap(px(ICON_GAP))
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

fn meaning(state: StepState) -> Meaning {
    match state {
        StepState::Pending => Meaning::Neutral,
        StepState::Active => Meaning::Progress,
        StepState::Done | StepState::AlreadyDone => Meaning::Healthy,
        StepState::Failed => Meaning::Failed,
    }
}

/// It never turns. Nothing here moves by itself.
fn mark(meaning: Meaning, p: Palette) -> AnyElement {
    colored(meaning.icon(), meaning.tone(p).text)
}

fn colored(icon: IconName, color: u32) -> AnyElement {
    Icon::new(icon)
        .size(px(ICON))
        .flex_shrink_0()
        .text_color(rgb(color))
        .into_any_element()
}

/// The numbers of the download, or what the first boot is doing.
fn detail(stage: Stage, step: &Step, now: u64) -> Option<String> {
    if let Some(phase) = step.phase {
        return Some(words::phase(phase).into());
    }
    let bytes = step.bytes.filter(|_| stage == Stage::Download)?;
    if bytes.is_complete() {
        return Some(format!(
            "{}. Checking and unpacking",
            estimate::size(bytes.total)
        ));
    }
    let mut text = format!(
        "{} of {}",
        estimate::size(bytes.done),
        estimate::size(bytes.total)
    );
    if let Some(speed) = bytes.speed(now) {
        text.push_str(&format!(" · {} a second", estimate::size(speed)));
    }
    Some(text)
}

/// For the download alone.
fn time_left(step: &Step, now: u64) -> Option<String> {
    let bytes = step.bytes.filter(|bytes| !bytes.is_complete())?;
    let left = (bytes.total - bytes.done) as f64 / bytes.speed(now)? as f64;
    Some(estimate::time_left(left))
}

/// The numbers in the list of steps, where the download has its own bar.
fn numbers(text: String, step: &Step, p: Palette) -> impl IntoElement {
    let percent = step
        .bytes
        .map(|bytes| (bytes.done as f64 / bytes.total as f64 * 100.).floor() as f32);
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .pt(px(4.))
        .children(
            percent.map(|percent| {
                step::progress("download-progress", "Download progress", percent, p)
            }),
        )
        .child(
            div()
                .id("step-detail")
                .debug_selector(|| "step-detail".into())
                .role(Role::Paragraph)
                .aria_label(text.clone())
                .text_size(px(theme::SMALL))
                .line_height(px(16.))
                .child(text),
        )
}
