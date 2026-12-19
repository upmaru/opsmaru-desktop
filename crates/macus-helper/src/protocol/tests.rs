use super::*;

const STATE: &str = "/Users/example/.tama/incus-mac";
const HOST: &str = include_str!("../../tests/fixtures/capabilities.json");
const SETUP: &str = include_str!("../../tests/fixtures/setup.json");
const SKIPPED: &str = include_str!("../../tests/fixtures/skipped.json");
const REMOVED: &str = include_str!("../../tests/fixtures/removed.json");

fn success(request: Request, body: &str) -> Result<Outcome, Failure> {
    decode(request, Path::new(STATE), Some(0), body.as_bytes(), b"")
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
            decode(Request::Setup, state, code, stdout, stderr),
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
            Some(exit),
            b"",
            stderr.as_bytes(),
        );
        assert_eq!(result, Err(expected));
        assert!(!format!("{result:?}").contains("canary"));
    }
}
