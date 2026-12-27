//! Starting, stopping and restarting one instance through the native Incus
//! API, with this app's certificate and never the owner's credential. Each
//! confirmed action is sent at most once. Its operation is then followed on
//! connections of its own, apart from the live one.
use crate::{
    discovery::Endpoint,
    http::{self, Reply},
    identity::{Identity, Store},
    transport,
};
use observation::{Action, Actions, Blocked, InstanceKey, Message, Outcome, Roster, Run, Subject};
use serde::Deserialize;
use std::{sync::Arc, time::Duration};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::{
    sync::{mpsc, watch as signal},
    task::{AbortHandle, JoinSet},
    time::{Instant, sleep_until, timeout, timeout_at},
};

/// How long each part may take.
#[derive(Clone, Copy)]
struct Pace {
    /// One read of the instance, with its connection.
    read: Duration,
    /// Connecting to send the request. The instance was read just before.
    connect: Duration,
    /// The answer to the request.
    answer: Duration,
    /// One held wait. Incus answers after 30 seconds at the latest.
    held: Duration,
    /// How long a clean shutdown may take before Incus gives up.
    clean: Duration,
    /// The first and the longest pause before a lost wait is repeated.
    retry: (Duration, Duration),
    /// How long an operation is followed.
    follow: Duration,
}

impl Pace {
    const REAL: Self = Self {
        read: Duration::from_secs(10),
        connect: Duration::from_secs(2),
        answer: Duration::from_secs(15),
        held: Duration::from_secs(40),
        clean: Duration::from_secs(60),
        retry: (Duration::from_secs(1), Duration::from_secs(30)),
        follow: Duration::from_secs(10 * 60),
    };
}

#[cfg(not(test))]
const PACE: Pace = Pace::REAL;
/// The real limits, so that a slow machine reaches none that a test is not
/// about. A test that waits for a limit sets that one lower. Only the pauses
/// and the time of a clean shutdown, which tests always wait for, are short.
#[cfg(test)]
const PACE: Pace = Pace {
    clean: Duration::from_millis(300),
    retry: (Duration::from_millis(20), Duration::from_millis(80)),
    ..Pace::REAL
};

/// The most a reply may hold. An instance comes with its configuration.
pub(crate) const INSTANCE_LIMIT: usize = 4 << 20;
pub(crate) const OPERATION_LIMIT: usize = 256 << 10;

// Requests

/// The path of one instance, `None` for a name that Incus cannot have.
pub(crate) fn path((project, name): &InstanceKey, rest: &str) -> Option<String> {
    let accepted = |name: &str| !matches!(name, "" | "." | "..") && !name.contains('/');
    (accepted(project) && accepted(name)).then(|| {
        let (project, name) = (encoded(project), encoded(name));
        format!("/1.0/instances/{name}{rest}?project={project}")
    })
}

/// Percent-encode everything that is not unreserved in a URL.
pub(crate) fn encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// The body of each request there is. Incus takes a timeout of 0 as force,
/// even without `force`, and waits 10 minutes without a timeout.
fn body(action: Action, saved_memory: bool) -> String {
    let (name, stateful) = match action {
        Action::Start => ("start", saved_memory),
        Action::Stop | Action::ForceStop => ("stop", false),
        Action::Restart | Action::ForceRestart => ("restart", false),
    };
    let force = action.is_forced();
    let timeout = if force { 0 } else { 60 };
    format!(r#"{{"action":"{name}","timeout":{timeout},"force":{force},"stateful":{stateful}}}"#)
}

fn change(endpoint: &Endpoint, run: &Run) -> Option<String> {
    let path = path(&run.key, "/state")?;
    let body = body(run.action, run.subject.saved_memory);
    Some(format!(
        "PUT {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        endpoint.authority(),
        body.len()
    ))
}

/// Ask for something. This changes nothing, so it can be asked again.
pub(crate) async fn get(
    endpoint: &Endpoint,
    identity: &Identity,
    path: &str,
    limit: usize,
    deadline: Instant,
) -> Option<Reply> {
    let connect = transport::connect_tls(endpoint, Some(identity));
    let stream = timeout_at(deadline, connect).await.ok()?.ok()?;
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
        endpoint.authority()
    );
    http::exchange(stream, &request, limit, deadline).await
}

// Replies. Serde's errors can quote what they could not read, so they are
// dropped where they arise. Fields not named here are never kept.

#[derive(Deserialize)]
struct Envelope<T> {
    r#type: String,
    metadata: T,
}

pub(crate) fn metadata<'a, T: Deserialize<'a>>(kind: &str, body: &'a [u8]) -> Option<T> {
    let envelope: Envelope<T> = serde_json::from_slice(body).ok()?;
    (envelope.r#type == kind).then_some(envelope.metadata)
}

pub(crate) fn is_uuid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(i, byte)| match i {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
}

#[derive(Deserialize)]
struct Instance {
    name: String,
    r#type: String,
    status: String,
    created_at: String,
    ephemeral: bool,
    stateful: bool,
    config: Option<Config>,
}

/// The only setting that is read.
#[derive(Deserialize)]
struct Config {
    #[serde(rename = "volatile.uuid")]
    uuid: Option<String>,
}

fn subject(body: &[u8], name: &str) -> Option<Subject> {
    let instance: Instance = metadata("sync", body)?;
    let created = OffsetDateTime::parse(&instance.created_at, &Rfc3339).ok()?;
    let uuid = instance.config.and_then(|config| config.uuid);
    let uuid = uuid.filter(|uuid| !uuid.is_empty());
    // Another setting must not get in here by mistake.
    let expected = instance.name == name && uuid.as_deref().is_none_or(is_uuid);
    expected.then(|| Subject {
        kind: instance.r#type,
        status: instance.status,
        created: created.into(),
        uuid,
        temporary: instance.ephemeral,
        saved_memory: instance.stateful,
    })
}

#[derive(Deserialize)]
struct Operation {
    id: String,
    status_code: i64,
    err: Option<String>,
}

/// The ID of the operation that Incus started.
pub(crate) fn accepted(body: &[u8]) -> Option<String> {
    let operation: Operation = metadata("async", body)?;
    is_uuid(&operation.id).then_some(operation.id)
}

/// The error is raw here, so only tests can print it.
#[derive(PartialEq, Eq)]
#[cfg_attr(test, derive(Debug))]
pub(crate) enum Progress {
    Running,
    Success,
    Failure(String),
}

fn progress(body: &[u8], id: &str) -> Option<Progress> {
    let operation: Operation =
        metadata("sync", body).filter(|operation: &Operation| operation.id == id)?;
    Some(match operation.status_code {
        200 => Progress::Success,
        201.. => Progress::Failure(operation.err.unwrap_or_default()),
        _ => Progress::Running,
    })
}

pub(crate) fn refusal(body: &[u8]) -> Option<Message> {
    #[derive(Deserialize)]
    struct Refusal {
        error: String,
    }
    let refusal: Refusal = serde_json::from_slice(body).ok()?;
    Message::new(&refusal.error)
}

/// Whether Incus says that the instance did not shut down in time. The time
/// alone does not show it: a start can fail late too, and so can the cleanup
/// after a stop. Incus 7.0.2 words it so for both types of instance.
fn out_of_time(action: Action, took: Duration, clean: Duration, error: &str) -> bool {
    matches!(action, Action::Stop | Action::Restart)
        && took >= clean
        && error.starts_with("Failed shutting down instance")
        && error.ends_with("context deadline exceeded")
}

// Following

/// How an operation is followed.
#[derive(Clone, Copy)]
pub(crate) struct Patience {
    /// One held wait.
    pub held: Duration,
    /// The first and the longest pause before a lost wait is repeated.
    pub retry: (Duration, Duration),
    pub until: Instant,
    /// Each answer that it still runs allows this much more.
    pub renewed: Option<Duration>,
}

/// Wait until the operation has ended. `None` if that cannot be known. Asking
/// changes nothing, so it can be repeated.
pub(crate) async fn follow(
    place: &mut signal::Receiver<Endpoint>,
    identity: &Identity,
    project: &str,
    id: &str,
    patience: Patience,
) -> Option<Progress> {
    let project = encoded(project);
    let path = format!("/1.0/operations/{id}/wait?project={project}&timeout=30");
    let Patience {
        held,
        retry: (first, longest),
        mut until,
        renewed,
    } = patience;
    let mut pause = first;
    while Instant::now() < until {
        let asked = Instant::now();
        let deadline = until.min(asked + held);
        let endpoint = place.borrow_and_update().clone();
        match get(&endpoint, identity, &path, OPERATION_LIMIT, deadline).await {
            // Incus forgets an operation soon after its end.
            Some(Reply { status: 404, .. }) => return None,
            Some(Reply {
                status: 200,
                body: Some(body),
                ..
            }) => match progress(&body, id) {
                Some(Progress::Running) => {
                    if let Some(more) = renewed {
                        until = Instant::now() + more;
                    }
                    // The answer was held, so ask again at once.
                    if asked.elapsed() >= first {
                        pause = first;
                        continue;
                    }
                }
                None => {}
                ended => return ended,
            },
            _ => {}
        }
        // Go on sooner if the server is published anew.
        let wake = until.min(Instant::now() + pause);
        tokio::select! {
            changed = place.changed() => changed.ok()?,
            () = sleep_until(wake) => {}
        }
        pause = longest.min(pause * 2);
    }
    None
}

// The work

async fn read(
    endpoint: &Endpoint,
    identity: &Identity,
    key: &InstanceKey,
    limit: Duration,
) -> Result<Subject, Blocked> {
    let path = path(key, "").ok_or(Blocked::Unreadable)?;
    let deadline = Instant::now() + limit;
    match get(endpoint, identity, &path, INSTANCE_LIMIT, deadline).await {
        Some(Reply {
            status: 200,
            body: Some(body),
            ..
        }) => subject(&body, &key.1).ok_or(Blocked::Unreadable),
        Some(Reply { status: 404, .. }) => Err(Blocked::Gone),
        _ => Err(Blocked::Unreadable),
    }
}

/// What the work has done so far.
#[derive(Debug)]
enum Step {
    Read(Result<Subject, Blocked>),
    /// From here on the server may have the request.
    Sending,
    Accepted,
    Ended(Outcome),
}

/// One confirmed action.
struct Work {
    /// The installation. Its address can change while it restarts.
    place: signal::Receiver<Endpoint>,
    identity: Arc<Identity>,
    run: Run,
    steps: mpsc::UnboundedSender<Step>,
    pace: Pace,
}

impl Work {
    async fn carry_out(mut self) {
        let outcome = self.act().await;
        self.report(Step::Ended(outcome));
    }

    fn report(&self, step: Step) {
        let _ = self.steps.send(step);
    }

    async fn read(&self) -> Result<Subject, Blocked> {
        let endpoint = self.place.borrow().clone();
        read(&endpoint, &self.identity, &self.run.key, self.pace.read).await
    }

    async fn act(&mut self) -> Outcome {
        let endpoint = self.place.borrow().clone();
        let Some(request) = change(&endpoint, &self.run) else {
            return Outcome::NotSent(Blocked::Unreadable);
        };
        // Incus takes no condition with the request, so compare just before.
        let run = &self.run;
        let same = read(&endpoint, &self.identity, &run.key, self.pace.read).await;
        if let Err(why) = same.and_then(|now| run.subject.still(&now, run.action)) {
            return Outcome::NotSent(why);
        }
        let connect = transport::connect_tls(&endpoint, Some(&self.identity));
        let Ok(Ok(stream)) = timeout(self.pace.connect, connect).await else {
            return Outcome::NotSent(Blocked::NoConnection);
        };
        self.report(Step::Sending);
        let sent = Instant::now();
        let deadline = sent + self.pace.answer;
        let operation = match http::exchange(stream, &request, OPERATION_LIMIT, deadline).await {
            Some(Reply {
                status: 202,
                body: Some(body),
                ..
            }) => accepted(&body),
            Some(Reply {
                status: status @ 400..500,
                body,
                ..
            }) => {
                return Outcome::Refused {
                    gone: status == 404,
                    message: body.and_then(|body| refusal(&body)),
                };
            }
            // Even an error from the gateway does not say whether Incus has
            // the request.
            _ => None,
        };
        let Some(id) = operation else {
            return self.unknown(false).await;
        };
        self.report(Step::Accepted);
        let patience = Patience {
            held: self.pace.held,
            retry: self.pace.retry,
            until: sent + self.pace.follow,
            renewed: None,
        };
        let project = &self.run.key.0;
        match follow(&mut self.place, &self.identity, project, &id, patience).await {
            Some(Progress::Success) => Outcome::Done,
            // Incus does not say when an operation failed. Counted from
            // before the request, this is never less than what it took.
            Some(Progress::Failure(error))
                if out_of_time(self.run.action, sent.elapsed(), self.pace.clean, &error) =>
            {
                let now = self.read().await;
                let run = &self.run;
                Outcome::OutOfTime {
                    force: now.is_ok_and(|now| run.subject.still(&now, run.action).is_ok()),
                }
            }
            Some(Progress::Failure(error)) => Outcome::Failed(Message::new(&error)),
            _ => self.unknown(true).await,
        }
    }

    /// Look at the instance once. That says where it is now, not whether
    /// this request brought it there.
    async fn unknown(&self, accepted: bool) -> Outcome {
        let now = self.read().await.ok();
        let same = now.filter(|now| self.run.subject.became(now));
        Outcome::Unknown {
            accepted,
            status: same.map(|now| now.status),
        }
    }
}

// The owner's side

/// What the owner asked for last. Numbers tell one time from the next, since
/// the driver may see only the latest state.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Wish {
    asked: u64,
    /// The open confirmation.
    ask: Option<(u64, InstanceKey, Action)>,
    confirmed: u64,
}

impl Wish {
    pub fn ask(&mut self, key: InstanceKey, action: Action) -> u64 {
        self.asked += 1;
        self.ask = Some((self.asked, key, action));
        self.asked
    }
    /// Whether this is the first time for the open confirmation. It stays
    /// open here, so that the driver can still say why nothing was sent.
    pub fn confirm(&mut self, id: u64) -> bool {
        let first = self.ask.as_ref().is_some_and(|ask| ask.0 == id) && self.confirmed != id;
        if first {
            self.confirmed = id;
        }
        first
    }
    pub fn dismiss(&mut self) -> bool {
        self.ask.take().is_some()
    }
}

/// Work under way. Dropping it stops it. What was sent stays sent.
pub(crate) struct Job<S> {
    pub steps: mpsc::UnboundedReceiver<S>,
    task: AbortHandle,
}

impl<S> Drop for Job<S> {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// How an action reaches one installation.
struct Reach {
    place: signal::Sender<Endpoint>,
    identity: Arc<Identity>,
}

/// The driver's part: one confirmation and one action at a time.
pub struct Desk {
    out: async_channel::Sender<Actions>,
    shown: Actions,
    state: Actions,
    wish: Wish,
    reach: Option<Reach>,
    job: Option<Job<Step>>,
    /// Whether the request was sent, and then whether it was accepted.
    sent: Option<bool>,
}

impl Desk {
    pub fn new(out: async_channel::Sender<Actions>) -> Self {
        Self {
            out,
            shown: Actions::default(),
            state: Actions::default(),
            wish: Wish::default(),
            reach: None,
            job: None,
            sent: None,
        }
    }

    /// Carry out what the owner confirmed. Do this before anything else the
    /// owner did, such as leaving the page right afterwards.
    pub fn confirm(&mut self, wish: &Wish, tasks: &mut JoinSet<()>) {
        if wish.confirmed == self.wish.confirmed {
            return;
        }
        self.wish.confirmed = wish.confirmed;
        let Some(run) = self.state.confirm(wish.confirmed) else {
            return;
        };
        self.sent = None;
        self.job = self.reach.as_ref().map(|reach| {
            let (place, identity) = (reach.place.subscribe(), reach.identity.clone());
            spawn(tasks, |steps| {
                Work {
                    place,
                    identity,
                    run,
                    steps,
                    pace: PACE,
                }
                .carry_out()
            })
        });
        if self.job.is_none() {
            self.state.finish(Outcome::NotSent(Blocked::Unreadable));
        }
    }

    /// Open or close a confirmation.
    pub fn ask(
        &mut self,
        wish: &Wish,
        roster: &Roster,
        endpoint: Option<&Endpoint>,
        store: &Store,
        tasks: &mut JoinSet<()>,
    ) {
        if wish.ask == self.wish.ask {
            return;
        }
        self.wish.ask.clone_from(&wish.ask);
        let running = self.state.is_running();
        if !running {
            self.job = None;
        }
        let Some((id, key, action)) = wish.ask.clone() else {
            self.state.dismiss();
            return;
        };
        if !self.state.ask(id, key.clone(), action, roster) {
            return;
        }
        let Some((endpoint, identity)) = endpoint.cloned().zip(store.load().ok()) else {
            self.state.checked(Err(Blocked::Unreadable));
            return;
        };
        let identity = Arc::new(identity);
        self.reach = Some(Reach {
            place: signal::channel(endpoint.clone()).0,
            identity: identity.clone(),
        });
        self.job = Some(spawn(tasks, |steps| async move {
            let _ = steps.send(Step::Read(
                read(&endpoint, &identity, &key, PACE.read).await,
            ));
        }));
    }

    /// The app quits. What was accepted goes on in Macus.
    pub fn quit(&mut self) {
        self.job = None;
    }

    /// The owner opened or left an instance.
    pub fn leave(&mut self) {
        self.state.leave();
    }

    /// The same installation, perhaps at another address.
    pub fn place(&self, endpoint: &Endpoint) {
        if let Some(reach) = &self.reach {
            reach.place.send_if_modified(|place| {
                let moved = place != endpoint;
                place.clone_from(endpoint);
                moved
            });
        }
    }

    /// Wait for the next step, or forever without work.
    pub async fn next(&mut self) -> Next {
        match &mut self.job {
            Some(job) => Next(job.steps.recv().await),
            None => std::future::pending().await,
        }
    }

    pub fn take(&mut self, Next(step): Next) {
        match step {
            Some(Step::Sending) => self.sent = Some(false),
            Some(Step::Accepted) => self.sent = Some(true),
            Some(Step::Read(answer)) => {
                self.job = None;
                self.state.checked(answer);
            }
            Some(Step::Ended(outcome)) => {
                self.job = None;
                self.state.finish(outcome);
            }
            // The work ended without a word.
            None => self.end(Blocked::Unreadable),
        }
    }

    /// Stop whatever is under way for good.
    pub fn end(&mut self, why: Blocked) {
        // It may have got further than was read.
        while let Some(Ok(step)) = self.job.as_mut().map(|job| job.steps.try_recv()) {
            self.take(Next(Some(step)));
        }
        self.job = None;
        self.reach = None;
        self.state.lose(why, self.sent);
    }

    /// Follow the list and show what changed.
    pub fn publish(&mut self, roster: &Roster) {
        self.state.follow(roster);
        if self.shown != self.state {
            self.shown = self.state.clone();
            let _ = self.out.force_send(self.state.clone());
        }
    }
}

/// What [`Desk::next`] waited for.
pub struct Next(Option<Step>);

pub(crate) fn spawn<S, W: Future<Output = ()> + Send + 'static>(
    tasks: &mut JoinSet<()>,
    work: impl FnOnce(mpsc::UnboundedSender<S>) -> W,
) -> Job<S> {
    while tasks.try_join_next().is_some() {}
    let (send, steps) = mpsc::unbounded_channel();
    let task = tasks.spawn(work(send));
    Job { steps, task }
}

#[cfg(test)]
#[path = "actions_tests.rs"]
pub(crate) mod tests;
