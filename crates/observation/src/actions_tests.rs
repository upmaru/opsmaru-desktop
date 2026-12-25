use super::*;
use std::time::Duration;

const RUNNING: &str = "Running";
const STOPPED: &str = "Stopped";

fn instance(project: &str, name: &str, status: &str) -> Instance {
    Instance {
        project: project.into(),
        name: name.into(),
        kind: "container".into(),
        status: status.into(),
        image: None,
    }
}

fn web() -> InstanceKey {
    ("default".into(), "web".into())
}

fn list(status: &str) -> Roster {
    let mut roster = Roster::default();
    roster.complete(vec![
        instance("default", "web", status),
        instance("other", "web", RUNNING),
    ]);
    roster
}

fn subject(status: &str) -> Subject {
    Subject {
        kind: "container".into(),
        status: status.into(),
        created: SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        uuid: Some("0f0e".into()),
        temporary: false,
        saved_memory: false,
    }
}

/// An action the owner confirmed for `web`.
fn running(action: Action) -> Actions {
    let status = if action == Action::Start {
        STOPPED
    } else {
        RUNNING
    };
    let mut actions = Actions::default();
    assert!(actions.ask(1, web(), action, &list(status)));
    actions.checked(Ok(subject(status)));
    assert!(actions.confirm(1).is_some());
    actions
}

fn asked(actions: &Actions) -> &AskState {
    &actions.ask.as_ref().unwrap().state
}

fn outcome(actions: &Actions) -> Option<&Outcome> {
    actions.run.as_ref().unwrap().outcome.as_ref()
}

#[test]
fn each_status_offers_what_incus_can_do() {
    use Action::{Restart, Start, Stop};
    for (status, expected) in [
        (STOPPED, Ok(&[Start][..])),
        (RUNNING, Ok(&[Stop, Restart][..])),
        ("Ready", Ok(&[Stop, Restart][..])),
        ("Frozen", Err(Withheld::Paused)),
        ("Error", Err(Withheld::Failed)),
        ("Starting", Err(Withheld::Changing)),
        ("Stopping", Err(Withheld::Changing)),
        ("Aborting", Err(Withheld::Changing)),
        ("Freezing", Err(Withheld::Changing)),
        ("Thawed", Err(Withheld::Changing)),
        ("", Err(Withheld::UnknownStatus)),
        ("running", Err(Withheld::UnknownStatus)),
        ("Reticulating", Err(Withheld::UnknownStatus)),
    ] {
        for kind in ["container", "virtual-machine"] {
            let mut instance = instance("default", "web", status);
            instance.kind = kind.into();
            assert_eq!(offered(&instance, InstanceState::Current), expected);
        }
    }
    let mut unknown = instance("default", "web", RUNNING);
    unknown.kind = "micro-vm".into();
    let withheld = offered(&unknown, InstanceState::Current);
    assert_eq!(withheld, Err(Withheld::UnknownKind));
}

#[test]
fn a_list_that_is_not_current_offers_nothing() {
    let web = instance("default", "web", RUNNING);
    for why in [
        Outdated::Closed,
        Outdated::Unavailable,
        Outdated::Interrupted,
        Outdated::Incompatible,
        Outdated::TooLarge,
    ] {
        let withheld = offered(&web, InstanceState::NotCurrent(why));
        assert_eq!(withheld, Err(Withheld::NotCurrent(Some(why))));
    }
    for state in [
        InstanceState::NotConnected,
        InstanceState::Connecting,
        InstanceState::Removed,
        InstanceState::Waiting,
    ] {
        assert_eq!(offered(&web, state), Err(Withheld::NotCurrent(None)));
    }
}

#[test]
fn only_the_two_docker_projects_are_left_to_docker() {
    for project in ["macus-docker", "macus-containers"] {
        for status in [RUNNING, STOPPED, "Frozen", ""] {
            let engine = instance(project, "docker-engine", status);
            for state in [
                InstanceState::Current,
                InstanceState::NotCurrent(Outdated::Interrupted),
            ] {
                assert_eq!(offered(&engine, state), Err(Withheld::Docker));
            }
        }
        // Not even a request that skips the page is accepted.
        let mut roster = Roster::default();
        roster.complete(vec![instance(project, "docker-engine", RUNNING)]);
        let key = (project.into(), "docker-engine".into());
        let mut actions = Actions::default();
        assert!(!actions.ask(1, key, Action::Stop, &roster));
        assert_eq!(asked(&actions), &AskState::Blocked(Blocked::NotOffered));
    }
    for project in [
        "macus",
        "docker",
        "macus-docker-2",
        "my-macus-docker",
        "Macus-Docker",
        "macus-container",
        "macus_containers",
        "macus-containers ",
    ] {
        let mine = instance(project, "docker-engine", RUNNING);
        assert!(offered(&mine, InstanceState::Current).is_ok(), "{project}");
    }
}

#[test]
fn a_confirmation_is_carried_out_once() {
    let mut actions = Actions::default();
    assert!(actions.ask(7, web(), Action::Stop, &list(RUNNING)));
    assert_eq!(asked(&actions), &AskState::Checking);
    assert_eq!(actions.confirm(7), None, "nothing was read yet");
    actions.checked(Ok(subject(RUNNING)));
    assert_eq!(asked(&actions), &AskState::Ready(subject(RUNNING)));
    assert_eq!(actions.confirm(6), None, "another confirmation");
    let run = actions.confirm(7).unwrap();
    assert_eq!((run.key, run.action), (web(), Action::Stop));
    assert_eq!(actions.confirm(7), None);
    assert!(actions.is_running() && actions.ask.is_none());

    // Until it ends there is no other action, on any instance.
    let other = ("other".into(), "web".into());
    assert!(!actions.ask(8, other, Action::Stop, &list(RUNNING)));
    assert_eq!(asked(&actions), &AskState::Blocked(Blocked::Busy));
    actions.finish(Outcome::Done);
    actions.finish(Outcome::Failed(None));
    assert_eq!(outcome(&actions), Some(&Outcome::Done));
    assert!(actions.ask(9, web(), Action::Start, &list(STOPPED)));
}

#[test]
fn a_temporary_instance_starts_but_never_stops() {
    for (action, status, expected) in [
        (Action::Stop, RUNNING, false),
        (Action::Restart, RUNNING, false),
        (Action::Start, STOPPED, true),
    ] {
        let mut temporary = subject(status);
        temporary.temporary = true;
        let mut actions = Actions::default();
        assert!(actions.ask(1, web(), action, &list(status)));
        actions.checked(Ok(temporary.clone()));
        let state = match expected {
            true => AskState::Ready(temporary),
            false => AskState::Blocked(Blocked::Temporary),
        };
        assert_eq!(asked(&actions), &state);
        assert_eq!(actions.confirm(1).is_some(), expected);
    }
}

#[test]
fn a_blocked_confirmation_stays_blocked() {
    let interrupted = {
        let mut roster = list(RUNNING);
        roster.outdated(Outdated::Interrupted);
        roster
    };
    let removed = {
        let mut roster = list(RUNNING);
        roster.remove(&[web()]);
        roster
    };
    for (roster, why) in [
        (interrupted, Blocked::NotCurrent),
        (Roster::default(), Blocked::NotCurrent),
        (removed, Blocked::Gone),
        (list(STOPPED), Blocked::Status),
        (list("Frozen"), Blocked::Status),
    ] {
        for read in [false, true] {
            let mut actions = Actions::default();
            assert!(actions.ask(1, web(), Action::Stop, &list(RUNNING)));
            if read {
                actions.checked(Ok(subject(RUNNING)));
            }
            actions.follow(&list(RUNNING));
            actions.follow(&roster);
            assert_eq!(asked(&actions), &AskState::Blocked(why));
            // A later reason does not replace the first.
            for later in [Roster::default(), list("Frozen")] {
                actions.follow(&later);
                assert_eq!(asked(&actions), &AskState::Blocked(why));
            }
            // The old name returns, and a late answer arrives.
            actions.follow(&list(RUNNING));
            actions.checked(Ok(subject(RUNNING)));
            actions.lose(Blocked::AccessRemoved, None);
            assert_eq!(asked(&actions), &AskState::Blocked(why));
            // The owner may have confirmed what they saw before.
            assert_eq!(actions.confirm(1), None);
            actions.leave();
            let result = read.then_some(Outcome::NotSent(why));
            assert_eq!(actions.run.and_then(|run| run.outcome), result);
        }
        // Nor is it opened from such a list.
        assert!(!Actions::default().ask(1, web(), Action::Stop, &roster));
    }
}

#[test]
fn the_first_read_must_fit_the_action() {
    for (answer, why) in [
        (Ok(subject(STOPPED)), Blocked::Status),
        (Ok(subject("Frozen")), Blocked::Status),
        (Err(Blocked::Gone), Blocked::Gone),
        (Err(Blocked::Unreadable), Blocked::Unreadable),
    ] {
        let mut actions = Actions::default();
        assert!(actions.ask(1, web(), Action::Restart, &list(RUNNING)));
        actions.checked(answer);
        assert_eq!(asked(&actions), &AskState::Blocked(why));
    }
}

#[test]
fn anything_but_the_status_makes_it_another_instance() {
    let before = subject(RUNNING);
    let changed = |change: fn(&mut Subject)| {
        let mut now = subject(RUNNING);
        change(&mut now);
        before.still(&now, Action::Stop)
    };
    assert_eq!(changed(|_| {}), Ok(()));
    assert_eq!(changed(|now| now.status = "Ready".into()), Ok(()));
    let status = changed(|now| now.status = STOPPED.into());
    assert_eq!(status, Err(Blocked::Status));
    for change in [
        (|now| now.uuid = Some("other".into())) as fn(&mut Subject),
        |now| now.uuid = None,
        |now| now.created += Duration::from_nanos(1000),
        |now| now.kind = "virtual-machine".into(),
        |now| now.temporary = true,
        |now| now.saved_memory = true,
    ] {
        assert_eq!(changed(change), Err(Blocked::Replaced));
    }
}

#[test]
fn a_start_changes_what_an_instance_says_about_itself() {
    let mut new = subject(STOPPED);
    new.uuid = None;
    new.saved_memory = true;
    assert!(new.became(&subject(RUNNING)));
    assert!(!subject(RUNNING).became(&new));
    let mut later = subject(RUNNING);
    later.created += Duration::from_secs(1);
    assert!(!new.became(&later));
}

#[test]
fn force_follows_only_a_clean_attempt_that_ran_out_of_time() {
    for (clean, forced) in [
        (Action::Stop, Action::ForceStop),
        (Action::Restart, Action::ForceRestart),
    ] {
        let mut actions = running(clean);
        actions.finish(Outcome::OutOfTime { force: true });
        // It matches what was tried, on the same instance.
        let other = if forced == Action::ForceStop {
            Action::ForceRestart
        } else {
            Action::ForceStop
        };
        let elsewhere = ("other".into(), "web".into());
        assert!(!actions.ask(2, web(), other, &list(RUNNING)));
        assert!(!actions.ask(2, elsewhere, forced, &list(RUNNING)));
        assert_eq!(asked(&actions), &AskState::Blocked(Blocked::NotOffered));

        assert!(actions.ask(3, web(), forced, &list(RUNNING)));
        let mut replaced = subject(RUNNING);
        replaced.uuid = Some("another".into());
        actions.checked(Ok(replaced));
        assert_eq!(asked(&actions), &AskState::Blocked(Blocked::Replaced));

        actions.dismiss();
        assert!(actions.ask(4, web(), forced, &list(RUNNING)));
        actions.checked(Ok(subject(RUNNING)));
        assert_eq!(actions.confirm(4).unwrap().action, forced);
        // A forced action that fails is not offered again.
        actions.finish(Outcome::OutOfTime { force: true });
        assert_eq!(
            outcome(&actions),
            Some(&Outcome::OutOfTime { force: false })
        );
    }
    for other in [
        Outcome::Done,
        Outcome::Failed(None),
        Outcome::NotSent(Blocked::Unreadable),
        Outcome::OutOfTime { force: false },
        Outcome::Unknown {
            accepted: true,
            status: None,
        },
    ] {
        let mut actions = running(Action::Stop);
        actions.finish(other);
        assert!(!actions.ask(2, web(), Action::ForceStop, &list(RUNNING)));
    }
    let mut actions = Actions::default();
    assert!(!actions.ask(1, web(), Action::ForceStop, &list(RUNNING)));
    let mut actions = running(Action::Start);
    actions.finish(Outcome::OutOfTime { force: true });
    assert_eq!(
        outcome(&actions),
        Some(&Outcome::OutOfTime { force: false })
    );
}

#[test]
fn the_offer_to_force_ends_with_what_it_was_for() {
    let offer = || {
        let mut actions = running(Action::Stop);
        actions.finish(Outcome::OutOfTime { force: true });
        actions
    };
    let ended = Some(&Outcome::OutOfTime { force: false });
    let mut actions = offer();
    actions.follow(&list(RUNNING));
    // A list that is not current says nothing about the instance.
    actions.follow(&Roster::default());
    assert_ne!(outcome(&actions), ended);
    actions.follow(&list(STOPPED));
    assert_eq!(outcome(&actions), ended);
    actions.follow(&list(RUNNING));
    assert_eq!(outcome(&actions), ended);

    let mut actions = offer();
    let mut roster = list(RUNNING);
    roster.remove(&[web()]);
    actions.follow(&roster);
    assert_eq!(outcome(&actions), ended);

    let mut actions = offer();
    actions.leave();
    assert_eq!(outcome(&actions), ended);

    let mut actions = offer();
    actions.lose(Blocked::OtherInstallation, None);
    assert_eq!(outcome(&actions), ended);

    // The owner left before the time was over.
    let mut actions = running(Action::Stop);
    actions.leave();
    assert!(actions.is_running());
    actions.finish(Outcome::OutOfTime { force: true });
    assert_eq!(outcome(&actions), ended);
}

#[test]
fn losing_access_ends_an_action_as_far_as_it_got() {
    let why = Blocked::AccessRemoved;
    for (sent, expected) in [
        (None, Outcome::NotSent(why)),
        (
            Some(false),
            Outcome::Unknown {
                accepted: false,
                status: None,
            },
        ),
        (
            Some(true),
            Outcome::Unknown {
                accepted: true,
                status: None,
            },
        ),
    ] {
        let mut actions = running(Action::Stop);
        actions.lose(why, sent);
        assert_eq!(outcome(&actions), Some(&expected));
        // A result that was known stays.
        actions.lose(why, None);
        assert_eq!(outcome(&actions), Some(&expected));
    }
}

#[test]
fn another_installation_keeps_its_instances_apart() {
    let why = Blocked::OtherInstallation;
    // A result from before stays, and says where it belongs.
    let mut actions = running(Action::Stop);
    actions.finish(Outcome::Done);
    actions.lose(Blocked::AccessRemoved, None);
    assert!(!actions.run.as_ref().unwrap().elsewhere);
    actions.lose(why, None);
    assert_eq!(outcome(&actions), Some(&Outcome::Done));
    assert!(actions.run.as_ref().unwrap().elsewhere);
    // So does an action that this ends.
    let mut actions = running(Action::Stop);
    actions.lose(why, Some(true));
    assert!(actions.run.as_ref().unwrap().elsewhere);
    // The next action is of the new installation.
    assert!(actions.ask(2, web(), Action::Stop, &list(RUNNING)));
    actions.checked(Ok(subject(RUNNING)));
    assert!(!actions.confirm(2).unwrap().elsewhere);
    actions.finish(Outcome::Done);
    // A late confirmation belongs to the old one, whatever came first.
    assert!(actions.ask(3, web(), Action::Stop, &list(RUNNING)));
    actions.checked(Ok(subject(RUNNING)));
    actions.follow(&Roster::default());
    actions.lose(why, None);
    assert_eq!(asked(&actions), &AskState::Blocked(why));
    assert_eq!(actions.confirm(3), None);
    assert_eq!(outcome(&actions), Some(&Outcome::NotSent(why)));
    assert!(actions.run.as_ref().unwrap().elsewhere);
}

#[test]
fn messages_are_short_clean_and_never_printed_by_accident() {
    let text = "Failed\r\n\tstarting \u{1b}[31m\u{202e}\"/var/lib/x\"\u{200b} ";
    let message = Message::new(text).unwrap();
    assert_eq!(message.text(), "Failed   starting [31m\"/var/lib/x\"");
    let failed = Outcome::Failed(Some(message));
    assert_eq!(format!("{failed:?}"), "Failed(Some(Message(hidden)))");
    for empty in ["", " \n", "\u{200b}\u{7}"] {
        assert_eq!(Message::new(empty), None);
    }
    let exact = "é".repeat(MESSAGE_LIMIT);
    assert_eq!(Message::new(&exact).unwrap().text(), exact);
    let cut = Message::new(&format!("{exact}é")).unwrap();
    assert_eq!(cut.text(), format!("{exact}…"));
}
