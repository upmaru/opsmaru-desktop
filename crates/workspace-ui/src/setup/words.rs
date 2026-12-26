//! What the first run says. The titles and explanations of the steps are the
//! app's own.
use super::{Answer, Asked, Screen, Setup};
use observation::setup::{Phase, Progress, Run, Stage};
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
            Screen::Welcome => "Welcome to Macus",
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
                Progress::Going => "Setting up Macus",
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
                "Macus runs containers and virtual machines on this Mac, in a small Linux system of its own."
            }
            Screen::Review { plan, .. } if plan.existing => {
                "Macus was set up on this Mac before. Setup keeps its disk and your instances."
            }
            Screen::Review { .. } => "This is what setup will do on this Mac.",
            Screen::Answered(answer) => match answer {
                Answer::Homebrew(_) => {
                    "Homebrew's Macus is set up on this Mac. The app works with it, so there is nothing to change."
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
                Progress::Going => "You can quit this app. Setup goes on without it.",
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
            Progress::Going => match step {
                Some(stage) => format!("{heading}. {}", title(stage)),
                None => heading.into(),
            },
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
