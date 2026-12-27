//! Every page of the first run, with invented facts. No setup runs here, and
//! nothing looks at this computer.
use crate::sample::clock;
use observation::{
    Message,
    setup::{Event, Phase, Plan, Progress, Run, Stage, Standing, StepState},
};
use std::{
    future::{pending, ready},
    rc::Rc,
    time::Duration,
};
use workspace_ui::{
    Location,
    setup::{Answer, Host, Started},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    Welcome,
    Moved,
    Checking,
    Review,
    Existing,
    Changed,
    Homebrew,
    Other,
    Missing,
    Impossible,
    Incompatible,
    Unclear,
    Refused,
    Silent,
    Downloading,
    Stalled,
    Unpacking,
    FirstBoot,
    SecondRun,
    DownloadFailed,
    BootFailed,
    Interrupted,
    Ready,
}

/// Each scene, its name and the keys that reach it from the first page.
pub const SCENES: [(&str, Scene, &str); 23] = [
    ("SetupWelcome", Scene::Welcome, ""),
    ("SetupMoved", Scene::Moved, ""),
    ("SetupChecking", Scene::Checking, "enter"),
    ("SetupReview", Scene::Review, "enter"),
    ("SetupExisting", Scene::Existing, "enter"),
    ("SetupChanged", Scene::Changed, "enter tab enter"),
    ("SetupHomebrew", Scene::Homebrew, "enter"),
    ("SetupOtherCopy", Scene::Other, "enter"),
    ("SetupMissingCopy", Scene::Missing, "enter"),
    ("SetupImpossible", Scene::Impossible, "enter"),
    ("SetupIncompatible", Scene::Incompatible, "enter"),
    ("SetupUnclear", Scene::Unclear, "enter"),
    ("SetupRefused", Scene::Refused, "enter tab enter"),
    ("SetupSilent", Scene::Silent, "enter tab enter"),
    ("SetupDownloading", Scene::Downloading, ""),
    ("SetupStalled", Scene::Stalled, ""),
    ("SetupUnpacking", Scene::Unpacking, ""),
    ("SetupFirstBoot", Scene::FirstBoot, ""),
    ("SetupSecondRun", Scene::SecondRun, ""),
    ("SetupDownloadFailed", Scene::DownloadFailed, ""),
    ("SetupBootFailed", Scene::BootFailed, ""),
    ("SetupInterrupted", Scene::Interrupted, ""),
    ("SetupReady", Scene::Ready, ""),
];

const SIZE: u64 = 824_000_000;

fn plan() -> Plan {
    Plan {
        folder: "/Users/sample/.tama/incus-mac".into(),
        existing: false,
        download: Some(SIZE),
        processors: 4,
        memory_mib: 8192,
        disk_gib: 64,
        skipped: Vec::new(),
    }
}

/// A run in which each stage before `at` is done.
fn run(at: Stage, state: StepState, seconds: u64) -> Run {
    const ENDS: [u64; 8] = [1, 79, 80, 82, 88, 91, 166, 168];
    let started = clock() - Duration::from_secs(seconds);
    let mut run = Run::new("sample".into(), started);
    let mut event = |stage, state, elapsed, bytes, phase| {
        run.record(Event {
            stage,
            state,
            elapsed,
            bytes,
            phase,
        })
    };
    let mut begin = 0;
    for (stage, end) in Stage::ALL.into_iter().zip(ENDS) {
        event(stage, StepState::Active, begin, None, None);
        if stage == at {
            break;
        }
        event(stage, StepState::Done, end, None, None);
        begin = end;
    }
    if at == Stage::FirstBoot && state == StepState::Active {
        event(at, state, seconds, None, Some(Phase::Storage));
    }
    if state == StepState::Failed {
        event(at, state, seconds, None, None);
    }
    run
}

fn download(state: StepState, done: u64, seconds: u64) -> Run {
    let mut run = run(Stage::Download, StepState::Active, seconds);
    let mut report = |state, elapsed, done| {
        run.record(Event {
            stage: Stage::Download,
            state,
            elapsed,
            bytes: Some((done, SIZE)),
            phase: None,
        })
    };
    for part in 1..=4 {
        report(StepState::Active, 1 + part * 7, done * part / 4);
    }
    if state == StepState::Failed {
        report(state, seconds, done);
    }
    run
}

fn message(text: &str) -> Option<Message> {
    Message::new(text)
}

/// The run that is on record when the app opens.
fn standing(scene: Scene) -> Standing {
    let mut published = false;
    let run = match scene {
        Scene::Downloading => download(StepState::Active, 356_000_000, 30),
        Scene::Stalled => download(StepState::Active, 356_000_000, 95),
        Scene::Unpacking => download(StepState::Active, SIZE, 33),
        Scene::FirstBoot => run(Stage::FirstBoot, StepState::Active, 121),
        Scene::SecondRun => {
            let mut run = Run::new("sample".into(), clock() - Duration::from_secs(9));
            let first = [Stage::Checks, Stage::Download, Stage::Verification];
            for stage in first.into_iter().chain([Stage::Preparation]) {
                run.record(Event {
                    stage,
                    state: StepState::AlreadyDone,
                    elapsed: 6,
                    bytes: None,
                    phase: None,
                });
            }
            run.record(Event {
                stage: Stage::Services,
                state: StepState::Active,
                elapsed: 6,
                bytes: None,
                phase: None,
            });
            run
        }
        Scene::DownloadFailed => {
            let mut run = download(StepState::Failed, 356_000_000, 44);
            run.progress = Progress::Failed(message(
                "The download stopped: The network connection was lost.",
            ));
            run
        }
        Scene::BootFailed => {
            published = true;
            let mut run = run(Stage::FirstBoot, StepState::Failed, 991);
            run.progress = Progress::Failed(message(
                "The virtual machine did not report that it is ready within 15 minutes.",
            ));
            run
        }
        Scene::Interrupted => {
            let mut run = run(Stage::FirstBoot, StepState::Active, 121);
            run.progress = Progress::Interrupted(None);
            run
        }
        Scene::Ready => run(Stage::Readiness, StepState::Active, 168),
        _ => return Standing::default(),
    };
    Standing {
        run: Some(run),
        published,
    }
}

/// How the run in this scene ends while the window is open.
fn end(scene: Scene) -> Option<Standing> {
    let mut standing = standing(scene);
    standing.run.as_mut()?.progress = Progress::Ready;
    (scene == Scene::Ready).then_some(standing)
}

fn answer(scene: Scene) -> Answer {
    match scene {
        Scene::Existing => Answer::Review(Plan {
            // The longest name that a person is likely to have here.
            folder: "/Users/a.sample.name.that.is.as.long.as.they.get/.tama/incus-mac".into(),
            existing: true,
            download: None,
            skipped: Stage::ALL[1..4].to_vec(),
            ..plan()
        }),
        Scene::Homebrew => Answer::Homebrew("/opt/homebrew/opt/macus/bin/macus".into()),
        Scene::Other => Answer::Other("/usr/local/src/macus/.build/release/macus".into()),
        Scene::Missing => {
            Answer::Missing("/Users/sample/Downloads/Macus.app/Contents/Helpers/macus".into())
        }
        Scene::Impossible => Answer::Impossible(message(
            "Macus needs a Mac with Apple silicon that can run virtual machines.",
        )),
        Scene::Incompatible => Answer::Incompatible,
        Scene::Unclear => Answer::Unclear,
        _ => Answer::Review(plan()),
    }
}

fn started(scene: Scene) -> Started {
    match scene {
        Scene::Changed => Started::Changed(Answer::Review(Plan {
            download: None,
            skipped: vec![Stage::Download],
            ..plan()
        })),
        Scene::Refused => Started::Refused(message(
            "Another macus start is working on ~/.tama/incus-mac.",
        )),
        Scene::Silent => Started::Silent,
        _ => Started::Going(Box::new(self::standing(Scene::Downloading))),
    }
}

/// What the adapter would supply.
pub fn host(scene: Scene) -> Host {
    let news = Rc::new(std::cell::Cell::new(end(scene)));
    Host {
        location: match scene {
            Scene::Moved => Location::OutsideApplications,
            _ => Location::System,
        },
        standing: standing(scene),
        follow: Rc::new(move || match news.take() {
            Some(standing) => Box::pin(ready(Some(standing))),
            None => Box::pin(pending()),
        }),
        check: Rc::new(move || match scene {
            Scene::Checking => Box::pin(pending()),
            _ => Box::pin(ready(answer(scene))),
        }),
        start: Rc::new(move |_| Box::pin(ready(started(scene)))),
        diagnostics: Rc::new(|| Box::pin(ready("Sample diagnostics".into()))),
        enrolled: Rc::new(|| false),
    }
}
