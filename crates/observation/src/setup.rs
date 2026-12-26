//! The first setup of a product, as an adapter reports it: what it would do,
//! and how far one run is. The view owns every word about it.

use crate::Message;
use std::time::{Duration, SystemTime};

/// What setup does, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Check this computer.
    Checks,
    Download,
    /// Compare the download with its published checksums.
    Verification,
    Preparation,
    /// Start the background services.
    Services,
    /// Create the disks.
    Machine,
    FirstBoot,
    /// Wait until workloads can be used.
    Readiness,
}

impl Stage {
    pub const ALL: [Self; 8] = [
        Self::Checks,
        Self::Download,
        Self::Verification,
        Self::Preparation,
        Self::Services,
        Self::Machine,
        Self::FirstBoot,
        Self::Readiness,
    ];
}

/// What setup would do. Asking for it changed nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The folder that setup uses.
    pub folder: String,
    /// The computer already has a runtime, which setup keeps.
    pub existing: bool,
    /// The size of the download, if something must be downloaded.
    pub download: Option<u64>,
    pub processors: u32,
    pub memory_mib: u64,
    pub disk_gib: u64,
    /// The stages that setup will not run.
    pub skipped: Vec<Stage>,
}

/// What the first boot is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Image,
    Packages,
    Storage,
    Restart,
    Incus,
    Recovery,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepState {
    #[default]
    Pending,
    Active,
    Done,
    /// Nothing was left to do.
    AlreadyDone,
    Failed,
}

/// Times are whole seconds since the run started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub state: StepState,
    /// When it began to work, if that was reported.
    pub since: Option<u64>,
    /// When it ended.
    pub until: Option<u64>,
    /// How much is downloaded. Kept after a failure.
    pub bytes: Option<Bytes>,
    pub phase: Option<Phase>,
}

impl Step {
    /// How long it worked, or has worked at `elapsed`. `None` if it did not
    /// report when it began.
    pub fn seconds(&self, elapsed: u64) -> Option<u64> {
        let end = self.until.unwrap_or(elapsed);
        self.since.map(|since| end.saturating_sub(since))
    }
}

/// A download, with what its speed is worked out from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bytes {
    pub done: u64,
    pub total: u64,
    /// When `done` was reported.
    at: u64,
    /// An earlier report: when, and how much.
    from: (u64, u64),
    /// The report that replaces `from` when it is too old.
    next: (u64, u64),
}

/// The speed is measured over about this many seconds.
const WINDOW: u64 = 10;

impl Bytes {
    fn new(done: u64, total: u64, at: u64) -> Self {
        let done = done.min(total);
        Self {
            done,
            total,
            at,
            from: (at, done),
            next: (at, done),
        }
    }

    fn report(&mut self, done: u64, total: u64, at: u64) {
        let done = done.min(total);
        // It started over.
        if done < self.done || total != self.total || at < self.at {
            *self = Self::new(done, total, at);
            return;
        }
        (self.done, self.at) = (done, at);
        if at - self.next.0 >= WINDOW {
            self.from = self.next;
            self.next = (at, done);
        }
    }

    /// Bytes in a second, measured up to `elapsed`, so that a download that
    /// stands still becomes slower. `None` before there is enough to tell, and
    /// when nothing has arrived for a while.
    pub fn speed(&self, elapsed: u64) -> Option<u64> {
        if elapsed.saturating_sub(self.at) > WINDOW {
            return None;
        }
        let time = elapsed.max(self.at) - self.from.0;
        let speed = (self.done - self.from.1).checked_div(time)?;
        (speed > 0).then_some(speed)
    }

    pub fn is_complete(&self) -> bool {
        self.done == self.total
    }
}

/// How a run stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Progress {
    Going,
    Ready,
    Failed(Option<Message>),
    /// It was stopped, or ended without saying how.
    Interrupted(Option<Message>),
}

/// One change of one stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub stage: Stage,
    pub state: StepState,
    /// Seconds since the run started.
    pub elapsed: u64,
    /// Downloaded, and the whole size.
    pub bytes: Option<(u64, u64)>,
    pub phase: Option<Phase>,
}

/// One run of setup, complete or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// Different for each run.
    pub id: String,
    pub started: SystemTime,
    pub progress: Progress,
    /// When the last change was reported.
    elapsed: u64,
    steps: [Step; Stage::ALL.len()],
}

impl Run {
    pub fn new(id: String, started: SystemTime) -> Self {
        Self {
            id,
            started,
            progress: Progress::Going,
            elapsed: 0,
            steps: Default::default(),
        }
    }

    pub fn step(&self, stage: Stage) -> &Step {
        &self.steps[stage as usize]
    }

    pub fn steps(&self) -> impl Iterator<Item = (Stage, &Step)> {
        Stage::ALL.into_iter().zip(&self.steps)
    }

    pub fn failed(&self) -> Option<Stage> {
        self.find(StepState::Failed)
    }

    pub fn active(&self) -> Option<Stage> {
        self.find(StepState::Active)
    }

    fn find(&self, state: StepState) -> Option<Stage> {
        self.steps()
            .find_map(|(stage, step)| (step.state == state).then_some(stage))
    }

    /// Seconds since the run started. Changes are reported seldom, so a run
    /// that is going counts by the clock.
    pub fn elapsed(&self, now: SystemTime) -> u64 {
        match self.progress {
            Progress::Going => now
                .duration_since(self.started)
                .unwrap_or(Duration::ZERO)
                .as_secs()
                .max(self.elapsed),
            _ => self.elapsed,
        }
    }

    pub fn record(&mut self, event: Event) {
        let at = event.elapsed.max(self.elapsed);
        self.elapsed = at;
        let step = &self.steps[event.stage as usize];
        // Macus reports the last stage as active from the start of the first
        // boot. It begins when the first boot is done.
        if event.stage == Stage::Readiness
            && event.state == StepState::Active
            && !self.is_over(Stage::FirstBoot)
        {
            return;
        }
        let mut next = Step {
            state: event.state,
            since: step.since,
            until: None,
            bytes: step.bytes,
            phase: event.phase,
        };
        match event.state {
            StepState::Pending => next = Step::default(),
            StepState::Active => {
                next.since = step.since.or(Some(at));
                next.phase = event.phase.or(step.phase);
            }
            StepState::Done | StepState::AlreadyDone | StepState::Failed => next.until = Some(at),
        }
        if let Some((done, total)) = event.bytes.filter(|(_, total)| *total > 0) {
            match &mut next.bytes {
                Some(bytes) => bytes.report(done, total, at),
                none => *none = Some(Bytes::new(done, total, at)),
            }
        }
        self.steps[event.stage as usize] = next;
        let last = &mut self.steps[Stage::Readiness as usize];
        if event.stage == Stage::FirstBoot
            && matches!(event.state, StepState::Done | StepState::AlreadyDone)
            && last.state == StepState::Pending
        {
            (last.state, last.since) = (StepState::Active, Some(at));
        }
    }

    pub fn is_over(&self, stage: Stage) -> bool {
        matches!(
            self.step(stage).state,
            StepState::Done | StepState::AlreadyDone
        )
    }

    /// The run ended and did not say how.
    pub fn vanish(&mut self) {
        if self.progress == Progress::Going {
            self.progress = match self.failed() {
                Some(_) => Progress::Failed(None),
                None => Progress::Interrupted(None),
            };
        }
    }
}

/// What the files of a product say about its setup.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    /// The last run that is on record.
    pub run: Option<Run>,
    /// A server has published where it can be reached. That happens before
    /// the first boot, so it does not say that setup is complete.
    pub published: bool,
}

impl Standing {
    /// The run that the owner has to know about, whether or not there is an
    /// endpoint: one that goes on, failed or was interrupted.
    pub fn unfinished(&self) -> Option<&Run> {
        self.run
            .as_ref()
            .filter(|run| run.progress != Progress::Ready)
    }

    /// Whether nothing was set up here yet.
    pub fn is_fresh(&self) -> bool {
        !self.published && self.unfinished().is_none()
    }
}

#[cfg(test)]
#[path = "setup_tests.rs"]
mod tests;
