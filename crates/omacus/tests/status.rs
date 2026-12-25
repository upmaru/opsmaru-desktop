//! Checks the adapter against the fixture service. No installed Omacus takes part.
mod fixture;

use fixture::{Answer, Fixture, OWNER, Statuses, VERSION};
use observation::{Connection, Freshness, Health, Product, Reason, Stale, Update};
use omacus_observer::{Client, Failure, Status, Trust, observe};
use std::time::{Duration, SystemTime};
use tokio::{
    task::JoinHandle,
    time::{Instant, sleep, timeout},
};

struct Session {
    client: Client,
    updates: async_channel::Receiver<Update>,
    task: JoinHandle<()>,
}

impl Session {
    fn open(fixture: &Fixture) -> Self {
        let trust = Trust {
            peer: OWNER,
            protocols: VERSION..=VERSION,
        };
        let (client, updates, run) = observe("Default".into(), fixture.clone(), trust);
        let task = tokio::spawn(run);
        client.window(true);
        Self {
            client,
            updates,
            task,
        }
    }

    async fn until(&self, connection: Connection) -> Update {
        loop {
            // Time is paused, so a state that never comes fails at once.
            let update = timeout(Duration::from_secs(3600), self.updates.recv())
                .await
                .unwrap_or_else(|_| panic!("never {connection:?}"))
                .unwrap();
            assert_eq!(update.observation.product(), Product::Omacus);
            assert_eq!(update.observation.installation(), "Default");
            assert!(update.access.is_none());
            if update.observation.connection() == connection {
                return update;
            }
        }
    }

    /// Paused time only passes once the adapter has nothing left to do.
    async fn settles(&self) {
        sleep(Duration::from_millis(1)).await;
        while self.updates.try_recv().is_ok() {}
    }

    async fn stays_quiet(&self, fixture: &Fixture) {
        self.settles().await;
        fixture.calls();
        sleep(Duration::from_secs(3600)).await;
        assert!(self.updates.try_recv().is_err());
        assert!(fixture.calls().is_empty());
    }
}

fn status(target: &str, health: Health) -> Result<Status, Failure> {
    Ok(Status {
        target: target.into(),
        health,
    })
}

fn ready(statuses: &Statuses) {
    statuses.send(status("bench", Health::Ready)).unwrap();
}

fn why(update: &Update) -> (Option<Reason>, Option<Stale>) {
    (update.observation.reason(), update.observation.stale())
}

/// When the connection was lost, if it was.
fn lost(update: &Update) -> SystemTime {
    match update.observation.stale() {
        Some(Stale::Lost(at)) => at,
        other => panic!("{other:?}"),
    }
}

fn reading(update: &Update) -> (&str, Health, Freshness) {
    let snapshot = update.observation.snapshot().unwrap();
    assert!(!snapshot.access_history);
    (
        &snapshot.target,
        snapshot.health,
        update.observation.freshness(),
    )
}

#[tokio::test(start_paused = true)]
async fn shows_the_verified_target_and_each_later_health() {
    let fixture = Fixture::default();
    let statuses = fixture.trusted();
    let session = Session::open(&fixture);
    assert_eq!(
        session
            .until(Connection::Connecting)
            .await
            .observation
            .freshness(),
        Freshness::Unavailable
    );
    ready(&statuses);
    for health in [Health::Ready, Health::Failed, Health::Stopped] {
        let live = session.until(Connection::Live).await;
        assert_eq!(reading(&live), ("bench", health, Freshness::Current));
        assert!(live.detail.is_empty());
        assert_eq!(why(&live), (None, None));
        let next = match health {
            Health::Ready => Health::Failed,
            _ => Health::Stopped,
        };
        statuses.send(status("bench", next)).unwrap();
    }
    assert_eq!(fixture.calls()[..3], ["connect", "protocol", "status"]);
}

#[tokio::test(start_paused = true)]
async fn a_missing_service_is_found_once_it_appears() {
    let fixture = Fixture::default();
    let session = Session::open(&fixture);
    let missing = session.until(Connection::Missing).await;
    assert_eq!(missing.detail, "Omacus is not set up on this device");
    assert!(missing.observation.snapshot().is_none());
    session.stays_quiet(&fixture).await;

    let next = fixture.trusted();
    ready(&next);
    fixture.replace();
    session.until(Connection::Live).await;
}

#[tokio::test(start_paused = true)]
async fn an_unreachable_service_is_retried_with_bounded_delays() {
    let fixture = Fixture::default();
    for _ in 0..7 {
        fixture.answer(Answer::Fail(Failure::Closed));
    }
    let started = Instant::now();
    let statuses = fixture.trusted();
    ready(&statuses);
    let session = Session::open(&fixture);
    let offline = session.until(Connection::Offline).await;
    assert_eq!(offline.detail, "Waiting for the Omacus service");
    assert_eq!(why(&offline), (Some(Reason::NoResponse), None));
    session.until(Connection::Live).await;
    assert_eq!(
        started.elapsed().as_secs(),
        1 + 2 + 4 + 8 + 16 + 30 + 30,
        "delays double up to 30 seconds"
    );

    // A verified status starts the delays over.
    let next = fixture.trusted();
    ready(&next);
    let lost = Instant::now();
    drop(statuses);
    session.until(Connection::Stale).await;
    session.until(Connection::Live).await;
    assert_eq!(lost.elapsed().as_secs(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_service_that_never_answers_is_offline() {
    let fixture = Fixture::default();
    fixture.answer(Answer::Silent);
    let started = Instant::now();
    let session = Session::open(&fixture);
    session.until(Connection::Offline).await;
    assert_eq!(started.elapsed().as_secs(), 10);

    // While the next attempt waits, the screen keeps the reason. A change
    // here would be announced again with every retry.
    fixture.answer(Answer::Silent);
    sleep(Duration::from_secs(5)).await;
    assert_eq!(fixture.calls(), ["connect", "connect"]);
    assert!(session.updates.try_recv().is_err());
}

#[tokio::test(start_paused = true)]
async fn an_unexpected_peer_is_never_read() {
    for peer in [Some("another-program"), None] {
        let fixture = Fixture::default();
        let statuses = fixture.accept(peer, Ok(VERSION));
        ready(&statuses);
        let session = Session::open(&fixture);
        let denied = session.until(Connection::Denied).await;
        assert_eq!(
            denied.detail,
            "Another program may be answering in place of the Omacus service"
        );
        assert_eq!(why(&denied), (Some(Reason::NotVerified), None));
        assert!(denied.observation.snapshot().is_none());
        assert_eq!(fixture.calls(), ["connect", "close"]);
        session.stays_quiet(&fixture).await;

        let next = fixture.trusted();
        ready(&next);
        fixture.replace();
        session.until(Connection::Live).await;
    }
}

#[tokio::test(start_paused = true)]
async fn an_unsupported_protocol_is_rejected_before_its_status() {
    for version in [VERSION - 1, VERSION + 1] {
        let fixture = Fixture::default();
        let statuses = fixture.accept(Some(OWNER), Ok(version));
        ready(&statuses);
        let session = Session::open(&fixture);
        let refused = session.until(Connection::Incompatible).await;
        assert_eq!(
            refused.detail,
            "The service uses another protocol version. Update Omacus."
        );
        assert_eq!(why(&refused), (Some(Reason::Version), None));
        assert!(refused.observation.snapshot().is_none());
        assert_eq!(fixture.calls(), ["connect", "protocol", "close"]);
        session.stays_quiet(&fixture).await;
    }
}

#[tokio::test(start_paused = true)]
async fn refusals_and_unreadable_replies_clear_the_status() {
    for (reply, connection, reason) in [
        (Err(Failure::Refused), Connection::Denied, Reason::NotOwner),
        (
            Err(Failure::Malformed),
            Connection::Incompatible,
            Reason::Reply,
        ),
        (
            status(" ", Health::Ready),
            Connection::Incompatible,
            Reason::Reply,
        ),
        (
            status("a\nb", Health::Ready),
            Connection::Incompatible,
            Reason::Reply,
        ),
        (
            status(&"x".repeat(257), Health::Ready),
            Connection::Incompatible,
            Reason::Reply,
        ),
    ] {
        let fixture = Fixture::default();
        let statuses = fixture.trusted();
        ready(&statuses);
        let session = Session::open(&fixture);
        session.until(Connection::Live).await;
        statuses.send(reply).unwrap();
        let ended = session.until(connection).await;
        assert!(ended.observation.snapshot().is_none());
        assert!(!ended.detail.is_empty());
        assert_eq!(why(&ended), (Some(reason), None));
        session.stays_quiet(&fixture).await;
        assert!(statuses.is_closed());
    }
}

#[tokio::test(start_paused = true)]
async fn a_lost_status_stays_stale_until_a_verified_reply() {
    let fixture = Fixture::default();
    let first = fixture.trusted();
    ready(&first);
    let session = Session::open(&fixture);
    session.until(Connection::Live).await;

    first.send(Err(Failure::Closed)).unwrap();
    // The next connection opens but has not sent a status yet.
    let second = fixture.trusted();
    let stale = session.until(Connection::Stale).await;
    assert_eq!(reading(&stale), ("bench", Health::Ready, Freshness::Stale));
    assert_eq!(stale.observation.reason(), Some(Reason::NoResponse));
    lost(&stale);
    sleep(Duration::from_secs(2)).await;
    assert!(second.send(status("bench", Health::Starting)).is_ok());
    // The first connection is gone, so a late status cannot arrive from it.
    assert!(first.send(status("bench", Health::Failed)).is_err());
    let live = session.until(Connection::Live).await;
    assert_eq!(
        reading(&live),
        ("bench", Health::Starting, Freshness::Current)
    );

    // An untrusted program at the same endpoint clears it instead.
    drop(second);
    fixture.accept(Some("another-program"), Ok(VERSION));
    let denied = session.until(Connection::Denied).await;
    assert!(denied.observation.snapshot().is_none());
}

#[tokio::test(start_paused = true)]
async fn another_target_appears_only_after_the_old_one_is_cleared() {
    let fixture = Fixture::default();
    let statuses = fixture.trusted();
    ready(&statuses);
    let session = Session::open(&fixture);
    session.until(Connection::Live).await;

    statuses.send(status("other", Health::Failed)).unwrap();
    let cleared = session.until(Connection::Connecting).await;
    assert_eq!(cleared.detail, "The service changed its target");
    assert!(cleared.observation.snapshot().is_none());
    assert!(statuses.is_closed());

    fixture.calls();
    let next = fixture.trusted();
    next.send(status("other", Health::Failed)).unwrap();
    let live = session.until(Connection::Live).await;
    assert_eq!(
        reading(&live),
        ("other", Health::Failed, Freshness::Current)
    );
    assert_eq!(fixture.calls()[..3], ["connect", "protocol", "status"]);
}

#[tokio::test(start_paused = true)]
async fn a_replaced_endpoint_is_verified_again() {
    let fixture = Fixture::default();
    let first = fixture.trusted();
    ready(&first);
    let session = Session::open(&fixture);
    session.until(Connection::Live).await;

    fixture.accept(Some("another-program"), Ok(VERSION));
    fixture.replace();
    session.until(Connection::Denied).await;
    assert!(first.is_closed());
}

#[tokio::test(start_paused = true)]
async fn a_status_from_a_replaced_endpoint_is_never_shown() {
    let fixture = Fixture::default();
    let old = fixture.trusted();
    let next = fixture.trusted();
    let session = Session::open(&fixture);
    // Both are waiting when the adapter looks again. The replacement has not
    // answered, so an accepted status would stay on screen.
    session.settles().await;
    ready(&old);
    fixture.replace();
    sleep(Duration::from_millis(1)).await;
    assert!(old.is_closed());
    while let Ok(update) = session.updates.try_recv() {
        assert!(update.observation.snapshot().is_none());
    }
    next.send(status("bench", Health::Starting)).unwrap();
    session.until(Connection::Live).await;

    // The same for a later status, and for a change while connecting.
    let third = fixture.trusted();
    ready(&third);
    let fourth = fixture.trusted();
    fixture.replace_while_connecting();
    next.send(status("bench", Health::Failed)).unwrap();
    fixture.replace();
    let stale = session.until(Connection::Stale).await;
    assert_eq!(reading(&stale).1, Health::Starting);
    sleep(Duration::from_millis(1)).await;
    assert!(next.is_closed() && third.is_closed());
    assert!(session.updates.try_recv().is_err());
    fourth.send(status("bench", Health::Stopped)).unwrap();
    let live = session.until(Connection::Live).await;
    assert_eq!(reading(&live).1, Health::Stopped);
}

#[tokio::test(start_paused = true)]
async fn only_a_visible_window_holds_a_connection() {
    let fixture = Fixture::default();
    let first = fixture.trusted();
    ready(&first);
    let session = Session::open(&fixture);
    session.until(Connection::Live).await;

    session.client.window(false);
    session.until(Connection::Stale).await;
    assert!(first.is_closed());
    session.stays_quiet(&fixture).await;

    let second = fixture.trusted();
    session.client.window(true);
    session.settles().await;
    assert_eq!(fixture.calls(), ["connect", "protocol", "status"]);
    ready(&second);
    session.until(Connection::Live).await;

    // Quitting closes the connection and nothing else.
    drop(session.client);
    session.task.await.unwrap();
    assert!(second.is_closed());
}

#[tokio::test(start_paused = true)]
async fn a_connection_is_lost_only_when_an_attempt_fails() {
    let fixture = Fixture::default();
    let first = fixture.trusted();
    ready(&first);
    let session = Session::open(&fixture);
    session.until(Connection::Live).await;

    // This client closes the connection itself, twice: for a hidden window
    // and for another endpoint. Nothing is lost while the next look lasts.
    session.client.window(false);
    let hidden = session.until(Connection::Stale).await;
    assert_eq!(why(&hidden), (None, Some(Stale::Rechecking)));
    let second = fixture.trusted();
    session.client.window(true);
    session.settles().await;
    ready(&second);
    session.until(Connection::Live).await;
    fixture.answer(Answer::Silent);
    fixture.replace();
    let replaced = session.until(Connection::Stale).await;
    assert_eq!(why(&replaced), (None, Some(Stale::Rechecking)));
    let failed = session.until(Connection::Stale).await;
    assert_eq!(failed.observation.reason(), Some(Reason::NoResponse));
    let at = lost(&failed);

    // Failed retries for another reason keep the time.
    fixture.answer(Answer::Fail(Failure::Stopped));
    fixture.replace();
    let retried = session.until(Connection::Stale).await;
    assert_eq!(lost(&retried), at);
    assert_eq!(retried.observation.reason(), Some(Reason::NotRunning));
    fixture.answer(Answer::Fail(Failure::Closed));
    fixture.replace();
    let retried = session.until(Connection::Stale).await;
    assert_eq!(retried.observation.reason(), Some(Reason::NoResponse));
    assert_eq!(lost(&retried), at);

    // So does hiding the window, because the connection was lost before.
    fixture.answer(Answer::Silent);
    fixture.replace();
    session.settles().await;
    session.client.window(false);
    let hidden = session.until(Connection::Stale).await;
    assert_eq!(lost(&hidden), at);

    let last = fixture.trusted();
    ready(&last);
    session.client.window(true);
    let live = session.until(Connection::Live).await;
    assert_eq!(why(&live), (None, None));
}

#[tokio::test(start_paused = true)]
async fn quitting_ends_every_wait() {
    for answer in [
        None,
        Some(Answer::Silent),
        Some(Answer::Fail(Failure::Closed)),
    ] {
        let fixture = Fixture::default();
        if let Some(answer) = answer {
            fixture.answer(answer);
        }
        let session = Session::open(&fixture);
        session.settles().await;
        let quit = Instant::now();
        drop(session.client);
        session.task.await.unwrap();
        assert_eq!(quit.elapsed(), Duration::ZERO);
    }
}
