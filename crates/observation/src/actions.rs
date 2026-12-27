//! Starting, stopping and restarting one instance: when each is offered, what
//! the owner confirms and what became of it. An adapter reads the instance,
//! sends the request and feeds the answers in. Views read snapshots.

use crate::{Instance, InstanceKey, InstanceState, Outdated, Roster, hidden};
use std::time::SystemTime;

/// Macus runs these projects for Docker, which keeps its own record of what
/// is in them. The first holds the engine, the second native containers.
const DOCKER: [&str; 2] = ["macus-docker", "macus-containers"];

/// Docker manages the instances of this project.
pub fn is_dockers(project: &str) -> bool {
    DOCKER.contains(&project)
}

/// Everything this app can do to an instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Start,
    Stop,
    Restart,
    ForceStop,
    ForceRestart,
}

impl Action {
    /// What the status allows, or why nothing. Forced actions are never here.
    pub fn for_status(status: &str) -> Result<&'static [Self], Withheld> {
        match status {
            "Stopped" => Ok(&[Self::Start]),
            "Running" | "Ready" => Ok(&[Self::Stop, Self::Restart]),
            "Frozen" => Err(Withheld::Paused),
            "Error" => Err(Withheld::Failed),
            "Starting" | "Stopping" | "Aborting" | "Freezing" | "Thawed" => Err(Withheld::Changing),
            _ => Err(Withheld::UnknownStatus),
        }
    }

    /// The forced form of a clean stop or restart.
    pub fn forced(self) -> Option<Self> {
        match self {
            Self::Stop => Some(Self::ForceStop),
            Self::Restart => Some(Self::ForceRestart),
            _ => None,
        }
    }

    pub fn is_forced(self) -> bool {
        matches!(self, Self::ForceStop | Self::ForceRestart)
    }

    /// Whether an instance in this status can take the action.
    fn fits(self, status: &str) -> bool {
        Self::for_status(status).is_ok_and(|allowed| {
            allowed
                .iter()
                .any(|clean| *clean == self || clean.forced() == Some(self))
        })
    }
}

/// Why the page offers no usable action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Withheld {
    /// Docker manages the instance.
    Docker,
    /// Neither a container nor a virtual machine.
    UnknownKind,
    /// The list is not current, for this reason if one is known.
    NotCurrent(Option<Outdated>),
    /// The instance is frozen.
    Paused,
    /// Incus reports an error.
    Failed,
    /// The instance is between two states.
    Changing,
    /// The server has no status, or one that this client does not know.
    UnknownStatus,
    /// This app is still having it created.
    Creating,
}

/// The actions to offer for an instance of a list in this state.
pub fn offered(instance: &Instance, list: InstanceState) -> Result<&'static [Action], Withheld> {
    if is_dockers(&instance.project) {
        return Err(Withheld::Docker);
    }
    if !known(&instance.kind) {
        return Err(Withheld::UnknownKind);
    }
    match list {
        InstanceState::Current => Action::for_status(&instance.status),
        InstanceState::NotCurrent(why) => Err(Withheld::NotCurrent(Some(why))),
        _ => Err(Withheld::NotCurrent(None)),
    }
}

fn known(kind: &str) -> bool {
    matches!(kind, "container" | "virtual-machine")
}

/// What the server says about one instance when it is asked directly. The
/// creation time and the UUID tell it from a later one with the same name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subject {
    pub kind: String,
    pub status: String,
    pub created: SystemTime,
    /// Absent if the instance has never started.
    pub uuid: Option<String>,
    /// Incus deletes the instance when it stops.
    pub temporary: bool,
    /// Incus kept the instance's memory when it stopped.
    pub saved_memory: bool,
}

impl Subject {
    fn allows(&self, action: Action) -> Result<(), Blocked> {
        if self.temporary && action != Action::Start {
            Err(Blocked::Temporary)
        } else if known(&self.kind) && action.fits(&self.status) {
            Ok(())
        } else {
            Err(Blocked::Status)
        }
    }

    /// Whether `now` can be this instance after it was started or stopped. A
    /// first start gives it a UUID, and a start uses up its saved memory.
    pub fn became(&self, now: &Self) -> bool {
        self.kind == now.kind
            && self.created == now.created
            && (self.uuid.is_none() || self.uuid == now.uuid)
    }

    /// Whether `now` is what the owner confirmed and can still take the
    /// action. Nothing but the status may differ, and it must fit.
    pub fn still(&self, now: &Self, action: Action) -> Result<(), Blocked> {
        let same = Self {
            status: self.status.clone(),
            ..now.clone()
        };
        if same != *self {
            return Err(Blocked::Replaced);
        }
        now.allows(action)
    }
}

/// Why nothing is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// Incus would delete the instance.
    Temporary,
    /// The instance was removed or renamed.
    Gone,
    /// It is not the instance the owner chose, or it was changed.
    Replaced,
    /// The status no longer fits the action.
    Status,
    /// The list is no longer current.
    NotCurrent,
    /// The server did not say what the instance is now.
    Unreadable,
    /// The request could not be sent.
    NoConnection,
    /// Another action is under way.
    Busy,
    /// This app is still having the instance created.
    Creating,
    /// The action is not offered for this instance. Force follows only a
    /// clean attempt that ran out of time.
    NotOffered,
    /// The server no longer trusts this app with workloads.
    AccessRemoved,
    /// Another installation was selected.
    OtherInstallation,
}

/// One confirmation. It belongs to one instance and never moves to another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub id: u64,
    pub key: InstanceKey,
    pub action: Action,
    pub state: AskState,
    /// The instance the owner was asked about, once it was read.
    pub subject: Option<Subject>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskState {
    /// The instance is being read.
    Checking,
    /// The owner can confirm.
    Ready(Subject),
    /// The owner cannot confirm, and that stays so.
    Blocked(Blocked),
}

/// Text from the server for the owner's eyes. It may name paths or devices,
/// so it has no debug output.
#[derive(Clone, PartialEq, Eq)]
pub struct Message(String);

/// The most characters shown.
const MESSAGE_LIMIT: usize = 300;

impl Message {
    /// `None` if nothing readable is left.
    pub fn new(text: &str) -> Option<Self> {
        let spaced = text
            .chars()
            .map(|c| if c.is_whitespace() { ' ' } else { c });
        let clean: String = spaced
            .filter(|c| !hidden(*c))
            .take(MESSAGE_LIMIT + 1)
            .collect();
        let mut clean = clean.trim().to_owned();
        if let Some((end, _)) = clean.char_indices().nth(MESSAGE_LIMIT) {
            clean.truncate(end);
            clean.push('…');
        }
        (!clean.is_empty()).then_some(Self(clean))
    }

    pub fn text(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Message {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Message(hidden)")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// Nothing was sent.
    NotSent(Blocked),
    /// The server refused, and nothing changed.
    Refused {
        /// It does not know the instance.
        gone: bool,
        message: Option<Message>,
    },
    /// The instance did not shut down in time. It may still do so later.
    OutOfTime {
        /// The owner may force it now.
        force: bool,
    },
    Failed(Option<Message>),
    /// The server may have done it. The request is not sent again.
    Unknown {
        /// The server had accepted the request.
        accepted: bool,
        /// The status it gave when asked once more.
        status: Option<String>,
    },
}

/// One confirmed action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub key: InstanceKey,
    pub action: Action,
    pub subject: Subject,
    /// The owner left the instance's page meanwhile.
    pub left: bool,
    /// Another installation was selected since. An instance with the same
    /// name there has nothing to do with this.
    pub elsewhere: bool,
    /// Absent while the action is under way.
    pub outcome: Option<Outcome>,
}

/// The open confirmation and the last action. There is one of each at most,
/// for all instances together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Actions {
    pub ask: Option<Ask>,
    pub run: Option<Run>,
}

impl Actions {
    pub fn is_running(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.outcome.is_none())
    }

    /// Open a confirmation in place of any other. Whether to read the
    /// instance for it.
    pub fn ask(&mut self, id: u64, key: InstanceKey, action: Action, roster: &Roster) -> bool {
        let blocked = if self.is_running() {
            Some(Blocked::Busy)
        } else if action.is_forced() && self.forcible(&key, action).is_none() {
            Some(Blocked::NotOffered)
        } else {
            listed(&key, action, roster).err()
        };
        self.ask = Some(Ask {
            id,
            key,
            action,
            state: blocked.map_or(AskState::Checking, AskState::Blocked),
            subject: None,
        });
        blocked.is_none()
    }

    /// Take the answer to the first read.
    pub fn checked(&mut self, answer: Result<Subject, Blocked>) {
        let Some(ask) = &self.ask else { return };
        if ask.state != AskState::Checking {
            return;
        }
        let answer = answer.and_then(|now| {
            // Force is for the instance that did not shut down.
            match self.forcible(&ask.key, ask.action) {
                Some(before) => before.still(&now, ask.action)?,
                None if ask.action.is_forced() => return Err(Blocked::NotOffered),
                None => now.allows(ask.action)?,
            }
            Ok(now)
        });
        if let Some(ask) = &mut self.ask {
            ask.subject = answer.as_ref().ok().cloned();
        }
        self.set(match answer {
            Ok(subject) => AskState::Ready(subject),
            Err(why) => AskState::Blocked(why),
        });
    }

    /// The owner confirmed. Returns the action to carry out, once. If
    /// something changed just before, the result is that nothing was sent. It
    /// has to be kept here, since the owner can leave at the same moment.
    pub fn confirm(&mut self, id: u64) -> Option<Run> {
        let asked = |ask: &mut Ask| ask.id == id && ask.subject.is_some();
        let ask = self.ask.take_if(asked)?;
        let late = match ask.state {
            AskState::Blocked(why) => Some(why),
            _ => None,
        };
        let run = Run {
            key: ask.key,
            action: ask.action,
            subject: ask.subject?,
            left: false,
            elsewhere: late == Some(Blocked::OtherInstallation),
            outcome: late.map(Outcome::NotSent),
        };
        self.run = Some(run.clone());
        late.is_none().then_some(run)
    }

    /// The owner cancelled, or no longer sees the confirmation.
    pub fn dismiss(&mut self) {
        self.ask = None;
    }

    /// The owner left the instance's page.
    pub fn leave(&mut self) {
        self.dismiss();
        self.withdraw_force();
        if let Some(run) = &mut self.run {
            run.left = true;
        }
    }

    /// Follow the list. What it says once about a confirmation stays.
    pub fn follow(&mut self, roster: &Roster) {
        if let Some(ask) = &self.ask
            && !matches!(ask.state, AskState::Blocked(_))
            && let Err(why) = listed(&ask.key, ask.action, roster)
        {
            self.set(AskState::Blocked(why));
        }
        if let Some(run) = &self.run
            && let Some(force) = run.action.forced()
            && roster.is_current()
            && listed(&run.key, force, roster).is_err()
        {
            self.withdraw_force();
        }
    }

    /// Access to the installation, or the installation itself, is gone.
    /// `sent` tells what happened to an action under way: whether it was
    /// sent, and then whether it was accepted.
    pub fn lose(&mut self, why: Blocked, sent: Option<bool>) {
        let elsewhere = why == Blocked::OtherInstallation;
        // Another installation outweighs any earlier reason.
        if let Some(ask) = &self.ask
            && (elsewhere || !matches!(ask.state, AskState::Blocked(_)))
        {
            self.set(AskState::Blocked(why));
        }
        self.withdraw_force();
        self.finish(match sent {
            None => Outcome::NotSent(why),
            Some(accepted) => Outcome::Unknown {
                accepted,
                status: None,
            },
        });
        if let Some(run) = &mut self.run {
            run.elsewhere |= elsewhere;
        }
    }

    /// End the action under way, if there is one.
    pub fn finish(&mut self, mut outcome: Outcome) {
        let Some(run) = self.run.as_mut().filter(|run| run.outcome.is_none()) else {
            return;
        };
        if let Outcome::OutOfTime { force } = &mut outcome {
            *force &= !run.left && run.action.forced().is_some();
        }
        run.outcome = Some(outcome);
    }

    /// The instance that this forced action is offered for.
    fn forcible(&self, key: &InstanceKey, action: Action) -> Option<&Subject> {
        let run = self.run.as_ref()?;
        let offered = run.outcome == Some(Outcome::OutOfTime { force: true });
        (offered && run.key == *key && run.action.forced() == Some(action)).then_some(&run.subject)
    }

    fn withdraw_force(&mut self) {
        if let Some(Outcome::OutOfTime { force }) =
            self.run.as_mut().and_then(|run| run.outcome.as_mut())
        {
            *force = false;
        }
    }

    fn set(&mut self, state: AskState) {
        if let Some(ask) = &mut self.ask {
            ask.state = state;
        }
    }
}

/// Whether the current list has the instance in a status for the action.
fn listed(key: &InstanceKey, action: Action, roster: &Roster) -> Result<(), Blocked> {
    if !roster.is_current() {
        return Err(Blocked::NotCurrent);
    }
    let instance = roster.get(key).ok_or(Blocked::Gone)?;
    if roster.is_making(key) {
        return Err(Blocked::Creating);
    }
    offered(instance, InstanceState::Current).map_err(|why| match why {
        Withheld::Docker | Withheld::UnknownKind => Blocked::NotOffered,
        _ => Blocked::Status,
    })?;
    match action.fits(&instance.status) {
        true => Ok(()),
        false => Err(Blocked::Status),
    }
}

#[cfg(test)]
#[path = "actions_tests.rs"]
mod tests;
