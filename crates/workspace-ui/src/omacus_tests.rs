use super::Situation;
use jiff::{ZonedDateTime, civil::date, tz::TimeZone};
use observation::{
    Connection, Event, Health, Observation, PROTOCOL, Product, Reason, Snapshot, Stale,
};
use std::time::SystemTime;

/// Two hours ahead of UTC, so a time in the wrong zone is noticed.
pub(super) fn local(day: i8, hour: i8, minute: i8) -> ZonedDateTime {
    let zone = TimeZone::posix("<+02>-2").unwrap();
    date(2026, 12, day)
        .at(hour, minute, 0, 0)
        .to_zoned_datetime(zone)
        .unwrap()
}

pub(super) fn instant(at: &ZonedDateTime) -> SystemTime {
    at.timestamp().try_into().unwrap()
}

pub(super) fn status(health: Health) -> Event {
    Event::Authenticated(Snapshot {
        principal: "omacus-owner".into(),
        target: "exos-example-1".into(),
        protocol: PROTOCOL,
        health,
        access_history: false,
    })
}

/// Each event ends one attempt, all at 14:02 local time.
pub(super) fn after(events: Vec<Event>) -> Observation {
    let mut obs = Observation::new(Product::Omacus, "Default");
    for event in events {
        let generation = obs.begin();
        assert!(obs.apply_at(&generation, event, instant(&local(24, 14, 2))));
    }
    obs
}

/// Every situation as the plan words it.
pub(super) fn rows() -> Vec<(Observation, &'static str, &'static str, &'static str)> {
    let mut connecting = Observation::new(Product::Omacus, "Default");
    connecting.begin();
    vec![
        (
            after(vec![status(Health::Ready)]),
            "Omacus is ready",
            "The service can reach ExOS.",
            "Ready",
        ),
        (
            after(vec![status(Health::Starting)]),
            "Omacus is starting",
            "The service is running but hasn't finished checking ExOS.",
            "Starting",
        ),
        (
            after(vec![status(Health::Failed)]),
            "Omacus can't reach ExOS",
            "The service is running but can't serve requests. Its log has the reason.",
            "Failed",
        ),
        (
            connecting,
            "Connecting to Omacus",
            "Nothing has been verified yet.",
            "Connecting",
        ),
        (
            after(vec![status(Health::Ready), Event::Rechecking]),
            "Checking Omacus again",
            "This is the last known status.",
            "Connecting",
        ),
        (
            after(vec![
                status(Health::Ready),
                Event::Ended(Reason::NoResponse),
            ]),
            "Omacus isn't answering",
            "The connection was lost at 14:02. This is the last known status, and the app keeps trying.",
            "Not answering",
        ),
        (
            after(vec![Event::Ended(Reason::NotRunning)]),
            "Omacus isn't running",
            "Nothing is listening on this computer. This app keeps checking.",
            "Offline",
        ),
        (
            after(vec![Event::Ended(Reason::NoResponse)]),
            "Omacus isn't responding",
            "The service didn't answer in time. This app keeps trying.",
            "Offline",
        ),
        (
            after(vec![Event::Missing]),
            "Omacus isn't set up",
            "This computer has no Omacus service. Set it up first, then this app connects.",
            "Not set up",
        ),
        (
            after(vec![Event::Ended(Reason::NotOwner)]),
            "No access to Omacus",
            "This account isn't its owner.",
            "No access",
        ),
        (
            after(vec![Event::Ended(Reason::NotVerified)]),
            "Omacus can't be verified",
            "Another program may be answering in its place. Nothing was read from it.",
            "Not verified",
        ),
        (
            after(vec![Event::Ended(Reason::Version)]),
            "Omacus and this app don't match",
            "They use different versions of the connection. Update both.",
            "Incompatible",
        ),
        (
            after(vec![Event::Ended(Reason::Reply)]),
            "Omacus sent an unreadable reply",
            "Nothing from it is shown. Check for updates.",
            "Incompatible",
        ),
        (
            Observation::new(Product::Omacus, "Default"),
            "This build can't connect to Omacus",
            "Nothing on this computer has been checked.",
            "Not checked",
        ),
    ]
}

#[test]
fn each_situation_has_the_planned_words() {
    let now = local(24, 15, 30);
    let rows = rows();
    for (i, (obs, heading, sentence, word)) in rows.iter().enumerate() {
        let situation = Situation::of(obs);
        assert_eq!(situation.heading(), *heading);
        assert_eq!(situation.sentence(&now), *sentence);
        assert_eq!(situation.word(), *word);
        assert!(
            rows[..i]
                .iter()
                .all(|(o, ..)| Situation::of(o) != situation)
        );
    }
}

/// The client knows nothing about agents, waiting requests or running work.
#[test]
fn no_words_claim_what_the_service_does_not_report() {
    let now = local(24, 15, 30);
    for (obs, ..) in rows() {
        let situation = Situation::of(&obs);
        let text = format!(
            "{} {} {}",
            situation.heading(),
            situation.sentence(&now),
            situation.word()
        )
        .to_lowercase();
        // The one thing said about requests is that none can be served.
        let text = text.replace("can't serve requests", "");
        for claim in [
            "agent",
            "request",
            "work",
            "approv",
            "permission",
            "waiting",
            "quiet",
            "needs you",
            "instance",
            "project",
            "healthy",
        ] {
            assert!(!text.contains(claim), "{claim}: {text}");
        }
    }
}

/// The shared model allows more than the Omacus contract can produce. None of
/// it may look ready.
#[test]
fn what_the_contract_cannot_report_still_has_words() {
    use Situation::*;
    for (events, connection, situation) in [
        (vec![Event::Offline], Connection::Offline, NoResponse),
        (vec![Event::Denied], Connection::Denied, NotVerified),
        (
            vec![Event::Incompatible],
            Connection::Incompatible,
            Unreadable,
        ),
        (vec![Event::Outdated], Connection::Outdated, Unreadable),
        (vec![status(Health::Stopped)], Connection::Live, Unreadable),
        (
            vec![status(Health::Stopped), Event::Offline],
            Connection::Stale,
            Unreadable,
        ),
    ] {
        let obs = after(events);
        assert_eq!(obs.connection(), connection);
        assert_eq!(Situation::of(&obs), situation);
    }
    // Every health reads the same once the connection is lost, or while the
    // client looks again.
    for health in [Health::Ready, Health::Starting, Health::Failed] {
        for (end, stale) in [
            (Event::Rechecking, Checking),
            (Event::Offline, Lost(instant(&local(24, 14, 2)))),
            (
                Event::Ended(Reason::NotRunning),
                Lost(instant(&local(24, 14, 2))),
            ),
        ] {
            let obs = after(vec![status(health), end]);
            assert_eq!(obs.connection(), Connection::Stale);
            assert_eq!(Situation::of(&obs), stale);
        }
    }
}

#[test]
fn a_loss_on_another_day_names_the_day() {
    let obs = after(vec![status(Health::Ready), Event::Offline]);
    assert!(matches!(obs.stale(), Some(Stale::Lost(_))));
    let lost = Situation::of(&obs);
    // 14:02 on the 24th here is 12:02 in UTC.
    for (now, expected) in [
        (local(24, 23, 59), "lost at 14:02."),
        (local(25, 0, 0), "lost on 24 December 2026 at 14:02."),
        // The clock was set back.
        (local(23, 12, 0), "lost on 24 December 2026 at 14:02."),
    ] {
        let sentence = lost.sentence(&now);
        assert!(sentence.contains(expected), "{sentence}");
    }
    // The local day counts, not the day in UTC.
    let midnight = Situation::Lost(instant(&local(25, 0, 30)));
    let sentence = midnight.sentence(&local(25, 9, 0));
    assert!(sentence.contains("lost at 00:30."), "{sentence}");
}
