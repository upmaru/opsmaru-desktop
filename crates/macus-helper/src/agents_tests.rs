use super::*;
use observation::pairing::Standing;
use serde_json::json;

const STATE: &str = "/Users/example/.tama/incus-mac";
const HELPER: &str = "/Applications/Macus.app/Contents/Helpers/macus";
const CLAUDE: &str = include_str!("../tests/fixtures/agent-added-claude.json");
const CODEX: &str = include_str!("../tests/fixtures/agent-added-codex.json");
const OTHER: &str = include_str!("../tests/fixtures/agent-added-other.json");
const LISTED: &str = include_str!("../tests/fixtures/agents-listed.json");
const REMOVED: &str = include_str!("../tests/fixtures/agent-removed.json");
const LOOK: AgentRequest = AgentRequest::Add {
    agent: Agent::ClaudeCode,
    access: Access::LookOnly,
};
const CHANGES: AgentRequest = AgentRequest::Add {
    agent: Agent::Codex,
    access: Access::Changes,
};
const REMOVE: AgentRequest = AgentRequest::Remove {
    agent: Agent::Codex,
};

fn at(time: &str) -> SystemTime {
    let time: jiff::Timestamp = time.parse().unwrap();
    SystemTime::UNIX_EPOCH + Duration::from_secs(time.as_second() as u64)
}

fn answered(request: AgentRequest, body: &str) -> Result<Outcome, Failure> {
    let state = Path::new(STATE);
    request.decode(state, state, Some(0), body.as_bytes(), b"")
}

/// The reply with one value replaced, or removed if there is none.
fn edit(body: &str, at: &str, value: Option<Value>) -> String {
    let mut body: Value = serde_json::from_str(body).unwrap();
    let (parent, key) = at.rsplit_once('/').unwrap();
    let parent = body.pointer_mut(parent).unwrap();
    match (parent, value) {
        (Value::Array(items), Some(value)) => items[key.parse::<usize>().unwrap()] = value,
        (Value::Array(items), None) => _ = items.remove(key.parse().unwrap()),
        (parent, Some(value)) => parent[key] = value,
        (parent, None) => _ = parent.as_object_mut().unwrap().remove(key).unwrap(),
    }
    body.to_string()
}

#[test]
fn requests_name_the_state_one_of_three_agents_and_one_of_two_accesses() {
    let state = "/Users/example/other state";
    for (request, words, seconds) in [
        (AgentRequest::List, &["list"][..], 40),
        (LOOK, &["add", "claude"], 75),
        (CHANGES, &["add", "codex", "--allow-changes"], 75),
        (
            AgentRequest::Add {
                agent: Agent::Other,
                access: Access::LookOnly,
            },
            &["add", "other"],
            75,
        ),
        (REMOVE, &["remove", "codex"], 45),
    ] {
        let expected = [
            &["--state-dir", state, "mcp", "client"][..],
            words,
            &["--json"],
        ]
        .concat();
        assert_eq!(request.args(Path::new(state)), expected);
        assert_eq!(request.timeout(), Duration::from_secs(seconds));
        assert_eq!(request.changes(), request != AgentRequest::List);
    }
}

#[test]
fn a_new_token_has_exactly_the_access_asked_for() {
    let grant = |access| Grant {
        access,
        expires: at("2027-03-26T09:00:00Z"),
        active: true,
        in_file: true,
    };
    let added = |agent, access| {
        let grant = grant(access);
        Ok(Outcome::Added { agent, grant })
    };
    let claude = added(Agent::ClaudeCode, Access::LookOnly);
    assert_eq!(answered(LOOK, CLAUDE), claude);
    let codex = added(Agent::Codex, Access::Changes);
    assert_eq!(answered(CHANGES, CODEX), codex);

    // The order of the scopes says nothing, and a later Macus can add fields.
    let order = json!(["incus.read", "runtime.read"]);
    let same = edit(CLAUDE, "/client/scopes", Some(order));
    let same = edit(&same, "/client/later", Some(json!("field")));
    assert_eq!(answered(LOOK, &same), claude);

    for (at, value) in [
        ("/client/name", Some(json!("codex"))),
        ("/client/allow_changes", Some(json!(true))),
        ("/client/allow_changes", None),
        ("/client/scopes", None),
        ("/client/scopes", Some(json!([]))),
        ("/client/scopes", Some(json!(["incus.read"]))),
        ("/client/scopes", Some(json!(["incus.read", "incus.read"]))),
        (
            "/client/scopes",
            Some(json!(["runtime.read", "incus.read", "incus.write"])),
        ),
        (
            "/client/scopes",
            Some(json!(["runtime.read", "incus.read", "runtime.write"])),
        ),
        (
            "/client/scopes",
            Some(json!([
                "runtime.read",
                "incus.read",
                "incus.write",
                "incus.delete"
            ])),
        ),
        ("/client/token_id", Some(json!("0123456789ABCDEF"))),
        ("/client/token_id", None),
        ("/client/token_state", Some(json!("revoked"))),
        ("/client/token_state", Some(json!("later"))),
        ("/client/expires_at", Some(Value::Null)),
        ("/client/expires_at", Some(json!("tomorrow"))),
        ("/client/expires_at", Some(json!("1960-01-01T00:00:00Z"))),
        ("/client/token_file", Some(json!("/tmp/claude.token"))),
        ("/client/token_file", None),
        ("/client/bridge", None),
        ("/client/bridge", Some(json!(["macus", "mcp"]))),
        (
            "/client/bridge",
            Some(json!([
                "macus",
                "mcp",
                "--token-file",
                "/Users/example/.tama/incus-mac/clients/codex.token"
            ])),
        ),
        ("/replaced", None),
        ("/client", None),
        ("/clients", Some(json!([]))),
        ("/removed", Some(json!("claude"))),
        ("/error", Some(json!({}))),
        ("/trust_token", Some(json!({}))),
    ] {
        let body = edit(CLAUDE, at, value);
        assert_eq!(answered(LOOK, &body), Err(Failure::Protocol), "{body}");
    }
    // More than was asked for, also if the reply agrees with itself, and less.
    for (request, access) in [(LOOK, Access::Changes), (CHANGES, Access::LookOnly)] {
        let AgentRequest::Add { agent, .. } = request else {
            unreachable!()
        };
        let other = AgentRequest::Add { agent, access };
        let body = if request == LOOK { CLAUDE } else { CODEX };
        assert_eq!(answered(other, body), Err(Failure::Protocol));
    }
}

#[test]
fn the_list_has_the_three_agents_and_ignores_others() {
    let Ok(Outcome::Agents(grants)) = answered(AgentRequest::List, LISTED) else {
        panic!("refused")
    };
    let now = at("2026-12-27T00:00:00Z");
    assert_eq!(
        grants.standing(Agent::ClaudeCode, now),
        Standing::HasAccess {
            access: Access::LookOnly,
            expires: at("2027-03-26T09:00:00Z"),
            earlier: None,
        }
    );
    // Its earlier token could not be revoked.
    assert_eq!(
        grants.standing(Agent::Codex, now),
        Standing::HasAccess {
            access: Access::Changes,
            expires: at("2027-03-26T10:00:00Z"),
            earlier: Some(Access::LookOnly),
        }
    );
    assert_eq!(grants.standing(Agent::Other, now), Standing::NoAccess);

    let empty = Ok(Outcome::Agents(Grants::default()));
    assert_eq!(answered(AgentRequest::List, r#"{"clients":[]}"#), empty);
    // The owner can give other names any access.
    let other = edit(LISTED, "/clients/3/scopes", None);
    assert!(answered(AgentRequest::List, &other).is_ok());
    let ended = edit(LISTED, "/clients/0/token_state", Some(json!("revoked")));
    let Ok(Outcome::Agents(grants)) = answered(AgentRequest::List, &ended) else {
        panic!("refused")
    };
    assert_eq!(grants.standing(Agent::ClaudeCode, now), Standing::Ended);

    for (at, value) in [
        ("/clients", None),
        ("/clients", Some(json!({}))),
        ("/clients/0", Some(json!("claude"))),
        ("/clients/3/name", None),
        ("/clients/0/in_token_file", None),
        ("/clients/0/scopes", Some(json!(["runtime.read"]))),
        ("/clients/0/allow_changes", Some(json!(true))),
        ("/clients/0/token_state", Some(json!("later"))),
        ("/clients/0/token_file", Some(json!("/tmp/claude.token"))),
        ("/clients/0/expires_at", None),
        ("/client", Some(json!({}))),
        ("/removed", Some(json!("claude"))),
        ("/error", Some(json!({}))),
    ] {
        let body = edit(LISTED, at, value);
        let result = answered(AgentRequest::List, &body);
        assert_eq!(result, Err(Failure::Protocol), "{body}");
    }
}

#[test]
fn a_removal_names_its_agent() {
    let agent = Agent::Codex;
    assert_eq!(answered(REMOVE, REMOVED), Ok(Outcome::Withdrawn { agent }));
    for body in [
        r#"{"removed":"claude"}"#,
        // The reply of another command.
        r#"{"removed":true}"#,
        r#"{"removed":"codex","state_directory":"/Users/example/.tama/incus-mac"}"#,
        r#"{"removed":"codex","removed":"codex"}"#,
        r#"{"removed":"codex","clients":[]}"#,
        "{}",
    ] {
        assert_eq!(answered(REMOVE, body), Err(Failure::Protocol), "{body}");
    }
}

#[test]
fn a_reply_belongs_to_one_request() {
    let replies = [CLAUDE, CODEX, OTHER, LISTED, REMOVED];
    for (request, own) in [
        (AgentRequest::List, LISTED),
        (LOOK, CLAUDE),
        (CHANGES, CODEX),
        (REMOVE, REMOVED),
    ] {
        for body in replies {
            assert_eq!(answered(request, body).is_ok(), body == own, "{body}");
        }
    }
}

#[test]
fn every_failure_keeps_its_kind_and_loses_its_message() {
    let state = Path::new(STATE);
    let failed = |exit, code: &str| {
        let body = json!({"error": {"code": code, "message": "The new token is in /secret"}});
        LOOK.decode(state, state, Some(exit), b"", body.to_string().as_bytes())
    };
    for (exit, code, expected) in [
        // An older helper, and an older server.
        (2, "invalid_request", Failure::InvalidRequest),
        (1, "not_found", Failure::NotFound),
        (1, "unavailable", Failure::Unavailable),
        (1, "conflict", Failure::Conflict),
        (1, "io", Failure::Io),
        (1, "invalid_configuration", Failure::InvalidConfiguration),
        (1, "later", Failure::Protocol),
        (0, "io", Failure::Protocol),
    ] {
        assert_eq!(failed(exit, code), Err(expected), "{exit} {code}");
    }
    for (exit, stdout, stderr) in [
        (Some(0), CLAUDE, "warning\n"),
        (Some(1), CLAUDE, ""),
        (None, "", ""),
        (Some(0), "", ""),
    ] {
        let result = LOOK.decode(state, state, exit, stdout.as_bytes(), stderr.as_bytes());
        assert_eq!(result, Err(Failure::Protocol));
    }
}

#[test]
fn nothing_that_identifies_a_token_leaves_the_decoder() {
    for (request, body) in [
        (LOOK, CLAUDE),
        (CHANGES, CODEX),
        (AgentRequest::List, LISTED),
    ] {
        let shown = format!("{:?}", answered(request, body).unwrap());
        for private in ["0123456789abcdef", "fedcba9876543210", "token\"", "/Users"] {
            assert!(!shown.contains(private), "{shown}");
        }
    }
}

/// The state is named in the agent's command unless it is the default one.
#[test]
fn another_state_must_be_the_one_in_the_reply() {
    let state = "/private/tmp/example state";
    let file = |state: &str| format!("{state}/clients/claude.token");
    let reply = |shown: &str, words: Value| {
        let body = edit(CLAUDE, "/client/token_file", Some(json!(file(shown))));
        edit(&body, "/client/bridge", Some(words))
    };
    let named = |shown: &str| {
        let words = json!([
            "macus",
            "mcp",
            "--state-dir",
            shown,
            "--token-file",
            file(shown)
        ]);
        reply(shown, words)
    };
    let decode = |body: String| {
        LOOK.decode(
            Path::new(state),
            Path::new(STATE),
            Some(0),
            body.as_bytes(),
            b"",
        )
    };
    assert!(decode(named(state)).is_ok());
    assert!(decode(named("/tmp/example state")).is_ok());
    let unnamed = json!(["macus", "mcp", "--token-file", file(state)]);
    for body in [
        CLAUDE.to_owned(),
        named("/private/tmp/example"),
        named("/var/example state"),
        reply(state, unnamed),
    ] {
        assert_eq!(decode(body), Err(Failure::Protocol));
    }
}

#[test]
fn the_command_is_the_one_that_macus_prints_with_the_path_of_the_helper() {
    let state = Path::new(STATE);
    for (agent, reply) in [
        (Agent::ClaudeCode, CLAUDE),
        (Agent::Codex, CODEX),
        (Agent::Other, OTHER),
    ] {
        let reply: Value = serde_json::from_str(reply).unwrap();
        let printed = reply["client"]["command"].as_str().unwrap();
        let own = command(agent, Path::new(HELPER), state, state).unwrap();
        assert_eq!(own.replace(HELPER, "macus"), printed);
        assert!(own.contains(HELPER));
    }
}

/// What each of the Mac's shells reads from `text`, word by word.
#[cfg(target_os = "macos")]
fn read_by_shells(text: &str) -> Vec<String> {
    let read = ["/bin/sh", "/bin/zsh", "/bin/bash"].map(|shell| {
        let script = format!("set -- {text}\nprintf '%s\\0' \"$@\"");
        let output = std::process::Command::new(shell)
            .args(["-c", &script])
            .output()
            .unwrap();
        assert!(output.status.success() && output.stderr.is_empty());
        String::from_utf8(output.stdout).unwrap()
    });
    assert!(read.iter().all(|other| *other == read[0]));
    let words = read[0].strip_suffix('\0').unwrap();
    words.split('\0').map(str::to_owned).collect()
}

#[cfg(target_os = "macos")]
#[test]
fn a_shell_reads_each_path_as_one_word() {
    for folder in [
        "plain",
        "with space",
        "it's",
        "'",
        "$HOME `id` $(id)",
        "a\"b\\c",
        "zoë 日本",
        "~*?[x]{a,b};&|<>#!",
        "-n",
    ] {
        let helper = format!("/Applications/{folder}/Macus.app/Contents/Helpers/macus");
        let state = format!("/Users/example/{folder}");
        let command = command(
            Agent::ClaudeCode,
            Path::new(&helper),
            Path::new(&state),
            Path::new(STATE),
        )
        .unwrap();
        let expected = [
            "claude",
            "mcp",
            "add",
            "--scope",
            "user",
            "macus",
            "--",
            &helper,
            "mcp",
            "--state-dir",
            &state,
            "--token-file",
            &format!("{state}/clients/claude.token"),
        ];
        assert_eq!(read_by_shells(&command), expected, "{command}");
    }
}

#[test]
fn a_path_that_does_not_show_as_it_is_gives_no_command() {
    let plain = Path::new(STATE);
    let helper = Path::new(HELPER);
    for bad in [
        "/Users/a\nb",
        "/Users/a\u{1b}b",
        "/Users/a\u{202e}b",
        "/Users/a\u{200b}b",
        "relative",
        "/Users/../b",
    ] {
        let bad = Path::new(bad);
        assert_eq!(command(Agent::Codex, helper, bad, plain), None, "{bad:?}");
        assert_eq!(command(Agent::Codex, bad, plain, plain), None, "{bad:?}");
    }
}

/// Two states must not count as one because their paths end alike.
#[test]
fn only_the_links_of_macos_are_the_same_path() {
    for (path, expected) in [
        ("/tmp/a", "/private/tmp/a"),
        ("/private/var/a", "/var/a"),
        ("/etc", "/private/etc"),
    ] {
        assert!(same(path, expected), "{path}");
    }
    for (path, expected) in [
        ("/Users/example/a", "/private/Users/example/a"),
        ("/tmpfiles/a", "/private/tmpfiles/a"),
        ("tmp/a", "/privatetmp/a"),
        ("/a", "/private/a"),
        ("", "/private"),
    ] {
        assert!(!same(path, expected), "{path}");
        assert!(!same(expected, path), "{path}");
    }
    let state = "/private/Users/example/.tama/incus-mac";
    let listed = AgentRequest::List.decode(
        Path::new(state),
        Path::new(STATE),
        Some(0),
        LISTED.as_bytes(),
        b"",
    );
    assert_eq!(listed, Err(Failure::Protocol));
}
