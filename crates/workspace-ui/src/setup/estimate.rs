//! How far setup is, and about how long it still takes. The durations are
//! guesses until they are measured on real hardware. This is their only place.
use observation::setup::{Progress, Run, Stage, Step, StepState};

/// Bytes in a second that a download is taken to reach until it is measured.
const RATE: f64 = 12_000_000.;
/// Checking and unpacking after the last byte.
const UNPACK: f64 = 15.;
/// The download, while its size is not known.
const DOWNLOAD: f64 = 75.;
/// A step that takes longer than usual is taken to need this much more of the
/// time it has run, so the time left grows instead of reaching zero.
const OVERRUN: f64 = 0.15;
/// How long a download may take to show its speed.
const PATIENCE: u64 = 10;

/// How long a step usually takes.
fn typical(stage: Stage, size: Option<u64>) -> f64 {
    match stage {
        Stage::Checks | Stage::Verification | Stage::Preparation | Stage::Readiness => 1.,
        Stage::Download => size.map_or(DOWNLOAD, |size| size as f64 / RATE + UNPACK),
        Stage::Services => 5.,
        Stage::Machine => 3.,
        Stage::FirstBoot => 75.,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Estimate {
    /// From 0 to 1.
    pub(super) done: f64,
    /// Seconds, unless there is no way to tell.
    pub(super) left: Option<f64>,
}

/// `size` is the download from the plan, until the run itself reports it.
pub(super) fn estimate(run: &Run, now: u64, size: Option<u64>) -> Estimate {
    if run.progress == Progress::Ready {
        return Estimate {
            done: 1.,
            left: None,
        };
    }
    let size = run.step(Stage::Download).bytes.map(|b| b.total).or(size);
    let (mut whole, mut done, mut left) = (0., 0., Some(0.));
    for (stage, step) in run.steps() {
        let usual = typical(stage, size);
        whole += usual;
        let (share, rest) = match step.state {
            StepState::Pending => (0., Some(usual)),
            StepState::Done | StepState::AlreadyDone => (1., Some(0.)),
            StepState::Active | StepState::Failed if stage == Stage::Download => {
                download(step, now, usual)
            }
            StepState::Active | StepState::Failed => {
                let time = step.seconds(now).unwrap_or(0) as f64;
                let rest = (usual - time).max(time * OVERRUN).max(1.);
                (time / (time + rest), Some(rest))
            }
        };
        done += usual * share;
        left = left.zip(rest).map(|(left, rest)| left + rest);
    }
    Estimate {
        done: done / whole,
        left: left.filter(|_| run.progress == Progress::Going),
    }
}

/// The share of the step that is done, and the seconds that it still needs.
fn download(step: &Step, now: u64, usual: f64) -> (f64, Option<f64>) {
    let time = step.seconds(now).unwrap_or(0);
    let Some(bytes) = step.bytes else {
        // A download from an earlier run is checked without any count.
        let rest = (usual - time as f64).max(time as f64 * OVERRUN).max(1.);
        return (0., Some(rest));
    };
    let fetching = (usual - UNPACK) / usual;
    let share = fetching * bytes.done as f64 / bytes.total as f64;
    if bytes.is_complete() {
        return (share, Some(UNPACK));
    }
    let speed = bytes.speed(now).map(|speed| speed as f64);
    let speed = speed.or((time < PATIENCE).then_some(RATE));
    let rest = speed.map(|speed| (bytes.total - bytes.done) as f64 / speed + UNPACK);
    (share, rest)
}

/// Always approximate, and never zero.
pub(super) fn time_left(seconds: f64) -> String {
    let minutes = (seconds / 60.).round() as u64;
    match minutes {
        _ if seconds < 60. => "Less than a minute left".into(),
        0 | 1 => "About 1 minute left".into(),
        _ => format!("About {minutes} minutes left"),
    }
}

pub(super) fn duration(seconds: u64) -> String {
    match (seconds / 60, seconds % 60) {
        (0, seconds) => format!("{seconds} s"),
        (minutes, 0) => format!("{minutes} min"),
        (minutes, seconds) => format!("{minutes} min {seconds} s"),
    }
}

/// In decimal units, as macOS shows files.
pub(super) fn size(bytes: u64) -> String {
    match bytes {
        999_500_000.. => format!("{:.1} GB", bytes as f64 / 1e9),
        1_000_000.. => format!("{:.0} MB", bytes as f64 / 1e6),
        _ => format!("{} KB", bytes / 1000),
    }
}

pub(super) fn memory(mebibytes: u64) -> String {
    if mebibytes.is_multiple_of(1024) {
        format!("{} GB", mebibytes / 1024)
    } else {
        format!("{:.1} GB", mebibytes as f64 / 1024.)
    }
}

#[cfg(test)]
#[path = "estimate_tests.rs"]
mod tests;
