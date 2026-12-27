//! Pure state for a single selected installation. Adapters authenticate their own
//! transport and translate product responses into this internal contract.

use std::{
    sync::{Arc, OnceLock},
    time::SystemTime,
};

mod actions;
mod agents;
mod creation;
mod instances;
pub mod pairing;
mod reading;
mod redaction;
pub mod setup;
mod shell;
pub use actions::*;
pub use agents::{Agent, AgentRow};
pub use creation::*;
pub use instances::*;
pub use reading::*;
pub use redaction::{Masked, redact};
pub use shell::*;

/// Internal observation schema version, independent of product wire protocols.
pub const PROTOCOL: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Product {
    Macus,
    Omacus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    Ready,
    Starting,
    Stopped,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connection {
    Unsupported,
    Connecting,
    Missing,
    Offline,
    Denied,
    Incompatible,
    /// The service runs, but its version does not offer observation.
    Outdated,
    Live,
    Stale,
}

/// Why there is no connection, from an adapter that can tell. Each reason
/// belongs to one connection state. The view owns the words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Offline. The service is set up, but nothing listens.
    NotRunning,
    /// Offline. The service did not answer in time, or the connection ended.
    NoResponse,
    /// Denied. The service refused this account.
    NotOwner,
    /// Denied. The other end may not be the service.
    NotVerified,
    /// Incompatible. The service speaks another version.
    Version,
    /// Incompatible. A reply does not follow the contract.
    Reply,
}

/// Why the retained snapshot is stale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stale {
    /// The client ended the connection itself, and its next attempt has not
    /// ended yet.
    Rechecking,
    /// The connection was lost at this time, by this computer's clock.
    Lost(SystemTime),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freshness {
    Unavailable,
    Current,
    Stale,
}

/// The open page. Adapters read what it shows, and what every page shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    /// The first page.
    #[default]
    Now,
    Map,
    /// A project, or an instance in it.
    Instances,
    History,
}

/// A complete observation. The principal and target must be verified identifiers.
/// Never pass credentials or raw transport errors to the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub principal: String,
    pub target: String,
    pub protocol: u16,
    pub health: Health,
    pub access_history: bool,
}

#[derive(Debug)]
pub enum Event {
    Missing,
    Offline,
    Denied,
    Incompatible,
    Outdated,
    /// The connection or the attempt ended for this reason. The events above
    /// say the same without one.
    Ended(Reason),
    /// The client ended the connection itself and will look again.
    Rechecking,
    Authenticated(Snapshot),
}

/// Opaque identity for one attempt. Capture it when scheduling work. A delayed
/// reply keeps the allocation alive, so even independent workspaces cannot
/// accidentally accept each other's replies.
#[derive(Debug, Clone)]
pub struct Generation(Arc<()>);

#[derive(Debug, Clone)]
pub struct Observation {
    product: Product,
    installation: String,
    active: Option<Generation>,
    connection: Connection,
    reason: Option<Reason>,
    snapshot: Option<Snapshot>,
    /// Only set while the snapshot is retained without a connection.
    lost: Option<SystemTime>,
}

impl Observation {
    pub fn new(product: Product, installation: impl Into<String>) -> Self {
        Self {
            product,
            installation: installation.into(),
            active: None,
            connection: Connection::Unsupported,
            reason: None,
            snapshot: None,
            lost: None,
        }
    }

    pub fn product(&self) -> Product {
        self.product
    }

    pub fn installation(&self) -> &str {
        &self.installation
    }

    pub fn connection(&self) -> Connection {
        self.connection
    }

    /// Why the last connection or attempt ended. None while connected, and
    /// from an adapter that gives no reason.
    pub fn reason(&self) -> Option<Reason> {
        self.reason
    }

    /// None unless the connection is stale.
    pub fn stale(&self) -> Option<Stale> {
        (self.connection == Connection::Stale)
            .then(|| self.lost.map_or(Stale::Rechecking, Stale::Lost))
    }

    pub fn snapshot(&self) -> Option<&Snapshot> {
        self.snapshot.as_ref()
    }

    pub fn freshness(&self) -> Freshness {
        match self.connection {
            Connection::Live => Freshness::Current,
            Connection::Stale => Freshness::Stale,
            _ => Freshness::Unavailable,
        }
    }

    /// Use for a new selection or a change in identity, even at the same path.
    pub fn select(&mut self, product: Product, installation: impl Into<String>) -> Generation {
        *self = Self::new(product, installation);
        self.begin()
    }

    /// Start a connection or retry for the same selection. Reconnecting alone
    /// never makes the retained snapshot current, and keeps the time at which
    /// the connection was lost.
    pub fn begin(&mut self) -> Generation {
        let generation = Generation(Arc::new(()));
        self.active = Some(generation.clone());
        self.pending();
        generation
    }

    fn pending(&mut self) {
        self.connection = if self.snapshot.is_some() {
            Connection::Stale
        } else {
            self.reason = None;
            Connection::Connecting
        };
    }

    /// Call before tearing down the transport or cancelling outstanding reads.
    pub fn cancel(&mut self) {
        self.clear(Connection::Offline, None);
    }

    fn clear(&mut self, connection: Connection, reason: Option<Reason>) {
        self.active = None;
        self.snapshot = None;
        self.lost = None;
        self.connection = connection;
        self.reason = reason;
    }

    /// Keep the snapshot, marked stale. A failed retry is not another loss.
    fn interrupt(&mut self, reason: Option<Reason>, now: SystemTime) {
        self.active = None;
        self.reason = reason;
        self.connection = if self.snapshot.is_some() {
            self.lost.get_or_insert(now);
            Connection::Stale
        } else {
            Connection::Offline
        };
    }

    pub fn is_current(&self, generation: &Generation) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(&active.0, &generation.0))
    }

    /// Returns false for obsolete work. Ended connections cannot present new
    /// results, even if an already queued callback runs after disconnection.
    pub fn apply(&mut self, generation: &Generation, event: Event) -> bool {
        self.apply_at(generation, event, SystemTime::now())
    }

    /// The same for an event at a given time.
    pub fn apply_at(&mut self, generation: &Generation, event: Event, now: SystemTime) -> bool {
        if !self.is_current(generation) {
            return false;
        }
        match event {
            Event::Missing => self.clear(Connection::Missing, None),
            Event::Denied => self.clear(Connection::Denied, None),
            Event::Incompatible => self.clear(Connection::Incompatible, None),
            Event::Outdated => self.clear(Connection::Outdated, None),
            Event::Offline => self.interrupt(None, now),
            Event::Ended(reason) => match reason {
                Reason::NotRunning | Reason::NoResponse => self.interrupt(Some(reason), now),
                Reason::NotOwner | Reason::NotVerified => {
                    self.clear(Connection::Denied, Some(reason));
                }
                Reason::Version | Reason::Reply => {
                    self.clear(Connection::Incompatible, Some(reason));
                }
            },
            // A connection that was lost before this stays lost.
            Event::Rechecking => {
                self.active = None;
                self.pending();
            }
            Event::Authenticated(next) => {
                if next.protocol != PROTOCOL {
                    self.clear(Connection::Incompatible, None);
                } else if next.principal.trim().is_empty()
                    || next.target.trim().is_empty()
                    || self.snapshot.as_ref().is_some_and(|old| {
                        old.principal != next.principal || old.target != next.target
                    })
                {
                    self.clear(Connection::Denied, None);
                } else {
                    self.snapshot = Some(next);
                    self.lost = None;
                    self.reason = None;
                    self.connection = Connection::Live;
                }
            }
        }
        true
    }
}

/// Whitelisted gateway fields. Strings are never reconstructed from a
/// formatted log line. A missing value is distinct from a literal dash.
#[derive(Clone, Debug, Default)]
pub struct RequestFields {
    pub id: String,
    pub time: Option<String>,
    pub protocol: Option<String>,
    pub method: Option<String>,
    pub path: Option<String>,
    pub status: Option<u64>,
    pub admitted_as: Option<String>,
    pub outcome: Option<String>,
    pub dropped_before: Option<u64>,
    pub sequence_gap: Option<u64>,
}

impl RequestFields {
    pub fn into_shared(self) -> Arc<Request> {
        Arc::new(Request {
            fields: self,
            normalized: OnceLock::new(),
        })
    }

    /// Keep the previous case-insensitive search surface, including separators.
    pub fn search_text(&self) -> String {
        let mut text = format!(
            "{}   {}   {}   {}   {}",
            self.time.as_deref().unwrap_or("—"),
            self.protocol.as_deref().unwrap_or("—"),
            self.method.as_deref().unwrap_or("—"),
            self.path.as_deref().unwrap_or("—"),
            self.status.map_or_else(|| "—".into(), |s| s.to_string())
        );
        for value in [&self.admitted_as, &self.outcome].into_iter().flatten() {
            text.push_str("   ");
            text.push_str(value);
        }
        if let Some(n) = self.dropped_before {
            text.push_str(&format!(" · {n} dropped before"));
        }
        if let Some(n) = self.sequence_gap {
            text.push_str(&format!(" · Sequence gap: {n}"));
        }
        text
    }
}

/// Immutable after publication. A corrected row gets its own search cache,
/// while snapshots that share an unchanged row also share its cache.
#[derive(Debug)]
pub struct Request {
    fields: RequestFields,
    normalized: OnceLock<String>,
}

impl Request {
    pub fn fields(&self) -> &RequestFields {
        &self.fields
    }

    /// Built on the filtering worker only when a nonempty query needs it.
    pub fn normalized_search_text(&self) -> &str {
        self.normalized
            .get_or_init(|| self.fields.search_text().to_lowercase())
    }
}

pub type Requests = Arc<[Arc<Request>]>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccessSource {
    #[default]
    Checking,
    Saved,
    CatchingUp,
    Live,
    Unsafe,
    Denied,
}

/// One owner-checked reader lifetime. A replacement at the same path must
/// still invalidate UI state if intermediate updates were coalesced.
#[derive(Clone, Default)]
pub struct AccessContext(Arc<()>);

impl AccessContext {
    pub fn same_reader(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Rendered history is immutable so a background search can finish safely
/// after a new batch or a change of identity. Row IDs survive rotation.
#[derive(Clone, Default)]
pub struct Access {
    pub source: AccessSource,
    pub context: AccessContext,
    pub rows: Requests,
}

pub struct Update {
    pub observation: Observation,
    pub detail: String,
    /// The detail tells of an upgrade, or of instances that nobody can reach
    /// now. A page says so also while the product is ready.
    pub restricted: bool,
    pub access: Option<Access>,
    /// Present only while the window is visible, on every page.
    pub instances: Option<Instances>,
    /// Present only while the page or the details of an instance show.
    pub opened: Option<Opened>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_requests_reuse_the_normalized_search_text() {
        let request = RequestFields {
            method: Some("GET".into()),
            path: Some("/MÜNCHEN   East".into()),
            admitted_as: Some("Local Owner".into()),
            dropped_before: Some(2),
            ..Default::default()
        }
        .into_shared();
        let snapshot = request.clone();
        assert!(request.normalized.get().is_none());
        let first = request.normalized_search_text();
        assert_eq!(
            first,
            "—   —   get   /münchen   east   —   local owner · 2 dropped before"
        );
        assert!(std::ptr::eq(first, snapshot.normalized_search_text()));
    }

    fn snapshot(health: Health) -> Snapshot {
        Snapshot {
            principal: "owner".into(),
            target: "local".into(),
            protocol: PROTOCOL,
            health,
            access_history: true,
        }
    }

    fn live() -> (Observation, Generation) {
        let mut obs = Observation::new(Product::Macus, "A");
        let generation = obs.begin();
        obs.apply(&generation, Event::Authenticated(snapshot(Health::Ready)));
        (obs, generation)
    }

    #[test]
    fn returning_to_a_does_not_revive_old_work() {
        let (mut obs, first) = live();
        let second = obs.select(Product::Omacus, "B");
        assert!(obs.snapshot().is_none());
        assert_eq!(obs.product(), Product::Omacus);
        let third = obs.select(Product::Macus, "A");
        assert_eq!(obs.installation(), "A");
        assert!(obs.apply(&third, Event::Authenticated(snapshot(Health::Starting))));
        assert!(!obs.apply(&first, Event::Authenticated(snapshot(Health::Ready))));
        assert!(!obs.apply(&second, Event::Denied));
        assert_eq!(obs.snapshot().unwrap().health, Health::Starting);
        assert_eq!(obs.connection(), Connection::Live);
    }

    #[test]
    fn cancellation_and_other_workspaces_cannot_reuse_a_connection() {
        let (mut obs, generation) = live();
        let (_, other) = live();
        assert!(!obs.apply(&other, Event::Missing));
        obs.cancel();
        assert!(!obs.apply(&generation, Event::Authenticated(snapshot(Health::Ready))));
        assert_eq!(obs.freshness(), Freshness::Unavailable);
        assert!(obs.snapshot().is_none());
    }

    #[test]
    fn stale_until_a_fresh_authenticated_snapshot() {
        let (mut obs, generation) = live();
        obs.apply(&generation, Event::Offline);
        assert_eq!(obs.freshness(), Freshness::Stale);
        assert_eq!(obs.snapshot().unwrap().health, Health::Ready);
        assert!(!obs.apply(&generation, Event::Authenticated(snapshot(Health::Ready))));
        let retry = obs.begin();
        assert_eq!(obs.freshness(), Freshness::Stale);
        let mut next = snapshot(Health::Stopped);
        next.access_history = false;
        assert!(obs.apply(&retry, Event::Authenticated(next.clone())));
        assert_eq!(obs.snapshot(), Some(&next));
        assert_eq!(obs.freshness(), Freshness::Current);
    }

    #[test]
    fn denial_or_identity_change_clears_data_and_invalidates_the_generation() {
        for event in [
            Event::Denied,
            Event::Authenticated(Snapshot {
                target: "other".into(),
                ..snapshot(Health::Ready)
            }),
            Event::Authenticated(Snapshot {
                principal: "other".into(),
                ..snapshot(Health::Ready)
            }),
        ] {
            let (mut obs, generation) = live();
            obs.apply(&generation, event);
            assert_eq!(obs.connection(), Connection::Denied);
            assert!(obs.snapshot().is_none());
            assert!(!obs.apply(&generation, Event::Authenticated(snapshot(Health::Ready))));
        }
    }

    #[test]
    fn unsupported_observation_version_cannot_establish_a_live_session() {
        let (mut obs, generation) = live();
        obs.apply(
            &generation,
            Event::Authenticated(Snapshot {
                protocol: PROTOCOL + 1,
                ..snapshot(Health::Ready)
            }),
        );
        assert_eq!(obs.connection(), Connection::Incompatible);
        assert!(obs.snapshot().is_none());
        assert!(!obs.is_current(&generation));
    }

    fn at(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds)
    }

    #[test]
    fn each_reason_belongs_to_one_connection() {
        use Reason::*;
        for (reason, connection) in [
            (NotRunning, Connection::Offline),
            (NoResponse, Connection::Offline),
            (NotOwner, Connection::Denied),
            (NotVerified, Connection::Denied),
            (Version, Connection::Incompatible),
            (Reply, Connection::Incompatible),
        ] {
            let mut obs = Observation::new(Product::Omacus, "A");
            let first = obs.begin();
            assert!(obs.apply(&first, Event::Ended(reason)));
            assert_eq!((obs.connection(), obs.reason()), (connection, Some(reason)));
            assert_eq!(obs.stale(), None);
            // The next attempt starts without it.
            obs.begin();
            assert_eq!(obs.connection(), Connection::Connecting);
            assert_eq!(obs.reason(), None);

            // Only an unreachable service leaves the snapshot in place.
            let (mut obs, generation) = live();
            assert_eq!((obs.reason(), obs.stale()), (None, None));
            assert!(obs.apply_at(&generation, Event::Ended(reason), at(1)));
            assert_eq!(obs.reason(), Some(reason));
            let kept = connection == Connection::Offline;
            assert_eq!(obs.snapshot().is_some(), kept);
            assert_eq!(obs.stale(), kept.then_some(Stale::Lost(at(1))));
            assert!(kept || obs.connection() == connection);
        }
        // Without a reason from the adapter there is none to show.
        for event in [Event::Offline, Event::Denied, Event::Incompatible] {
            let (mut obs, generation) = live();
            obs.apply(&generation, event);
            assert_eq!(obs.reason(), None);
        }
    }

    #[test]
    fn the_time_of_loss_survives_retries_and_goes_with_the_status() {
        let lost = || {
            let (mut obs, generation) = live();
            obs.apply_at(&generation, Event::Ended(Reason::NoResponse), at(1));
            // A late reply sets neither the reason nor the time.
            for event in [
                Event::Ended(Reason::NotRunning),
                Event::Ended(Reason::NotOwner),
                Event::Rechecking,
                Event::Authenticated(snapshot(Health::Ready)),
            ] {
                assert!(!obs.apply_at(&generation, event, at(2)));
            }
            assert_eq!(obs.reason(), Some(Reason::NoResponse));
            assert_eq!(obs.stale(), Some(Stale::Lost(at(1))));
            for (second, reason) in [(3, Reason::NotRunning), (4, Reason::NoResponse)] {
                let retry = obs.begin();
                assert_eq!(obs.stale(), Some(Stale::Lost(at(1))));
                assert!(obs.apply_at(&retry, Event::Ended(reason), at(second)));
                assert_eq!(obs.stale(), Some(Stale::Lost(at(1))));
                assert_eq!(obs.reason(), Some(reason));
            }
            obs
        };
        for event in [
            Event::Missing,
            Event::Outdated,
            Event::Ended(Reason::NotOwner),
            Event::Ended(Reason::Reply),
            Event::Authenticated(snapshot(Health::Ready)),
            // Another target.
            Event::Authenticated(Snapshot {
                target: "other".into(),
                ..snapshot(Health::Ready)
            }),
        ] {
            let mut obs = lost();
            let next = obs.begin();
            assert!(obs.apply_at(&next, event, at(5)));
            assert_eq!(obs.stale(), None);
            // Nor does it come back with the next status that is lost.
            let next = obs.begin();
            obs.apply(&next, Event::Authenticated(snapshot(Health::Ready)));
            obs.apply_at(&next, Event::Offline, at(6));
            assert_eq!(obs.stale(), Some(Stale::Lost(at(6))));
        }
        let mut obs = lost();
        obs.cancel();
        assert_eq!((obs.stale(), obs.reason()), (None, None));
    }

    #[test]
    fn a_connection_the_client_ended_is_not_lost_until_an_attempt_fails() {
        let (mut obs, generation) = live();
        assert!(obs.apply_at(&generation, Event::Rechecking, at(1)));
        assert_eq!(obs.connection(), Connection::Stale);
        assert_eq!(obs.stale(), Some(Stale::Rechecking));
        assert!(!obs.is_current(&generation));
        let next = obs.begin();
        assert_eq!(obs.stale(), Some(Stale::Rechecking));
        obs.apply_at(&next, Event::Ended(Reason::NoResponse), at(2));
        assert_eq!(obs.stale(), Some(Stale::Lost(at(2))));

        // Looking again does not make a lost connection less lost.
        let next = obs.begin();
        obs.apply_at(&next, Event::Rechecking, at(3));
        assert_eq!(obs.stale(), Some(Stale::Lost(at(2))));

        // Without a snapshot nothing is stale.
        let mut obs = Observation::new(Product::Omacus, "A");
        let first = obs.begin();
        assert!(obs.apply(&first, Event::Rechecking));
        assert_eq!(obs.connection(), Connection::Connecting);
        assert_eq!(obs.stale(), None);
    }
}
