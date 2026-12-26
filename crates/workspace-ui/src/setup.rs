//! The first run: from Welcome to a Macus that runs. The product supplies the
//! facts and the few requests that a button can make. This crate knows no
//! file, process or command, and nothing here asks for anything by itself.
use crate::{Location, theme::palette};
use gpui_kit::{
    ClipboardItem, Context, EventEmitter, FocusHandle, KeyDownEvent, ScrollHandle, Task, Window,
    prelude::*, px,
};
use observation::{
    Message,
    setup::{Plan, Progress, Run, Stage, Standing},
};
use std::{
    future::Future,
    pin::Pin,
    rc::Rc,
    time::{Duration, SystemTime},
};

mod estimate;
mod view;
mod words;

pub type Later<T> = Pin<Box<dyn Future<Output = T>>>;

/// What a look at this Mac found. Paths are display text only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Setup can run, and would do this.
    Review(Plan),
    /// This copy is not where it can stay.
    Moved(Location),
    /// Homebrew's Macus is set up here.
    Homebrew(String),
    /// Another copy is set up here.
    Other(String),
    /// The copy that was set up is gone.
    Missing(String),
    /// This Mac or its state cannot be used, for this reason.
    Impossible(Option<Message>),
    /// The bundled helper does not know the request.
    Incompatible,
    /// There was no answer to rely on.
    Unclear,
}

/// What came of **Set Up** or **Try Again**.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Started {
    /// It runs. This is how it stands.
    Going(Box<Standing>),
    /// The look before it found something else than the owner saw, so
    /// nothing was started.
    Changed(Answer),
    /// It ended before it could report anything.
    Refused(Option<Message>),
    /// It was started and reports nothing.
    Silent,
}

/// What the product supplies. No function may do anything before its result
/// is first polled, and dropping that must not stop a setup.
pub struct Host {
    pub location: Location,
    pub standing: Standing,
    /// The next change of `standing`, or none if no more can come.
    pub follow: Rc<dyn Fn() -> Later<Option<Standing>>>,
    /// Looks at this Mac and changes nothing.
    pub check: Rc<dyn Fn() -> Later<Answer>>,
    /// Looks again and then starts setup, unless the plan is another one than
    /// the owner saw. **Try Again** shows no plan and passes none.
    pub start: Rc<dyn Fn(Option<Plan>) -> Later<Started>>,
    /// A text for the clipboard, without secrets.
    pub diagnostics: Rc<dyn Fn() -> Later<String>>,
    /// Whether this app already has access to workloads.
    pub enrolled: Rc<dyn Fn() -> bool>,
}

/// The flow is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Leave {
    /// The owner goes on to connect the app.
    Continue,
    /// There is nothing left to do.
    Finished,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Screen {
    Welcome,
    /// `changed` if it replaces another plan that the owner saw.
    Review {
        plan: Plan,
        changed: bool,
    },
    /// Anything else that a look at this Mac found.
    Answered(Answer),
    Run(Box<Run>),
    NotStarted(Option<Message>),
    Silent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Check,
    Start,
}

#[derive(Default)]
enum Copying {
    #[default]
    No,
    Going(#[allow(dead_code)] Task<()>),
    Done,
}

pub(crate) struct Setup {
    host: Host,
    clock: fn() -> SystemTime,
    screen: Screen,
    asked: Option<(Asked, Task<()>)>,
    copying: Copying,
    /// The last run that the owner knows of. Once its page is left, its end is
    /// no news. The files hold one run, so one is enough.
    known: Option<String>,
    /// The download from the last plan, for the first estimate.
    size: Option<u64>,
    /// The furthest that the bar of a run was, so that it never moves back.
    furthest: (String, f64),
    tick: Option<Task<()>>,
    _follow: Task<()>,
    /// The page itself, the main button, and the two beside it.
    page: FocusHandle,
    main: FocusHandle,
    copy: FocusHandle,
    skip: FocusHandle,
    scroll: ScrollHandle,
}

impl EventEmitter<Leave> for Setup {}

impl Setup {
    pub(crate) fn new(
        host: Host,
        clock: fn() -> SystemTime,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let follow = host.follow.clone();
        let follow = cx.spawn_in(window, async move |this, cx| {
            while let Some(standing) = follow().await {
                let shown = this.update_in(cx, |this, w, cx| this.receive(standing, w, cx));
                if shown.is_err() {
                    break;
                }
            }
        });
        let screen = match host.standing.unfinished() {
            Some(run) => Screen::Run(Box::new(run.clone())),
            None => Screen::Welcome,
        };
        let known = host.standing.run.as_ref().map(|run| run.id.clone());
        let handle = |cx: &mut Context<Self>| cx.focus_handle().tab_stop(true);
        let setup = Self {
            host,
            clock,
            screen,
            asked: None,
            copying: Copying::No,
            known,
            size: None,
            furthest: Default::default(),
            tick: None,
            _follow: follow,
            page: cx.focus_handle(),
            main: handle(cx),
            copy: handle(cx),
            skip: handle(cx),
            scroll: Default::default(),
        };
        setup.focus(window, cx);
        setup
    }

    /// Only Welcome has the focus on its button. Elsewhere, pressing Enter
    /// twice must not start setup.
    fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        let welcome = self.screen == Screen::Welcome && self.host.location.stable();
        let handle = if welcome { &self.main } else { &self.page };
        window.focus(handle, cx);
    }

    fn show(&mut self, screen: Screen, window: &mut Window, cx: &mut Context<Self>) {
        self.screen = screen;
        self.copying = Copying::No;
        self.scroll.set_offset(Default::default());
        self.focus(window, cx);
        cx.notify();
    }

    /// The files say something new.
    fn receive(&mut self, standing: Standing, window: &mut Window, cx: &mut Context<Self>) {
        self.host.standing = standing;
        let run = self.host.standing.run.clone();
        let starting = self.is_starting();
        if let Screen::Run(shown) = &mut self.screen {
            match run {
                Some(run) if run.id == shown.id => {
                    // Focus moves only when the page becomes another one.
                    let ended =
                        shown.progress == Progress::Going && run.progress != Progress::Going;
                    **shown = run;
                    if ended {
                        self.scroll.set_offset(Default::default());
                        self.focus(window, cx);
                    }
                    cx.notify();
                }
                // The press gets its answer first.
                Some(run) if ended_badly(&run) && starting => cx.notify(),
                Some(run) => self.follow(run, window, cx),
                // Its file is gone, so nobody can tell how it stands.
                None => {
                    shown.vanish();
                    cx.notify();
                }
            }
            return;
        }
        if let Some(run) = self.news() {
            self.follow(run, window, cx);
        } else if self.host.standing.published
            && self.host.standing.unfinished().is_none()
            && matches!(self.screen, Screen::Welcome | Screen::Review { .. })
        {
            cx.emit(Leave::Finished);
        } else {
            cx.notify();
        }
    }

    /// The run to show in place of a page without one: one that goes on, or
    /// one that did not succeed and that the owner has not seen.
    fn news(&self) -> Option<Run> {
        let run = self.host.standing.run.as_ref()?;
        let unseen =
            ended_badly(run) && self.known.as_ref() != Some(&run.id) && !self.is_starting();
        (run.progress == Progress::Going || unseen).then(|| run.clone())
    }

    fn is_starting(&self) -> bool {
        matches!(self.asked, Some((Asked::Start, _)))
    }

    fn follow(&mut self, run: Run, window: &mut Window, cx: &mut Context<Self>) {
        self.asked = None;
        self.known = Some(run.id.clone());
        self.show(Screen::Run(Box::new(run)), window, cx);
    }

    /// The app is connected and the runtime is ready. An earlier failure is
    /// then history.
    pub(crate) fn connected(&mut self, cx: &mut Context<Self>) {
        if let Screen::Run(run) = &self.screen
            && ended_badly(run)
            && self.asked.is_none()
            && (self.host.enrolled)()
        {
            cx.emit(Leave::Finished);
        }
    }

    fn check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.asked.is_some() || !self.host.location.stable() {
            return;
        }
        let answer = (self.host.check)();
        let task = cx.spawn_in(window, async move |this, cx| {
            let answer = answer.await;
            let _ = this.update_in(cx, |this, w, cx| {
                this.finish(cx);
                this.answer(answer, false, w, cx);
            });
        });
        self.asked = Some((Asked::Check, task));
        cx.notify();
    }

    /// Set Up and Try Again.
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.asked.is_some() {
            return;
        }
        let seen = match &self.screen {
            Screen::Review { plan, .. } => Some(plan.clone()),
            Screen::Run(run) if run.progress != Progress::Going => None,
            _ => return,
        };
        let result = (self.host.start)(seen);
        let task = cx.spawn_in(window, async move |this, cx| {
            let result = result.await;
            let _ = this.update_in(cx, |this, w, cx| {
                this.finish(cx);
                // Another run can have failed while the press was answered.
                if !matches!(result, Started::Going(_))
                    && let Some(run) = this.news()
                {
                    return this.follow(run, w, cx);
                }
                match result {
                    Started::Going(standing) => {
                        this.host.standing = *standing;
                        match this.host.standing.run.clone() {
                            Some(run) => this.follow(run, w, cx),
                            None => this.show(Screen::Silent, w, cx),
                        }
                    }
                    Started::Changed(answer) => this.answer(answer, true, w, cx),
                    Started::Refused(why) => this.show(Screen::NotStarted(why), w, cx),
                    Started::Silent => this.show(Screen::Silent, w, cx),
                }
            });
        });
        self.asked = Some((Asked::Start, task));
        cx.notify();
    }

    /// This runs inside the task. Let it finish rather than cancel it.
    fn finish(&mut self, cx: &mut Context<Self>) {
        if let Some((_, task)) = self.asked.take() {
            task.detach();
        }
        cx.notify();
    }

    fn answer(
        &mut self,
        answer: Answer,
        changed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let screen = match answer {
            Answer::Review(plan) => {
                self.size = plan.download;
                Screen::Review { plan, changed }
            }
            Answer::Moved(location) => {
                self.host.location = location;
                Screen::Welcome
            }
            other => Screen::Answered(other),
        };
        self.show(screen, window, cx);
    }

    fn copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.copying, Copying::Going(_)) {
            return;
        }
        let text = (self.host.diagnostics)();
        self.copying = Copying::Going(cx.spawn_in(window, async move |this, cx| {
            let text = text.await;
            let _ = this.update(cx, |this, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                if let Copying::Going(task) = std::mem::replace(&mut this.copying, Copying::Done) {
                    task.detach();
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Count the seconds of a run that goes on. Macus reports them seldom.
    fn tick(&mut self, cx: &mut Context<Self>) {
        let going = matches!(&self.screen, Screen::Run(run) if run.progress == Progress::Going);
        if !going {
            self.tick = None;
        } else if self.tick.is_none() {
            self.tick = Some(cx.spawn(async move |this, cx| {
                loop {
                    let second = Duration::from_secs(1);
                    cx.background_executor().timer(second).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
            }));
        }
    }

    /// The share that is done and the time left, as text.
    fn progress(&mut self, run: &Run) -> (f64, Option<String>) {
        let now = run.elapsed((self.clock)());
        let estimate = estimate::estimate(run, now, self.size);
        if self.furthest.0 != run.id {
            self.furthest = (run.id.clone(), 0.);
        }
        self.furthest.1 = estimate.done.max(self.furthest.1);
        (self.furthest.1, estimate.left.map(estimate::time_left))
    }

    /// The step that a run is at.
    fn current(run: &Run) -> Option<Stage> {
        run.failed().or(run.active()).or_else(|| {
            // Between two steps, the next one is about to begin.
            Stage::ALL.into_iter().find(|stage| !run.is_over(*stage))
        })
    }

    fn scroll_by_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let offset = self.scroll.offset();
        let height = self.scroll.bounds().size.height;
        let bottom = -self.scroll.max_offset().y;
        let y = match event.keystroke.key.as_str() {
            "pageup" => offset.y + height,
            "pagedown" => offset.y - height,
            "home" => px(0.),
            "end" => bottom,
            _ => return,
        };
        self.scroll
            .set_offset(gpui_kit::point(px(0.), y.clamp(bottom, px(0.))));
        cx.notify();
        cx.stop_propagation();
    }
}

fn ended_badly(run: &Run) -> bool {
    matches!(run.progress, Progress::Failed(_) | Progress::Interrupted(_))
}

impl Render for Setup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.tick(cx);
        self.draw(palette(cx), window, cx)
    }
}

#[cfg(test)]
#[path = "setup/tests.rs"]
mod tests;
