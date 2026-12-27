//! What Macus is doing, in one state for the connection and the health
//! together. The sidebar, Now and Settings take it from here, so that they
//! never disagree. Omacus has its own in `omacus.rs`.
use crate::{icons, panel::Tone, theme::Palette};
use gpui_kit::assets::IconName;
use observation::{Connection, Health, Observation, Stale};

/// What a state means for the owner. It decides the color, and the icon that
/// says the same without color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meaning {
    Healthy,
    /// Something is under way.
    Progress,
    /// It was true when it was last read.
    Stale,
    Failed,
    /// Neither under way nor failed.
    Neutral,
}

impl Meaning {
    pub const ALL: [Self; 5] = [
        Self::Healthy,
        Self::Progress,
        Self::Stale,
        Self::Failed,
        Self::Neutral,
    ];

    pub fn icon(self) -> IconName {
        match self {
            Self::Healthy => icons::DONE,
            Self::Progress => icons::PROGRESS,
            Self::Stale => icons::STALE,
            Self::Failed => icons::FAILED,
            Self::Neutral => icons::NEUTRAL,
        }
    }

    pub(crate) fn tone(self, p: Palette) -> Tone {
        match self {
            Self::Healthy => p.current.into(),
            Self::Progress => p.live.into(),
            Self::Stale => p.stale.into(),
            Self::Failed => p.denied.into(),
            Self::Neutral => Tone::neutral(p),
        }
    }
}

/// The state of Macus. After a lost connection, attempts that fail do not
/// change it, so there is nothing to announce again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Nothing is verified yet, or the app looks again after it ended the
    /// connection itself.
    Connecting,
    Ready,
    Starting,
    Stopped,
    Failed,
    /// The connection was lost. The last facts are retained.
    Lost,
    /// There is no answer, and nothing is known.
    Offline,
    NotSetUp,
    NoAccess,
    WrongVersion,
    UpdateNeeded,
    /// This build cannot look for Macus.
    NotAvailable,
}

impl State {
    pub fn of(obs: &Observation) -> Self {
        match obs.connection() {
            Connection::Connecting => Self::Connecting,
            Connection::Live => match obs.snapshot().map(|s| s.health) {
                Some(Health::Ready) => Self::Ready,
                Some(Health::Starting) => Self::Starting,
                Some(Health::Stopped) => Self::Stopped,
                Some(Health::Failed) => Self::Failed,
                // A live observation always has a snapshot. Without one
                // nothing would be verified.
                None => Self::Connecting,
            },
            Connection::Stale => match obs.stale() {
                Some(Stale::Lost(_)) => Self::Lost,
                Some(Stale::Rechecking) | None => Self::Connecting,
            },
            Connection::Offline => Self::Offline,
            Connection::Missing => Self::NotSetUp,
            Connection::Denied => Self::NoAccess,
            Connection::Incompatible => Self::WrongVersion,
            Connection::Outdated => Self::UpdateNeeded,
            Connection::Unsupported => Self::NotAvailable,
        }
    }

    /// Beside This Mac in the sidebar, and in Settings.
    pub fn word(self) -> &'static str {
        match self {
            Self::Connecting => "Connecting",
            Self::Ready => "Ready",
            Self::Starting => "Starting",
            Self::Stopped => "Stopped",
            Self::Failed => "Failed",
            Self::Lost | Self::Offline => "Not answering",
            Self::NotSetUp => "Not set up",
            Self::NoAccess => "No access",
            Self::WrongVersion => "Wrong version",
            Self::UpdateNeeded => "Update needed",
            Self::NotAvailable => "Not available",
        }
    }

    /// The heading of Now. It names Macus, so that it also works alone when it
    /// is announced.
    pub fn heading(self) -> &'static str {
        match self {
            Self::Connecting => "Looking for Macus",
            Self::Ready => "Macus is ready",
            Self::Starting => "Macus is starting",
            Self::Stopped => "Macus is stopped",
            Self::Failed => "Macus has a problem",
            Self::Lost | Self::Offline => "Macus isn't answering",
            Self::NotSetUp => "Macus isn't set up here",
            Self::NoAccess => "Macus refused access",
            Self::WrongVersion => "This app can't read this version of Macus",
            Self::UpdateNeeded => "Macus needs an update",
            Self::NotAvailable => "This build can't look for Macus",
        }
    }

    pub fn meaning(self) -> Meaning {
        match self {
            Self::Ready => Meaning::Healthy,
            Self::Connecting | Self::Starting => Meaning::Progress,
            Self::Lost => Meaning::Stale,
            Self::Failed
            | Self::Offline
            | Self::NoAccess
            | Self::WrongVersion
            | Self::UpdateNeeded => Meaning::Failed,
            Self::Stopped | Self::NotSetUp | Self::NotAvailable => Meaning::Neutral,
        }
    }
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
