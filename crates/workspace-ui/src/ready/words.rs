//! The texts of Ready. `access.rs` has those that other pages show too. Those
//! about access follow the plan of Macus.
use super::{News, Press, Projects};
use crate::access::{Words, agent_name, day, trouble};
use jiff::tz::TimeZone;
use observation::pairing::{Access, Agent, Standing};

pub(super) const SWITCH: &str = "Allow changes";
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
pub(super) fn detail(agent: Agent, standing: Standing, next: Access, words: Words) -> String {
    let who = subject(agent);
    let gives = match next {
        Access::LookOnly => "Copy gives access",
        Access::Changes if words.projects.is_some() => {
            "Copy lets the agent ask for projects and containers"
        }
        Access::Changes => "Copy gives access to make changes",
    };
    match standing {
        Standing::NoAccess
            if matches!(
                words.projects,
                Some(Projects::Withdrawing | Projects::Unavailable)
            ) =>
        {
            "Copy issues a token and copies the command.".into()
        }
        Standing::NoAccess => format!("{gives} and copies the command."),
        Standing::HasAccess { expires, .. } => match day(expires, TimeZone::system()) {
            Some(day) if words.projects.is_some() => {
                format!("{} {day}. Copy does not change this.", words.expiry())
            }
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
pub(super) fn status(agent: Agent, standing: Standing, next: Access, words: Words) -> String {
    let status = format!(
        "{}: {}. {}",
        agent_name(agent),
        words.standing(standing),
        detail(agent, standing, next, words)
    );
    match warning(standing, words) {
        Some(warning) => format!("{status} {warning}"),
        None => status,
    }
}

/// A token that should not work any more, and how to end it.
pub(super) fn warning(standing: Standing, words: Words) -> Option<String> {
    let end = match standing {
        Standing::HasAccess { .. } => "Try Again ends it.",
        _ => "Copy and Remove Access both end it.",
    };
    words
        .earlier(standing)
        .map(|works| format!("{works} {end}"))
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

pub(super) fn news(agent: Agent, news: News, words: Words) -> String {
    let who = subject(agent);
    match news {
        News::Copied { .. } if words.projects.is_some() => "Command copied.".into(),
        News::Changed(_) if words.projects.is_some() => {
            format!("The access setting for {who} was updated.")
        }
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
        News::Removed if words.projects.is_some() => {
            format!("No token remains for {}.", agent_name(agent))
        }
        News::Removed => format!("{who} has no access any more."),
        News::Failed(why) => format!(
            "Macus did not confirm the change. {} The access shown is what Macus reports now.",
            trouble(why)
        ),
    }
}

/// A request to try, and (when the app cannot answer) what to do in Terminal.
pub(super) fn first_request(
    agent: Agent,
    standing: Standing,
    access: Access,
    words: Words,
    in_app: bool,
) -> (String, Option<String>) {
    let Some(projects) = words.projects else {
        return (ask(agent).into(), None);
    };
    let who = match agent {
        Agent::Other => "your MCP client",
        _ => agent_name(agent),
    };
    if matches!(projects, Projects::AgreementNeeded)
        && !matches!(standing, Standing::HasAccess { .. })
    {
        return (
            "This agent needs a token and your agreement to ask for projects.".into(),
            None,
        );
    }
    if !matches!(projects, Projects::Known(_)) {
        return (projects.message(access), None);
    }
    if access == Access::Changes {
        let terminal = (!in_app).then(|| "In Terminal, review with macus mcp project requests and answer with macus mcp project approve ID or macus mcp project deny ID.".into());
        return (
            format!(
                "Then start {who} in your repository and ask:\n“Ask Macus for a project for this repository”"
            ),
            terminal,
        );
    }
    if let Some(name) = projects.confirmed().next() {
        return (
            format!("Then start {who} and ask: “List my Macus instances in {name}”"),
            None,
        );
    }
    if matches!(projects, Projects::Known(rows) if !rows.is_empty()) {
        return (projects.message(access), None);
    }
    let terminal = (!in_app).then(|| {
        let name = match agent {
            Agent::ClaudeCode => "claude",
            Agent::Codex => "codex",
            Agent::Other => "other",
        };
        format!("In Terminal, run macus mcp project open ADDRESS --agent {name}.")
    });
    (
        "It can only look, so it sees nothing until you give it a project.".into(),
        terminal,
    )
}
