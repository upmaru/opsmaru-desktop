//! The words about access to workloads, about a list that is not current and
//! about the access of agents. Every page that depends on them takes them from
//! here.
use crate::{
    panel::Tone,
    parts::{Notice, notice},
    ready::Trouble,
    theme::Palette,
};
use gpui_kit::assets::IconName;
use jiff::tz::TimeZone;
use observation::{
    ConnectFailure, Connection, INSTANCE_LIMIT, InstanceState, Instances, Outdated,
    pairing::{Access, Agent, Standing},
};
use std::time::SystemTime;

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
        "Macus trusts this app, so it can show your containers and virtual machines.",
    )
}

pub(super) fn describe(data: &Instances, p: Palette) -> Notice {
    let stale: Tone = p.stale.into();
    match data.state {
        InstanceState::NotConnected => notice(
            Tone::neutral(p),
            IconName::Info,
            "Not connected to workloads",
            "Connect to see your containers and virtual machines. Macus will trust a certificate made for this app on this Mac. The certificate gives full access to Incus. This app uses it to show instances, to create one, and to start, stop or restart one when you confirm.",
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
            "This app’s stored key or certificate cannot be used safely. It was not changed. Check the app-identity folder in Library/Application Support/Macus."
        }
        ConnectFailure::DockerOnly => {
            "Macus already trusts this app’s certificate, but for Docker only. Remove it with incus config trust remove, then connect again."
        }
        ConnectFailure::Refused => {
            "Macus did not accept this app. Check that Macus is running, then connect again."
        }
    }
}

/// Only as many instances are here as the app reads.
pub(crate) fn more() -> String {
    format!("Showing the first {INSTANCE_LIMIT} instances of this Mac. There are more.")
}

/// How the app calls an agent.
pub(crate) fn agent_name(agent: Agent) -> &'static str {
    match agent {
        Agent::ClaudeCode => "Claude Code",
        Agent::Codex => "Codex",
        Agent::Other => "Other MCP client",
    }
}

/// The standing in a few words.
pub(crate) fn standing(standing: Standing) -> &'static str {
    match standing {
        Standing::NoAccess => "No access yet",
        Standing::HasAccess {
            access: Access::LookOnly,
            ..
        } => "Can only look",
        Standing::HasAccess {
            access: Access::Changes,
            ..
        } => "Can make changes",
        Standing::Elsewhere(_) => "Cannot connect",
        Standing::Ended => "Access has ended",
    }
}

/// A token that should not work any more, and what it allows.
pub(crate) fn earlier(standing: Standing) -> Option<&'static str> {
    let (Standing::HasAccess {
        earlier: Some(access),
        ..
    }
    | Standing::Elsewhere(access)) = standing
    else {
        return None;
    };
    Some(match access {
        Access::LookOnly => "An earlier token still works. It can only look.",
        Access::Changes => "An earlier token still works. It allows changes.",
    })
}

/// Why the access of agents is not known, or was not changed.
pub(crate) fn trouble(why: Trouble) -> &'static str {
    match why {
        Trouble::NotPackaged => {
            "Connecting an agent needs the packaged Macus app. Open Macus from Applications and try again."
        }
        Trouble::HelperOutdated => {
            "The macus command in this app is too old to connect agents. Update Macus and try again."
        }
        Trouble::ServerOutdated => {
            "The Macus that runs on this Mac is too old to connect agents. Update and restart it, then try again."
        }
        Trouble::NotRunning => "Macus did not answer. Check that it is running, then try again.",
        Trouble::Unclear => "Macus gave no clear answer. Try again.",
    }
}

/// Such as 3 January 2027.
pub(crate) fn day(at: SystemTime, zone: TimeZone) -> Option<String> {
    let at = jiff::Timestamp::try_from(at).ok()?;
    let at = at.to_zoned_datetime(zone);
    Some(at.strftime("%-d %B %Y").to_string())
}

/// Project access already resolved for presentation. A project name on its
/// own never grants access. The reader of the real answer belongs to Macus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectAccess {
    Waiting(String),
    Look(String),
    Ask(String),
    /// Looking works, but exOS has not yet confirmed requests for containers.
    WaitingToAsk(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Projects {
    Known(Vec<ProjectAccess>),
    AgreementNeeded,
    Withdrawing,
    Unavailable,
}

/// Scoped to one installation. The product always uses Direct for now.
#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) enum Route {
    #[default]
    Direct,
    Exos(std::rc::Rc<[Projects; 3]>),
}

impl Route {
    pub(crate) fn words(&self, agent: Agent) -> Words<'_> {
        match self {
            Self::Direct => Words { projects: None },
            Self::Exos(all) => Words {
                projects: Some(&all[agent as usize]),
            },
        }
    }
}

/// The same answer on Ready, Now and the map.
#[derive(Clone, Copy)]
pub(crate) struct Words<'a> {
    pub(crate) projects: Option<&'a Projects>,
}

impl Projects {
    pub(crate) fn confirmed(&self) -> impl Iterator<Item = &str> {
        let rows = match self {
            Self::Known(rows) => &rows[..],
            _ => &[],
        };
        rows.iter().filter_map(|row| match row {
            ProjectAccess::Waiting(_) => None,
            ProjectAccess::Look(name)
            | ProjectAccess::Ask(name)
            | ProjectAccess::WaitingToAsk(name) => Some(name.as_str()),
        })
    }

    pub(crate) fn message(&self, access: Access) -> String {
        let rows = match self {
            Self::AgreementNeeded => {
                return "This agent can only look until you allow changes again.".into();
            }
            Self::Withdrawing => {
                return "exOS hasn’t confirmed the end of an earlier access yet.".into();
            }
            Self::Unavailable => {
                return "exOS didn’t answer. Macus can’t find out what this agent can do right now."
                    .into();
            }
            Self::Known(rows) => rows,
        };
        let mut lines = Vec::new();
        let may_ask = access == Access::Changes;
        let mut look = Vec::new();
        let mut ask = Vec::new();
        let mut waiting = Vec::new();
        let mut more = Vec::new();
        for row in rows {
            match row {
                ProjectAccess::Look(name) => look.push(name.as_str()),
                ProjectAccess::Ask(name) if may_ask => ask.push(name.as_str()),
                ProjectAccess::Ask(name) => look.push(name.as_str()),
                ProjectAccess::Waiting(name) => waiting.push(name.as_str()),
                ProjectAccess::WaitingToAsk(name) => {
                    look.push(name.as_str());
                    if may_ask {
                        more.push(name.as_str());
                    }
                }
            }
        }
        for (what, names) in [
            ("Can look in", look),
            ("Can look and ask for containers in", ask),
            ("Access isn’t confirmed for", waiting),
            ("Container requests aren’t confirmed for", more),
        ] {
            if let Some(first) = names.first() {
                let rest = match names.len() {
                    1 => String::new(),
                    2 => format!(" and {}", names[1]),
                    n => format!(" and {} more", n - 1),
                };
                lines.push(format!("{what} {first}{rest}."));
            }
        }
        if lines.is_empty() {
            "No projects yet.".into()
        } else {
            lines.join(" ")
        }
    }
}

impl Words<'_> {
    pub(crate) fn changes(self) -> &'static str {
        match self.projects {
            None => {
                "This agent can create, change and stop your containers and virtual machines and run commands in them. Macus does not ask you before each step."
            }
            Some(_) => {
                "This agent can ask for projects and for containers in them. You approve each one. It can't change, stop or delete instances or run commands in them."
            }
        }
    }

    pub(crate) fn look_only(self) -> &'static str {
        match self.projects {
            None => {
                "While this is off, the agent can look at everything and change nothing. That includes the settings of your instances, with any password stored there."
            }
            Some(_) => {
                "While this is off, the agent can only look, and only in the projects that you give it. It sees the names of settings, but no password stored there."
            }
        }
    }

    /// A token's expiry does not tell us when exOS ends a project grant.
    pub(crate) fn expiry(self) -> &'static str {
        match self.projects {
            Some(_) => "Current token ends",
            None => "Access ends",
        }
    }

    pub(crate) fn standing(self, held: Standing) -> &'static str {
        match (self.projects, held) {
            (Some(Projects::Withdrawing | Projects::Unavailable), Standing::NoAccess) => "No token",
            (Some(projects), Standing::HasAccess { access, .. }) => match projects {
                Projects::Unavailable => "Access unknown",
                Projects::Withdrawing => "Ending access",
                Projects::AgreementNeeded => "Agreement needed",
                Projects::Known(rows)
                    if !rows.is_empty() && projects.confirmed().next().is_none() =>
                {
                    "Not confirmed"
                }
                Projects::Known(_) if access == Access::Changes => "Can ask",
                Projects::Known(rows) if rows.is_empty() => "No projects yet",
                Projects::Known(_) => "Can only look",
            },
            _ => standing(held),
        }
    }

    pub(crate) fn earlier(self, held: Standing) -> Option<&'static str> {
        let earlier = earlier(held)?;
        match self.projects {
            Some(_) => Some("An earlier token still works. Its project access is not shown."),
            None => Some(earlier),
        }
    }

    pub(crate) fn panel(self, held: Standing) -> Option<String> {
        let Some(projects) = self.projects else {
            return self.earlier(held).map(str::to_owned);
        };
        let mut note = match held {
            Standing::HasAccess { access, .. } => projects.message(access),
            _ => String::new(),
        };
        if matches!(
            held,
            Standing::HasAccess {
                access: Access::Changes,
                ..
            }
        ) && matches!(projects, Projects::Known(_))
        {
            note.push_str(" You approve each project and each container.");
        }
        if let Some(earlier) = self.earlier(held) {
            if !note.is_empty() {
                note.push(' ');
            }
            note.push_str(earlier);
        }
        Some(note)
    }
}
