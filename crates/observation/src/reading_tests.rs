use super::*;
use std::time::{Duration, UNIX_EPOCH};

fn process(pid: u64, parent: u64) -> Process {
    Process {
        pid,
        parent,
        name: format!("p{pid}"),
        state: "S".into(),
        started_at: Some(1_700_000_000 + pid as i64),
        cpu_seconds: 0.5,
        memory: 4096,
        details: Details::default(),
    }
}

fn reading(processes: Vec<Process>) -> Reading {
    let total = processes.len() as u64;
    Reading::new(processes, total, vec![], Resources::default())
}

/// PID, level and the parent's PID of each row.
fn shape(reading: &Reading) -> Vec<(u64, usize, Option<u64>)> {
    let rows = reading.rows();
    rows.iter()
        .enumerate()
        .map(|(index, row)| {
            assert!(row.parent.is_none_or(|parent| parent < index));
            let parent = row.parent.map(|parent| &rows[parent]);
            assert_eq!(row.level, parent.map_or(0, |parent| parent.level + 1));
            (row.process.pid, row.level, parent.map(|p| p.process.pid))
        })
        .collect()
}

#[test]
fn processes_are_below_their_parent_in_pid_order() {
    let given = [(30, 1), (12, 10), (1, 0), (10, 1), (11, 10), (40, 12)];
    let tree = reading(given.map(|(pid, parent)| process(pid, parent)).into());
    assert_eq!(
        shape(&tree),
        [
            (1, 0, None),
            (10, 1, Some(1)),
            (11, 2, Some(10)),
            (12, 2, Some(10)),
            (40, 3, Some(12)),
            (30, 1, Some(1)),
        ]
    );
}

#[test]
fn a_process_without_a_listed_parent_is_a_root() {
    let given = [(5, 0), (7, 99), (8, 7), (9, 9)];
    let tree = reading(given.map(|(pid, parent)| process(pid, parent)).into());
    assert_eq!(
        shape(&tree),
        [(5, 0, None), (7, 0, None), (8, 1, Some(7)), (9, 0, None)]
    );
}

#[test]
fn a_parent_loop_breaks_at_its_lowest_pid() {
    // 3 hangs from the loop of 10, 11 and 12. 20 and 21 are another one.
    let given = [(3, 11), (10, 12), (11, 10), (12, 11), (20, 21), (21, 20)];
    let tree = reading(given.map(|(pid, parent)| process(pid, parent)).into());
    assert_eq!(
        shape(&tree),
        [
            (10, 0, None),
            (11, 1, Some(10)),
            (3, 2, Some(11)),
            (12, 2, Some(11)),
            (20, 0, None),
            (21, 1, Some(20)),
        ]
    );
}

#[test]
fn a_repeated_pid_is_listed_each_time() {
    let mut again = process(2, 1);
    again.started_at = Some(5);
    let tree = reading(vec![process(1, 0), process(2, 1), again, process(3, 2)]);
    assert_eq!(
        shape(&tree),
        [
            (1, 0, None),
            (2, 1, Some(1)),
            (3, 2, Some(2)),
            (2, 1, Some(1))
        ]
    );
}

#[test]
fn deep_and_wide_trees_keep_every_process() {
    for parent in [|pid: u64| pid - 1, |_| 1, |pid| pid / 2] {
        let count = PROCESS_LIMIT as u64;
        let tree = reading((1..=count).map(|pid| process(pid, parent(pid))).collect());
        let mut pids: Vec<_> = shape(&tree).iter().map(|row| row.0).collect();
        pids.sort_unstable();
        assert_eq!(pids, (1..=count).collect::<Vec<_>>());
    }
    let deepest = reading((1..=4096).map(|pid| process(pid, pid - 1)).collect());
    assert_eq!(deepest.rows().last().unwrap().level, 4095);
}

#[test]
fn processes_past_the_limit_are_counted() {
    let many = |count: u64| (1..=count).map(|pid| process(pid, 1)).collect::<Vec<_>>();
    let tree = Reading::new(many(4096), 5210, vec![], Resources::default());
    assert_eq!((tree.rows().len(), tree.total()), (4096, 5210));
    // Whatever the server lists or counts.
    let tree = Reading::new(many(5000), 3, vec![], Resources::default());
    assert_eq!((tree.rows().len(), tree.total()), (4096, 5000));
}

#[test]
fn a_name_has_no_unsafe_characters() {
    let mut odd = process(1, 0);
    odd.name = "a\u{202E}b\u{200B}\n\u{1b}[1m".into();
    odd.state = "S\u{7}".into();
    let reading = reading(vec![odd]);
    let shown = &reading.rows()[0].process;
    assert_eq!((&*shown.name, &*shown.state), ("ab[1m", "S"));
}

#[test]
fn a_reused_pid_is_another_process() {
    let before = reading(vec![process(1, 0), process(7, 1)]);
    let key = before.rows()[1].process.key();
    let mut next = process(7, 1);
    next.started_at = Some(1_800_000_000);
    let after = reading(vec![process(1, 0), next]);
    assert!(before.find(key).is_some() && after.find(key).is_none());
}

#[test]
fn figures_that_are_missing_stay_missing() {
    let empty = reading(vec![]);
    assert_eq!((empty.total(), empty.started_at()), (0, None));
    assert_eq!(empty.resources().memory_used(), None);
    let mut resources = Resources {
        memory_total: Some(100),
        ..Resources::default()
    };
    assert_eq!(resources.memory_used(), None);
    resources.memory_available = Some(40);
    assert_eq!(resources.memory_used(), Some(60));
    resources.memory_available = Some(400);
    assert_eq!(resources.memory_used(), None);

    // The start of process 1, not of the lowest PID or the machine.
    assert_eq!(reading(vec![process(2, 0)]).started_at(), None);
    let tree = reading(vec![process(2, 1), process(1, 0)]);
    assert_eq!(tree.started_at(), Some(1_700_000_001));
}

#[test]
fn the_first_addresses_are_kept_with_the_number_of_others() {
    let address = |n: usize| Address {
        address: format!("192.0.2.{n}"),
        interface: None,
    };
    for (given, kept, more) in [(0, 0, 0), (8, 8, 0), (11, 8, 3)] {
        let addresses = (0..given).map(address).collect();
        let reading = Reading::new(vec![], 0, addresses, Resources::default());
        assert_eq!(
            (reading.addresses().len(), reading.more_addresses()),
            (kept, more)
        );
    }
}

fn details(arguments: &[&str]) -> Details {
    Details::new(
        arguments.iter().map(|a| a.to_string()).collect(),
        Some("/srv/token=example-one".into()),
    )
}

#[test]
fn a_command_line_at_the_limit_may_be_cut() {
    // "app" and the second argument, each with the byte that ends it.
    assert!(!details(&["app", &"x".repeat(4090)]).may_be_cut());
    assert!(details(&["app", &"x".repeat(4091)]).may_be_cut());
    // Bytes count, not characters, and only at that length is an unfinished
    // token recognized.
    assert!(details(&["app", &"é".repeat(2046)]).may_be_cut());
    let filler = "x".repeat(4096 - "app".len() - "ghp_exam".len() - 2);
    assert!(details(&["app", &filler, "ghp_exam"]).command().hides());
    assert!(!details(&["app", "ghp_exam"]).command().hides());
    assert!(!Details::default().may_be_cut());
}

#[test]
fn details_give_hidden_and_full_text() {
    let given = details(&["app", "--token", "example\u{200B}-one\n"]);
    assert_eq!(given.command().text(), "app --token ••••••");
    assert_eq!(given.full_command(), "app --token \"example-one \"");
    assert_eq!(given.directory().unwrap().text(), "/srv/token=••••••");
    assert_eq!(given.full_directory().unwrap(), "/srv/token=example-one");
    assert!(Details::default().directory().is_none());
}

#[test]
fn nothing_about_a_process_is_printed() {
    let mut secret = process(1, 0);
    secret.name = "MARKER".into();
    secret.state = "MARKER".into();
    secret.details = Details::new(vec!["MARKER".into()], Some("MARKER".into()));
    let mut visit = Visit::new(("default".into(), "web".into()));
    let report = Report::Reading(reading(vec![secret.clone()]));
    let mut printed = format!("{secret:?} {:?} {report:?}", secret.details);
    visit.report(report, UNIX_EPOCH);
    let shown = visit.snapshot();
    printed += &format!(
        "{visit:?} {shown:?} {:?}",
        shown.reading.as_ref().unwrap().rows()
    );
    assert!(!printed.contains("MARKER"), "{printed}");
}

// The states of one visit.

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

fn list(status: &str) -> Roster {
    let mut roster = Roster::default();
    let named = |name: &str, status: &str| Instance {
        project: "default".into(),
        name: name.into(),
        kind: "container".into(),
        status: status.into(),
        image: None,
    };
    roster.complete(vec![named("db", "Running"), named("web", status)]);
    roster
}

fn without() -> Roster {
    let mut roster = list("Running");
    roster.remove(&[("default".into(), "web".into())]);
    roster
}

fn outdated(why: Outdated) -> Roster {
    let mut roster = list("Running");
    roster.outdated(why);
    roster
}

fn some() -> Report {
    Report::Reading(reading(vec![process(1, 0)]))
}

fn opened(status: &str) -> Visit {
    let mut visit = Visit::new(("default".into(), "web".into()));
    assert_eq!(visit.snapshot().state, ReadingState::Waiting);
    visit.follow(&list(status), at(1));
    visit
}

/// A visit with a live reading.
fn live() -> Visit {
    let mut visit = opened("Running");
    visit.report(some(), at(2));
    let shown = visit.snapshot();
    assert_eq!((shown.state, shown.since), (ReadingState::Live, None));
    assert!(shown.reading.is_some());
    visit
}

fn check(visit: &Visit, state: ReadingState, reading: bool) {
    let shown = visit.snapshot();
    assert_eq!((shown.state, shown.reading.is_some()), (state, reading));
}

#[test]
fn each_answer_has_its_state_and_keeps_or_clears_the_reading() {
    use ReadingState::{BadName, NoShell, NotCurrent, Waiting};
    for (report, state, kept) in [
        (Report::NotRunning, Waiting, false),
        (Report::NotListed, Waiting, false),
        (Report::NoShell, NoShell, false),
        (Report::BadName, BadName, false),
        (Report::AgentSilent, NotCurrent(Missing::AgentSilent), true),
        (Report::TooLarge, NotCurrent(Missing::TooLarge), true),
        (Report::Busy, NotCurrent(Missing::Busy), true),
        (Report::Lost, NotCurrent(Missing::Interrupted), true),
        (Report::Unavailable, NotCurrent(Missing::Interrupted), true),
        (
            Report::Incompatible,
            NotCurrent(Missing::Incompatible),
            true,
        ),
        // The list is still open, so only this reading ended.
        (Report::Closed, NotCurrent(Missing::Interrupted), true),
        (Report::Pending, NotCurrent(Missing::Interrupted), true),
        (Report::Refused, NotCurrent(Missing::Interrupted), false),
    ] {
        let mut visit = live();
        visit.report(report.clone(), at(3));
        check(&visit, state, kept);
        assert_eq!(visit.snapshot().since, kept.then(|| at(3)), "{report:?}");
        // Only a new reading makes it current.
        visit.report(some(), at(9));
        check(&visit, ReadingState::Live, true);
        assert_eq!(visit.snapshot().since, None);
        // Without an earlier reading there is nothing to keep.
        let mut visit = opened("Running");
        visit.report(report.clone(), at(3));
        let state = if report == Report::Pending {
            Waiting
        } else {
            state
        };
        check(&visit, state, false);
        assert_eq!(visit.snapshot().since, None);
    }
}

#[test]
fn a_reading_stays_the_last_known_until_a_new_one_arrives() {
    let mut visit = live();
    visit.report(Report::Lost, at(10));
    visit.report(Report::Pending, at(20));
    visit.report(Report::AgentSilent, at(30));
    visit.report(Report::Pending, at(40));
    check(&visit, ReadingState::NotCurrent(Missing::AgentSilent), true);
    // The time is when it stopped being current, not when the reason changed.
    assert_eq!(visit.snapshot().since, Some(at(10)));
}

#[test]
fn time_alone_never_makes_a_reading_old() {
    let mut visit = live();
    visit.follow(&list("Running"), at(1_000_000));
    check(&visit, ReadingState::Live, true);
    assert_eq!(visit.snapshot().since, None);
}

#[test]
fn incus_is_closed_only_if_the_list_says_so_too() {
    let closed = ReadingState::NotCurrent(Missing::Closed);
    let mut visit = live();
    visit.report(Report::Closed, at(3));
    check(&visit, ReadingState::NotCurrent(Missing::Interrupted), true);
    visit.follow(&outdated(Outdated::Closed), at(4));
    check(&visit, closed, true);
    visit.follow(&list("Running"), at(5));
    check(&visit, ReadingState::NotCurrent(Missing::Interrupted), true);
    // The list alone ends no reading, whichever comes first.
    let mut visit = live();
    visit.follow(&outdated(Outdated::Closed), at(3));
    check(&visit, ReadingState::Live, true);
    assert!(!visit.snapshot().listed);
    visit.report(Report::Closed, at(4));
    check(&visit, closed, true);
}

#[test]
fn a_stopped_instance_never_shows_processes() {
    for status in ["Stopped", "Frozen", ""] {
        let mut visit = live();
        visit.follow(&list(status), at(3));
        check(&visit, ReadingState::NotRunning, false);
        assert_eq!(visit.snapshot().instance.unwrap().status, status);
        visit.report(Report::NotRunning, at(4));
        check(&visit, ReadingState::NotRunning, false);
        // After the start, the server says so again until it reads.
        visit.follow(&list("Running"), at(5));
        check(&visit, ReadingState::Waiting, false);
        visit.report(Report::NotRunning, at(6));
        check(&visit, ReadingState::Waiting, false);
        visit.report(some(), at(7));
        check(&visit, ReadingState::Live, true);
    }
    // Without a current list, the server's own answer is the best there is.
    let mut visit = live();
    visit.follow(&outdated(Outdated::Interrupted), at(3));
    visit.report(Report::NotRunning, at(4));
    check(&visit, ReadingState::NotRunning, false);
}

#[test]
fn an_answer_about_one_run_does_not_hold_for_the_next() {
    let restarted = |report| {
        let mut visit = live();
        visit.report(report, at(3));
        visit.follow(&list("Stopped"), at(4));
        check(&visit, ReadingState::NotRunning, false);
        visit.follow(&list("Running"), at(5));
        visit.snapshot().state
    };
    assert_eq!(restarted(Report::NoShell), ReadingState::Waiting);
    assert_eq!(restarted(Report::AgentSilent), ReadingState::Waiting);
    assert_eq!(
        restarted(Report::Incompatible),
        ReadingState::NotCurrent(Missing::Incompatible)
    );
}

#[test]
fn a_reported_removal_is_final() {
    let mut visit = live();
    visit.follow(&without(), at(3));
    check(&visit, ReadingState::Gone, false);
    assert!(visit.is_gone() && !visit.is_listed());
    // The view still says which instance it was.
    assert_eq!(visit.snapshot().instance.unwrap().name, "web");
    // Neither a new instance with the name nor a hidden window changes that.
    visit.follow(&list("Running"), at(4));
    visit.report(some(), at(5));
    check(&visit, ReadingState::Gone, false);
    visit.hide();
    visit.follow(&list("Running"), at(6));
    check(&visit, ReadingState::Gone, false);
}

#[test]
fn a_list_that_is_not_current_removes_nothing() {
    let mut visit = live();
    let mut empty = Roster::default();
    empty.outdated(Outdated::Interrupted);
    visit.follow(&empty, at(3));
    check(&visit, ReadingState::Live, true);
}

#[test]
fn a_hidden_visit_drops_the_reading() {
    let mut visit = live();
    visit.hide();
    check(&visit, ReadingState::Waiting, false);
    assert!(!visit.is_listed());
    visit.follow(&list("Running"), at(4));
    check(&visit, ReadingState::Waiting, false);
}

#[test]
fn without_a_list_the_view_says_why_nothing_is_read() {
    for (why, state) in [
        (Outdated::Closed, Missing::Closed),
        (Outdated::Incompatible, Missing::Incompatible),
        (Outdated::Unavailable, Missing::Interrupted),
        (Outdated::Interrupted, Missing::Interrupted),
        (Outdated::TooLarge, Missing::Interrupted),
    ] {
        let mut visit = Visit::new(("default".into(), "web".into()));
        visit.follow(&outdated(why), at(1));
        check(&visit, ReadingState::NotCurrent(state), false);
    }
}
