//! Finds the coding agents that the app knows among the processes of a reading.
//!
//! The rules are decision 2 of `add-macus-instance-agents`. They read command
//! lines, which can hold the owner's prompt, so a result says which agent it is
//! and never what matched.

use crate::reading::{Process, ProcessRow};
use crate::redaction::Masked;

/// A coding agent the app looks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Agent {
    ClaudeCode,
    Codex,
    Pi,
    GeminiCli,
    OpenCode,
    Aider,
    Amp,
    Goose,
}

impl Agent {
    /// Every agent, in the order in which to name them.
    pub const ALL: [Self; 8] = [
        Self::ClaudeCode,
        Self::Codex,
        Self::Pi,
        Self::GeminiCli,
        Self::OpenCode,
        Self::Aider,
        Self::Amp,
        Self::Goose,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
            Self::Pi => "pi",
            Self::GeminiCli => "Gemini CLI",
            Self::OpenCode => "OpenCode",
            Self::Aider => "Aider",
            Self::Amp => "Amp",
            Self::Goose => "Goose",
        }
    }

    fn rule(self) -> Rule {
        match self {
            Self::ClaudeCode => Rule {
                programs: &["claude", "claude.exe"],
                interpreters: &[Interpreter::Node],
                scripts: &["claude"],
                files: &["@anthropic-ai/claude-code/cli.js"],
                excluded: &[
                    "daemon",
                    "remote-control",
                    "rc",
                    "agents",
                    "attach",
                    "logs",
                    "gateway",
                    "self-hosted-agent-proxy",
                    "self-hosted-runner",
                    "mcp",
                ],
            },
            Self::Codex => Rule {
                programs: &[
                    "codex",
                    "codex-x86_64-unknown-linux-musl",
                    "codex-aarch64-unknown-linux-musl",
                ],
                interpreters: &[Interpreter::Node, Interpreter::Bun],
                scripts: &["codex"],
                files: &["@openai/codex/bin/codex.js"],
                excluded: &[
                    "app-server",
                    "remote-control",
                    "exec-server",
                    "mcp-server",
                    "sandbox",
                    "agents",
                    "mcp",
                ],
            },
            Self::Pi => Rule {
                programs: &["pi", "pi-rpc"],
                interpreters: &[Interpreter::Node],
                scripts: &["pi"],
                files: &[
                    "@earendil-works/pi-coding-agent/dist/cli.js",
                    "@earendil-works/pi-coding-agent/dist/bundle/cli.js",
                    "@mariozechner/pi-coding-agent/dist/cli.js",
                    "@mariozechner/pi-coding-agent/dist/bundle/cli.js",
                ],
                excluded: &[],
            },
            Self::GeminiCli => Rule {
                programs: &[],
                interpreters: &[Interpreter::Node],
                scripts: &["gemini"],
                files: &[
                    "@google/gemini-cli/bundle/gemini.js",
                    "@google/gemini-cli/dist/index.js",
                ],
                excluded: &["mcp"],
            },
            Self::OpenCode => Rule {
                programs: &["opencode", "opencode2", "opencode.exe", ".opencode"],
                interpreters: &[Interpreter::Node],
                scripts: &["opencode"],
                files: &["opencode-ai/bin/opencode"],
                excluded: &["serve"],
            },
            Self::Aider => Rule {
                programs: &["aider"],
                interpreters: &[Interpreter::Python],
                scripts: &["aider"],
                files: &[],
                excluded: &[],
            },
            Self::Amp => Rule {
                programs: &["amp"],
                interpreters: &[Interpreter::Node],
                scripts: &["amp"],
                files: &[
                    "@sourcegraph/amp/dist/main.js",
                    "@sourcegraph/amp/dist/amp.js",
                ],
                excluded: &[],
            },
            Self::Goose => Rule {
                programs: &["goose"],
                interpreters: &[],
                scripts: &[],
                files: &[],
                excluded: &[],
            },
        }
    }

    /// Whether these arguments, after the program or script, are a session. A
    /// server or another program with the same name is not.
    fn is_session(self, arguments: &[String]) -> bool {
        let word = arguments.iter().find(|a| !a.starts_with('-'));
        let word = word.map(String::as_str);
        match self {
            // A database migration tool has the same name.
            Self::Goose => {
                arguments.is_empty()
                    || matches!(word, Some("session" | "s" | "run" | "acp" | "term"))
            }
            // Another `pi` computes digits.
            Self::Pi => {
                !word.is_some_and(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit()))
            }
            agent => !word.is_some_and(|w| agent.rule().excluded.contains(&w)),
        }
    }
}

struct Rule {
    /// File names of programs.
    programs: &'static [&'static str],
    /// What runs the scripts below.
    interpreters: &'static [Interpreter],
    /// File names of scripts, and names of Python modules.
    scripts: &'static [&'static str],
    /// Files below the last `node_modules/`.
    files: &'static [&'static str],
    /// First words that do not start a session.
    excluded: &'static [&'static str],
}

#[derive(Clone, Copy, PartialEq)]
enum Interpreter {
    Node,
    Bun,
    Python,
}

impl Interpreter {
    fn named(program: &str) -> Option<Self> {
        match program {
            "node" | "nodejs" => Some(Self::Node),
            "bun" => Some(Self::Bun),
            _ => program
                .strip_prefix("python")
                .is_some_and(|version| version.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
                .then_some(Self::Python),
        }
    }

    /// Whether the value of this option is the next argument.
    fn takes_value(self, option: &str) -> bool {
        match self {
            Self::Node | Self::Bun => matches!(
                option,
                "-r" | "--require"
                    | "--import"
                    | "--loader"
                    | "--experimental-loader"
                    | "-C"
                    | "--conditions"
            ),
            Self::Python => matches!(option, "-W" | "-X"),
        }
    }

    /// Where the script or module is in a command line.
    fn runs(self, arguments: &[String]) -> Option<Script> {
        let mut index = 1;
        let mut run = self == Self::Bun;
        loop {
            let argument = arguments.get(index)?.as_str();
            // An option can carry its value, as in `--eval=code`.
            let option = argument.split_once('=').map_or(argument, |(name, _)| name);
            match option {
                "-e" | "--eval" | "-p" | "--print" | "-c" | "-" => return None,
                "-m" if self == Self::Python => return Some(Script::Module(index + 1)),
                _ if self.takes_value(argument) => index += 2,
                _ if argument.starts_with('-') => index += 1,
                "run" if run && argument == "run" => {
                    run = false;
                    index += 1;
                }
                _ => return Some(Script::File(index)),
            }
        }
    }
}

/// The index of the argument that names what an interpreter runs.
enum Script {
    File(usize),
    Module(usize),
}

/// What a command line proves.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Match {
    agent: Agent,
    /// An interpreter runs it, so it can be a script that only starts the agent.
    script: bool,
}

/// The agent that a process is, by its command line alone. The short name of a
/// process proves nothing, because every program can choose it.
fn recognize(process: &Process) -> Option<Match> {
    if matches!(process.state.as_str(), "Z" | "X") {
        return None;
    }
    let arguments = process.details.arguments();
    // The server can cut the last argument, which could then end like an agent.
    let whole = arguments.len() - usize::from(process.details.may_be_cut());
    let first = arguments[..whole].first()?;
    let program = program(first)?;
    let found = |agent: Agent, last: usize, script| {
        agent
            .is_session(&arguments[last + 1..])
            .then_some(Match { agent, script })
    };
    let named = |agent: &Agent| agent.rule().programs.contains(&program);
    if let Some(agent) = Agent::ALL.into_iter().find(named) {
        return found(agent, 0, false);
    }
    if is_claude_version(first) {
        return found(Agent::ClaudeCode, 0, false);
    }
    let interpreter = Interpreter::named(program)?;
    let script = interpreter.runs(arguments)?;
    let (Script::File(index) | Script::Module(index)) = script;
    let text = arguments[..whole].get(index)?;
    let agent = Agent::ALL.into_iter().find(|agent| {
        let rule = agent.rule();
        rule.interpreters.contains(&interpreter)
            && match script {
                Script::Module(_) => rule.scripts.contains(&text.as_str()),
                Script::File(_) => {
                    rule.scripts.contains(&file_name(text))
                        || packaged(text).is_some_and(|file| rule.files.contains(&file))
                }
            }
    })?;
    found(agent, index, true)
}

/// The program that the first argument names. A program can also put a title
/// there, such as `npm exec example`.
fn program(first: &str) -> Option<&str> {
    let title = first.contains(' ') && !first.starts_with('/');
    (!title).then(|| file_name(first))
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or_default()
}

/// Claude Code's installer names the program after its version.
fn is_claude_version(path: &str) -> bool {
    let mut parts = path.rsplit('/');
    parts.next().is_some_and(|name| !name.is_empty())
        && parts.next() == Some("versions")
        && parts.next() == Some("claude")
}

/// The file inside its Node package, with the package's name.
fn packaged(path: &str) -> Option<&str> {
    match path.rsplit_once("/node_modules/") {
        Some((_, file)) => Some(file),
        None => path.strip_prefix("node_modules/"),
    }
}

/// An agent in a reading.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentRow {
    pub agent: Agent,
    /// Its row among the processes.
    pub row: usize,
    /// How many listed processes are below it.
    pub below: usize,
    /// Its working directory, always with recognized secrets hidden.
    pub folder: Option<Masked>,
}

/// The agents among rows in tree order, in the same order.
pub(crate) fn find(rows: &[ProcessRow]) -> Vec<AgentRow> {
    let matches: Vec<_> = rows.iter().map(|row| recognize(&row.process)).collect();
    // A parent is always earlier, so from the end every count is complete.
    let mut below = vec![0; rows.len()];
    let mut same = vec![0; rows.len()];
    for (index, row) in rows.iter().enumerate().rev() {
        if let Some(parent) = row.parent {
            below[parent] += below[index] + 1;
            let agent = matches[index].map(|m| m.agent);
            if agent.is_some() && agent == matches[parent].map(|m| m.agent) {
                same[parent] += 1;
            }
        }
    }
    // Some agents start themselves again. The child does the work.
    let mut launches = vec![None; rows.len()];
    let mut agents = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let Some(Match { agent, script }) = matches[index] else {
            continue;
        };
        let launched = row
            .parent
            .is_some_and(|parent| launches[parent] == Some(agent));
        if script && same[index] == 1 && !launched {
            launches[index] = Some(agent);
            continue;
        }
        agents.push(AgentRow {
            agent,
            row: index,
            below: below[index],
            folder: row.process.details.directory(),
        });
    }
    agents
}

#[cfg(test)]
#[path = "agents_tests.rs"]
mod tests;
