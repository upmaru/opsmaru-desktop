use super::*;
use observation::{Message, setup::Event};
use std::time::UNIX_EPOCH;

const SIZE: u64 = 824_000_000;

fn event(stage: Stage, state: StepState, elapsed: u64) -> Event {
    Event {
        stage,
        state,
        elapsed,
        bytes: None,
        phase: None,
    }
}

/// A whole first run, one change after the other.
fn changes() -> Vec<Event> {
    let ends = [1, 79, 80, 82, 88, 91, 166, 168];
    let mut begin = 0;
    let mut changes = Vec::new();
    for (stage, end) in Stage::ALL.into_iter().zip(ends) {
        changes.push(event(stage, StepState::Active, begin));
        if stage == Stage::Download {
            changes.extend((1..=9).map(|part| Event {
                bytes: Some((SIZE * part / 9, SIZE)),
                ..event(stage, StepState::Active, 1 + part * 7)
            }));
        }
        changes.push(event(stage, StepState::Done, end));
        begin = end;
    }
    changes
}

#[test]
fn the_estimate_goes_from_nothing_to_everything() {
    let mut run = Run::new("a".into(), UNIX_EPOCH);
    let first = estimate(&run, 0, Some(SIZE));
    assert_eq!(first.done, 0.);
    // The size from the plan counts until the run reports its own.
    assert!(first.left.unwrap() > estimate(&run, 0, Some(SIZE / 8)).left.unwrap());
    let mut last = 0.;
    for change in changes() {
        run.record(change);
        let now = estimate(&run, change.elapsed, Some(SIZE));
        assert!(now.done >= last, "{change:?}");
        assert!(now.done <= 1. && now.left.unwrap() >= 0.);
        last = now.done;
    }
    assert_eq!(last, 1.);
    run.progress = Progress::Ready;
    let ready = estimate(&run, 170, None);
    assert_eq!((ready.done, ready.left), (1., None));
}

#[test]
fn a_step_that_takes_long_keeps_some_time_left() {
    let mut run = Run::new("a".into(), UNIX_EPOCH);
    for stage in &Stage::ALL[..6] {
        run.record(event(*stage, StepState::AlreadyDone, 0));
    }
    run.record(event(Stage::FirstBoot, StepState::Active, 0));
    let at = |now| estimate(&run, now, None);
    let left = |now| at(now).left.unwrap();
    assert!(left(10) > left(60));
    assert!(left(600) > left(100), "it grows rather than reach zero");
    let mut last = 0.;
    for now in (0..5000).step_by(50) {
        assert!(at(now).done >= last && at(now).done < 1. && left(now) > 1.);
        last = at(now).done;
    }
}

#[test]
fn a_download_that_stands_still_has_no_time_left() {
    let mut run = Run::new("a".into(), UNIX_EPOCH);
    let report = |elapsed, done| Event {
        bytes: Some((done, SIZE)),
        ..event(Stage::Download, StepState::Active, elapsed)
    };
    run.record(report(0, 0));
    assert!(estimate(&run, 3, None).left.is_some(), "it only began");
    assert_eq!(estimate(&run, 60, None).left, None);
    run.record(report(61, SIZE / 2));
    run.record(report(66, SIZE / 2 + 60_000_000));
    assert!(estimate(&run, 66, None).left.is_some());
    assert_eq!(estimate(&run, 300, None).left, None);
    // All bytes are there. What follows does not depend on the network.
    run.record(report(301, SIZE));
    assert!(estimate(&run, 330, None).left.is_some());
}

#[test]
fn a_run_that_ended_has_no_time_left() {
    let mut run = Run::new("a".into(), UNIX_EPOCH);
    run.record(event(Stage::Checks, StepState::Done, 1));
    run.record(event(Stage::Services, StepState::Failed, 5));
    run.progress = Progress::Failed(Message::new("No."));
    assert_eq!(estimate(&run, 5, None).left, None);
}

#[test]
fn numbers_in_words() {
    for (seconds, text) in [
        (0., "Less than a minute left"),
        (59.9, "Less than a minute left"),
        (60., "About 1 minute left"),
        (89., "About 1 minute left"),
        (91., "About 2 minutes left"),
        (600., "About 10 minutes left"),
    ] {
        assert_eq!(time_left(seconds), text);
    }
    for (seconds, text) in [
        (0, "0 s"),
        (59, "59 s"),
        (60, "1 min"),
        (78, "1 min 18 s"),
        (3661, "61 min 1 s"),
    ] {
        assert_eq!(duration(seconds), text);
    }
    for (bytes, text) in [
        (0, "0 KB"),
        (999_999, "999 KB"),
        (1_000_000, "1 MB"),
        (824_000_000, "824 MB"),
        (999_499_999, "999 MB"),
        (999_500_000, "1.0 GB"),
        (1_540_000_000, "1.5 GB"),
    ] {
        assert_eq!(size(bytes), text);
    }
    assert_eq!(memory(8192), "8 GB");
    assert_eq!(memory(1536), "1.5 GB");
}
