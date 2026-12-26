use super::*;
use StepState::*;

fn run() -> Run {
    Run::new("one".into(), SystemTime::UNIX_EPOCH)
}

fn event(stage: Stage, state: StepState, elapsed: u64) -> Event {
    Event {
        stage,
        state,
        elapsed,
        bytes: None,
        phase: None,
    }
}

fn download(run: &mut Run, elapsed: u64, done: u64) {
    run.record(Event {
        bytes: Some((done, 1000)),
        ..event(Stage::Download, Active, elapsed)
    });
}

fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

#[test]
fn a_step_is_timed_from_its_first_report_to_its_last() {
    let mut run = run();
    run.record(event(Stage::Services, Active, 5));
    run.record(event(Stage::Services, Active, 7));
    assert_eq!(run.step(Stage::Services).seconds(20), Some(15));
    run.record(event(Stage::Services, Done, 9));
    assert_eq!(run.step(Stage::Services).seconds(20), Some(4));
    // Only its end was reported.
    run.record(event(Stage::Machine, Done, 9));
    assert_eq!(run.step(Stage::Machine).seconds(20), None);
    assert_eq!(run.active(), None);
}

#[test]
fn a_run_that_goes_on_counts_by_the_clock() {
    let mut run = run();
    run.record(event(Stage::Checks, Active, 4));
    assert_eq!(run.elapsed(at(90)), 90);
    // The clock was set back.
    assert_eq!(run.elapsed(at(2)), 4);
    run.progress = Progress::Failed(None);
    assert_eq!(run.elapsed(at(90)), 4);
}

#[test]
fn readiness_begins_after_the_first_boot() {
    let mut run = run();
    run.record(event(Stage::FirstBoot, Active, 10));
    run.record(event(Stage::Readiness, Active, 10));
    assert_eq!(run.step(Stage::Readiness).state, Pending);
    assert_eq!(run.active(), Some(Stage::FirstBoot));
    run.record(event(Stage::FirstBoot, Done, 80));
    assert_eq!(run.active(), Some(Stage::Readiness));
    run.record(event(Stage::Readiness, Done, 83));
    assert_eq!(run.step(Stage::Readiness).seconds(99), Some(3));
}

#[test]
fn the_phase_stays_until_another_is_reported() {
    let mut run = run();
    for (phase, elapsed) in [(Some(Phase::Storage), 1), (None, 2)] {
        run.record(Event {
            phase,
            ..event(Stage::FirstBoot, Active, elapsed)
        });
        assert_eq!(run.step(Stage::FirstBoot).phase, Some(Phase::Storage));
    }
    run.record(event(Stage::FirstBoot, Done, 3));
    assert_eq!(run.step(Stage::FirstBoot).phase, None);
}

#[test]
fn speed_is_measured_over_the_last_seconds() {
    let mut run = run();
    download(&mut run, 0, 0);
    let speed = |run: &Run, now| run.step(Stage::Download).bytes.unwrap().speed(now);
    assert_eq!(speed(&run, 0), None);
    for second in 1..=10 {
        download(&mut run, second, second * 10);
    }
    assert_eq!(speed(&run, 10), Some(10));
    // It becomes five times as fast. The first seconds no longer count.
    for second in 11..=30 {
        download(&mut run, second, 100 + (second - 10) * 40);
    }
    assert_eq!(speed(&run, 30), Some(40));
    // Nothing arrives any more.
    assert_eq!(speed(&run, 40), Some(20));
    assert_eq!(speed(&run, 41), None);
}

#[test]
fn a_download_can_start_over_and_never_exceeds_its_size() {
    let mut run = run();
    download(&mut run, 1, 0);
    download(&mut run, 5, 800);
    download(&mut run, 6, 100);
    let bytes = run.step(Stage::Download).bytes.unwrap();
    assert_eq!((bytes.done, bytes.speed(6)), (100, None));
    download(&mut run, 8, 5000);
    let bytes = run.step(Stage::Download).bytes.unwrap();
    assert!(bytes.is_complete());
    assert_eq!(bytes.speed(8), Some(450));
    // The end does not repeat the size.
    run.record(event(Stage::Download, Failed, 9));
    assert_eq!(run.step(Stage::Download).bytes.map(|b| b.done), Some(1000));
}

#[test]
fn times_never_run_backwards() {
    let mut run = run();
    download(&mut run, 9, 10);
    download(&mut run, 3, 20);
    assert_eq!(run.step(Stage::Download).seconds(9), Some(0));
    assert_eq!(run.step(Stage::Download).bytes.unwrap().speed(10), Some(10));
}

#[test]
fn a_run_that_vanishes_failed_only_if_a_step_did() {
    let mut run = run();
    run.record(event(Stage::FirstBoot, Active, 3));
    let mut failed = run.clone();
    run.vanish();
    assert_eq!(run.progress, Progress::Interrupted(None));
    failed.record(event(Stage::FirstBoot, Failed, 4));
    failed.vanish();
    assert_eq!(failed.progress, Progress::Failed(None));
    assert_eq!(failed.failed(), Some(Stage::FirstBoot));
    // A result stays.
    run.progress = Progress::Ready;
    run.vanish();
    assert_eq!(run.progress, Progress::Ready);
}

#[test]
fn a_run_without_success_comes_before_an_endpoint() {
    let run = |progress| {
        let mut run = Run::new("run".into(), SystemTime::UNIX_EPOCH);
        run.progress = progress;
        Some(run)
    };
    for (progress, unfinished) in [
        (None, false),
        (Some(Progress::Ready), false),
        (Some(Progress::Going), true),
        (Some(Progress::Failed(None)), true),
        (Some(Progress::Interrupted(None)), true),
    ] {
        for published in [false, true] {
            let run = progress.clone().and_then(run);
            let standing = Standing { run, published };
            assert_eq!(standing.unfinished().is_some(), unfinished);
            assert_eq!(standing.is_fresh(), !unfinished && !published);
        }
    }
}

#[test]
fn a_first_report_beyond_the_total_has_no_speed() {
    let mut bytes = Bytes::new(110, 100, 0);
    assert_eq!((bytes.done, bytes.speed(1)), (100, None));
    bytes.report(120, 100, 5);
    assert_eq!((bytes.done, bytes.speed(5)), (100, None));
}
