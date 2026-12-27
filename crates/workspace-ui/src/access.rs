//! The words about access to workloads and about a list that is not current.
//! Every page that depends on them takes them from here.
use crate::{
    panel::Tone,
    parts::{Notice, notice},
    theme::Palette,
};
use gpui_kit::assets::IconName;
use observation::{ConnectFailure, Connection, InstanceState, Instances, Outdated};

/// How to take the access of this app back.
pub(super) const UNDO: &str = "To undo it later, find Macus.app with incus config trust list and remove its fingerprint with incus config trust remove.";

/// What the page shows of a list on this connection. Without the gateway only
/// last known rows are worth showing, and nothing is current.
pub(super) fn known(connection: Connection, mut data: Instances) -> Option<Instances> {
    match (connection, data.state) {
        (Connection::Live, _) | (Connection::Stale, InstanceState::NotCurrent(_)) => Some(data),
        // The runtime reports an outage before the list does.
        (Connection::Stale, InstanceState::Current) => {
            data.state = InstanceState::NotCurrent(Outdated::Interrupted);
            Some(data)
        }
        _ => None,
    }
}

/// The app has access, whatever became of the list.
pub(super) fn connected(p: Palette) -> Notice {
    notice(
        p.current.into(),
        IconName::CircleCheck,
        "Connected to workloads",
        "Macus trusts this app. You can see your containers and virtual machines on the Instances page.",
    )
}

pub(super) fn describe(data: &Instances, p: Palette) -> Notice {
    let stale: Tone = p.stale.into();
    match data.state {
        InstanceState::NotConnected => notice(
            Tone::neutral(p),
            IconName::Info,
            "Not connected to workloads",
            "Connect to list your containers and virtual machines here. Macus will trust a certificate made for this app on this Mac. The certificate gives full access to Incus. This app uses it to show instances, to create one, and to start, stop or restart one when you confirm.",
        ),
        InstanceState::Connecting => notice(
            p.live.into(),
            IconName::Info,
            "Connecting to workloads",
            "Asking Macus to trust this app.",
        ),
        InstanceState::Failed(why) => notice(
            p.denied.into(),
            IconName::CircleX,
            "Could not connect to workloads",
            failure(why),
        ),
        InstanceState::Removed => notice(
            p.denied.into(),
            IconName::CircleX,
            "Access to workloads was removed",
            "Macus no longer trusts this app, so it cannot list instances. The other pages still work.",
        ),
        InstanceState::Waiting => notice(
            p.live.into(),
            IconName::Info,
            "Waiting for the first list",
            "Macus has not sent the instances yet.",
        ),
        InstanceState::Current if data.rows.is_empty() => notice(
            p.current.into(),
            IconName::CircleCheck,
            "No instances",
            "There are no instances yet.",
        ),
        InstanceState::Current => notice(p.current.into(), IconName::CircleCheck, "Live list", ""),
        InstanceState::NotCurrent(why) if data.rows.is_empty() => {
            notice(stale, IconName::ClockAlert, "No current list", reason(why))
        }
        InstanceState::NotCurrent(why) => {
            notice(stale, IconName::ClockAlert, "Last known list", reason(why))
        }
    }
}

pub(super) fn reason(why: Outdated) -> &'static str {
    match why {
        Outdated::Closed => "Incus is closed to clients, for example during an upgrade.",
        Outdated::Unavailable => "Macus cannot read the instances right now.",
        Outdated::Interrupted => "The live list was interrupted.",
        Outdated::TooLarge => "The list is larger than this app can read.",
        Outdated::Incompatible => {
            "This app cannot read the list Macus sent. Check the installed versions."
        }
    }
}

fn failure(why: ConnectFailure) -> &'static str {
    match why {
        ConnectFailure::NotPackaged => {
            "Connecting needs the packaged Macus app. Open Macus from Applications and connect again."
        }
        ConnectFailure::HelperOutdated => {
            "The macus command in this app is too old to connect it. Update Macus and connect again."
        }
        ConnectFailure::Identity => {
            "This app's stored key or certificate cannot be used safely. It was not changed. Check the app-identity folder in Library/Application Support/Macus."
        }
        ConnectFailure::DockerOnly => {
            "Macus already trusts this app's certificate, but for Docker only. Remove it with incus config trust remove, then connect again."
        }
        ConnectFailure::Refused => {
            "Macus did not accept this app. Check that Macus is running, then connect again."
        }
    }
}
