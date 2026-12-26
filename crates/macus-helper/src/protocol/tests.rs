use super::*;

const STATE: &str = "/Users/example/.tama/incus-mac";
const HELPER: &str = "/Applications/Macus.app/Contents/Helpers/macus";
const HOST: &str = include_str!("../../tests/fixtures/capabilities.json");
const SETUP: &str = include_str!("../../tests/fixtures/setup.json");
const SKIPPED: &str = include_str!("../../tests/fixtures/skipped.json");
const REMOVED: &str = include_str!("../../tests/fixtures/removed.json");

fn success(request: Request, body: &str) -> Result<Outcome, Failure> {
    decode(
        request,
        Path::new(STATE),
        Path::new(HELPER),
        Some(0),
        body.as_bytes(),
        b"",
    )
}

#[test]
fn fixed_requests_and_deadlines() {
    for (op, args, seconds) in [
        (Request::Capabilities, "capabilities --json", 10),
        (Request::Setup, "start --json --progress plain", 1800),
        (
            Request::SetupWithoutClient,
            "start --without-client --json --progress plain",
            1800,
        ),
        (Request::Remove, "services remove --json", 650),
        (Request::Recover, "services remove --stale --json", 650),
        (Request::Inspect, "services inspect --json", 15),
        (Request::Plan, "start --plan --json --without-client", 15),
    ] {
        assert_eq!(op.args(), args.split_whitespace().collect::<Vec<_>>());
        assert_eq!(op.timeout(), Duration::from_secs(seconds));
    }
}

#[test]
fn accepts_typed_results_and_additive_fields() {
    for supported in [true, false] {
        let reply = HOST.replace("true", &supported.to_string());
        assert_eq!(
            success(Request::Capabilities, &reply),
            Ok(Outcome::Capabilities { supported })
        );
    }
    for installed in [true, false] {
        let reply = SETUP.replace("false", &installed.to_string());
        assert_eq!(
            success(Request::Setup, &reply),
            Ok(Outcome::Setup { installed })
        );
    }
    assert_eq!(
        decode(
            Request::SetupWithoutClient,
            Path::new(STATE),
            Path::new(HELPER),
            Some(0),
            SKIPPED.as_bytes(),
            b"Skipped client setup\n9/9 stages resolved\n"
        ),
        Ok(Outcome::SetupWithoutClient)
    );
    for request in [Request::Remove, Request::Recover] {
        for removed in [true, false] {
            let reply = REMOVED.replace("true", &removed.to_string());
            assert_eq!(success(request, &reply), Ok(Outcome::Removed { removed }));
        }
    }
}

#[test]
fn rejects_inconsistent_or_cross_state_results() {
    for (op, body, from, to) in [
        (Request::Capabilities, HOST, "darwin", "linux"),
        (Request::Capabilities, HOST, "arm64", "x86_64"),
        (Request::Capabilities, HOST, "apple-vz", "other"),
        (Request::Capabilities, HOST, "true", "1"),
        (Request::Capabilities, HOST, "false", "null"),
        (Request::Setup, SETUP, STATE, "/other"),
        (Request::Setup, SETUP, r#""macus""#, r#""other""#),
        (Request::Setup, SETUP, "/opt/", "relative/"),
        (
            Request::Setup,
            SETUP,
            r#""connected":true"#,
            r#""connected":false"#,
        ),
        (Request::Setup, SETUP, r#""ready":true"#, r#""ready":false"#),
        (Request::SetupWithoutClient, SKIPPED, "skipped", "installed"),
        (Request::SetupWithoutClient, SKIPPED, "false", "true"),
        (
            Request::SetupWithoutClient,
            SKIPPED,
            "client setup",
            "doctor",
        ),
        (
            Request::SetupWithoutClient,
            SKIPPED,
            "macus --state-dir",
            "other",
        ),
        (Request::SetupWithoutClient, SKIPPED, STATE, "/other"),
        (Request::Remove, REMOVED, STATE, "/other"),
        (Request::Recover, REMOVED, "true", "null"),
    ] {
        assert!(body.contains(from));
        assert_eq!(success(op, &body.replace(from, to)), Err(Failure::Protocol));
    }
    assert_eq!(
        success(
            Request::SetupWithoutClient,
            &SKIPPED.replacen(STATE, "/other", 1)
        ),
        Err(Failure::Protocol)
    );
    for (op, wrong_body) in [
        (Request::Remove, SKIPPED),
        (Request::Setup, SKIPPED),
        (Request::SetupWithoutClient, SETUP),
        (Request::Capabilities, REMOVED),
        (Request::Recover, HOST),
    ] {
        assert_eq!(success(op, wrong_body), Err(Failure::Protocol));
    }
}

#[test]
fn rejects_duplicate_missing_and_mixed_envelopes() {
    for body in [
        String::new(),
        "null".into(),
        HOST[..HOST.len() - 2].into(),
        format!("{HOST}{HOST}"),
        HOST.replacen('{', r#"{"error":null,"#, 1),
        HOST.replacen('{', r#"{"removed":true,"#, 1),
        HOST.replacen('{', r#"{"supp\u006frted":false,"#, 1),
        HOST.replacen('{', r#"{"extra":{"a":null,"a":42},"#, 1),
    ] {
        assert_eq!(
            success(Request::Capabilities, &body),
            Err(Failure::Protocol)
        );
    }
    let state = Path::new(STATE);
    let ok = SETUP.as_bytes();
    for (code, stdout, stderr) in [
        (Some(0), &b"\xff"[..], &b""[..]),
        (Some(0), ok, b"\xff"),
        (
            Some(0),
            ok,
            b" {\"error\":{\"code\":\"io\",\"message\":\"failed\"}}\n",
        ),
        (None, ok, b""),
        (
            Some(1),
            ok,
            b"{\"error\":{\"code\":\"io\",\"message\":\"failed\"}}\n",
        ),
        (
            Some(1),
            b"",
            b"{\"error\":{\"code\":\"io\",\"code\":\"timeout\",\"message\":\"failed\"}}\n",
        ),
        (Some(1), b"", b"{\"error\":{\"code\":\"io\"}}"),
        (
            Some(1),
            b"",
            b"{}\n{\"error\":{\"code\":\"io\",\"message\":\"failed\"}}\n",
        ),
    ] {
        assert_eq!(
            decode(
                Request::Setup,
                state,
                Path::new(HELPER),
                code,
                stdout,
                stderr
            ),
            Err(Failure::Protocol)
        );
    }
}

#[test]
fn classifies_terminal_errors_after_progress_by_exit_and_code_only() {
    for (exit, code, expected) in [
        (1, "conflict", Failure::Conflict),
        (1, "invalid_configuration", Failure::InvalidConfiguration),
        (1, "not_found", Failure::NotFound),
        (1, "unavailable", Failure::Unavailable),
        (1, "timeout", Failure::Timeout),
        (1, "io", Failure::Io),
        (1, "invalid_request", Failure::InvalidRequest),
        (2, "invalid_request", Failure::InvalidRequest),
        (130, "interrupted", Failure::Interrupted),
        (2, "conflict", Failure::Protocol),
        (130, "io", Failure::Protocol),
        (1, "interrupted", Failure::Protocol),
        (1, "unknown", Failure::Protocol),
        (7, "timeout", Failure::Protocol),
    ] {
        let stderr = format!(
            "Progress canary\r\n{{\"error\":{{\"code\":\"{code}\",\"message\":\"canary\"}}}}\n"
        );
        let result = decode(
            Request::Setup,
            Path::new(STATE),
            Path::new(HELPER),
            Some(exit),
            b"",
            stderr.as_bytes(),
        );
        assert_eq!(result, Err(expected));
        assert!(!format!("{result:?}").contains("canary"));
    }
}

const NONE: &str = include_str!("../../tests/fixtures/inspect-none.json");
const CURRENT: &str = include_str!("../../tests/fixtures/inspect-current.json");
const FORMULA: &str = include_str!("../../tests/fixtures/inspect-homebrew.json");
const MISSING: &str = include_str!("../../tests/fixtures/inspect-missing.json");

fn inspect(body: &str) -> Result<Outcome, Failure> {
    success(Request::Inspect, body)
}

/// A fixture with one field replaced or, for `null`, removed.
fn edit(body: &str, key: &str, value: serde_json::Value) -> String {
    let mut object: Map<String, Value> = serde_json::from_str(body).unwrap();
    if value.is_null() {
        object.remove(key);
    } else {
        object.insert(key.into(), value);
    }
    serde_json::to_string(&object).unwrap()
}

fn path(outcome: Result<Outcome, Failure>) -> String {
    match outcome {
        Ok(Outcome::Installation(
            Installation::Homebrew(p) | Installation::Other(p) | Installation::MissingBundle(p),
        )) => p.as_str().to_owned(),
        other => panic!("no foreign installation: {other:?}"),
    }
}

#[test]
fn identifies_each_installation_kind() {
    use serde_json::json;
    assert_eq!(inspect(NONE), Ok(Outcome::Installation(Installation::None)));
    assert_eq!(
        inspect(CURRENT),
        Ok(Outcome::Installation(Installation::Current))
    );
    // Swift escapes slashes. The same reply without escapes is identical.
    assert_eq!(
        inspect(&CURRENT.replace(r"\/", "/")),
        Ok(Outcome::Installation(Installation::Current))
    );
    assert!(matches!(
        inspect(FORMULA),
        Ok(Outcome::Installation(Installation::Homebrew(_)))
    ));
    assert_eq!(path(inspect(FORMULA)), "/opt/homebrew/opt/macus/bin/macus");
    for cellar in [
        "/opt/homebrew/Cellar/macus/0.2.0/bin/macus",
        "/usr/local/Cellar/macus/0.1.0_1/bin/macus",
        "/home/linuxbrew/.linuxbrew/opt/macus/bin/macus",
    ] {
        let reply = edit(FORMULA, "executable", json!(cellar));
        assert!(matches!(
            inspect(&reply),
            Ok(Outcome::Installation(Installation::Homebrew(_)))
        ));
        assert_eq!(path(inspect(&reply)), cellar);
    }
    for other in [
        "/Applications/Macus Copy.app/Contents/Helpers/macus",
        "/Users/example/src/macus/.build/release/macus",
        "/usr/local/bin/macus",
    ] {
        let reply = edit(
            &edit(CURRENT, "installation", json!("other")),
            "executable",
            json!(other),
        );
        assert!(matches!(
            inspect(&reply),
            Ok(Outcome::Installation(Installation::Other(_)))
        ));
        assert_eq!(path(inspect(&reply)), other);
    }
    assert!(matches!(
        inspect(MISSING),
        Ok(Outcome::Installation(Installation::MissingBundle(_)))
    ));
    assert_eq!(
        path(inspect(MISSING)),
        "/Users/example/Downloads/Macus.app/Contents/Helpers/macus"
    );
    // Display paths are redacted from debug output.
    assert!(!format!("{:?}", inspect(MISSING)).contains("Downloads"));
}

#[test]
fn rejects_mismatched_identities_and_contradictions() {
    use serde_json::json;
    let kind = |body: &str, value: &str| edit(body, "installation", json!(value));
    let other_app = "/Applications/Other.app/Contents/Helpers/macus";
    for reply in [
        // This copy must be named exactly, and only as the current one.
        edit(CURRENT, "executable", json!(other_app)),
        edit(CURRENT, "executable", json!(format!("{HELPER}2"))),
        edit(CURRENT, "executable", Value::Null),
        kind(CURRENT, "other"),
        kind(CURRENT, "homebrew"),
        kind(CURRENT, "missing_bundle"),
        // A kind its path contradicts.
        kind(FORMULA, "other"),
        kind(FORMULA, "missing_bundle"),
        edit(FORMULA, "executable", json!(other_app)),
        edit(MISSING, "executable", json!("/usr/local/bin/macus")),
        edit(
            MISSING,
            "executable",
            json!("/Users/example/Macus.app/Contents/MacOS/macus"),
        ),
        // None names no executable. Unknown or missing kinds fail.
        edit(NONE, "executable", json!(other_app)),
        kind(CURRENT, "unknown"),
        kind(NONE, "Current"),
        edit(CURRENT, "installation", Value::Null),
        edit(CURRENT, "installation", json!(true)),
        edit(CURRENT, "executable", json!(42)),
        edit(CURRENT, "executable", json!([HELPER])),
    ] {
        assert_eq!(inspect(&reply), Err(Failure::Protocol), "{reply}");
    }
}

#[test]
fn rejects_unsafe_or_malformed_paths() {
    use serde_json::json;
    let long = format!("/{}/macus", "a".repeat(1020));
    for bad in [
        "",
        "macus",
        "relative/bin/macus",
        "/usr/local/bin/macus-other",
        "/usr/local/bin/",
        "/usr//local/bin/macus",
        "/usr/./bin/macus",
        "/usr/local/../bin/macus",
        "/usr/local/bin/../macus",
        "/usr/local/bin\n/macus",
        "/usr/local/bin\u{7}/macus",
        "/usr/local/\u{1b}[31mbin/macus",
        "/usr/local/bin\u{85}/macus",
        "/Applications/\u{202E}ppa.Macus/macus",
        "/Applications/Ma\u{200B}cus/macus",
        "/Applications/Macus\u{2066}/macus",
        "/Applications/\u{FEFF}Macus/macus",
        "/Applications/Ma\u{AD}cus/macus",
        "/Applications/Macus\u{2028}/macus",
        "/Applications/Ma\u{E0061}cus.app/Contents/Helpers/macus",
        "/Applications/Ma\u{E0001}cus/macus",
        "/Applications/Ma\u{E0100}cus/macus",
        "/Applications/Ma\u{FE0F}cus/macus",
        "/Applications/Ma\u{034F}cus/macus",
        "/Applications/Ma\u{0600}cus/macus",
        "/Applications/Ma\u{08E2}cus/macus",
        "/Applications/Ma\u{115F}cus/macus",
        "/Applications/Ma\u{3164}cus/macus",
        "/Applications/Ma\u{FFA0}cus/macus",
        "/Applications/Ma\u{110BD}cus/macus",
        "/Applications/Ma\u{13430}cus/macus",
        "/Applications/Ma\u{1BCA0}cus/macus",
        "/Applications/Ma\u{1D173}cus/macus",
        &long,
    ] {
        for body in [
            edit(FORMULA, "executable", json!(bad)),
            edit(&kind_other(), "executable", json!(bad)),
        ] {
            assert_eq!(inspect(&body), Err(Failure::Protocol), "{bad:?}");
        }
    }
    // Unicode letters and spaces remain valid display text.
    let accepted = "/Users/例え/Applications/Macus Ünïcode.app/Contents/Helpers/macus";
    let reply = edit(&kind_other(), "executable", json!(accepted));
    assert_eq!(path(inspect(&reply)), accepted);
    let limit = format!("/{}/macus", "a".repeat(1017));
    assert_eq!(limit.len(), 1024);
    let reply = edit(&kind_other(), "executable", json!(limit));
    assert_eq!(path(inspect(&reply)), limit);
}

fn kind_other() -> String {
    edit(
        &edit(CURRENT, "installation", serde_json::json!("other")),
        "executable",
        serde_json::json!("/usr/local/bin/macus"),
    )
}

#[test]
fn rejects_conflicting_extended_or_cross_state_inspections() {
    use serde_json::json;
    for reply in [
        edit(CURRENT, "state_directory", json!("/other")),
        edit(CURRENT, "state_directory", Value::Null),
        edit(NONE, "removed", json!(false)),
        edit(NONE, "ready", json!(true)),
        edit(NONE, "supported", json!(true)),
        edit(NONE, "error", json!({"code": "io", "message": "failed"})),
        edit(NONE, "registered", json!(true)),
        format!("{NONE}{NONE}"),
        NONE.replacen('{', r#"{"installation":"current","#, 1),
        "[]".into(),
    ] {
        assert_eq!(inspect(&reply), Err(Failure::Protocol), "{reply}");
    }
    // Success needs exit zero, empty stderr and exactly one reply on stdout.
    let state = Path::new(STATE);
    let helper = Path::new(HELPER);
    let error = b"{\"error\":{\"code\":\"conflict\",\"message\":\"canary\"}}\n";
    for (exit, stdout, stderr) in [
        (Some(0), NONE.as_bytes(), &b"warning\n"[..]),
        (Some(0), NONE.as_bytes(), b"\n"),
        (Some(0), NONE.as_bytes(), error),
        (Some(0), b"", b""),
        (None, NONE.as_bytes(), b""),
        (Some(1), NONE.as_bytes(), error),
        (Some(1), b"", b"progress\n{\"error\":{\"code\":\"conflict\",\"message\":\"canary\"}}\n"),
        (
            Some(1),
            b"",
            b"{\"error\":{\"code\":\"conflict\",\"message\":\"canary\"},\"installation\":\"none\"}\n",
        ),
    ] {
        assert_eq!(
            decode(Request::Inspect, state, helper, exit, stdout, stderr),
            Err(Failure::Protocol)
        );
    }
    // Inspection results never satisfy another request, or the reverse.
    for request in [
        Request::Capabilities,
        Request::Remove,
        Request::Recover,
        Request::Setup,
        Request::SetupWithoutClient,
    ] {
        for body in [NONE, CURRENT, FORMULA, MISSING] {
            assert_eq!(success(request, body), Err(Failure::Protocol));
        }
    }
    for body in [HOST, SETUP, SKIPPED, REMOVED] {
        assert_eq!(inspect(body), Err(Failure::Protocol));
    }
    // A combined removal and inspection reply is ambiguous for removal too.
    assert_eq!(
        success(
            Request::Remove,
            &edit(REMOVED, "installation", json!("none"))
        ),
        Err(Failure::Protocol)
    );
}

#[test]
fn reports_failed_and_incompatible_helpers_without_their_text() {
    let state = Path::new(STATE);
    let helper = Path::new(HELPER);
    for (exit, code, expected) in [
        // Ambiguous or inconsistent registrations.
        (1, "conflict", Failure::Conflict),
        (1, "io", Failure::Io),
        (1, "timeout", Failure::Timeout),
        (1, "invalid_configuration", Failure::InvalidConfiguration),
        // An older helper without `services inspect`.
        (2, "invalid_request", Failure::InvalidRequest),
        (130, "interrupted", Failure::Interrupted),
        (2, "conflict", Failure::Protocol),
    ] {
        let stderr = format!("{{\"error\":{{\"code\":\"{code}\",\"message\":\"canary\"}}}}\n");
        let result = decode(
            Request::Inspect,
            state,
            helper,
            Some(exit),
            b"",
            stderr.as_bytes(),
        );
        assert_eq!(result, Err(expected));
        assert!(!format!("{result:?}").contains("canary"));
    }
    // An older helper that prints usage text instead of an envelope.
    assert_eq!(
        decode(
            Request::Inspect,
            state,
            helper,
            Some(2),
            b"",
            b"Usage: macus\n"
        ),
        Err(Failure::Protocol)
    );
}

const ISSUED: &str = include_str!("../../tests/fixtures/token-issued.json");
const REVOKED: &str = include_str!("../../tests/fixtures/token-revoked.json");
const OBSERVED: &str = "/private/tmp/example state";
const TOKEN_FILE: &str =
    "/Users/example/Library/Application Support/Macus/app-identity/enrollment.token";

fn issue() -> Token {
    Token::Issue {
        fingerprint: "c".repeat(64),
        output: TOKEN_FILE.into(),
    }
}

fn revoke() -> Token {
    Token::Revoke {
        id: "0123456789abcdef".into(),
    }
}

fn answered(token: &Token, body: &str) -> Result<Outcome, Failure> {
    token.decode(Path::new(OBSERVED), Some(0), body.as_bytes(), b"")
}

#[test]
fn token_requests_name_the_observed_state_and_nothing_secret() {
    let state = Path::new(OBSERVED);
    let fingerprint = "c".repeat(64);
    let words = ["--state-dir", OBSERVED, "server", "trust", "token"];
    let issued = [
        "issue",
        "--name",
        "Macus.app",
        "--client-fingerprint",
        &fingerprint,
        "--expires-in",
        "5m",
        "--output",
        TOKEN_FILE,
        "--json",
    ];
    assert_eq!(issue().args(state), [&words[..], &issued].concat());
    let revoked = ["revoke", "0123456789abcdef", "--json"];
    assert_eq!(revoke().args(state), [&words[..], &revoked].concat());
    for token in [issue(), revoke()] {
        assert_eq!(token.timeout(), Duration::from_secs(15));
        assert!(token.is_valid(state));
        for other in ["", "relative", "/a/../b", "/a\nb", "/a\0b"] {
            assert!(!token.is_valid(Path::new(other)), "{other:?}");
        }
    }
    let with = |fingerprint: &str, output: &str| Token::Issue {
        fingerprint: fingerprint.into(),
        output: output.into(),
    };
    for token in [
        with("", TOKEN_FILE),
        with(&"c".repeat(63), TOKEN_FILE),
        with(&"C".repeat(64), TOKEN_FILE),
        with(&"g".repeat(64), TOKEN_FILE),
        with(&fingerprint, "enrollment.token"),
        with(&fingerprint, "/a/../enrollment.token"),
        with(&fingerprint, "/a/enrollment\n.token"),
        Token::Revoke { id: "".into() },
        Token::Revoke { id: "--all".into() },
        Token::Revoke {
            id: "0123456789abcdeF".into(),
        },
    ] {
        assert!(!token.is_valid(state), "{token:?}");
    }
}

#[test]
fn a_token_reply_must_match_its_request() {
    use serde_json::json;
    let id = "0123456789abcdef".to_owned();
    assert_eq!(answered(&issue(), ISSUED), Ok(Outcome::Issued { id }));
    assert_eq!(answered(&revoke(), REVOKED), Ok(Outcome::Revoked));
    let again = edit(REVOKED, "already_revoked", json!(true));
    assert_eq!(answered(&revoke(), &again), Ok(Outcome::Revoked));

    let change = |body: &str, key: &str, value: Value| {
        let mut token = serde_json::from_str::<Value>(body).unwrap()["trust_token"].take();
        match value {
            Value::Null => _ = token.as_object_mut().unwrap().remove(key),
            value => token[key] = value,
        }
        edit(body, "trust_token", token)
    };
    let mut wrong = vec![
        (issue(), REVOKED.to_owned()),
        (revoke(), ISSUED.to_owned()),
        (issue(), edit(ISSUED, "error", json!({}))),
        (issue(), edit(ISSUED, "removed", json!(true))),
        (issue(), edit(ISSUED, "ready", json!(true))),
        (issue(), edit(ISSUED, "already_revoked", json!(false))),
        (revoke(), edit(REVOKED, "state_directory", json!("/other"))),
        (revoke(), edit(REVOKED, "state_directory", Value::Null)),
        (revoke(), edit(REVOKED, "already_revoked", Value::Null)),
        (revoke(), edit(REVOKED, "trust_token", Value::Null)),
        (issue(), format!("{ISSUED}{ISSUED}")),
        (issue(), ISSUED.replace("\"id\"", "\"id\":\"x\",\"id\"")),
    ];
    for (key, value) in [
        ("scope", json!("docker")),
        ("name", json!("laptop")),
        ("client_fingerprint", json!("d".repeat(64))),
        ("state_directory", json!("/Users/example/.tama/incus-mac")),
        ("output", json!("/tmp/enrollment.token")),
        ("id", json!("0123456789ABCDEF")),
        ("revoked_at", json!("2026-12-24T09:01:00Z")),
        ("redeemed_at", json!("2026-12-24T09:01:00Z")),
    ] {
        wrong.push((issue(), change(ISSUED, key, value)));
        wrong.push((issue(), change(ISSUED, key, Value::Null)));
    }
    for (key, value) in [
        ("scope", json!("docker")),
        ("id", json!("fedcba9876543210")),
        ("revoked_at", Value::Null),
        ("redeemed_at", json!("2026-12-24T09:01:00Z")),
    ] {
        wrong.push((revoke(), change(REVOKED, key, value)));
    }
    for (token, body) in wrong {
        assert_eq!(answered(&token, &body), Err(Failure::Protocol), "{body}");
    }
    // A service request never accepts a token's reply.
    for request in [Request::Remove, Request::Inspect, Request::Setup] {
        let body = edit(REVOKED, "state_directory", json!(STATE));
        assert_eq!(success(request, &body), Err(Failure::Protocol));
    }
}

#[test]
fn token_failures_are_typed_without_their_text() {
    for (exit, code, expected) in [
        // An older helper does not know the option.
        (2, "invalid_request", Failure::InvalidRequest),
        // The server is stopped or has published no endpoint.
        (1, "unavailable", Failure::Unavailable),
        // The token was redeemed or has expired.
        (1, "conflict", Failure::Conflict),
        (1, "not_found", Failure::NotFound),
        (1, "io", Failure::Io),
    ] {
        let stderr = format!("{{\"error\":{{\"code\":\"{code}\",\"message\":\"canary\"}}}}\n");
        for token in [issue(), revoke()] {
            let result = token.decode(Path::new(OBSERVED), Some(exit), b"", stderr.as_bytes());
            assert_eq!(result, Err(expected));
        }
    }
    for (exit, stdout, stderr) in [
        (Some(2), &b""[..], &b"Usage: macus\n"[..]),
        (Some(1), ISSUED.as_bytes(), b""),
        (None, b"", b""),
        // Token requests have no progress lines.
        (Some(0), ISSUED.as_bytes(), b"progress\n"),
    ] {
        let result = issue().decode(Path::new(OBSERVED), exit, stdout, stderr);
        assert_eq!(result, Err(Failure::Protocol));
    }
}
