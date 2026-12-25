//! What Now says. The connection, the reason for its end and the health become
//! one situation with one set of words. Nothing here claims more than the
//! service has reported or this client has established.
use jiff::{ZonedDateTime, tz::TimeZone};
use observation::{Connection, Health, Observation, Reason, Stale};
use std::{borrow::Cow, time::SystemTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Situation {
    Ready,
    Starting,
    Failed,
    Connecting,
    /// The client ended the connection itself and looks again.
    Checking,
    /// The last status is retained since this time.
    Lost(SystemTime),
    NotRunning,
    NoResponse,
    NotSetUp,
    NotOwner,
    NotVerified,
    Version,
    Unreadable,
    /// This build has no adapter, or it could not start.
    Unchecked,
}

impl Situation {
    pub(super) fn of(obs: &Observation) -> Self {
        let ended = |reason| match reason {
            Reason::NotRunning => Self::NotRunning,
            Reason::NoResponse => Self::NoResponse,
            Reason::NotOwner => Self::NotOwner,
            Reason::NotVerified => Self::NotVerified,
            Reason::Version => Self::Version,
            Reason::Reply => Self::Unreadable,
        };
        match obs.connection() {
            Connection::Live => match obs.snapshot().map(|s| s.health) {
                Some(Health::Ready) => Self::Ready,
                Some(Health::Starting) => Self::Starting,
                Some(Health::Failed) => Self::Failed,
                // The Omacus contract has no stopped health.
                Some(Health::Stopped) | None => Self::Unreadable,
            },
            Connection::Connecting => Self::Connecting,
            Connection::Stale => match obs.stale() {
                Some(Stale::Lost(at)) => Self::Lost(at),
                Some(Stale::Rechecking) | None => Self::Checking,
            },
            // Without a reason, say the one that claims least.
            Connection::Offline => obs.reason().map_or(Self::NoResponse, ended),
            Connection::Denied => obs.reason().map_or(Self::NotVerified, ended),
            Connection::Incompatible => obs.reason().map_or(Self::Unreadable, ended),
            // Nor can it report an outdated version.
            Connection::Outdated => Self::Unreadable,
            Connection::Missing => Self::NotSetUp,
            Connection::Unsupported => Self::Unchecked,
        }
    }

    /// Names Omacus, so that it also works when announced alone.
    pub(super) fn heading(self) -> &'static str {
        match self {
            Self::Ready => "Omacus is ready",
            Self::Starting => "Omacus is starting",
            Self::Failed => "Omacus can't reach ExOS",
            Self::Connecting => "Connecting to Omacus",
            Self::Checking => "Checking Omacus again",
            Self::Lost(_) => "Omacus isn't answering",
            Self::NotRunning => "Omacus isn't running",
            Self::NoResponse => "Omacus isn't responding",
            Self::NotSetUp => "Omacus isn't set up",
            Self::NotOwner => "No access to Omacus",
            Self::NotVerified => "Omacus can't be verified",
            Self::Version => "Omacus and this app don't match",
            Self::Unreadable => "Omacus sent an unreadable reply",
            Self::Unchecked => "This build can't connect to Omacus",
        }
    }

    /// `now` gives the time zone, and the day on which a time needs no date.
    pub(super) fn sentence(self, now: &ZonedDateTime) -> Cow<'static, str> {
        match self {
            Self::Ready => "The service can reach ExOS.",
            Self::Starting => "The service is running but hasn't finished checking ExOS.",
            Self::Failed => {
                "The service is running but can't serve requests. Its log has the reason."
            }
            Self::Connecting => "Nothing has been verified yet.",
            Self::Checking => "This is the last known status.",
            Self::Lost(at) => {
                return format!(
                    "The connection was lost{}. This is the last known status, and the app keeps trying.",
                    when(at, now)
                )
                .into();
            }
            Self::NotRunning => {
                "Nothing is listening on this computer. This app keeps checking."
            }
            Self::NoResponse => "The service didn't answer in time. This app keeps trying.",
            Self::NotSetUp => {
                "This computer has no Omacus service. Set it up first, then this app connects."
            }
            Self::NotOwner => "This account isn't its owner.",
            Self::NotVerified => {
                "Another program may be answering in its place. Nothing was read from it."
            }
            Self::Version => "They use different versions of the connection. Update both.",
            Self::Unreadable => "Nothing from it is shown. Check for updates.",
            Self::Unchecked => "Nothing on this computer has been checked.",
        }
        .into()
    }

    /// The state of this computer in the sidebar.
    pub(super) fn word(self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::Starting => "Starting",
            Self::Failed => "Failed",
            Self::Connecting | Self::Checking => "Connecting",
            Self::Lost(_) => "Not answering",
            Self::NotRunning | Self::NoResponse => "Offline",
            Self::NotSetUp => "Not set up",
            Self::NotOwner => "No access",
            Self::NotVerified => "Not verified",
            Self::Version | Self::Unreadable => "Incompatible",
            Self::Unchecked => "Not checked",
        }
    }
}

/// " at 14:02", with the date if it was on another day. Empty for a clock that
/// is set outside the calendar.
fn when(at: SystemTime, now: &ZonedDateTime) -> String {
    let zone: TimeZone = now.time_zone().clone();
    let Ok(at) = jiff::Timestamp::try_from(at) else {
        return String::new();
    };
    let at = at.to_zoned_datetime(zone);
    if at.date() == now.date() {
        at.strftime(" at %H:%M").to_string()
    } else {
        at.strftime(" on %-d %B %Y at %H:%M").to_string()
    }
}

#[cfg(test)]
#[path = "now_tests.rs"]
mod tests;
