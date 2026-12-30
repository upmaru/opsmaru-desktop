//! What the first run says. The titles and explanations of the steps are the
//! app's own.
use super::{Answer, Asked, Screen, Setup};
use observation::setup::{Phase, Progress, Run, Stage, StepState};
use std::borrow::Cow;

type Text = Cow<'static, str>;

pub(super) fn title(stage: Stage) -> &'static str {
    match stage {
        Stage::Checks => "Check this Mac",
        Stage::Download => "Download the Linux system",
        Stage::Verification => "Verify the Linux system",
        Stage::Preparation => "Prepare the disk",
        Stage::Services => "Start the Macus services",
        Stage::Machine => "Create the virtual machine",
        Stage::FirstBoot => "Start Linux for the first time",
        Stage::Readiness => "Check that everything works",
    }
}

/// The heading while a step runs.
fn doing(stage: Stage) -> &'static str {
    match stage {
        Stage::Checks => "Checking this Mac",
        Stage::Download => "Downloading Linux",
        Stage::Verification => "Verifying Linux",
        Stage::Preparation => "Preparing the disk",
        Stage::Services => "Starting the Macus services",
        Stage::Machine => "Creating the virtual machine",
        Stage::FirstBoot => "Starting Linux",
        Stage::Readiness => "Checking that everything works",
    }
}

/// A mark below the bar, for one step or more.
pub(super) struct Mark {
    /// True before its steps and after a failure.
    pub name: &'static str,
    going: &'static str,
    done: &'static str,
    pub stages: &'static [Stage],
}

/// Creating the virtual machine makes its disks.
pub(super) const MARKS: [Mark; 5] = [
    Mark {
        name: "Download",
        going: "Downloading",
        done: "Downloaded",
        stages: &[Stage::Checks, Stage::Download],
    },
    Mark {
        name: "Check",
        going: "Checking",
        done: "Checked",
        stages: &[Stage::Verification],
    },
    Mark {
        name: "Disk",
        going: "Preparing disk",
        done: "Disk ready",
        stages: &[Stage::Preparation, Stage::Services, Stage::Machine],
    },
    Mark {
        name: "Start",
        going: "Starting",
        done: "Started",
        stages: &[Stage::FirstBoot],
    },
    Mark {
        name: "Gate",
        going: "Gate",
        done: "Gate",
        stages: &[Stage::Readiness],
    },
];

impl Mark {
    /// `at` is the step under way.
    pub fn word(&self, state: StepState, at: Option<Stage>) -> &'static str {
        match state {
            StepState::Done | StepState::AlreadyDone => self.done,
            // These two steps neither download nor touch the disk.
            StepState::Active if !matches!(at, Some(Stage::Checks | Stage::Services)) => self.going,
            _ => self.name,
        }
    }
}

pub(super) fn explanation(stage: Stage) -> &'static str {
    match stage {
        Stage::Checks => "Macus makes sure that this Mac can run it.",
        Stage::Download => "This small system runs your containers and virtual machines.",
        Stage::Verification => "Macus makes sure that the system is complete and unchanged.",
        Stage::Preparation => "Your instances are kept on this disk.",
        Stage::Services => "They keep running in the background, also after you quit this app.",
        Stage::Machine => "Linux runs in it, apart from the rest of your Mac.",
        Stage::FirstBoot => "Linux sets itself up. This takes longer than a later start.",
        Stage::Readiness => "Macus asks Linux and Incus whether they are ready.",
    }
}

pub(super) fn phase(phase: Phase) -> &'static str {
    match phase {
        Phase::Image => "Checking the system",
        Phase::Packages => "Installing packages",
        Phase::Storage => "Preparing storage",
        Phase::Restart => "Restarting Linux",
        Phase::Incus => "Starting Incus",
        Phase::Recovery => "Bringing back your instances",
    }
}

pub(super) const BEGIN: &str = "Set up this Mac";
/// Below the button, because it only starts a look at this Mac.
pub(super) const PROMISE: &str = "You see the size and every change first. No account needed.";
pub(super) const ADVICE: &str = "Copy Diagnostics copies the status of Macus and the end of its setup log. It sends nothing. Read the text before you share it.";
pub(super) const CHANGED: &str = "This has changed since you last saw it. Nothing was started.";

/// What happens to the data after a run that did not succeed.
pub(super) fn kept(run: &Run) -> &'static str {
    let download = run.step(Stage::Download);
    if run.is_over(Stage::Download) {
        "The disk, your Incus data and the finished download were kept."
    } else if download.since.is_some() {
        "The disk and your Incus data were kept. The download was not finished, so it starts from the beginning."
    } else {
        "The disk and your Incus data were kept."
    }
}

impl Setup {
    pub(super) fn heading(&self) -> &'static str {
        match &self.screen {
            Screen::Welcome => "A safe place for your agents",
            Screen::Review { .. } => "Set up Macus",
            Screen::Answered(answer) => match answer {
                Answer::Homebrew(_) | Answer::Other(_) => "Macus is already set up",
                Answer::Missing(_) => "The copy of Macus that was set up is missing",
                Answer::Impossible(_) => "Macus cannot be set up yet",
                Answer::Incompatible => "This version of Macus does not fit the app",
                Answer::Unclear => "This Mac could not be checked",
                // These have a screen of their own.
                Answer::Review(_) | Answer::Moved(_) => "",
            },
            Screen::Run(run) => match run.progress {
                Progress::Going => Self::current(run).map_or("Setting up Macus", doing),
                Progress::Ready => "Macus is running",
                Progress::Failed(_) => "Setup failed",
                Progress::Interrupted(_) => "Setup was interrupted",
            },
            Screen::NotStarted(_) => "Setup could not start",
            Screen::Silent => "Setup has not reported anything yet",
        }
    }

    pub(super) fn sentence(&self) -> Text {
        match &self.screen {
            Screen::Welcome => {
                "Macus keeps a small Linux system on this Mac. Agents work inside it, by rules you set."
            }
            Screen::Review { plan, .. } if plan.existing => {
                "Macus was set up on this Mac before. Setup keeps its disk and your instances."
            }
            Screen::Review { .. } => "This is what setup will do on this Mac.",
            Screen::Answered(answer) => match answer {
                Answer::Homebrew(_) => {
                    "Homebrew’s Macus is set up on this Mac. The app works with it, so there is nothing to change."
                }
                Answer::Other(_) => {
                    "Another copy of Macus is set up on this Mac. The app works with it, so there is nothing to change."
                }
                Answer::Missing(_) => {
                    "It was moved or deleted. Put it back and open it. Or remove what it left behind with this command in Terminal, then check again."
                }
                Answer::Impossible(Some(why)) => return why.text().to_owned().into(),
                Answer::Impossible(None) => "Macus gave no reason. Nothing was changed.",
                Answer::Incompatible => {
                    "Nothing was changed. Replace the app with a new download of Macus."
                }
                Answer::Unclear => "The check did not finish. Nothing was changed.",
                Answer::Review(_) | Answer::Moved(_) => "",
            },
            Screen::Run(run) => match &run.progress {
                Progress::Going => "You can close this window. Setup carries on.",
                Progress::Ready => "Setup is complete.",
                Progress::Failed(_) => kept(run),
                Progress::Interrupted(_) => {
                    return format!("It ended before it was done. {}", kept(run)).into();
                }
            },
            Screen::NotStarted(Some(why)) => return why.text().to_owned().into(),
            Screen::NotStarted(None) => "Macus gave no reason. Copy Diagnostics has its log.",
            Screen::Silent => "It may still be running. The app does not start it again by itself.",
        }
        .into()
    }

    /// The one live region. It changes with the page, the step and the result
    /// of a press, and not with a number.
    pub(super) fn announcement(&self) -> String {
        if let Some((asked, _)) = &self.asked {
            return match asked {
                Asked::Check => "Checking this Mac",
                Asked::Start => "Starting setup",
            }
            .into();
        }
        if matches!(self.copying, super::Copying::Done) {
            return "Diagnostics copied".into();
        }
        let heading = self.heading();
        if matches!(self.screen, Screen::Review { changed: true, .. }) {
            return format!("{heading}. {CHANGED}");
        }
        let Screen::Run(run) = &self.screen else {
            return format!("{heading}. {}", self.sentence());
        };
        let step = Self::current(run);
        match &run.progress {
            // It names the step.
            Progress::Going => heading.into(),
            Progress::Ready => format!("{heading}. {}", self.sentence()),
            Progress::Failed(why) | Progress::Interrupted(why) => {
                let mut text = heading.to_owned();
                for part in [
                    step.map(title),
                    why.as_ref().map(|why| why.text()),
                    Some(&*self.sentence()),
                ]
                .into_iter()
                .flatten()
                {
                    text.push_str(". ");
                    text.push_str(part.trim_end_matches('.'));
                }
                text
            }
        }
    }
}
