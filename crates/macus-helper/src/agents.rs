//! Access for the owner's own agents, which Macus calls agent clients. The
//! agents, their names and both accesses are fixed. A token, its ID and the
//! texts of a reply never leave the decoder.
use crate::{
    Failure, Outcome,
    protocol::{hex, includes, invisible, plain, reply},
};
use observation::pairing::{Access, Agent, Grant, Grants};
use serde_json::Value;
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

/// Requests about the agents of the state that the app is observing, which
/// need not be the default. They change no service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentRequest {
    List,
    /// Issue a new token with exactly this access, whatever the agent had
    /// before. It replaces every earlier one.
    Add {
        agent: Agent,
        access: Access,
    },
    Remove {
        agent: Agent,
    },
}

impl AgentRequest {
    pub fn args(self, state: &Path) -> Vec<OsString> {
        let mut args = vec!["--state-dir".into(), state.into()];
        args.extend(["mcp", "client"].map(OsString::from));
        match self {
            Self::List => args.push("list".into()),
            Self::Add { agent, access } => {
                args.extend(["add", name(agent)].map(OsString::from));
                if access == Access::Changes {
                    args.push("--allow-changes".into());
                }
            }
            Self::Remove { agent } => args.extend(["remove", name(agent)].map(OsString::from)),
        }
        args.push("--json".into());
        args
    }

    /// Macus allows itself 30 seconds for each request to its server and 5
    /// for its lock. Wait for its own answer, because stopping it halfway can
    /// leave two tokens that work.
    pub fn timeout(self) -> Duration {
        Duration::from_secs(match self {
            Self::List => 40,
            Self::Add { .. } => 75,
            Self::Remove { .. } => 45,
        })
    }

    /// Whether the helper must reach its end once it was started.
    pub(crate) fn changes(self) -> bool {
        self != Self::List
    }

    /// Accept only a reply about exactly this request. `standard` is the
    /// default state, which the helper leaves out of the agent's command.
    pub fn decode(
        self,
        state: &Path,
        standard: &Path,
        exit: Option<i32>,
        stdout: &[u8],
        stderr: &[u8],
    ) -> Result<Outcome, Failure> {
        let body = reply(exit, stdout, stderr)?;
        // Each reply has one of these, and none of the others.
        let only = |key: &str| {
            let keys = ["client", "clients", "removed", "error"];
            keys.iter().all(|k| body.get(k).is_some() == (*k == key))
                && !includes(&body, &["trust_token", "state_directory"])
        };
        match self {
            Self::List if only("clients") => {
                let clients = body["clients"].as_array().ok_or(Failure::Protocol)?;
                let grants = clients
                    .iter()
                    .filter_map(|client| listed(client, state).transpose())
                    .collect::<Result<Grants, _>>()?;
                Ok(Outcome::Agents(grants))
            }
            Self::Add { agent, access } if only("client") && body["replaced"].is_boolean() => {
                let client = &body["client"];
                let words = bridge("macus", agent, state, standard).ok_or(Failure::Protocol)?;
                let bridge = client["bridge"].as_array().ok_or(Failure::Protocol)?;
                let same = bridge.len() == words.len()
                    && bridge.iter().zip(&words).all(|(word, expected)| {
                        word.as_str().is_some_and(|word| same(word, expected))
                    });
                // Macus has just put the new token in the file.
                let grant = grant(client, agent, state, true)?;
                if !same || client["name"] != name(agent) || grant.access != access || !grant.active
                {
                    return Err(Failure::Protocol);
                }
                Ok(Outcome::Added { agent, grant })
            }
            Self::Remove { agent } if only("removed") && body["removed"] == name(agent) => {
                Ok(Outcome::Withdrawn { agent })
            }
            _ => Err(Failure::Protocol),
        }
    }
}

fn name(agent: Agent) -> &'static str {
    match agent {
        Agent::ClaudeCode => "claude",
        Agent::Codex => "codex",
        Agent::Other => "other",
    }
}

fn file(agent: Agent, state: &Path) -> PathBuf {
    state.join("clients").join(format!("{}.token", name(agent)))
}

/// `None` for a client with another name, which the owner added in a terminal.
fn listed(client: &Value, state: &Path) -> Result<Option<(Agent, Grant)>, Failure> {
    let known = client["name"].as_str().ok_or(Failure::Protocol)?;
    let Some(agent) = Agent::ALL.into_iter().find(|agent| name(*agent) == known) else {
        return Ok(None);
    };
    let in_file = client["in_token_file"].as_bool().ok_or(Failure::Protocol)?;
    Ok(Some((agent, grant(client, agent, state, in_file)?)))
}

fn grant(client: &Value, agent: Agent, state: &Path, in_file: bool) -> Result<Grant, Failure> {
    let access = access(&client["scopes"]).ok_or(Failure::Protocol)?;
    let expected = file(agent, state);
    let consistent = client["allow_changes"].as_bool() == Some(access == Access::Changes)
        && client["token_id"].as_str().is_some_and(|id| hex(id, 16))
        && client["token_file"]
            .as_str()
            .zip(expected.to_str())
            .is_some_and(|(path, expected)| same(path, expected));
    let expires = client["expires_at"].as_str().ok_or(Failure::Protocol)?;
    let expires: jiff::Timestamp = expires.parse().map_err(|_| Failure::Protocol)?;
    let expires = expires
        .as_second()
        .try_into()
        .map_err(|_| Failure::Protocol)?;
    if !consistent {
        return Err(Failure::Protocol);
    }
    Ok(Grant {
        access,
        expires: SystemTime::UNIX_EPOCH + Duration::from_secs(expires),
        active: match client["token_state"].as_str() {
            Some("active") => true,
            Some("expired" | "revoked") => false,
            _ => return Err(Failure::Protocol),
        },
        in_file,
    })
}

/// The access with exactly these scopes, in any order.
fn access(scopes: &Value) -> Option<Access> {
    let scopes = scopes.as_array()?;
    let is = |expected: &[&str]| {
        scopes.len() == expected.len()
            && expected
                .iter()
                .all(|scope| scopes.iter().any(|s| s == scope))
    };
    if is(&["runtime.read", "incus.read"]) {
        Some(Access::LookOnly)
    } else if is(&["runtime.read", "incus.read", "incus.write", "incus.exec"]) {
        Some(Access::Changes)
    } else {
        None
    }
}

fn same(path: &str, expected: &str) -> bool {
    short(path) == short(expected)
}

/// Foundation, which the helper uses, writes `/private/tmp` as `/tmp`. macOS
/// has such a link for three folders. Any other path below `/private` is its
/// own.
fn short(path: &str) -> &str {
    match path.strip_prefix("/private") {
        Some(rest) if matches!(rest.split('/').nth(1), Some("tmp" | "var" | "etc")) => rest,
        _ => path,
    }
}

/// The words of the command that an agent runs to reach Macus.
fn bridge(program: &str, agent: Agent, state: &Path, standard: &Path) -> Option<Vec<String>> {
    let mut words = vec![program.to_owned(), "mcp".to_owned()];
    if state != standard {
        words.extend(["--state-dir".to_owned(), state.to_str()?.to_owned()]);
    }
    let file = file(agent, state).to_str()?.to_owned();
    words.extend(["--token-file".to_owned(), file]);
    Some(words)
}

/// What the owner pastes to connect an agent, with the full path of the
/// helper. It names the token's file and never holds the token. `None` if a
/// path cannot be shown as it is.
pub(crate) fn command(
    agent: Agent,
    helper: &Path,
    state: &Path,
    standard: &Path,
) -> Option<String> {
    let clear = |path: &Path| {
        plain(path)
            && path
                .to_str()
                .is_some_and(|text| !text.chars().any(invisible))
    };
    if !clear(helper) || !clear(state) {
        return None;
    }
    let start: &[&str] = match agent {
        // Otherwise Claude Code adds it for the current folder only.
        Agent::ClaudeCode => &["claude", "mcp", "add", "--scope", "user", "macus", "--"],
        Agent::Codex => &["codex", "mcp", "add", "macus", "--"],
        Agent::Other => &[],
    };
    let bridge = bridge(helper.to_str()?, agent, state, standard)?;
    let words = start.iter().map(|word| quote(word));
    let words = words.chain(bridge.iter().map(|word| quote(word)));
    Some(words.collect::<Vec<_>>().join(" "))
}

/// One word for a shell.
fn quote(word: &str) -> String {
    let safe = |b: u8| b.is_ascii_alphanumeric() || b"/._:-".contains(&b);
    if !word.is_empty() && word.bytes().all(safe) {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
#[path = "agents_tests.rs"]
mod tests;
