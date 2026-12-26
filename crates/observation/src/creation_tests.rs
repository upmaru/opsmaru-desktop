use super::*;
use crate::{Blocked, Instance, NoShell, Outdated, Roster};
use std::sync::Arc;

fn instance(project: &str, name: &str) -> Instance {
    Instance {
        project: project.into(),
        name: name.into(),
        kind: "container".into(),
        status: "Running".into(),
        image: None,
    }
}

fn list(rows: &[(&str, &str)]) -> Instances {
    Instances {
        state: InstanceState::Current,
        rows: rows.iter().map(|(p, n)| Arc::new(instance(p, n))).collect(),
        ..Default::default()
    }
}

fn facts() -> Facts {
    Facts {
        machines: true,
        defaults: Defaults {
            root_disk: true,
            ..Default::default()
        },
        free: 32 * GIB,
    }
}

fn order(name: &str) -> Order {
    Order {
        name: InstanceName::new(name).unwrap(),
        kind: InstanceKind::Container,
        image: Image::Debian,
    }
}

/// An open form with these facts.
fn form(facts: Facts) -> Creations {
    let mut creations = Creations::default();
    creations.open(1);
    creations.checked(Some(facts));
    creations
}

fn ticket(creations: &Creations) -> u64 {
    creations.form.as_ref().unwrap().ticket
}

/// A form that was sent.
fn sent() -> Creations {
    let mut creations = form(facts());
    assert!(creations.send(ticket(&creations), order("debian"), &list(&[])));
    creations
}

fn outcome(creations: &Creations) -> Option<CreationOutcome> {
    creations.run.as_ref().unwrap().outcome.clone()
}

#[test]
fn each_image_has_its_types() {
    use InstanceKind::{Container, Machine};
    let offered = Image::ALL.map(|image| {
        let types = (image.offered_as(Container), image.offered_as(Machine));
        (image.title(), types)
    });
    assert_eq!(
        offered,
        [
            ("Debian 13", (true, true)),
            ("Ubuntu 26.04 LTS", (true, true)),
            ("Alpine 3.25", (true, false)),
        ]
    );
    // What a new form starts with.
    assert_eq!(
        (Image::default(), InstanceKind::default()),
        (Image::Debian, Container)
    );
    let size = |disk, cpus, memory| InstanceSize { disk, cpus, memory };
    assert_eq!(Container.size(), size(5, None, None));
    assert_eq!(Machine.size(), size(10, Some(2), Some(1)));
    assert_eq!(Container.size().disk_bytes(), 5_368_709_120);
    assert_eq!(IMAGE_SERVER, "images.linuxcontainers.org");
}

#[test]
fn the_suggested_name_is_free() {
    let free = |image, rows: &[(&str, &str)]| InstanceName::free(image, &list(rows)).0;
    assert_eq!(free(Image::Debian, &[]), "debian");
    assert_eq!(free(Image::Ubuntu, &[("default", "debian")]), "ubuntu");
    assert_eq!(free(Image::Alpine, &[("default", "alpine")]), "alpine-2");
    // The same name in another project is not in the way.
    assert_eq!(free(Image::Debian, &[("team", "debian")]), "debian");
    let names: Vec<_> = (2..200).map(|n| format!("debian-{n}")).collect();
    let mut many: Vec<_> = names.iter().map(|name| ("default", &name[..])).collect();
    many.push(("default", "debian"));
    assert_eq!(free(Image::Debian, &many), "debian-200");
    many.retain(|(_, name)| *name != "debian-7");
    assert_eq!(free(Image::Debian, &many), "debian-7");
    // Every suggestion is a name that the form accepts.
    for image in Image::ALL {
        assert!(InstanceName::new(image.base()).is_ok());
        assert!(InstanceName::new(&format!("{}-10000", image.base())).is_ok());
    }
}

/// The rule of Incus 7.0.2, `shared/validate.IsHostname`.
fn incus_accepts(name: &str) -> bool {
    (1..=63).contains(&name.len())
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name.parse::<u64>().is_err()
        && name.bytes().all(|b| b == b'-' || b.is_ascii_alphanumeric())
}

#[test]
fn a_name_is_one_that_incus_accepts() {
    let longest = "a".repeat(63);
    for name in ["a", "z9", "a-b", "a--b", "debian-2", "a1-2-3b", &longest] {
        assert_eq!(InstanceName::new(name).unwrap().text(), name);
        assert!(incus_accepts(name), "{name}");
    }
    let long = "a".repeat(64);
    for (name, why) in [
        ("", NameProblem::Empty),
        ("Debian", NameProblem::Capital),
        ("debiaN", NameProblem::Capital),
        ("Éa", NameProblem::Capital),
        ("1a", NameProblem::Start),
        ("123", NameProblem::Start),
        ("-a", NameProblem::Start),
        ("-", NameProblem::Start),
        ("a-", NameProblem::End),
        (" a", NameProblem::Character),
        ("a b", NameProblem::Character),
        ("a\n", NameProblem::Character),
        ("a.b", NameProblem::Character),
        ("a_b", NameProblem::Character),
        ("a/b", NameProblem::Character),
        ("a?b", NameProblem::Character),
        ("é", NameProblem::Character),
        ("a\u{202e}b", NameProblem::Character),
        (&long, NameProblem::TooLong),
    ] {
        assert_eq!(InstanceName::new(name), Err(why), "{name:?}");
    }
    assert_eq!(
        InstanceName::new("a").unwrap().key(),
        ("default".into(), "a".into())
    );
}

#[test]
fn the_form_says_what_stands_in_the_way() {
    let ready = form(facts());
    let empty = list(&[]);
    assert_eq!(ready.obstacle(&order("debian"), &empty), None);

    // The list and access.
    for (state, why) in [
        (InstanceState::Waiting, Obstacle::NotCurrent),
        (
            InstanceState::NotCurrent(Outdated::Interrupted),
            Obstacle::NotCurrent,
        ),
        (InstanceState::NotConnected, Obstacle::NoAccess),
        (InstanceState::Removed, Obstacle::NoAccess),
        (InstanceState::Connecting, Obstacle::NoAccess),
    ] {
        let list = Instances {
            state,
            ..Default::default()
        };
        assert_eq!(ready.obstacle(&order("debian"), &list), Some(why));
    }

    // What Macus says.
    let mut waiting = Creations::default();
    assert_eq!(
        waiting.obstacle(&order("a"), &empty),
        Some(Obstacle::Reading)
    );
    waiting.open(1);
    assert_eq!(
        waiting.obstacle(&order("a"), &empty),
        Some(Obstacle::Reading)
    );
    waiting.checked(None);
    assert_eq!(
        waiting.obstacle(&order("a"), &empty),
        Some(Obstacle::Unread)
    );

    let with = |change: fn(&mut Facts)| {
        let mut facts = facts();
        change(&mut facts);
        form(facts)
    };
    let machine = |image| Order {
        kind: InstanceKind::Machine,
        image,
        ..order("vm")
    };
    let no_disk = with(|facts| facts.defaults.root_disk = false);
    assert_eq!(
        no_disk.obstacle(&order("a"), &empty),
        Some(Obstacle::NoRootDisk)
    );
    let no_machines = with(|facts| facts.machines = false);
    assert_eq!(no_machines.obstacle(&order("a"), &empty), None);
    assert_eq!(
        no_machines.obstacle(&machine(Image::Debian), &empty),
        Some(Obstacle::NoMachines)
    );
    assert_eq!(ready.obstacle(&machine(Image::Debian), &empty), None);
    assert_eq!(
        ready.obstacle(&machine(Image::Alpine), &empty),
        Some(Obstacle::ContainerOnly)
    );

    // The name, only in the same project.
    let names = list(&[("default", "web"), ("team", "db")]);
    assert_eq!(ready.obstacle(&order("web"), &names), Some(Obstacle::Taken));
    assert_eq!(ready.obstacle(&order("db"), &names), None);
}

#[test]
fn space_is_enough_at_the_exact_size() {
    for (kind, size) in [(InstanceKind::Container, 5), (InstanceKind::Machine, 10)] {
        let needed = size * GIB;
        let with = |free| Facts { free, ..facts() };
        assert_eq!(with(needed).lack(kind), None);
        let free = needed - 1;
        let lack = with(free).lack(kind);
        assert_eq!(lack, Some(Obstacle::NoSpace { free, needed }));
    }
}

#[test]
fn a_ticket_works_once() {
    let mut creations = form(facts());
    let first = ticket(&creations);
    assert!(!creations.send(first + 1, order("a"), &list(&[])));
    assert!(creations.run.is_none());
    assert!(creations.send(first, order("a"), &list(&[])));
    // A double click, and one after the result.
    assert!(!creations.send(first, order("a"), &list(&[])));
    creations.finish(CreationOutcome::Refused(None));
    assert!(!creations.send(first, order("a"), &list(&[])));
    let second = ticket(&creations);
    assert_ne!(first, second);
    assert!(creations.send(second, order("a"), &list(&[])));
    // Another form does not start over.
    creations.open(2);
    assert!(![first, second].contains(&ticket(&creations)));
}

#[test]
fn what_stands_in_the_way_is_the_result_of_the_click() {
    let mut creations = form(facts());
    let taken = list(&[("default", "web")]);
    assert!(!creations.send(ticket(&creations), order("web"), &taken));
    let why = Unsent::Obstacle(Obstacle::Taken);
    assert_eq!(outcome(&creations), Some(CreationOutcome::NotSent(why)));
    assert!(!creations.is_running());
    // Without a form nothing can be sent at all.
    let last = ticket(&creations);
    creations.close();
    assert!(!creations.send(last, order("web"), &list(&[])));
}

#[test]
fn one_creation_at_a_time() {
    let mut creations = sent();
    creations.advance(CreationStage::Preparing);
    creations.open(2);
    creations.checked(Some(facts()));
    let run = creations.run.clone();
    assert_eq!(
        creations.obstacle(&order("web"), &list(&[])),
        Some(Obstacle::Busy)
    );
    assert!(!creations.send(ticket(&creations), order("web"), &list(&[])));
    assert_eq!(creations.run, run);
    creations.finish(CreationOutcome::Done);
    // The other form is still there.
    assert!(creations.send(ticket(&creations), order("web"), &list(&[])));
}

#[test]
fn the_form_stays_until_macus_can_have_the_request() {
    let mut creations = sent();
    creations.advance(CreationStage::Sending);
    assert!(creations.form.is_some());
    for (stage, stays) in [
        (CreationStage::Sending, true),
        (CreationStage::Preparing, false),
        (CreationStage::FindingOut, false),
    ] {
        let mut creations = sent();
        creations.advance(stage);
        assert_eq!(creations.form.is_some(), stays);
    }
    for (outcome, stays) in [
        (CreationOutcome::NotSent(Unsent::NoConnection), true),
        (CreationOutcome::Refused(None), true),
        (CreationOutcome::Unknown, false),
        (CreationOutcome::NotFound, false),
    ] {
        let mut creations = sent();
        creations.finish(outcome);
        assert_eq!(creations.form.is_some(), stays);
    }
    // Leaving does not change what was sent, and nothing opens again.
    creations.close();
    creations.finish(CreationOutcome::Refused(None));
    assert!(creations.form.is_none());
    // A result comes once.
    creations.finish(CreationOutcome::Done);
    creations.advance(CreationStage::Creating);
    assert_eq!(outcome(&creations), Some(CreationOutcome::Refused(None)));
}

#[test]
fn a_failed_check_can_be_repeated() {
    let mut creations = Creations::default();
    assert!(!creations.check());
    creations.open(1);
    assert!(!creations.check());
    creations.checked(None);
    let before = ticket(&creations);
    assert!(creations.check());
    assert_eq!(creations.form.as_ref().unwrap().facts, FormFacts::Reading);
    assert_eq!(ticket(&creations), before);
    creations.checked(Some(facts()));
    assert!(!creations.check());
}

#[test]
fn losing_access_keeps_the_form_and_another_installation_closes_it() {
    for (sent, expected) in [
        (true, CreationOutcome::Unknown),
        (
            false,
            CreationOutcome::NotSent(Unsent::Obstacle(Obstacle::NoAccess)),
        ),
    ] {
        let mut creations = self::sent();
        creations.lose_access(sent);
        assert_eq!(outcome(&creations), Some(expected));
        assert!(!creations.run.as_ref().unwrap().elsewhere);
    }
    let mut waiting = Creations::default();
    waiting.open(1);
    waiting.lose_access(false);
    assert_eq!(waiting.form.as_ref().unwrap().facts, FormFacts::Failed);
    let mut open = form(facts());
    open.lose_access(false);
    assert_eq!(open, form(facts()));

    for (sent, expected) in [
        (true, CreationOutcome::Unknown),
        (false, CreationOutcome::NotSent(Unsent::OtherInstallation)),
    ] {
        let mut creations = self::sent();
        creations.move_away(sent);
        assert_eq!(outcome(&creations), Some(expected));
        assert!(creations.form.is_none());
        assert!(creations.run.unwrap().elsewhere);
    }
    // A result that was there before belongs to the other installation too.
    let mut done = self::sent();
    done.finish(CreationOutcome::Done);
    done.move_away(false);
    let run = done.run.unwrap();
    assert_eq!(
        (run.outcome, run.elsewhere),
        (Some(CreationOutcome::Done), true)
    );
}

#[test]
fn a_new_instance_is_left_alone_until_the_end() {
    let mut creations = sent();
    assert_eq!(creations.making(), None);
    let key = order("debian").name.key();
    for stage in [
        CreationStage::Sending,
        CreationStage::Preparing,
        CreationStage::Creating,
        CreationStage::FindingOut,
    ] {
        creations.advance(stage);
        assert_eq!(creations.making().as_ref(), Some(&key));
    }

    let mut roster = Roster::default();
    roster.complete(vec![
        instance("default", "debian"),
        instance("default", "web"),
        instance("team", "debian"),
    ]);
    roster.making(creations.making());
    let web = ("default".to_owned(), "web".to_owned());
    assert_eq!(roster.shell(&key), Err(NoShell::Creating));
    assert_eq!(roster.shell(&web), Ok(()));
    let shown = roster.snapshot();
    let held: Vec<_> = shown.rows.iter().map(|row| shown.is_making(row)).collect();
    assert_eq!(held, [true, false, false]);
    let mut actions = crate::Actions::default();
    assert!(!actions.ask(1, key.clone(), crate::Action::Stop, &roster));
    let blocked = crate::AskState::Blocked(Blocked::Creating);
    assert_eq!(actions.ask.as_ref().unwrap().state, blocked);
    // Another instance can be stopped meanwhile.
    assert!(actions.ask(2, web, crate::Action::Stop, &roster));

    creations.finish(CreationOutcome::Done);
    roster.making(creations.making());
    assert_eq!(roster.shell(&key), Ok(()));
}
