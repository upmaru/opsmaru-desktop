use super::*;
use observation::setup::Stage;

const RUNNING: &str = include_str!("../tests/fixtures/progress-running.jsonl");
const READY: &str = include_str!("../tests/fixtures/progress-ready.jsonl");
const CACHED: &str = include_str!("../tests/fixtures/progress-cached.jsonl");
const FAILED: &str = include_str!("../tests/fixtures/progress-failed.jsonl");
const INTERRUPTED: &str = include_str!("../tests/fixtures/progress-interrupted.jsonl");

fn run(text: &str) -> Run {
    Record::decode(text.as_bytes()).expect("a header").run
}

fn after(run: &Run, seconds: u64) -> SystemTime {
    run.started + Duration::from_secs(seconds)
}

fn seconds(run: &Run) -> Vec<Option<u64>> {
    let elapsed = run.elapsed(after(run, 9999));
    run.steps().map(|(_, step)| step.seconds(elapsed)).collect()
}

#[test]
fn reads_a_download_that_goes_on() {
    let record = Record::decode(RUNNING.as_bytes()).unwrap();
    assert_eq!((record.pid, record.started_at), (4242, 1_767_258_000));
    let run = record.run;
    assert_eq!(run.id, "00000000-0000-4000-8000-000000000001");
    assert_eq!(run.progress, Progress::Going);
    assert_eq!(run.active(), Some(Stage::Download));
    assert_eq!(run.step(Stage::Checks).state, StepState::Done);
    assert_eq!(run.step(Stage::FirstBoot).state, StepState::Pending);
    let bytes = run.step(Stage::Download).bytes.unwrap();
    assert_eq!((bytes.done, bytes.total), (690_000_000, 1_000_000_000));
    assert_eq!(bytes.speed(58), Some(12_500_000));
    assert_eq!(run.elapsed(after(&run, 60)), 60);
}

#[test]
fn reads_a_complete_setup() {
    let run = run(READY);
    assert_eq!(run.progress, Progress::Ready);
    assert!(run.steps().all(|(_, s)| s.state == StepState::Done));
    let times = [
        Some(1),
        Some(109),
        None,
        Some(1),
        Some(5),
        Some(3),
        Some(66),
        Some(0),
    ];
    assert_eq!(seconds(&run), times);
}

#[test]
fn a_cached_download_was_already_done() {
    let run = run(CACHED);
    assert_eq!(run.progress, Progress::Ready);
    assert_eq!(run.step(Stage::Download).state, StepState::AlreadyDone);
    assert_eq!(run.step(Stage::Verification).state, StepState::Done);
}

#[test]
fn reads_a_failure_and_an_interruption() {
    let failed = run(FAILED);
    let text = "The guest did not report ready before the deadline.";
    assert_eq!(failed.progress, Progress::Failed(Message::new(text)));
    assert_eq!(failed.failed(), Some(Stage::FirstBoot));
    assert_eq!(failed.step(Stage::Readiness).state, StepState::Pending);
    assert_eq!(seconds(&failed)[6], Some(581));

    let stopped = run(INTERRUPTED);
    let Progress::Interrupted(Some(message)) = &stopped.progress else {
        panic!("{:?}", stopped.progress);
    };
    assert!(message.text().starts_with("Start interrupted."));
    assert_eq!(stopped.active(), Some(Stage::FirstBoot));
    assert_eq!(stopped.step(Stage::FirstBoot).phase, Some(Phase::Storage));
    assert_eq!(stopped.elapsed(after(&stopped, 9999)), 134);
}

/// However the file is cut, the reader sees a whole number of its lines.
#[test]
fn waits_for_the_end_of_a_line() {
    let whole = |lines: usize| {
        let text: String = READY.split_inclusive('\n').take(lines).collect();
        Record::decode(text.as_bytes())
    };
    for cut in 0..=READY.len() {
        let lines = READY[..cut].matches('\n').count();
        assert_eq!(Record::decode(&READY.as_bytes()[..cut]), whole(lines));
    }
    assert_eq!(whole(0), None);
}

#[test]
fn ignores_lines_stages_and_states_it_does_not_know() {
    let added = [
        r#"{"later":true}"#,
        "not JSON",
        "",
        "[]",
        r#"{"elapsed_seconds":3,"stage":"later","state":"failed"}"#,
        r#"{"elapsed_seconds":3,"stage":"client_setup","state":"active"}"#,
        r#"{"elapsed_seconds":3,"stage":"preparation","state":"later"}"#,
        r#"{"stage":"preparation","state":"failed"}"#,
        r#"{"elapsed_seconds":-3,"stage":"preparation","state":"failed"}"#,
        r#"{"diagnostic":"Warning"}"#,
    ];
    let known = run(RUNNING);
    for line in added {
        assert_eq!(run(&format!("{RUNNING}{line}\n")), known, "{line}");
    }
    let mut bytes = RUNNING.as_bytes().to_vec();
    bytes.extend(b"\xff\xfe\n");
    assert_eq!(Record::decode(&bytes).unwrap().run, known);
}

#[test]
fn needs_a_header_of_its_version() {
    let (header, rest) = RUNNING.split_once('\n').unwrap();
    for (from, to) in [
        (r#""setup":1"#, r#""setup":2"#),
        (r#""setup":1"#, r#""later":1"#),
        ("4242", "0"),
        ("4242", "-1"),
        ("4242", "4294967296"),
        ("00000000-0000", "../../../0000"),
        ("2026-01-01T09:00:00Z", "yesterday"),
        ("2026-01-01T09:00:00Z", "1969-01-01T09:00:00Z"),
        (r#""pid""#, r#""pid":1,"pid""#),
    ] {
        let changed = header.replace(from, to);
        assert_ne!(changed, header);
        let file = format!("{changed}\n{rest}");
        assert_eq!(Record::decode(file.as_bytes()), None, "{to}");
    }
    assert_eq!(Record::decode(rest.as_bytes()), None);
    assert_eq!(Record::decode(b""), None);
    assert_eq!(Record::decode(b"\n"), None);
}

#[test]
fn a_failure_needs_no_failed_step() {
    let end = r#"{"result":"failed","exit":1,"error_code":"io","message":"Docker\nfailed.\u202e"}"#;
    let (events, _) = READY.split_once(r#"{"exit""#).unwrap();
    let failed = run(&format!("{events}{end}\n{{\"result\":\"ready\"}}\n"));
    // Control characters are gone, and only the first result counts.
    let message = Message::new("Docker failed.");
    assert_eq!(failed.progress, Progress::Failed(message));
    assert_eq!(failed.failed(), None);
    // An unknown result is not a success.
    let later = run(&format!("{events}{{\"result\":\"later\"}}\n"));
    assert_eq!(later.progress, Progress::Failed(None));
}
