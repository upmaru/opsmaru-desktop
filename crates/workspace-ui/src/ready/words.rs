//! The texts of Ready. `access.rs` has those that other pages show too. Those
//! about access follow the plan of Macus.
use super::{News, Press};
use crate::access::{agent_name, day, earlier, standing as standing_words, trouble};
use jiff::tz::TimeZone;
use observation::pairing::{Access, Agent, Standing};

pub(super) const SWITCH: &str = "Allow changes";
pub(super) const CHANGES: &str = "This agent can create, change and stop your containers and virtual machines and run commands in them. Macus does not ask you before each step.";
pub(super) const LOOK_ONLY: &str = "While this is off, the agent can look at everything and change nothing. That includes the settings of your instances, with any password stored there.";
/// At the end of the first run.
pub(super) const FIRST: &str = "It’s yours. Let someone in.";
/// When the owner opens the page later.
pub(super) const LATER: &str = "Connect an agent";
pub(super) const MORE: &str = "You can connect more agents later, from the Help menu.";
pub(super) const ASKING: &str = "Asking Macus what your agents may do.";
pub(super) const CHANGING: &str = "Changing the access.";
/// Below the pointer.
pub(super) const COPY: &str = "Copy the command";
pub(super) const NO_COMMAND: &str = "The path of Macus or of its folder has characters that cannot be shown, so there is no command to copy.";

/// At the start of a sentence.
fn subject(agent: Agent) -> &'static str {
    match agent {
        Agent::Other => "The client",
        agent => agent_name(agent),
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

/// What the command is for.
pub(super) fn run(agent: Agent) -> &'static str {
    match agent {
        Agent::ClaudeCode => "Run this in Terminal to connect Claude Code.",
        Agent::Codex => "Run this in Terminal to connect Codex.",
        Agent::Other => "Give this command to your MCP client.",
    }
}

/// A first request that also works with access that can only look.
pub(super) fn ask(agent: Agent) -> &'static str {
    match agent {
        Agent::ClaudeCode => "Then start Claude Code and ask: “List my Macus instances”",
        Agent::Codex => "Then start Codex and ask: “List my Macus instances”",
        Agent::Other => "Then ask it: “List my Macus instances”",
    }
}

/// `next` is the access that **Copy** would give.
pub(super) fn detail(agent: Agent, standing: Standing, next: Access) -> String {
    let who = subject(agent);
    let gives = match next {
        Access::LookOnly => "Copy gives access",
        Access::Changes => "Copy gives access to make changes",
    };
    match standing {
        Standing::NoAccess => format!("{gives} and copies the command."),
        Standing::HasAccess { expires, .. } => match day(expires, TimeZone::system()) {
            Some(day) => format!("Until {day}. Copy does not change this."),
            None => "Copy does not change this.".into(),
        },
        Standing::Elsewhere(_) => {
            format!("{who} has no token that works. Copy gives it a new one.")
        }
        Standing::Ended => format!("{gives} again."),
    }
}

/// For the live region.
pub(super) fn status(agent: Agent, standing: Standing, next: Access) -> String {
    let status = format!(
        "{}: {}. {}",
        agent_name(agent),
        standing_words(standing),
        detail(agent, standing, next)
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

/// What is under way, for the live region. The page shows a spinner.
pub(super) fn started(press: Press) -> &'static str {
    match press {
        // The title of the page is read out.
        Press::Read { again: false } => "",
        Press::Read { again: true } => "Reading the access.",
        Press::Copy => "Checking the access.",
        Press::Change(_) | Press::Repeat(_) => CHANGING,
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
