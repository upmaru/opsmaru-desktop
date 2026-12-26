use super::*;
use crate::{Outcome, Request, protocol};
use serde_json::json;
use std::path::Path;

const STATE: &str = "/Users/example/.tama/incus-mac";
const HELPER: &str = "/Applications/Macus.app/Contents/Helpers/macus";
const FRESH: &str = include_str!("../tests/fixtures/plan-fresh.json");
const CACHED: &str = include_str!("../tests/fixtures/plan-cached.json");
const EXISTING: &str = include_str!("../tests/fixtures/plan-existing.json");

fn reply(exit: i32, stdout: &str, stderr: &str) -> Result<Outcome, Failure> {
    protocol::decode(
        Request::Plan,
        Path::new(STATE),
        Path::new(HELPER),
        Some(exit),
        stdout.as_bytes(),
        stderr.as_bytes(),
    )
}

fn plan(body: &str) -> Plan {
    match reply(0, body, "") {
        Ok(Outcome::Plan(plan)) => plan,
        other => panic!("{other:?}"),
    }
}

/// The fresh plan with one value changed, or removed if it is null.
fn edited(pointer: &str, value: Value) -> Result<Outcome, Failure> {
    let mut body: Value = serde_json::from_str(FRESH).unwrap();
    let (parent, key) = pointer.rsplit_once('/').unwrap();
    let parent = body.pointer_mut(parent).unwrap().as_object_mut().unwrap();
    if value.is_null() {
        parent.remove(key);
    } else {
        parent.insert(key.into(), value);
    }
    reply(0, &body.to_string(), "")
}

#[test]
fn reads_the_plans_that_macus_recorded() {
    let fresh = Plan {
        folder: STATE.into(),
        existing: false,
        download: Some(1_000_000_000),
        processors: 4,
        memory_mib: 4096,
        disk_gib: 32,
        skipped: vec![],
    };
    assert_eq!(plan(FRESH), fresh);
    let cached = Plan {
        download: None,
        ..fresh
    };
    assert_eq!(plan(CACHED), cached);
    use Stage::*;
    let existing = Plan {
        existing: true,
        skipped: vec![Download, Verification, Preparation, Machine],
        ..cached
    };
    assert_eq!(plan(EXISTING), existing);
}

#[test]
fn ignores_what_a_later_macus_adds() {
    assert_eq!(
        edited("/later", json!({"anything": 1})),
        Ok(Outcome::Plan(plan(FRESH)))
    );
    let mut body: Value = serde_json::from_str(FRESH).unwrap();
    let stages = body["stages"].as_array_mut().unwrap();
    stages.insert(3, json!({"stage": "later", "skip": true, "more": 1}));
    assert_eq!(plan(&body.to_string()), plan(FRESH));
}

#[test]
fn refuses_another_version_state_or_contradiction() {
    for (pointer, value) in [
        ("/plan", json!(2)),
        ("/plan", json!("1")),
        ("/plan", Value::Null),
        ("/state_directory", json!("/Users/example/other")),
        ("/state_directory", Value::Null),
        ("/runtime", json!("broken")),
        ("/runtime", json!("existing")),
        ("/runtime", Value::Null),
        ("/appliance/cached", json!(true)),
        ("/appliance/cached", Value::Null),
        ("/appliance/download_required", json!(false)),
        ("/appliance/download_bytes", json!(0)),
        ("/appliance/download_bytes", json!(-1)),
        ("/configuration/cpu_count", json!(0)),
        ("/configuration/cpu_count", json!(4_294_967_296_u64)),
        ("/configuration/memory_mib", json!("4096")),
        ("/configuration/data_disk_gib", Value::Null),
        ("/stages", json!([])),
        ("/stages", json!([{"stage": "preflight"}])),
        ("/removed", json!(true)),
        ("/installation", json!("none")),
        ("/platform", json!("darwin")),
        ("/trust_token", json!({})),
    ] {
        assert_eq!(
            edited(pointer, value.clone()),
            Err(Failure::Protocol),
            "{pointer} {value}"
        );
    }
    let mut body: Value = serde_json::from_str(FRESH).unwrap();
    body["stages"].as_array_mut().unwrap().swap(0, 1);
    assert_eq!(reply(0, &body.to_string(), ""), Err(Failure::Protocol));
    let repeated = FRESH.replacen('{', r#"{"plan":1,"#, 1);
    assert_eq!(reply(0, &repeated, ""), Err(Failure::Protocol));
    assert_eq!(reply(0, FRESH, "warning"), Err(Failure::Protocol));
}

#[test]
fn a_plan_answers_no_other_request() {
    for request in [Request::Capabilities, Request::Inspect, Request::Remove] {
        let decoded = protocol::decode(
            request,
            Path::new(STATE),
            Path::new(HELPER),
            Some(0),
            FRESH.as_bytes(),
            b"",
        );
        assert_eq!(decoded, Err(Failure::Protocol));
    }
    // Not even when the rest answers it.
    let mixed = json!({"removed": true, "state_directory": STATE, "stages": []}).to_string();
    let decoded = protocol::decode(
        Request::Remove,
        Path::new(STATE),
        Path::new(HELPER),
        Some(0),
        mixed.as_bytes(),
        b"",
    );
    assert_eq!(decoded, Err(Failure::Protocol));
}

#[test]
fn says_why_setup_cannot_work_here() {
    let error = |code: &str, message: &str| {
        json!({"error": {"code": code, "message": message}}).to_string() + "\n"
    };
    for code in [
        "unavailable",
        "invalid_configuration",
        "conflict",
        "not_found",
        "io",
        "timeout",
    ] {
        let Ok(Outcome::Impossible(Some(message))) = reply(
            1,
            "",
            &error(code, "This Mac has no\u{1b}[31m virtualization."),
        ) else {
            panic!("{code}");
        };
        // One line, without control characters.
        assert_eq!(message.text(), "This Mac has no[31m virtualization.");
    }
    assert_eq!(
        reply(1, "", &error("io", " ")),
        Ok(Outcome::Impossible(None))
    );
    // An older helper does not know the option.
    assert_eq!(
        reply(2, "", &error("invalid_request", "Unknown option --plan")),
        Err(Failure::InvalidRequest)
    );
    assert_eq!(
        reply(1, "", &error("later", "Something")),
        Err(Failure::Protocol)
    );
    assert_eq!(reply(1, FRESH, ""), Err(Failure::Protocol));
}
