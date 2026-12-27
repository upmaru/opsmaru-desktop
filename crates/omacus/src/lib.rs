//! Status-only Omacus observations. The driver here decides what to show and
//! when to try again. On Linux, `start` connects it to the owner socket of the
//! installed service. Tests also run it against an in-memory fixture.
#[cfg(target_os = "linux")]
mod protocol;
#[cfg(target_os = "linux")]
mod socket;
#[cfg(all(test, target_os = "linux"))]
mod socket_tests;

#[cfg(target_os = "linux")]
pub use socket::start;

use observation::{
    Connection as State, Event, Health, Observation, PROTOCOL, Product, Reason, Snapshot, Stale,
    Update,
};
use std::{future::Future, ops::RangeInclusive, time::Duration};
use tokio::{
    sync::watch as signal,
    time::{Instant, sleep_until, timeout_at},
};

/// The selected owner service. It never offers another one as a fallback.
pub trait Service {
    /// Who the operating system reports at the other end.
    type Peer: PartialEq;
    type Connection: Connection<Peer = Self::Peer>;

    fn connect(&mut self) -> impl Future<Output = Result<Self::Connection, Failure>>;

    /// Resolves once the selected endpoint may differ from the one the last
    /// `connect` found, including a change made during that call. Dropping
    /// the future must not lose a change.
    fn changed(&mut self) -> impl Future<Output = ()>;
}

/// One connection. Dropping it closes it.
pub trait Connection {
    type Peer;

    /// None if the operating system cannot tell.
    fn peer(&self) -> Option<Self::Peer>;

    /// The version the service speaks. Not called before the peer is verified.
    fn protocol(&mut self) -> impl Future<Output = Result<u16, Failure>>;

    /// The current status first, then each later one. Not called before the
    /// protocol is accepted. Dropping the future must not lose a status.
    fn status(&mut self) -> impl Future<Output = Result<Status, Failure>>;
}

/// Everything this client reads from the service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub target: String,
    pub health: Health,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Omacus is not set up on this device.
    Missing,
    /// Omacus is set up, but nothing listens at the selected endpoint.
    Stopped,
    /// The endpoint is not one that only the service could have published.
    Untrusted,
    /// The service does not answer, or the connection ended.
    Closed,
    /// The service refused this owner.
    Refused,
    /// The reply does not follow the contract.
    Malformed,
}

/// What a service must prove before its status is read.
pub struct Trust<P> {
    pub peer: P,
    pub protocols: RangeInclusive<u16>,
}

/// Why an attempt ended.
enum End {
    Failed(Failure),
    WrongPeer,
    Unsupported,
    /// The service reports another target than the one on screen.
    Moved,
    /// Look at the endpoint again now.
    Changed,
    Hidden,
    Released,
}

impl From<Failure> for End {
    fn from(failure: Failure) -> Self {
        Self::Failed(failure)
    }
}

/// Dropping the client ends the observation. The service is unaffected.
pub struct Client(signal::Sender<bool>);

impl Client {
    /// Only a visible window holds a connection.
    pub fn window(&self, visible: bool) {
        self.0.send_if_modified(|v| {
            let changed = *v != visible;
            *v = visible;
            changed
        });
    }
}

/// The caller runs the returned future. It only keeps the latest update for
/// a slow reader.
pub fn observe<S: Service>(
    installation: String,
    service: S,
    trust: Trust<S::Peer>,
) -> (
    Client,
    async_channel::Receiver<Update>,
    impl Future<Output = ()>,
) {
    let (client, visible) = signal::channel(false);
    let (out, updates) = async_channel::bounded(1);
    let driver = Driver {
        service,
        trust,
        visible,
        out,
        obs: Observation::new(Product::Omacus, installation),
        shown: None,
        retry: 1,
    };
    (Client(client), updates, driver.run())
}

/// Bounds connecting, both checks and the first status together.
const HANDSHAKE: Duration = Duration::from_secs(10);
const MAX_TARGET: usize = 256;

struct Driver<S: Service> {
    service: S,
    trust: Trust<S::Peer>,
    visible: signal::Receiver<bool>,
    out: async_channel::Sender<Update>,
    obs: Observation,
    /// What the last update showed.
    shown: Option<Shown>,
    retry: u64,
}

type Shown = (
    State,
    Option<Reason>,
    Option<Stale>,
    Option<Snapshot>,
    String,
);

impl<S: Service> Driver<S> {
    async fn run(mut self) {
        loop {
            // Err means that the client is gone.
            if self.visible.wait_for(|v| *v).await.is_err() {
                return;
            }
            let end = self.attempt().await;
            match end {
                End::Released => return,
                End::Hidden | End::Changed => {
                    if self.obs.snapshot().is_some() {
                        self.apply(Event::Rechecking);
                        self.publish("");
                    }
                }
                End::Failed(failure @ (Failure::Closed | Failure::Stopped)) => {
                    let (reason, why) = match failure {
                        Failure::Stopped => {
                            (Reason::NotRunning, "The Omacus service is not running")
                        }
                        _ => (Reason::NoResponse, "Waiting for the Omacus service"),
                    };
                    // Keep the last status, marked stale.
                    self.apply(Event::Ended(reason));
                    self.publish(why);
                    if !self.pause().await {
                        return;
                    }
                }
                End::Moved => {
                    // Clear the old target before anything about the new one
                    // can appear, then verify the service again.
                    self.obs.cancel();
                    self.obs.begin();
                    self.publish("The service changed its target");
                    if !self.pause().await {
                        return;
                    }
                }
                // Asking again cannot help until the endpoint changes.
                End::Failed(Failure::Missing) => {
                    let why = "Omacus is not set up on this device";
                    if !self.stop(Event::Missing, why).await {
                        return;
                    }
                }
                End::Failed(Failure::Refused) => {
                    let why = "This account is not the owner of the Omacus service";
                    if !self.stop(Event::Ended(Reason::NotOwner), why).await {
                        return;
                    }
                }
                End::WrongPeer | End::Failed(Failure::Untrusted) => {
                    let why = "Another program may be answering in place of the Omacus service";
                    if !self.stop(Event::Ended(Reason::NotVerified), why).await {
                        return;
                    }
                }
                End::Unsupported => {
                    let why = "The service uses another protocol version. Update Omacus.";
                    if !self.stop(Event::Ended(Reason::Version), why).await {
                        return;
                    }
                }
                End::Failed(Failure::Malformed) => {
                    let why = "Unreadable reply from the Omacus service";
                    if !self.stop(Event::Ended(Reason::Reply), why).await {
                        return;
                    }
                }
            }
        }
    }

    async fn attempt(&mut self) -> End {
        // A retry keeps showing why the last attempt failed. Otherwise every
        // retry would be announced as a change.
        if !matches!(self.obs.connection(), State::Offline | State::Stale) {
            self.obs.begin();
            self.publish("");
        }
        let deadline = Instant::now() + HANDSHAKE;
        let mut connection = tokio::select! {
            end = hidden(&mut self.visible) => return end,
            opened = timeout_at(deadline, self.service.connect()) => match opened {
                Ok(Ok(connection)) => connection,
                Ok(Err(failure)) => return failure.into(),
                Err(_) => return Failure::Closed.into(),
            },
        };
        // From here a change always comes first, so nothing is accepted from
        // an endpoint that has been replaced, even while connecting.
        let mut status = tokio::select! {
            biased;
            end = hidden(&mut self.visible) => return end,
            _ = self.service.changed() => return End::Changed,
            first = timeout_at(deadline, verify(&mut connection, &self.trust)) => match first {
                Ok(Ok(status)) => status,
                Ok(Err(end)) => return end,
                Err(_) => return Failure::Closed.into(),
            },
        };
        loop {
            if let Err(end) = self.receive(status) {
                return end;
            }
            status = tokio::select! {
                biased;
                end = hidden(&mut self.visible) => return end,
                _ = self.service.changed() => return End::Changed,
                next = connection.status() => match next {
                    Ok(next) => next,
                    Err(failure) => return failure.into(),
                },
            };
        }
    }

    fn receive(&mut self, status: Status) -> Result<(), End> {
        let target = status.target;
        if target.trim().is_empty()
            || target.len() > MAX_TARGET
            || target.chars().any(char::is_control)
        {
            return Err(Failure::Malformed.into());
        }
        if self.obs.snapshot().is_some_and(|old| old.target != target) {
            return Err(End::Moved);
        }
        self.apply(Event::Authenticated(Snapshot {
            principal: "omacus-owner".into(),
            target,
            protocol: PROTOCOL,
            health: status.health,
            access_history: false,
        }));
        self.retry = 1;
        self.publish("");
        Ok(())
    }

    fn apply(&mut self, event: Event) {
        let generation = self.obs.begin();
        self.obs.apply(&generation, event);
    }

    /// Clear the status and wait for another endpoint. False once released.
    async fn stop(&mut self, event: Event, why: &str) -> bool {
        self.apply(event);
        self.retry = 1;
        self.publish(why);
        tokio::select! {
            _ = released(&mut self.visible) => false,
            _ = self.service.changed() => true,
        }
    }

    /// Wait before the next attempt, or until the endpoint changes. False
    /// once released.
    async fn pause(&mut self) -> bool {
        let next = Instant::now() + Duration::from_secs(self.retry);
        self.retry = (self.retry * 2).min(30);
        tokio::select! {
            _ = released(&mut self.visible) => false,
            _ = self.service.changed() => true,
            _ = sleep_until(next) => true,
        }
    }

    /// The service repeats its status, and a retry can fail as before. Neither
    /// is a change.
    fn publish(&mut self, detail: &str) {
        let next = (
            self.obs.connection(),
            self.obs.reason(),
            self.obs.stale(),
            self.obs.snapshot().cloned(),
            detail.to_owned(),
        );
        if self.shown.as_ref() == Some(&next) {
            return;
        }
        self.shown = Some(next);
        let _ = self.out.force_send(Update {
            observation: self.obs.clone(),
            detail: detail.into(),
            restricted: false,
            access: None,
            instances: None,
            opened: None,
        });
    }
}

/// Read nothing before the peer is verified, and only the version before the
/// protocol is accepted.
async fn verify<C: Connection>(connection: &mut C, trust: &Trust<C::Peer>) -> Result<Status, End>
where
    C::Peer: PartialEq,
{
    if connection.peer().as_ref() != Some(&trust.peer) {
        return Err(End::WrongPeer);
    }
    if !trust.protocols.contains(&connection.protocol().await?) {
        return Err(End::Unsupported);
    }
    Ok(connection.status().await?)
}

async fn hidden(visible: &mut signal::Receiver<bool>) -> End {
    match visible.wait_for(|v| !*v).await {
        Ok(_) => End::Hidden,
        Err(_) => End::Released,
    }
}

async fn released(visible: &mut signal::Receiver<bool>) {
    while visible.changed().await.is_ok() {}
}
