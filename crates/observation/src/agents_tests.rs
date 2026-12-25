//! All folders, names and command lines are invented. None was read from a
//! process.

use super::Agent::{Aider, Amp, ClaudeCode, Codex, GeminiCli, Goose, OpenCode, Pi};
use super::*;
use crate::reading::{Details, PROCESS_LIMIT, Reading, Resources};
use std::time::{Duration, Instant};

/// Split a command line as in a shell, with double quotes only.
fn split(line: &str) -> Vec<String> {
    let mut arguments = vec![];
    let mut open: Option<String> = None;
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                open.get_or_insert_default();
            }
            ' ' if !quoted => arguments.extend(open.take()),
            c => open.get_or_insert_default().push(c),
        }
    }
    arguments.extend(open);
    arguments
}

fn process(pid: u64, parent: u64, arguments: Vec<String>) -> Process {
    Process {
        pid,
        parent,
        name: "sample".into(),
        state: "S".into(),
        started_at: Some(1_700_000_000 + pid as i64),
        cpu_seconds: pid as f64,
        memory: pid * 1024,
        details: Details::new(arguments, Some(format!("/srv/{pid}"))),
    }
}

fn recognized(arguments: &[&str]) -> Option<Agent> {
    let arguments = arguments.iter().map(|a| a.to_string()).collect();
    recognize(&process(1, 0, arguments)).map(|m| m.agent)
}

fn line(line: &str) -> Option<Agent> {
    recognize(&process(1, 0, split(line))).map(|m| m.agent)
}

#[test]
fn known_agents_are_recognized() {
    for (given, agent) in [
        ("claude", ClaudeCode),
        ("claude --continue", ClaudeCode),
        (
            "/root/.local/share/claude/versions/2.1.358 --resume example",
            ClaudeCode,
        ),
        ("node /srv/app/node_modules/.bin/claude", ClaudeCode),
        ("claude \"explain the daemon\"", ClaudeCode),
        ("/usr/local/bin/codex exec example", Codex),
        (
            "/opt/node_modules/@openai/codex-linux-x64/vendor/x86_64-unknown-linux-musl/bin/codex exec example",
            Codex,
        ),
        ("node /usr/local/bin/codex", Codex),
        ("node /opt/node_modules/@openai/codex/bin/codex.js", Codex),
        ("pi \"\" \"\" \"\"", Pi),
        (
            "node --max-old-space-size=4096 /usr/local/bin/gemini",
            GeminiCli,
        ),
        (
            "node --require /srv/hook.js /usr/local/bin/gemini",
            GeminiCli,
        ),
        (
            "/usr/local/lib/node_modules/opencode-ai/bin/.opencode",
            OpenCode,
        ),
        (
            "/root/.local/share/uv/tools/aider/bin/python3.12 /root/.local/bin/aider",
            Aider,
        ),
        ("python3 -m aider --model example", Aider),
        ("amp", Amp),
        ("goose session", Goose),
        ("goose", Goose),
        // Wrong or unsure, and accepted in the plan.
        ("codex -c key=value app-server", Codex),
        ("amp notes.txt", Amp),
    ] {
        assert_eq!(line(given), Some(agent), "{given}");
    }
}

#[test]
fn other_programs_are_not_agents() {
    for given in [
        "",
        "\"\"",
        "vim claude",
        "grep codex notes.txt",
        "man pi",
        "sudo claude",
        "node server.js claude",
        "node -e \"require('codex')\"",
        "python3 -c \"import aider\"",
        "python3 /usr/local/bin/gemini load",
        "node /opt/node_modules/@openai/codex/node_modules/example/server.js",
        "node /srv/claude/server.js",
        "/srv/claude/server",
        "Claude",
        "claude-example",
        "codexample",
        "\"npm exec @openai/codex\"",
        "\"example title/claude\"",
        "claude daemon run",
        "codex app-server --listen example",
        "opencode serve",
        "goose postgres example up",
        "goose -dir migrations status",
        "goose --version",
        "pi 1000",
        // A path that only looks like a version of Claude Code.
        "/root/.local/share/claude/versions/",
        "/root/.local/share/claude/versions/2.1.358/example",
        "/root/.local/share/example/versions/2.1.358",
        // Wrong, and accepted in the plan.
        "claude \"daemon\"",
        "node --title example /usr/local/bin/gemini",
    ] {
        assert_eq!(line(given), None, "{given}");
    }
}

#[test]
fn a_short_name_is_no_evidence() {
    let mut nameless = process(1, 0, vec![]);
    nameless.name = "claude".into();
    assert_eq!(recognize(&nameless), None);
    // Nor is the folder.
    let folder = Some("/srv/claude".into());
    nameless.details = Details::new(vec!["bash".into()], folder);
    assert_eq!(recognize(&nameless), None);
}

#[test]
fn a_process_that_has_ended_is_no_agent() {
    for (state, agent) in [
        ("R", Some(ClaudeCode)),
        ("S", Some(ClaudeCode)),
        ("D", Some(ClaudeCode)),
        ("T", Some(ClaudeCode)),
        ("", Some(ClaudeCode)),
        ("Z", None),
        ("X", None),
    ] {
        let mut ended = process(1, 0, vec!["claude".into()]);
        ended.state = state.into();
        assert_eq!(recognize(&ended).map(|m| m.agent), agent, "{state}");
    }
}

/// Every program of the plan with a word that starts a session.
const PROGRAMS: [(&str, Agent); 14] = [
    ("claude", ClaudeCode),
    ("claude.exe", ClaudeCode),
    ("codex", Codex),
    ("codex-x86_64-unknown-linux-musl", Codex),
    ("codex-aarch64-unknown-linux-musl", Codex),
    ("pi", Pi),
    ("pi-rpc", Pi),
    ("opencode", OpenCode),
    ("opencode2", OpenCode),
    ("opencode.exe", OpenCode),
    (".opencode", OpenCode),
    ("aider", Aider),
    ("amp", Amp),
    ("goose", Goose),
];

/// Every script of the plan, by its command and by its package.
const SCRIPTS: [(&str, Agent); 17] = [
    ("claude", ClaudeCode),
    ("node_modules/@anthropic-ai/claude-code/cli.js", ClaudeCode),
    ("codex", Codex),
    ("node_modules/@openai/codex/bin/codex.js", Codex),
    ("pi", Pi),
    (
        "node_modules/@earendil-works/pi-coding-agent/dist/cli.js",
        Pi,
    ),
    (
        "node_modules/@earendil-works/pi-coding-agent/dist/bundle/cli.js",
        Pi,
    ),
    ("node_modules/@mariozechner/pi-coding-agent/dist/cli.js", Pi),
    (
        "node_modules/@mariozechner/pi-coding-agent/dist/bundle/cli.js",
        Pi,
    ),
    ("gemini", GeminiCli),
    (
        "node_modules/@google/gemini-cli/bundle/gemini.js",
        GeminiCli,
    ),
    ("node_modules/@google/gemini-cli/dist/index.js", GeminiCli),
    ("opencode", OpenCode),
    ("node_modules/opencode-ai/bin/opencode", OpenCode),
    ("amp", Amp),
    ("node_modules/@sourcegraph/amp/dist/main.js", Amp),
    ("node_modules/@sourcegraph/amp/dist/amp.js", Amp),
];

const EXCLUDED: [(Agent, &[&str]); 5] = [
    (
        ClaudeCode,
        &[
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
    ),
    (
        Codex,
        &[
            "app-server",
            "remote-control",
            "exec-server",
            "mcp-server",
            "sandbox",
            "agents",
            "mcp",
        ],
    ),
    (Pi, &["0", "1000"]),
    (GeminiCli, &["mcp"]),
    (OpenCode, &["serve"]),
];

#[test]
fn every_listed_program_counts_with_and_without_a_path() {
    for (name, agent) in PROGRAMS {
        for path in [
            "",
            "/usr/local/bin/",
            "./",
            "/srv/with space/",
            "/srv/node/",
        ] {
            let program = format!("{path}{name}");
            assert_eq!(recognized(&[&program]), Some(agent), "{program}");
        }
        for other in [
            name.to_uppercase(),
            format!("{name}-example"),
            format!("example-{name}"),
            format!("{name} "),
            format!("{name}/"),
            format!("{name}/example"),
        ] {
            assert_eq!(recognized(&[&other]), None, "{other}");
        }
        assert_eq!(recognized(&["example", name]), None, "{name}");
        // Not by an interpreter, unless it is also a script below.
        if !SCRIPTS.iter().any(|(script, _)| *script == name) {
            assert_eq!(recognized(&["node", name]), None, "{name}");
        }
    }
    assert_eq!(recognized(&["gemini"]), None, "Gemini CLI has no program");
}

#[test]
fn every_listed_script_counts_for_its_interpreter_only() {
    for (script, agent) in SCRIPTS {
        for path in ["", "/usr/local/lib/", "/srv/node_modules/example/"] {
            let script = format!("{path}{script}");
            for node in ["node", "nodejs", "/usr/bin/node"] {
                assert_eq!(recognized(&[node, &script]), Some(agent), "{script}");
            }
            let bun = (agent == Codex).then_some(Codex);
            assert_eq!(recognized(&["bun", &script]), bun, "{script}");
            assert_eq!(recognized(&["bun", "run", &script]), bun, "{script}");
            for other in ["python3", "node22", "deno", "bash"] {
                assert_eq!(recognized(&[other, &script]), None, "{other} {script}");
            }
            assert_eq!(recognized(&["node", "server.js", &script]), None);
            assert_eq!(recognized(&["node", "run", &script]), None);
            assert_eq!(recognized(&["node", &format!("{script}.map")]), None);
        }
        if let Some(file) = script.strip_prefix("node_modules/") {
            // Only the package's own files, directly below `node_modules`.
            for other in [
                file.to_owned(),
                format!("example_node_modules/{file}"),
                format!("node_modules/example/{file}"),
                format!("{script}/example.js"),
            ] {
                // `opencode` is also a command, wherever it is.
                if !other.ends_with("/opencode") {
                    assert_eq!(recognized(&["node", &other]), None, "{other}");
                }
            }
        }
    }
    for python in [
        "python",
        "python2",
        "python3",
        "python3.12",
        "/opt/bin/python3",
    ] {
        assert_eq!(recognized(&[python, "/opt/bin/aider"]), Some(Aider));
        assert_eq!(recognized(&[python, "-m", "aider"]), Some(Aider));
        assert_eq!(recognized(&[python, "-m", "/opt/bin/aider"]), None);
        assert_eq!(recognized(&[python, "-m", "example", "aider"]), None);
        assert_eq!(recognized(&[python, "-m"]), None);
    }
    assert_eq!(recognized(&["pythonic", "aider"]), None);
    assert_eq!(recognized(&["node", "aider"]), None);
    assert_eq!(recognized(&["node", "-m", "aider"]), None);
    assert_eq!(recognized(&["bun", "run", "run", "codex"]), None);
    assert_eq!(recognized(&["node", "goose"]), None);
}

#[test]
fn every_excluded_word_counts_as_the_first_word_only() {
    let commands = PROGRAMS
        .iter()
        .map(|(program, agent)| (vec![*program], *agent))
        .chain(
            SCRIPTS
                .iter()
                .map(|(script, agent)| (vec!["node", *script], *agent)),
        )
        .chain([(vec!["/srv/claude/versions/1.0.0"], ClaudeCode)]);
    for (command, agent) in commands {
        let with = |words: &[&str]| recognized(&[&command, words].concat());
        for (excluded, words) in EXCLUDED {
            for word in words {
                let expected = (excluded != agent
                    && agent != Goose
                    && !EXCLUDED
                        .iter()
                        .any(|(a, w)| *a == agent && w.contains(word)))
                .then_some(agent);
                assert_eq!(with(&[word]), expected, "{command:?} {word}");
                assert_eq!(with(&["--verbose", word]), expected, "{command:?} {word}");
                if agent != Goose {
                    assert_eq!(with(&["example", word]), Some(agent));
                    assert_eq!(with(&[&format!("{word} example")]), Some(agent));
                    assert_eq!(with(&[&format!("--{word}")]), Some(agent));
                }
            }
        }
    }
    for word in ["session", "s", "run", "acp", "term"] {
        assert_eq!(recognized(&["goose", word]), Some(Goose), "{word}");
        assert_eq!(recognized(&["goose", "--debug", word]), Some(Goose));
        assert_eq!(recognized(&["goose", "example", word]), None);
    }
    for word in ["up", "status", "serve", "", "Session"] {
        assert_eq!(recognized(&["goose", word]), None, "{word}");
    }
    for word in ["", "10 digits", "example-10", "1.5"] {
        assert_eq!(recognized(&["pi", word]), Some(Pi), "{word}");
    }
}

#[test]
fn options_of_an_interpreter_are_not_its_script() {
    let node = [
        "-r",
        "--require",
        "--import",
        "--loader",
        "--experimental-loader",
        "-C",
        "--conditions",
    ];
    let none = ["-e", "--eval", "-p", "--print", "-c", "-"];
    for (interpreter, script, valued) in [
        ("node", "/opt/bin/codex", &node[..]),
        ("bun", "/opt/bin/codex", &node[..]),
        ("python3", "/opt/bin/aider", &["-W", "-X"][..]),
    ] {
        let agent = recognized(&[interpreter, script]);
        assert!(agent.is_some());
        for option in valued {
            let option = *option;
            assert_eq!(recognized(&[interpreter, option, "x", script]), agent);
            let twice = [interpreter, option, "x", option, "y", script];
            assert_eq!(recognized(&twice), agent, "{option}");
            // The value is no script, and may be missing.
            assert_eq!(recognized(&[interpreter, option, script]), None);
            assert_eq!(recognized(&[interpreter, option]), None, "{option}");
            let joined = format!("{option}=x");
            assert_eq!(recognized(&[interpreter, &joined, script]), agent);
        }
        for option in ["--example", "--example=x", "-u", "--"] {
            assert_eq!(recognized(&[interpreter, option, script]), agent);
            assert_eq!(recognized(&[interpreter, option]), None, "{option}");
        }
        for option in none {
            assert_eq!(recognized(&[interpreter, option, script]), None);
            assert_eq!(recognized(&[interpreter, option, "x", script]), None);
            assert_eq!(recognized(&[interpreter, "-u", option, script]), None);
        }
        for option in ["--eval=x", "--print=x"] {
            assert_eq!(recognized(&[interpreter, option, script]), None);
        }
        assert_eq!(recognized(&[interpreter]), None);
        assert_eq!(recognized(&[interpreter, "", script]), None);
    }
    // Each interpreter has its own.
    assert_eq!(recognized(&["node", "-W", "x", "codex"]), None);
    assert_eq!(recognized(&["python3", "-r", "x", "aider"]), None);
    assert_eq!(recognized(&["node", "-m", "/opt/bin/codex"]), Some(Codex));
}

#[test]
fn a_command_line_cut_by_the_server_is_not_guessed() {
    // Fills the line to the 4,096 bytes that the server reads.
    let filled = |before: &[&str], after: &[&str]| {
        let used: usize = [before, after].concat().iter().map(|a| a.len() + 1).sum();
        let filler = format!("--{}", "x".repeat(4_096 - used - 3));
        recognized(&[before, &[&filler], after].concat())
    };
    // The rest of the last argument is unknown.
    assert_eq!(filled(&["node"], &["/usr/local/bin/pi"]), None);
    assert_eq!(filled(&["python3"], &["-m", "aider"]), None);
    let path = format!("/{}/claude", "x".repeat(4_087));
    assert_eq!(path.len() + 1, 4_096);
    assert_eq!(recognized(&[&path]), None);
    assert_eq!(recognized(&[&path[1..]]), Some(ClaudeCode));
    // What comes before it is whole, and a cut prompt changes nothing.
    assert_eq!(filled(&["node", "/usr/local/bin/pi"], &[]), Some(Pi));
    assert_eq!(filled(&["node"], &["/usr/local/bin/pi", "exam"]), Some(Pi));
    let prompt = "x".repeat(4_096);
    assert_eq!(recognized(&["claude", &prompt]), Some(ClaudeCode));
    // A title fills the rest with empty arguments.
    let title = [vec!["pi"], vec![""; 4_093]].concat();
    assert_eq!(recognized(&title), Some(Pi));
}

const PIECES: [&str; 32] = [
    "claude",
    "codex",
    "pi",
    "gemini",
    "opencode",
    "aider",
    "amp",
    "goose",
    "node",
    "bun",
    "python3",
    "run",
    "session",
    "daemon",
    "versions",
    "node_modules",
    "@openai",
    "bin",
    "/",
    "/",
    "-",
    "-",
    "=",
    ".",
    " ",
    "-r",
    "-m",
    "-e",
    "é",
    "\u{202E}",
    "\n",
    "7",
];

#[test]
fn random_input_never_panics() {
    let mut seed = 11u64;
    let mut pick = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let mut found = [0; 2];
    for _ in 0..100_000 {
        let arguments: Vec<String> = (0..pick(6))
            .map(|_| (0..pick(5)).map(|_| PIECES[pick(PIECES.len())]).collect())
            .collect();
        let random = process(1, 0, arguments);
        found[usize::from(recognize(&random).is_some())] += 1;
    }
    assert!(found[0] > 1_000 && found[1] > 1_000, "{found:?}");
}

#[test]
fn work_grows_with_the_length_only() {
    // With quadratic work, a single one of these takes minutes.
    let started = Instant::now();
    for piece in PIECES
        .iter()
        .chain(&["/node_modules/", "--x ", "claude/versions/"])
    {
        for program in ["", "claude", "node", "bun", "python3", "goose"] {
            let long = piece.repeat(1 << 20);
            let many = vec![piece.to_string(); 1 << 18];
            for rest in [vec![long], many] {
                let arguments = [vec![program.to_owned()], rest].concat();
                recognize(&process(1, 0, arguments.clone()));
                recognize(&process(1, 0, arguments[1..].to_vec()));
            }
        }
    }
    let took = started.elapsed();
    assert!(took < Duration::from_secs(60), "{took:?}");
}

// Agents of a reading.

fn reading(processes: &[(u64, u64, &str)]) -> Reading {
    let processes: Vec<_> = processes
        .iter()
        .map(|(pid, parent, line)| process(*pid, *parent, split(line)))
        .collect();
    let total = processes.len() as u64;
    Reading::new(processes, total, vec![], Resources::default())
}

/// The agent, PID and number of processes below of each agent.
fn found(reading: &Reading) -> Vec<(Agent, u64, usize)> {
    let rows = reading.rows();
    let agents = reading.agents().iter();
    agents
        .map(|a| (a.agent, rows[a.row].process.pid, a.below))
        .collect()
}

#[test]
fn an_agent_has_its_folder_figures_and_processes() {
    let reading = reading(&[
        (1, 0, "/sbin/init"),
        (10, 1, "bash"),
        (11, 10, "claude"),
        (12, 11, "bash"),
        (13, 12, "sleep 5"),
        (14, 11, "git status"),
        (20, 1, "codex exec example"),
    ]);
    assert_eq!(found(&reading), [(ClaudeCode, 11, 3), (Codex, 20, 0)]);
    let agent = &reading.agents()[0];
    assert_eq!(agent.folder.as_ref().unwrap().text(), "/srv/11");
    let process = &reading.rows()[agent.row].process;
    assert_eq!(process.started_at, Some(1_700_000_011));
    assert_eq!((process.cpu_seconds, process.memory), (11., 11 * 1024));
}

#[test]
fn a_folder_hides_secrets_and_can_be_missing() {
    let folder = |folder: Option<&str>| {
        let mut agent = process(1, 0, vec!["claude".into()]);
        agent.details = Details::new(vec!["claude".into()], folder.map(str::to_owned));
        let reading = Reading::new(vec![agent], 1, vec![], Resources::default());
        reading.agents()[0].folder.clone()
    };
    let hidden = folder(Some("/srv/token=example-one")).unwrap();
    assert_eq!(hidden.text(), "/srv/token=••••••");
    assert_eq!(hidden.spoken(), "/srv/token=hidden value");
    assert_eq!(folder(None), None);
}

#[test]
fn a_launcher_and_its_agent_count_once() {
    const LAUNCHER: &str = "node /usr/local/bin/gemini";
    const AGAIN: &str = "node --max-old-space-size=4096 /usr/local/bin/gemini";
    for (processes, expected) in [
        (
            vec![(5, 1, "node /usr/local/bin/codex"), (6, 5, "codex")],
            vec![(Codex, 6, 0)],
        ),
        // It has not started the agent yet.
        (
            vec![(5, 1, "node /usr/local/bin/codex")],
            vec![(Codex, 5, 0)],
        ),
        (
            vec![(5, 1, LAUNCHER), (6, 5, AGAIN), (7, 6, "bash")],
            vec![(GeminiCli, 6, 1)],
        ),
        // The agent has started another one.
        (
            vec![(5, 1, LAUNCHER), (6, 5, AGAIN), (7, 6, LAUNCHER)],
            vec![(GeminiCli, 6, 1), (GeminiCli, 7, 0)],
        ),
        // That one starts itself again too.
        (
            vec![
                (5, 1, LAUNCHER),
                (6, 5, AGAIN),
                (7, 6, LAUNCHER),
                (8, 7, AGAIN),
            ],
            vec![(GeminiCli, 6, 2), (GeminiCli, 8, 0)],
        ),
        // Two children, so it does more than start one.
        (
            vec![(5, 1, LAUNCHER), (6, 5, AGAIN), (7, 5, AGAIN)],
            vec![(GeminiCli, 5, 2), (GeminiCli, 6, 0), (GeminiCli, 7, 0)],
        ),
        // Other children do not matter.
        (
            vec![(5, 1, LAUNCHER), (6, 5, AGAIN), (7, 5, "bash")],
            vec![(GeminiCli, 6, 0)],
        ),
        // Nor do they keep another agent from starting itself again.
        (
            vec![
                (5, 1, LAUNCHER),
                (6, 5, AGAIN),
                (7, 5, "node /usr/local/bin/codex"),
                (8, 7, "codex"),
            ],
            vec![(GeminiCli, 6, 0), (Codex, 8, 0)],
        ),
        // The child is another agent, or a grandchild.
        (
            vec![(5, 1, LAUNCHER), (6, 5, "codex")],
            vec![(GeminiCli, 5, 1), (Codex, 6, 0)],
        ),
        (
            vec![(5, 1, LAUNCHER), (6, 5, "bash"), (7, 6, AGAIN)],
            vec![(GeminiCli, 5, 2), (GeminiCli, 7, 0)],
        ),
        // No interpreter runs the first one.
        (
            vec![(5, 1, "claude"), (6, 5, "claude -p example")],
            vec![(ClaudeCode, 5, 1), (ClaudeCode, 6, 0)],
        ),
        (
            vec![(5, 1, "claude"), (6, 5, "bash"), (7, 6, "codex")],
            vec![(ClaudeCode, 5, 2), (Codex, 7, 0)],
        ),
    ] {
        let reading = reading(&processes);
        assert_eq!(found(&reading), expected, "{processes:?}");
        // The launcher stays in the tree.
        assert_eq!(reading.rows().len(), processes.len());
    }
}

#[test]
fn an_agent_that_has_ended_does_not_count() {
    let mut child = process(6, 5, vec!["codex".into()]);
    child.state = "Z".into();
    let launcher = process(5, 1, split("node /usr/local/bin/codex"));
    let reading = Reading::new(vec![launcher, child], 2, vec![], Resources::default());
    // It is still a process below the launcher.
    assert_eq!(found(&reading), [(Codex, 5, 1)]);
}

#[test]
fn agents_are_found_whatever_their_parents() {
    // A parent that is not listed, itself, or part of a loop.
    let given = [
        (3, 99, "claude"),
        (4, 4, "codex"),
        (10, 12, "claude"),
        (11, 10, "codex"),
        (12, 11, "amp"),
    ];
    assert_eq!(
        found(&reading(&given)),
        [
            (ClaudeCode, 3, 0),
            (Codex, 4, 0),
            (ClaudeCode, 10, 2),
            (Codex, 11, 1),
            (Amp, 12, 0),
        ]
    );
    // A launcher and its child that form a loop.
    let given = [(5, 6, "node /usr/local/bin/codex"), (6, 5, "codex")];
    assert_eq!(found(&reading(&given)), [(Codex, 6, 0)]);
}

#[test]
fn every_process_can_be_an_agent() {
    let count = PROCESS_LIMIT as u64;
    for parent in [|pid: u64| pid - 1, |_| 1, |pid| pid / 2] {
        for given in ["claude", "node /usr/local/bin/gemini"] {
            let processes: Vec<_> = (1..=count).map(|pid| (pid, parent(pid), given)).collect();
            let reading = reading(&processes);
            assert_eq!(reading.rows().len(), PROCESS_LIMIT);
            for (index, row) in reading.rows().iter().enumerate() {
                assert!(row.parent.is_none_or(|parent| parent < index));
            }
            let agents = reading.agents();
            assert!(agents.is_sorted_by(|a, b| a.row < b.row));
            if given == "claude" {
                assert_eq!(agents.len(), PROCESS_LIMIT);
                assert_eq!(agents[0].below, PROCESS_LIMIT - 1);
            } else {
                // Two launchers never follow each other.
                assert!(agents.len() >= PROCESS_LIMIT / 2);
            }
        }
    }
}

#[test]
fn a_process_that_runs_another_program_is_no_longer_an_agent() {
    let before = reading(&[(1, 0, "claude")]);
    let after = reading(&[(1, 0, "bash")]);
    assert_eq!(found(&before), [(ClaudeCode, 1, 0)]);
    assert_eq!(found(&after), []);
    // The tree still has the same process.
    assert!(after.find(before.rows()[0].process.key()).is_some());
}

#[test]
fn an_agent_prints_nothing_of_its_process() {
    let mut agent = process(1, 0, split("claude MARKER"));
    agent.name = "MARKER".into();
    agent.details = Details::new(split("claude MARKER"), Some("/MARKER".into()));
    let printed = format!("{:?}", recognize(&agent));
    let reading = Reading::new(vec![agent], 1, vec![], Resources::default());
    let printed = format!("{printed} {:?} {reading:?}", reading.agents());
    assert!(printed.contains("ClaudeCode") && !printed.contains("MARKER"));
}

#[test]
fn every_agent_has_its_name() {
    assert_eq!(
        Agent::ALL.map(Agent::name),
        [
            "Claude Code",
            "Codex",
            "pi",
            "Gemini CLI",
            "OpenCode",
            "Aider",
            "Amp",
            "Goose"
        ]
    );
}
