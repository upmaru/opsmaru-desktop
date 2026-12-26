//! Creating one instance: what the owner can choose, what the form has to
//! show, when it can be sent and what became of the request. An adapter reads
//! Macus, sends the request and feeds the answers in. Views read snapshots.

use crate::{InstanceKey, InstanceState, Instances, Message};

/// Every instance is created in this project.
pub const CREATION_PROJECT: &str = "default";

/// The only server that images come from. Macus downloads them. The app
/// itself never connects to it.
pub const IMAGE_SERVER: &str = "images.linuxcontainers.org";

const GIB: u64 = 1 << 30;

// What the owner chooses

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InstanceKind {
    #[default]
    Container,
    Machine,
}

impl InstanceKind {
    pub fn size(self) -> InstanceSize {
        match self {
            Self::Container => InstanceSize {
                disk: 5,
                cpus: None,
                memory: None,
            },
            Self::Machine => InstanceSize {
                disk: 10,
                cpus: Some(2),
                memory: Some(1),
            },
        }
    }
}

/// What a new instance gets. A limit in the default profile comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstanceSize {
    /// In GiB.
    pub disk: u64,
    pub cpus: Option<u32>,
    /// In GiB.
    pub memory: Option<u32>,
}

impl InstanceSize {
    pub fn disk_bytes(self) -> u64 {
        self.disk * GIB
    }
}

/// The images that this version of the app offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Image {
    #[default]
    Debian,
    Ubuntu,
    Alpine,
}

impl Image {
    pub const ALL: [Self; 3] = [Self::Debian, Self::Ubuntu, Self::Alpine];

    pub fn title(self) -> &'static str {
        match self {
            Self::Debian => "Debian 13",
            Self::Ubuntu => "Ubuntu 26.04 LTS",
            Self::Alpine => "Alpine 3.25",
        }
    }

    /// What an instance of it is called at first.
    fn base(self) -> &'static str {
        match self {
            Self::Debian => "debian",
            Self::Ubuntu => "ubuntu",
            Self::Alpine => "alpine",
        }
    }

    /// Alpine starts as a virtual machine only without secure boot.
    pub fn offered_as(self, kind: InstanceKind) -> bool {
        self != Self::Alpine || kind == InstanceKind::Container
    }
}

/// A name that Incus accepts. Incus allows a little more, such as capitals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstanceName(String);

/// What is wrong with a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameProblem {
    Empty,
    Capital,
    /// Something that is no lowercase letter, digit or hyphen.
    Character,
    /// The first character is not a letter.
    Start,
    /// The last character is a hyphen.
    End,
    TooLong,
}

/// The most characters in a name.
pub const NAME_LIMIT: usize = 63;

impl InstanceName {
    pub fn new(text: &str) -> Result<Self, NameProblem> {
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
        if text.is_empty() {
            Err(NameProblem::Empty)
        } else if let Some(odd) = text.chars().find(|c| !plain(*c)) {
            Err(match odd.is_uppercase() {
                true => NameProblem::Capital,
                false => NameProblem::Character,
            })
        } else if !text.starts_with(|c: char| c.is_ascii_lowercase()) {
            Err(NameProblem::Start)
        } else if text.ends_with('-') {
            Err(NameProblem::End)
        } else if text.len() > NAME_LIMIT {
            Err(NameProblem::TooLong)
        } else {
            Ok(Self(text.into()))
        }
    }

    /// The first free name for this image: `debian`, `debian-2` and so on.
    pub fn free(image: Image, list: &Instances) -> Self {
        let base = image.base();
        let numbered = (2_u32..).map(|n| format!("{base}-{n}"));
        let mut names = std::iter::once(base.to_owned()).chain(numbered);
        let free = names.find(|name| !taken(name, list));
        Self(free.unwrap_or_else(|| base.into()))
    }

    pub fn text(&self) -> &str {
        &self.0
    }

    pub fn key(&self) -> InstanceKey {
        (CREATION_PROJECT.into(), self.0.clone())
    }
}

/// Whether the list has the name. Another project can use it as well.
fn taken(name: &str, list: &Instances) -> bool {
    let same = |row: &crate::Instance| row.project == CREATION_PROJECT && row.name == name;
    list.rows.iter().any(|row| same(row))
}

/// Everything the owner agrees to with one click, besides the facts shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    pub name: InstanceName,
    pub kind: InstanceKind,
    pub image: Image,
}

// What Macus says about it

/// What Macus gives every new instance. Nothing here has the value of a
/// setting that the app does not show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Defaults {
    /// Without a root disk there is nowhere to put an instance.
    pub root_disk: bool,
    /// Limits of the default profile. They come before the app's own.
    pub cpu: Option<String>,
    pub memory: Option<String>,
    /// What else the profile adds, besides its disk and its network.
    pub extras: Vec<Extra>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Extra {
    pub name: String,
    /// The type of a device. A setting has none.
    pub device: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    /// Whether Incus can run virtual machines on this Mac.
    pub machines: bool,
    pub defaults: Defaults,
    /// Bytes that are free in the pool of the root disk.
    pub free: u64,
}

// The form

/// Why the form cannot be sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Obstacle {
    /// Macus does not trust this app with workloads.
    NoAccess,
    /// The list is not current.
    NotCurrent,
    /// Another creation is under way.
    Busy,
    /// Macus is being asked.
    Reading,
    /// Macus did not say what the form has to show.
    Unread,
    NoRootDisk,
    /// This Mac cannot run virtual machines inside Macus.
    NoMachines,
    /// The image is not offered as a virtual machine.
    ContainerOnly,
    /// In bytes.
    NoSpace {
        free: u64,
        needed: u64,
    },
    /// Another instance has the name.
    Taken,
}

/// What the form shows from Macus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormFacts {
    Reading,
    Ready(Facts),
    Failed,
}

/// The open form. What the owner typed is in the view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreationForm {
    pub id: u64,
    /// The number of the next click. It works once, so a second click sends
    /// nothing before the owner has seen what became of the first.
    pub ticket: u64,
    pub facts: FormFacts,
}

// The creation

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CreationStage {
    /// Macus is asked once more. Nothing was sent.
    Checking,
    /// The request is on its way.
    Sending,
    /// It was accepted, and there is no progress yet.
    Preparing,
    Downloading {
        /// Absent if Macus gives none that this app can read.
        progress: Option<DownloadProgress>,
        /// The number has not changed for a while.
        still: bool,
    },
    /// The image is there. Incus creates and starts the instance.
    Creating,
    /// The answer was lost, and the app looks what became of the request.
    FindingOut,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadProgress {
    pub percent: u8,
    /// As Incus words it, such as `3.10MB/s`.
    pub speed: String,
}

/// Why nothing was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsent {
    Obstacle(Obstacle),
    /// Macus now gives something else than the form showed.
    Changed,
    NoConnection,
    /// Another installation was selected.
    OtherInstallation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CreationOutcome {
    /// It was created and started.
    Done,
    /// It was created, but its start failed.
    NotStarted(Option<Message>),
    /// It failed, and there is no such instance.
    NotCreated(Option<Message>),
    /// This request made nothing. An instance of another client has the name.
    MadeByAnother(Option<Message>),
    /// It failed, and it is not known whether the instance exists.
    Failed(Option<Message>),
    NotSent(Unsent),
    /// Macus or Incus refused, and nothing was made.
    Refused(Option<Message>),
    /// This request made the instance, and the app did not see the end.
    Exists,
    /// The answer was lost, and Macus shows no such instance.
    NotFound,
    /// The answer was lost, and Macus did not say what became of it.
    Unknown,
}

/// One click on **Create and start**.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Creation {
    /// The form it came from.
    pub form: u64,
    pub order: Order,
    pub stage: CreationStage,
    /// Another installation was selected since. An instance with the same
    /// name there has nothing to do with this.
    pub elsewhere: bool,
    /// Absent while it is under way.
    pub outcome: Option<CreationOutcome>,
}

/// The open form and the last creation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Creations {
    pub form: Option<CreationForm>,
    pub run: Option<Creation>,
    /// The last ticket given out.
    tickets: u64,
}

impl Creations {
    pub fn is_running(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.outcome.is_none())
    }

    /// The instance that a request under way makes. Until it ends, nothing
    /// else may be done to it.
    pub fn making(&self) -> Option<InstanceKey> {
        let run = self.run.as_ref().filter(|run| run.outcome.is_none())?;
        (run.stage != CreationStage::Checking).then(|| run.order.name.key())
    }

    /// Open an empty form in place of any other.
    pub fn open(&mut self, id: u64) {
        self.tickets += 1;
        self.form = Some(CreationForm {
            id,
            ticket: self.tickets,
            facts: FormFacts::Reading,
        });
    }

    /// The owner left the form.
    pub fn close(&mut self) {
        self.form = None;
    }

    /// Ask Macus again. Whether there is a form that needs it.
    pub fn check(&mut self) -> bool {
        let form = self.form.as_mut();
        let failed = form.filter(|form| form.facts == FormFacts::Failed);
        failed.map(|form| form.facts = FormFacts::Reading).is_some()
    }

    /// Show what Macus says.
    pub fn checked(&mut self, facts: Option<Facts>) {
        if let Some(form) = &mut self.form {
            form.facts = facts.map_or(FormFacts::Failed, FormFacts::Ready);
        }
    }

    /// The last read before sending found something else than the form showed.
    /// A form that was opened since has asked for itself.
    pub fn differs(&mut self, facts: Facts) {
        let from = self.run.as_ref().map(|run| run.form);
        if self.form.as_ref().map(|form| form.id) == from {
            self.checked(Some(facts));
        }
    }

    /// Why this cannot be sent now. The view and the driver both ask.
    pub fn obstacle(&self, order: &Order, list: &Instances) -> Option<Obstacle> {
        self.hurdle(order.kind, order.image, list)
            .or_else(|| taken(order.name.text(), list).then_some(Obstacle::Taken))
    }

    /// The same without a name, which may not be one yet.
    pub fn hurdle(&self, kind: InstanceKind, image: Image, list: &Instances) -> Option<Obstacle> {
        match list.state {
            InstanceState::Current => {}
            InstanceState::Waiting | InstanceState::NotCurrent(_) => {
                return Some(Obstacle::NotCurrent);
            }
            _ => return Some(Obstacle::NoAccess),
        }
        if self.is_running() {
            return Some(Obstacle::Busy);
        }
        let facts = match self.form.as_ref().map(|form| &form.facts) {
            Some(FormFacts::Ready(facts)) => facts,
            Some(FormFacts::Failed) => return Some(Obstacle::Unread),
            Some(FormFacts::Reading) | None => return Some(Obstacle::Reading),
        };
        if kind == InstanceKind::Machine && !facts.machines {
            return Some(Obstacle::NoMachines);
        }
        if !image.offered_as(kind) {
            return Some(Obstacle::ContainerOnly);
        }
        facts.lack(kind)
    }

    /// The owner clicked. Whether to go on, which each ticket can do once.
    /// If something stands in the way, the result is that nothing was sent.
    pub fn send(&mut self, ticket: u64, order: Order, list: &Instances) -> bool {
        let Some(form) = self.form.as_ref().filter(|form| form.ticket == ticket) else {
            return false;
        };
        if self.is_running() {
            return false;
        }
        let form = form.id;
        let obstacle = self.obstacle(&order, list);
        self.run = Some(Creation {
            form,
            order,
            stage: CreationStage::Checking,
            elsewhere: false,
            outcome: None,
        });
        if let Some(why) = obstacle {
            self.finish(CreationOutcome::NotSent(Unsent::Obstacle(why)));
        }
        obstacle.is_none()
    }

    /// The creation under way got further. Its form closes once the request
    /// can be with Macus for good.
    pub fn advance(&mut self, stage: CreationStage) {
        let Some(run) = self.run.as_mut().filter(|run| run.outcome.is_none()) else {
            return;
        };
        run.stage = stage;
        if !matches!(run.stage, CreationStage::Checking | CreationStage::Sending) {
            self.close_sent();
        }
    }

    /// End the creation under way, if there is one.
    pub fn finish(&mut self, outcome: CreationOutcome) {
        let Some(run) = self.run.as_mut().filter(|run| run.outcome.is_none()) else {
            return;
        };
        let again = matches!(
            outcome,
            CreationOutcome::NotSent(_) | CreationOutcome::Refused(_)
        );
        run.outcome = Some(outcome);
        match &mut self.form {
            // Nothing was made, so its form can be sent once more.
            Some(form) if again && form.id == run.form => {
                self.tickets += 1;
                form.ticket = self.tickets;
            }
            _ if again => {}
            _ => self.close_sent(),
        }
    }

    /// Macus no longer trusts the app. `sent` tells whether the request of a
    /// creation under way was sent.
    pub fn lose_access(&mut self, sent: bool) {
        if let Some(form) = &mut self.form
            && form.facts == FormFacts::Reading
        {
            form.facts = FormFacts::Failed;
        }
        self.finish(if sent {
            CreationOutcome::Unknown
        } else {
            CreationOutcome::NotSent(Unsent::Obstacle(Obstacle::NoAccess))
        });
    }

    /// Another installation was selected. Nothing goes from one to the other.
    pub fn move_away(&mut self, sent: bool) {
        self.finish(if sent {
            CreationOutcome::Unknown
        } else {
            CreationOutcome::NotSent(Unsent::OtherInstallation)
        });
        self.close();
        if let Some(run) = &mut self.run {
            run.elsewhere = true;
        }
    }

    /// Close the form that the creation came from, and no later one.
    fn close_sent(&mut self) {
        let from = self.run.as_ref().map(|run| run.form);
        self.form.take_if(|form| Some(form.id) == from);
    }
}

impl Facts {
    /// What is missing for an instance of this type.
    pub fn lack(&self, kind: InstanceKind) -> Option<Obstacle> {
        let needed = kind.size().disk_bytes();
        if !self.defaults.root_disk {
            Some(Obstacle::NoRootDisk)
        } else if self.free < needed {
            let free = self.free;
            Some(Obstacle::NoSpace { free, needed })
        } else {
            None
        }
    }
}

#[cfg(test)]
#[path = "creation_tests.rs"]
mod tests;
