//! Read-only Macus gateway observations. One owner task serializes file,
//! visibility and socket events. Dropping the last handle cancels it.
mod channels;
mod discovery;
mod history;
mod runtime;
mod transport;
mod watch;

use channels::{Channels, Event as Frame, Topic};
use discovery::{Endpoint, Error};
use futures_util::{SinkExt, StreamExt};
use history::History;
use observation::{Access, AccessSource, Event, Observation, Product, Update};
use std::{path::PathBuf, time::Duration};
use tokio::{
    sync::watch as signal,
    time::{Instant, sleep_until, timeout},
};
use tokio_tungstenite::tungstenite::{Message, protocol::frame::coding::CloseCode};
use transport::{Failure, Socket};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct Interest {
    window: bool,
    menu: bool,
    history: bool,
}
impl Interest {
    fn runtime(self) -> bool {
        self.window || self.menu
    }
    fn access(self) -> bool {
        self.window && self.history
    }
}

#[derive(Clone)]
pub struct Client(signal::Sender<Interest>, Option<PathBuf>);
impl Client {
    /// The state directory this observer selected, if the selection is
    /// valid. Hosts bind other work to it instead of deriving a selection
    /// from the displayed installation name.
    pub fn selection(&self) -> Option<&std::path::Path> {
        self.1.as_deref()
    }
    /// What to show until the first update arrives. Nothing is known yet.
    pub fn observation(&self) -> Observation {
        let mut obs = match &self.1 {
            Some(path) => Observation::new(Product::Macus, path.display().to_string()),
            None => Observation::new(Product::Macus, INVALID),
        };
        obs.begin();
        obs
    }
    pub fn window(&self, visible: bool, history: bool) {
        self.0.send_if_modified(|v| {
            let old = *v;
            v.window = visible;
            v.history = history;
            old != *v
        });
    }
    pub fn menu(&self, visible: bool) {
        self.0.send_if_modified(|v| {
            let old = v.menu;
            v.menu = visible;
            old != visible
        });
    }
}

const INVALID: &str = "Invalid selection";

pub fn start() -> (Client, async_channel::Receiver<Update>) {
    let env = ["MACUS_STATE_DIR", "TIM_STATE_DIR"]
        .into_iter()
        .filter_map(|k| {
            std::env::var_os(k).map(|v| (k.to_string(), v.into_string().unwrap_or_default()))
        })
        .collect();
    let args = std::env::args_os()
        .skip(1)
        .map(|s| s.into_string().unwrap_or_default())
        .collect::<Vec<_>>();
    let selection = discovery::select(&args, None, &env, &std::env::home_dir().unwrap_or_default());
    launch(selection.map(|path| discovery::system_alias(&path)))
}

fn launch(selection: Result<PathBuf, Error>) -> (Client, async_channel::Receiver<Update>) {
    let (tx, rx) = signal::channel(Interest::default());
    let (out, updates) = async_channel::bounded(1);
    let selected = selection.as_ref().ok().cloned();
    std::thread::spawn(move || {
        let Ok(state) = selection else {
            let mut obs = Observation::new(Product::Macus, INVALID);
            let generation = obs.begin();
            obs.apply(&generation, Event::Missing);
            let _ = out.force_send(Update {
                observation: obs,
                detail: "Invalid state directory selection".into(),
                access: None,
            });
            return;
        };
        let mut driver = Driver::new(state, out);
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            driver.stop("Cannot start observation worker", Event::Offline);
            return;
        };
        rt.block_on(driver.run(rx));
    });
    (Client(tx, selected), updates)
}

struct Driver {
    state: PathBuf,
    out: async_channel::Sender<Update>,
    interest: Interest,
    obs: Observation,
    detail: String,
    history: History,
    access: Option<Access>,
    access_denied: Option<Endpoint>,
    joined: bool,
    retry: u64,
}

impl Driver {
    fn new(state: PathBuf, out: async_channel::Sender<Update>) -> Self {
        let obs = Observation::new(Product::Macus, state.display().to_string());
        Self {
            state,
            out,
            interest: Interest::default(),
            obs,
            detail: String::new(),
            history: History::default(),
            access: None,
            access_denied: None,
            joined: false,
            retry: 1,
        }
    }
    fn publish(&self) {
        let _ = self.out.force_send(Update {
            observation: self.obs.clone(),
            detail: self.detail.clone(),
            access: self.access.clone(),
        });
    }
    fn apply(&mut self, event: Event) {
        let generation = self.obs.begin();
        self.obs.apply(&generation, event);
    }
    fn stop(&mut self, why: &str, event: Event) {
        self.history = History::default();
        self.access = None;
        self.joined = false;
        self.obs.cancel();
        self.apply(event);
        self.detail = why.into();
        self.publish();
    }
    fn update_history(&mut self, records: Option<Vec<serde_json::Value>>) {
        if !self.interest.access() {
            return;
        }
        if self.access_denied.is_some() {
            self.access = Some(Access {
                source: AccessSource::Denied,
                ..Default::default()
            });
            return;
        }
        // Revalidate ownership even after handoff. An unsafe log invalidates
        // the visible rows immediately, including a previously safe selection.
        if self.history.follow(&self.state).is_err() {
            self.history = History::default();
            self.access = Some(Access {
                source: AccessSource::Unsafe,
                ..Default::default()
            });
            return;
        }
        if let Some(records) = records {
            self.history.live(records);
        }
        // Hold the file snapshot during a pending first join. Only a
        // verified access reply or a genuine offline state can reveal it.
        if !self.joined
            && !matches!(
                self.obs.connection(),
                observation::Connection::Missing
                    | observation::Connection::Offline
                    | observation::Connection::Outdated
                    | observation::Connection::Stale
            )
        {
            self.access = Some(Access {
                source: AccessSource::Checking,
                ..Default::default()
            });
            return;
        }
        self.access = Some(Access {
            context: self.history.context.clone(),
            source: if self.history.is_live() {
                AccessSource::Live
            } else if self.joined {
                AccessSource::CatchingUp
            } else {
                AccessSource::Saved
            },
            rows: self.history.published_rows(),
        });
    }

    async fn run(&mut self, mut input: signal::Receiver<Interest>) {
        let Ok(mut files) = watch::Changes::new(&self.state) else {
            self.stop("Cannot watch the selected installation", Event::Offline);
            return;
        };
        let mut publication = None;
        // Removing a refused endpoint cannot grant access to saved history.
        // Only a different complete publication permits another attempt.
        let mut rejected: Option<Endpoint> = None;
        // The endpoint of a Macus without the live channel, and its
        // publication. Asking again is pointless until the server restarts.
        let mut outdated: Option<(Endpoint, Option<Vec<u8>>)> = None;

        let mut next = Instant::now();
        loop {
            // Read before connecting, so a restart during the attempt shows.
            let published = discovery::publication(&self.state);
            let current = discovery::discover(&self.state);
            if publication.as_ref() != Some(&current) {
                self.obs.cancel();
                self.detail.clear();
                self.access = None;
                if let Ok(endpoint) = &current
                    && rejected.as_ref() != Some(endpoint)
                {
                    rejected = None;
                    if self.access_denied.as_ref() != Some(endpoint) {
                        self.access_denied = None;
                    }
                }
                self.history = History::default();
                self.joined = false;
                self.retry = 1;
                next = Instant::now();

                publication = Some(current.clone());
                match &current {
                    Ok(_) if rejected.is_some() => {
                        self.stop("Waiting for corrected gateway authorization", Event::Denied)
                    }
                    Ok(_) => {
                        self.obs.begin();
                        self.publish();
                    }
                    Err(error) => {
                        let (why, event) = match error {
                            Error::Missing | Error::NotSetUp => {
                                ("Waiting for endpoint publication", Event::Missing)
                            }
                            Error::Unsafe => {
                                ("Unsafe state directory or file permissions", Event::Denied)
                            }
                            Error::Credential => {
                                ("Local credential missing or unsafe", Event::Denied)
                            }
                            Error::Malformed => {
                                ("Malformed endpoint publication", Event::Incompatible)
                            }
                            Error::Invalid => ("Invalid selection", Event::Missing),
                            Error::Unreadable => {
                                ("Cannot read the selected installation", Event::Offline)
                            }
                        };
                        self.stop(why, event);
                    }
                }
            }
            if let Some((endpoint, seen)) = &outdated
                && (current.as_ref() != Ok(endpoint) || published != *seen)
            {
                outdated = None;
                if current.is_ok() && rejected.is_none() {
                    self.obs.begin();
                    self.detail.clear();
                    self.retry = 1;
                    next = Instant::now();
                }
            }
            self.interest = *input.borrow_and_update();
            if !self.interest.access() {
                self.access = None;
                self.history = History::default();
            } else if rejected.is_none() && matches!(current, Ok(_) | Err(Error::NotSetUp)) {
                self.update_history(None);
            }
            self.publish();

            let endpoint = match &current {
                Ok(e) if rejected.is_none() && outdated.is_none() && self.interest.runtime() => e,
                _ => {
                    tokio::select! {
                        _ = files.changed() => {
                            if files.arm(&self.state).is_err() {
                                self.stop("Cannot monitor publication", Event::Offline);
                                return;
                            }
                        }
                        changed = input.changed() => if changed.is_err() {return},
                    }
                    continue;
                }
            };
            let connect = async move {
                sleep_until(next).await;
                transport::connect(endpoint).await
            };
            tokio::pin!(connect);
            let result = loop {
                tokio::select! {
                    changed = input.changed() => {
                        if changed.is_err() { return; }
                        self.interest = *input.borrow_and_update();
                        if !self.interest.runtime() { break Ok(()); }
                        if self.interest.access() {
                            self.update_history(None);
                        } else {
                            self.access = None;
                            self.history = History::default();
                        }
                        self.publish();
                    }
                    _ = files.changed() => {
                        if files.arm(&self.state).is_err() {
                            self.stop("Cannot monitor publication", Event::Offline);
                            return;
                        }
                        if discovery::discover(&self.state) != current { break Ok(()); }
                        self.update_history(None);
                        self.publish();
                    }
                    socket = &mut connect => break match socket {
                        Ok(socket) => self.session(socket, endpoint, &mut input, &mut files).await,
                        Err(error) => Err(error),
                    }
                }
            };
            self.joined = false;
            self.history.disconnected();
            match result {
                Ok(()) => {
                    if input.has_changed().is_err() {
                        return;
                    }
                    self.apply(Event::Offline);
                    next = Instant::now();
                }
                Err(Failure::Transient) => {
                    self.apply(Event::Offline);
                    self.detail = "Waiting for the local gateway".into();
                    next = Instant::now() + backoff(&mut self.retry);
                }
                Err(Failure::Outdated) => {
                    // The endpoint is trusted, so saved history stays.
                    self.apply(Event::Outdated);
                    self.detail = "Update Macus to see its status here".into();
                    outdated = Some((endpoint.clone(), published));
                }
                Err(failure) => {
                    rejected = Some(endpoint.clone());

                    match failure {
                        Failure::Pin => self.stop(
                            "Certificate does not match the published pin",
                            Event::Denied,
                        ),
                        Failure::Refused => {
                            self.stop("Local authorization refused or revoked", Event::Denied)
                        }
                        _ => self.stop("Unsupported gateway protocol", Event::Incompatible),
                    }
                }
            }
        }
    }
}

fn backoff(delay: &mut u64) -> Duration {
    let seconds = *delay;
    *delay = (seconds * 2).min(30);
    Duration::from_secs(seconds)
}

const HEARTBEAT: Duration = Duration::from_secs(30);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

async fn send(socket: &mut Socket, text: Option<String>) -> Result<(), Failure> {
    if let Some(text) = text {
        timeout(REQUEST_TIMEOUT, socket.send(Message::Text(text.into())))
            .await
            .map_err(|_| Failure::Transient)?
            .map_err(|_| Failure::Transient)?;
    }
    Ok(())
}

impl Driver {
    fn frame(&mut self, event: Frame, endpoint: &Endpoint, access: bool) -> Result<(), Failure> {
        match event {
            Frame::Retry => return Err(Failure::Transient),
            Frame::Incompatible => return Err(Failure::Protocol),
            Frame::Denied(Topic::Runtime) => return Err(Failure::Refused),
            Frame::Denied(Topic::Access) => {
                self.access_denied = Some(endpoint.clone());
                self.history = History::default();
                self.access = Some(Access {
                    source: AccessSource::Denied,
                    ..Default::default()
                });
                self.joined = false;
            }
            Frame::Runtime(value) => {
                let (snapshot, detail) =
                    runtime::snapshot(&value, endpoint.url.as_str(), self.joined)
                        .ok_or(Failure::Protocol)?;
                self.apply(Event::Authenticated(snapshot));
                self.detail = detail;
            }
            Frame::Pending | Frame::Unavailable => {
                self.apply(Event::Offline);
                self.detail = "Waiting for a current runtime snapshot".into();
            }
            Frame::Records(batch) if access => {
                self.joined = true;
                if let Some(mut current) = self
                    .obs
                    .snapshot()
                    .cloned()
                    .filter(|_| self.obs.connection() == observation::Connection::Live)
                {
                    current.access_history = true;
                    self.apply(Event::Authenticated(current));
                }
                self.update_history(Some(batch));
            }
            Frame::Records(_) => return Ok(()),
            Frame::Ack => {}
        }
        if !matches!(self.obs.connection(), observation::Connection::Connecting) {
            self.retry = 1;
        }
        Ok(())
    }

    async fn session(
        &mut self,
        mut socket: Socket,
        endpoint: &Endpoint,
        input: &mut signal::Receiver<Interest>,
        files: &mut watch::Changes,
    ) -> Result<(), Failure> {
        let mut channels = Channels::default();
        let mut heartbeat = Instant::now() + HEARTBEAT;
        let runtime_deadline = Instant::now() + REQUEST_TIMEOUT;
        let mut access_deadline = runtime_deadline;
        let mut access = false;
        send(&mut socket, channels.subscribe(Topic::Runtime)).await?;
        loop {
            let want = self.interest.access() && self.access_denied.is_none();
            if want != access {
                access = want;
                if want {
                    access_deadline = Instant::now() + REQUEST_TIMEOUT;
                    self.update_history(None);
                    send(&mut socket, channels.subscribe(Topic::Access)).await?;
                } else {
                    self.history = History::default();
                    self.joined = false;
                    if self.access_denied.is_none() {
                        self.access = None;
                    }
                    send(&mut socket, channels.leave(Topic::Access)).await?;
                }
                self.publish();
            }
            tokio::select! {
                changed = input.changed() => {
                    self.interest = *input.borrow_and_update();
                    if changed.is_err() || !self.interest.runtime() {
                        send(&mut socket, channels.leave(Topic::Access)).await?;
                        send(&mut socket, channels.leave(Topic::Runtime)).await?;
                        return Ok(());
                    }
                    if self.interest.access() && self.access_denied.is_some() {
                        self.update_history(None);
                        self.publish();
                    }
                }
                _ = files.changed() => {
                    files.arm(&self.state).map_err(|_| Failure::Transient)?;
                    if discovery::discover(&self.state).as_ref() != Ok(endpoint) { return Ok(()); }
                    if access {
                        self.update_history(None);
                        self.publish();
                    }
                }
                _ = sleep_until(runtime_deadline), if channels.joining(Topic::Runtime) => return Err(Failure::Transient),
                _ = sleep_until(access_deadline), if channels.joining(Topic::Access) => return Err(Failure::Transient),
                _ = sleep_until(heartbeat) => {
                    let beat = channels.heartbeat().ok_or(Failure::Transient)?;
                    send(&mut socket, Some(beat)).await?;
                    heartbeat = Instant::now() + HEARTBEAT;
                }
                msg = socket.next() => {
                    let text = match msg {
                        Some(Ok(Message::Text(text))) => text,
                        // Phoenix disconnects revoked sockets with a normal close.
                        Some(Ok(Message::Close(Some(frame))))
                            if matches!(frame.code, CloseCode::Normal | CloseCode::Policy) => return Err(Failure::Refused),
                        Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                        _ => return Err(Failure::Transient),
                    };
                    let Some(event) = channels.receive(&text) else {
                        if channels.protocol_error() { return Err(Failure::Protocol); }
                        continue;
                    };
                    self.frame(event, endpoint, access)?;
                    self.publish();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
