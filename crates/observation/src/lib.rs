//! Pure state for a single selected installation. Adapters authenticate their own
//! transport and translate product responses into this internal contract.

use std::sync::{Arc, OnceLock};

mod agents;
mod instances;
mod reading;
mod redaction;
pub use agents::{Agent, AgentRow};
pub use instances::*;
pub use reading::*;
pub use redaction::Masked;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freshness {
    Unavailable,
    Current,
    Stale,
}

/// The open page. Adapters read only what it shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Overview,
    Instances,
    Connection,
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
    snapshot: Option<Snapshot>,
}

impl Observation {
    pub fn new(product: Product, installation: impl Into<String>) -> Self {
        Self {
            product,
            installation: installation.into(),
            active: None,
            connection: Connection::Unsupported,
            snapshot: None,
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
    /// never makes the retained snapshot current.
    pub fn begin(&mut self) -> Generation {
        let generation = Generation(Arc::new(()));
        self.active = Some(generation.clone());
        self.connection = if self.snapshot.is_some() {
            Connection::Stale
        } else {
            Connection::Connecting
        };
        generation
    }

    /// Call before tearing down the transport or cancelling outstanding reads.
    pub fn cancel(&mut self) {
        self.clear(Connection::Offline);
    }

    fn clear(&mut self, connection: Connection) {
        self.active = None;
        self.snapshot = None;
        self.connection = connection;
    }

    pub fn is_current(&self, generation: &Generation) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(&active.0, &generation.0))
    }

    /// Returns false for obsolete work. Ended connections cannot present new
    /// results, even if an already queued callback runs after disconnection.
    pub fn apply(&mut self, generation: &Generation, event: Event) -> bool {
        if !self.is_current(generation) {
            return false;
        }
        match event {
            Event::Missing => self.clear(Connection::Missing),
            Event::Denied => self.clear(Connection::Denied),
            Event::Incompatible => self.clear(Connection::Incompatible),
            Event::Outdated => self.clear(Connection::Outdated),
            Event::Offline => {
                self.active = None;
                self.connection = if self.snapshot.is_some() {
                    Connection::Stale
                } else {
                    Connection::Offline
                };
            }
            Event::Authenticated(next) => {
                if next.protocol != PROTOCOL {
                    self.clear(Connection::Incompatible);
                } else if next.principal.trim().is_empty()
                    || next.target.trim().is_empty()
                    || self.snapshot.as_ref().is_some_and(|old| {
                        old.principal != next.principal || old.target != next.target
                    })
                {
                    self.clear(Connection::Denied);
                } else {
                    self.snapshot = Some(next);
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
    pub access: Option<Access>,
    /// Present only while the instances page asks for it.
    pub instances: Option<Instances>,
    /// Present only while an instance is open on that page.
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
}
