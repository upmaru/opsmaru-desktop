//! What a map shows, without where or how. The canvas knows nothing about
//! agents or instances, so another map only needs its own graph.
use crate::{status::Meaning, theme::Palette};
use gpui_kit::assets::IconName;
use observation::{InstanceKey, ProcessKey, pairing};

/// Names one item for as long as it exists. The layout keeps its place by it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ItemId {
    /// This computer.
    Host,
    /// An agent on this computer that has, or had, access.
    Agent(pairing::Agent),
    Project(String),
    Instance(InstanceKey),
    /// The instances of a project that have no card of their own.
    More(String),
    /// A coding agent found among the processes of an instance.
    Found(InstanceKey, ProcessKey),
}

/// Where an item belongs. The layout turns this into a position.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Place {
    /// The one item that everything else is around.
    Host,
    /// Left of the host.
    Source,
    /// Right of the host.
    Group,
    /// Right of its group.
    Member(ItemId),
    /// Right of its member.
    Inside(ItemId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    Quiet,
    Good,
    Live,
    Warn,
    Bad,
}

impl From<Meaning> for Tone {
    fn from(meaning: Meaning) -> Self {
        match meaning {
            Meaning::Healthy => Self::Good,
            Meaning::Progress => Self::Live,
            Meaning::Stale => Self::Warn,
            Meaning::Failed => Self::Bad,
            Meaning::Neutral => Self::Quiet,
        }
    }
}

impl Tone {
    pub(super) fn text(self, p: Palette) -> u32 {
        match self {
            Self::Quiet => p.secondary,
            Self::Good => p.current.text,
            Self::Live => p.live.text,
            Self::Warn => p.stale.text,
            Self::Bad => p.denied.text,
        }
    }

    pub(super) fn fill(self, p: Palette) -> u32 {
        match self {
            Self::Quiet => p.sidebar,
            Self::Good => p.current.fill,
            Self::Live => p.live.fill,
            Self::Warn => p.stale.fill,
            Self::Bad => p.denied.fill,
        }
    }
}

/// A status always has an icon, a word and its color.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Badge {
    pub tone: Tone,
    pub icon: IconName,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Item {
    pub id: ItemId,
    pub place: Place,
    /// Such as "instance", for assistive technology.
    pub kind: &'static str,
    /// What it belongs to, such as "in default", for the same.
    pub of: String,
    pub icon: IconName,
    /// The color of the icon.
    pub tone: Tone,
    /// Something is wrong or not known. The border says so too.
    pub dashed: bool,
    /// From before the connection was lost. Drawn gray.
    pub old: bool,
    pub name: String,
    /// The line below the name, on the map.
    pub line: String,
    /// The rest is in the card that opens.
    pub badge: Badge,
    pub detail: String,
    /// The words on the button that opens the item, if it has a place.
    pub action: Option<&'static str>,
}

impl Item {
    /// Its name, kind, state and what it belongs to, for assistive technology.
    pub(super) fn spoken(&self) -> String {
        let words = [&*self.name, self.kind, &self.line, &self.of];
        let words: Vec<_> = words.into_iter().filter(|word| !word.is_empty()).collect();
        words.join(", ")
    }
}

/// What a line means. The legend has the same words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    Making,
    Allowed,
    Contains,
    LastKnown,
    NotWorking,
}

impl Line {
    pub(super) const ALL: [Self; 5] = [
        Self::Making,
        Self::Allowed,
        Self::Contains,
        Self::LastKnown,
        Self::NotWorking,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Making => "Creating",
            Self::Allowed => "Allowed",
            Self::Contains => "Contains",
            Self::LastKnown => "Last known",
            Self::NotWorking => "Not working",
        }
    }

    pub(super) fn color(self, p: Palette) -> u32 {
        match self {
            Self::Making => p.live.text,
            Self::Allowed | Self::LastKnown => p.secondary,
            Self::Contains => p.control,
            Self::NotWorking => p.denied.text,
        }
    }

    pub(super) fn dashed(self) -> bool {
        matches!(self, Self::LastKnown | Self::NotWorking)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Link {
    pub from: ItemId,
    pub to: ItemId,
    pub line: Line,
    /// The whole connection as a sentence, for assistive technology.
    pub spoken: String,
}

/// Something about the whole map, such as why it has no instances.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Note {
    pub tone: Tone,
    pub icon: IconName,
    pub text: String,
}

/// Items are in reading order: column by column, as they are drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Graph {
    pub items: Vec<Item>,
    pub links: Vec<Link>,
    pub note: Option<Note>,
}
