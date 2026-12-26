//! The texts of Ready. Those about access follow the plan of Macus.
use super::{News, Press, Trouble};
use jiff::tz::TimeZone;
use observation::pairing::{Access, Agent, Standing};
use std::time::SystemTime;

pub(super) const SWITCH: &str = "Allow changes";
pub(super) const CHANGES: &str = "This agent can create, change and stop your containers and virtual machines and run commands in them. Macus does not ask you before each step.";
pub(super) const LOOK_ONLY: &str = "While this is off, the agent can look at everything and change nothing. That includes the settings of your instances, with any password stored there.";
pub(super) const REQUEST: &str = "List my Macus instances";
pub(super) const NO_COMMAND: &str = "The path of Macus or of its folder has characters that cannot be shown, so there is no command to copy.";

pub(crate) fn tab(agent: Agent) -> &'static str {
    match agent {
        Agent::ClaudeCode => "Claude Code",
        Agent::Codex => "Codex",
        Agent::Other => "Other MCP client",
    }
}

/// At the start of a sentence.
fn subject(agent: Agent) -> &'static str {
    match agent {
        Agent::Other => "The client",
        agent => tab(agent),
    }
}

/// The oldest version that should connect, as Macus documents it. Nobody has
/// tried it.
pub(super) fn version(agent: Agent) -> &'static str {
    match agent {
        Agent::ClaudeCode => "For Claude Code 2.1.292 or later. An older version may not connect.",
        Agent::Codex => {
            "For Codex 0.173.0 or later. An older version does not connect with its default settings."
        }
        Agent::Other => {
            "For a client that starts MCP servers as commands and uses MCP version 2026-07-28. All clients with this command share one access."
        }
    }
}

pub(super) fn paste(agent: Agent) -> &'static str {
    match agent {
        Agent::ClaudeCode => "Paste the command in a terminal. Then start Claude Code and ask:",
        Agent::Codex => "Paste the command in a terminal. Then start Codex and ask:",
        Agent::Other => "Give the command to your client. Then ask:",
    }
}

/// The standing in a few words.
pub(crate) fn title(standing: Standing) -> &'static str {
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

pub(super) fn detail(agent: Agent, standing: Standing) -> String {
    let who = subject(agent);
    match standing {
        Standing::NoAccess => "Copy gives access and copies the command.".into(),
        Standing::HasAccess { expires, .. } => match day(expires, TimeZone::system()) {
            Some(day) => format!("Until {day}. Copy does not change this."),
            None => "Copy does not change this.".into(),
        },
        Standing::Elsewhere(_) => {
            format!("{who} has no token that works. Copy gives it a new one.")
        }
        Standing::Ended => "Copy gives access again.".into(),
    }
}

/// For the live region.
pub(super) fn status(agent: Agent, standing: Standing) -> String {
    let status = format!(
        "{}: {}. {}",
        tab(agent),
        title(standing),
        detail(agent, standing)
    );
    match warning(standing) {
        Some(warning) => format!("{status} {warning}"),
        None => status,
    }
}

/// A token that should not work any more, and how to end it.
pub(super) fn warning(standing: Standing) -> Option<String> {
    let end = match standing {
        Standing::HasAccess { .. } => "Try Again ends it.",
        _ => "Copy and Remove Access both end it.",
    };
    earlier(standing).map(|works| format!("{works} {end}"))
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

pub(super) fn trouble(why: Trouble) -> &'static str {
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

/// What is under way, for the live region. The page shows a spinner.
pub(super) fn started(press: Press) -> &'static str {
    match press {
        // The title of the page is read out.
        Press::Read { again: false } => "",
        Press::Read { again: true } => "Reading the access.",
        Press::Copy => "Checking the access.",
        Press::Change(_) | Press::Repeat(_) => "Changing the access.",
        Press::Remove => "Removing the access.",
    }
}

fn can(access: Access) -> &'static str {
    match access {
        Access::LookOnly => "can only look",
        Access::Changes => "can make changes",
    }
}

pub(super) fn news(agent: Agent, news: News) -> String {
    let who = subject(agent);
    match news {
        News::Copied {
            access,
            issued: true,
        } => format!("Command copied. {who} now has access and {}.", can(access)),
        News::Copied { access, .. } => {
            format!(
                "Command copied. {who} already had access and {}.",
                can(access)
            )
        }
        News::Changed(access) => format!("{who} {} from its next request on.", can(access)),
        News::Removed => format!("{who} has no access any more."),
        News::Failed(why) => format!(
            "Macus did not confirm the change. {} The access shown is what Macus reports now.",
            trouble(why)
        ),
    }
}

pub(crate) fn day(at: SystemTime, zone: TimeZone) -> Option<String> {
    let at = jiff::Timestamp::try_from(at).ok()?;
    let at = at.to_zoned_datetime(zone);
    Some(at.strftime("%-d %B %Y").to_string())
}
