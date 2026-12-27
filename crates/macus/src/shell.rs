//! One shell in the open instance, through the native Incus API and with this
//! app's certificate, never the owner's credential. One click sends one
//! request to start it. Input and output have connections of their own, apart
//! from the live one. What passes through them is private, and Incus can
//! print secrets, so nothing here can be printed.
use crate::{
    actions::{Job, get, is_uuid, metadata, path, spawn},
    discovery::Endpoint,
    http::{self, Reply},
    identity::{Identity, Store},
    transport::{self, Socket},
};
use futures_util::{SinkExt, StreamExt};
use observation::{InstanceKey, NoShell, Roster, ShellEnd, ShellSize, ShellState, ShellUser};
use serde::Deserialize;
use serde_json::json;
use std::{
    fmt,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::Duration,
};
use tokio::{
    sync::{mpsc, watch as signal},
    task::JoinSet,
    time::{Instant, sleep, sleep_until, timeout},
};
use tokio_tungstenite::tungstenite::{Message, protocol::CloseFrame};

/// Opens the user's own login shell. Without `su` only root can have one, or
/// another user's name would open a root shell.
const SCRIPT: &str = r#"if command -v su >/dev/null 2>&1; then exec su -l "$1"; fi
[ "$1" = root ] || exit 125
cd; exec sh -l"#;

/// The most an answer may hold.
const ANSWER_LIMIT: usize = 64 << 10;
/// The largest message of a program. A larger one ends the shell.
const OUTPUT_LIMIT: usize = 1 << 20;
/// Incus sends nothing on the control connection.
const CONTROL_LIMIT: usize = 64 << 10;
/// The most input that waits to be sent.
pub const INPUT_LIMIT: usize = 2 << 20;
/// Input is sent in messages of at most this size, which leaves the gateway
/// room to hold it back.
const INPUT_MESSAGE: usize = 16 << 10;
/// How many messages of output wait to be shown. Beyond it none is read, and
/// the program waits.
const OUTPUT_WAITING: usize = 4;

/// How long each part may take.
#[derive(Clone, Copy)]
struct Pace {
    /// Connecting to send the request, and then its answer.
    connect: Duration,
    answer: Duration,
    /// Opening both connections. Incus gives up after 10 seconds as well.
    join: Duration,
    /// Between two sizes.
    resize: Duration,
    /// Saying goodbye.
    close: Duration,
    /// Reading the status. Incus holds this answer for 5 seconds at most.
    status: Duration,
    /// How long the last output may follow a stop of the instance.
    drain: Duration,
    /// How long the list can still explain an end.
    explain: Duration,
}

const PACE: Pace = Pace {
    connect: Duration::from_secs(10),
    answer: Duration::from_secs(15),
    join: Duration::from_secs(10),
    resize: Duration::from_millis(50),
    close: Duration::from_secs(1),
    status: Duration::from_secs(7),
    drain: Duration::from_secs(1),
    explain: Duration::from_secs(5),
};

/// What is typed, pasted or shown. Debug output says only that it exists.
#[derive(Clone, PartialEq, Eq)]
pub struct Content(Vec<u8>);

impl Content {
    pub fn new(bytes: impl Into<Vec<u8>>) -> Self {
        Self(bytes.into())
    }
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}

impl fmt::Debug for Content {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Content(..)")
    }
}

// The owner's side

/// Why input was not taken. Nothing of it is sent, then or later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Untaken {
    /// The shell is not open yet or has ended.
    NotOpen,
    /// The instance is paused.
    Paused,
    /// Too much waits to be sent.
    Full,
}

/// Whether input is taken, and how much of it waits.
#[derive(Default)]
struct Gate(Mutex<Queue>);

#[derive(Default)]
struct Queue {
    open: bool,
    /// It has ended, so nothing opens it again.
    over: bool,
    paused: bool,
    waiting: usize,
    used: bool,
}

impl Gate {
    fn open(&self, paused: bool) {
        let mut queue = self.0.lock().unwrap();
        (queue.open, queue.paused) = (!queue.over, paused);
    }
    /// Take nothing more, for good. Returns whether anything was taken.
    fn finish(&self) -> bool {
        let mut queue = self.0.lock().unwrap();
        (queue.open, queue.over) = (false, true);
        queue.used
    }
    fn is_open(&self) -> bool {
        self.0.lock().unwrap().open
    }
    fn sent(&self, bytes: usize) {
        self.0.lock().unwrap().waiting -= bytes;
    }
}

/// The owner's end of one shell. Dropping it ends the shell.
pub struct Shell {
    gate: Arc<Gate>,
    input: async_channel::Sender<Content>,
    size: signal::Sender<ShellSize>,
    output: async_channel::Receiver<Content>,
    states: async_channel::Receiver<ShellState>,
}

impl Shell {
    /// Send input as a whole or not at all.
    pub fn send(&self, input: Content) -> Result<(), Untaken> {
        let mut queue = self.gate.0.lock().unwrap();
        if !queue.open {
            return Err(Untaken::NotOpen);
        }
        if queue.paused {
            return Err(Untaken::Paused);
        }
        let size = input.0.len();
        // It would wait without counting.
        if size == 0 {
            return Ok(());
        }
        if size > INPUT_LIMIT - queue.waiting {
            return Err(Untaken::Full);
        }
        self.input
            .try_send(input)
            .map_err(|_| Untaken::NotOpen)
            .inspect(|()| {
                queue.waiting += size;
                queue.used = true;
            })
    }
    /// Tell the program its size. Only the latest is sent.
    pub fn resize(&self, size: ShellSize) {
        self.size.send_if_modified(|now| {
            let changed = *now != size;
            *now = size;
            changed
        });
    }
    /// What the shell shows. While this is not read, the program waits. It
    /// closes after the last output.
    pub fn output(&self) -> async_channel::Receiver<Content> {
        self.output.clone()
    }
    /// The state, each time it changes. Only one receiver gets each state. It
    /// closes when another shell opens or the page is left.
    pub fn states(&self) -> async_channel::Receiver<ShellState> {
        self.states.clone()
    }
}

/// The owner's click, with the other end of the shell.
#[derive(Clone)]
pub struct Request {
    id: u64,
    key: InstanceKey,
    user: ShellUser,
    gate: Arc<Gate>,
    input: async_channel::Receiver<Content>,
    size: signal::Receiver<ShellSize>,
    output: async_channel::Sender<Content>,
    states: async_channel::Sender<ShellState>,
}

impl Request {
    pub fn new(id: u64, key: InstanceKey, user: ShellUser, size: ShellSize) -> (Self, Shell) {
        let gate = Arc::<Gate>::default();
        // Its size is limited by the gate.
        let (send, input) = async_channel::unbounded();
        let (resize, size) = signal::channel(size);
        let (output, shown) = async_channel::bounded(OUTPUT_WAITING);
        let (states, state) = async_channel::bounded(1);
        let shell = Shell {
            gate: gate.clone(),
            input: send,
            size: resize,
            output: shown,
            states: state,
        };
        let request = Self {
            id,
            key,
            user,
            gate,
            input,
            size,
            output,
            states,
        };
        (request, shell)
    }
    /// Wait until the owner's end is dropped. A size that changes meanwhile
    /// stays news.
    fn left(&self) -> impl Future<Output = ()> + use<> {
        let mut size = self.size.clone();
        async move { while size.changed().await.is_ok() {} }
    }
}

/// Each click has its own number.
impl PartialEq for Request {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Request {}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Request(..)")
    }
}

// Requests and answers

fn start(endpoint: &Endpoint, request: &Request, size: ShellSize) -> Option<String> {
    let path = path(&request.key, "/exec")?;
    let body = json!({
        "command": ["sh", "-c", SCRIPT, "macus-shell", request.user.name()],
        "environment": {"TERM": "xterm-256color"},
        "interactive": true,
        "wait-for-websocket": true,
        "width": size.columns,
        "height": size.rows,
    })
    .to_string();
    Some(format!(
        "POST {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        endpoint.authority(),
        body.len()
    ))
}

/// The command that Incus prepared and the secrets of its two connections.
struct Prepared {
    id: String,
    terminal: String,
    control: String,
}

fn prepared(body: &[u8]) -> Option<Prepared> {
    #[derive(Deserialize)]
    struct Operation {
        id: String,
        metadata: Metadata,
    }
    #[derive(Deserialize)]
    struct Metadata {
        fds: Secrets,
    }
    #[derive(Deserialize)]
    struct Secrets {
        #[serde(rename = "0")]
        terminal: String,
        control: String,
    }
    let operation: Operation = metadata("async", body)?;
    let Secrets { terminal, control } = operation.metadata.fds;
    // They become part of an address.
    let secret = |text: &str| text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit());
    let valid = is_uuid(&operation.id) && secret(&terminal) && secret(&control);
    valid.then_some(Prepared {
        id: operation.id,
        terminal,
        control,
    })
}

/// How the command ended.
#[derive(Clone, Copy, Default)]
#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
struct Status {
    /// Incus gives -1 if there is none.
    code: Option<u8>,
    failed: bool,
}

fn status(body: &[u8], id: &str) -> Option<Status> {
    #[derive(Deserialize)]
    struct Operation {
        id: String,
        status_code: i64,
        metadata: Option<Metadata>,
    }
    #[derive(Deserialize)]
    struct Metadata {
        r#return: Option<i64>,
    }
    let operation: Operation = metadata("sync", body)?;
    // Below 200 it has not ended.
    (operation.id == id && operation.status_code >= 200).then(|| Status {
        code: operation
            .metadata
            .and_then(|data| u8::try_from(data.r#return?).ok()),
        failed: operation.status_code >= 400,
    })
}

// The end

/// How a connection ended.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(test, derive(Debug))]
enum Cut {
    /// The gateway's time limit.
    Deadline,
    /// The gateway ended it for another reason of its own.
    Policy,
    /// Any other close, also that of a program which ended.
    Closed,
    Lost,
}

fn cut(frame: Option<&CloseFrame>) -> Cut {
    match frame.map(|frame| (u16::from(frame.code), frame.reason.as_str())) {
        Some((1008, "Gateway WebSocket deadline")) => Cut::Deadline,
        Some((1008, _)) => Cut::Policy,
        _ => Cut::Closed,
    }
}

/// How the shell's own connection ended.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(test, derive(Debug))]
enum Last {
    /// Incus said that nothing more comes.
    Finished,
    Cut(Cut),
}

/// What is known when a shell has ended.
struct Facts {
    last: Last,
    /// How the control connection ended before that, if it did.
    control: Option<Cut>,
    status: Option<Status>,
    /// Nothing was shown and nothing typed.
    quiet: bool,
    machine: bool,
}

impl Facts {
    /// Whether the status could say more. It cannot if the gateway ended the
    /// program, and it cannot be asked without a connection.
    fn status_matters(&self) -> bool {
        match (self.control, self.last) {
            (Some(Cut::Deadline | Cut::Policy), _) => false,
            (_, Last::Finished) => true,
            (_, Last::Cut(cut)) => cut == Cut::Closed && self.machine && self.quiet,
        }
    }
    fn reason(&self) -> ShellEnd {
        let status = self.status.unwrap_or_default();
        // The gateway's reason comes first: the program ends because of it.
        match (self.control, self.last) {
            (Some(Cut::Deadline), _) | (_, Last::Cut(Cut::Deadline)) => ShellEnd::TimeLimit,
            (Some(Cut::Policy), _) | (_, Last::Cut(Cut::Policy)) => ShellEnd::Closed,
            _ if self.machine && self.quiet && status.failed => ShellEnd::AgentSilent,
            (_, Last::Cut(Cut::Closed)) => ShellEnd::Closed,
            (_, Last::Cut(Cut::Lost)) => ShellEnd::Lost,
            (_, Last::Finished) => match status.code {
                Some(126 | 127) if self.quiet => ShellEnd::NoSh,
                Some(125) if self.quiet => ShellEnd::NoSu,
                code => ShellEnd::Exited(code),
            },
        }
    }
}

// The work

enum Step {
    /// Both connections are open, and Incus starts the shell.
    Open,
    Ended(ShellEnd),
}

struct Links {
    id: String,
    terminal: Socket,
    control: Socket,
}

/// One shell, from the click to its end.
struct Work {
    endpoint: Endpoint,
    identity: Identity,
    request: Request,
    machine: bool,
    steps: mpsc::UnboundedSender<Step>,
    pace: Pace,
}

impl Work {
    async fn carry_out(mut self) {
        let mut size = *self.request.size.borrow_and_update();
        let left = self.request.left();
        let opened = tokio::select! {
            biased;
            // Incus starts nothing before both connections are open.
            () = left => None,
            opened = self.open(size) => Some(opened),
        };
        let end = match opened {
            Some(Ok(links)) => {
                let _ = self.steps.send(Step::Open);
                self.hold(links, &mut size).await
            }
            Some(Err(end)) => Some(end),
            None => None,
        };
        // What was read before can still be shown.
        self.request.output.close();
        if let Some(end) = end {
            let _ = self.steps.send(Step::Ended(end));
        }
    }

    /// Send the one request and open what its answer names. Nothing here is
    /// tried again: Incus may have the request.
    async fn open(&self, size: ShellSize) -> Result<Links, ShellEnd> {
        let Self {
            endpoint,
            identity,
            pace,
            ..
        } = self;
        let request = start(endpoint, &self.request, size).ok_or(ShellEnd::NotOpened)?;
        let connect = transport::connect_tls(endpoint, Some(identity));
        let Ok(Ok(stream)) = timeout(pace.connect, connect).await else {
            return Err(ShellEnd::NotOpened);
        };
        let deadline = Instant::now() + pace.answer;
        let prepared = match http::exchange(stream, &request, ANSWER_LIMIT, deadline).await {
            Some(Reply {
                status: 202,
                body: Some(body),
                ..
            }) => prepared(&body).ok_or(ShellEnd::NotOpened)?,
            Some(Reply { status: 404, .. }) => return Err(ShellEnd::Gone),
            Some(Reply { status: 503, .. }) => return Err(ShellEnd::Busy),
            _ => return Err(ShellEnd::NotOpened),
        };
        let Prepared {
            id,
            terminal,
            control,
        } = prepared;
        let join = async |secret: &str, limit| {
            let path = format!("/1.0/operations/{id}/websocket?secret={secret}");
            transport::connect_native(endpoint, identity, &path, limit)
                .await
                .map_err(|status| match status {
                    Some(503) => ShellEnd::Busy,
                    _ => ShellEnd::NotOpened,
                })
        };
        let both = async {
            tokio::try_join!(join(&control, CONTROL_LIMIT), join(&terminal, OUTPUT_LIMIT))
        };
        let (control, terminal) = timeout(pace.join, both)
            .await
            .map_err(|_| ShellEnd::NotOpened)??;
        Ok(Links {
            id,
            terminal,
            control,
        })
    }

    /// Carry input and output until the shell ends. `None` if the owner left.
    async fn hold(&mut self, links: Links, size: &mut ShellSize) -> Option<ShellEnd> {
        let Links {
            id,
            terminal,
            control,
        } = links;
        let (mut keys, mut screen) = terminal.split();
        let (mut control, mut signs) = control.split();
        let Request {
            gate,
            input,
            size: wanted,
            output,
            ..
        } = &mut self.request;
        let shown = AtomicBool::new(false);
        let ended = OnceLock::new();

        // Reads the next message only when this one has room, so the program
        // waits instead of filling the memory.
        let read = async {
            loop {
                let last = match screen.next().await {
                    Some(Ok(Message::Binary(bytes))) => {
                        shown.fetch_or(!bytes.is_empty(), Relaxed);
                        if output.send(Content(bytes.into())).await.is_err() {
                            return None;
                        }
                        continue;
                    }
                    Some(Ok(Message::Text(_))) => Last::Finished,
                    Some(Ok(Message::Close(frame))) => Last::Cut(cut(frame.as_ref())),
                    Some(Ok(_)) => continue,
                    Some(Err(_)) | None => Last::Cut(Cut::Lost),
                };
                return Some(last);
            }
        };
        // Goes on while output is held back, so that Control-C arrives.
        let write = async {
            while let Ok(first) = input.recv().await {
                let mut bytes = first.0;
                while bytes.len() < INPUT_MESSAGE
                    && let Ok(mut more) = input.try_recv()
                {
                    bytes.append(&mut more.0);
                }
                for part in bytes.chunks(INPUT_MESSAGE) {
                    // The list can end the shell before the connection does.
                    if gate.is_open() {
                        // Reading tells how the connection ended.
                        let _ = keys.send(Message::binary(part.to_vec())).await;
                    }
                    gate.sent(part.len());
                }
            }
            None
        };
        let steer = async {
            loop {
                tokio::select! {
                    // The rest of the output can still arrive after its end.
                    sign = signs.next() => match sign {
                        Some(Ok(Message::Close(frame))) => {
                            // Reading on answers the close.
                            let _ = ended.set(cut(frame.as_ref()));
                        }
                        Some(Ok(_)) => {}
                        Some(Err(_)) | None => {
                            let _ = ended.set(Cut::Lost);
                            return std::future::pending().await;
                        }
                    },
                    changed = wanted.changed() => {
                        if changed.is_err() {
                            return None;
                        }
                        let now = *wanted.borrow_and_update();
                        if now != *size {
                            *size = now;
                            let _ = control.send(resized(now)).await;
                            sleep(self.pace.resize).await;
                        }
                    }
                }
            }
        };
        let last = tokio::select! {
            last = read => last,
            left = write => left,
            left = steer => left,
        };
        // Nothing is sent from here on, though the reason takes longer.
        let used = gate.finish();
        // Incus ends the command only when both are closed.
        let _ = timeout(self.pace.close, async {
            tokio::join!(keys.close(), control.close())
        })
        .await;
        drop((keys, screen, control, signs));

        let mut facts = Facts {
            last: last?,
            control: ended.get().copied(),
            status: None,
            quiet: !shown.load(Relaxed) && !used,
            machine: self.machine,
        };
        if facts.status_matters() {
            facts.status = self.status(&id).await;
        }
        Some(facts.reason())
    }

    async fn status(&self, id: &str) -> Option<Status> {
        let path = format!("/1.0/operations/{id}/wait?timeout=5");
        let deadline = Instant::now() + self.pace.status;
        match get(
            &self.endpoint,
            &self.identity,
            &path,
            ANSWER_LIMIT,
            deadline,
        )
        .await?
        {
            Reply {
                status: 200,
                body: Some(body),
                ..
            } => status(&body, id),
            _ => None,
        }
    }
}

/// Incus reads the numbers as text.
fn resized(size: ShellSize) -> Message {
    let args = json!({"width": size.columns.to_string(), "height": size.rows.to_string()});
    let message = json!({"command": "window-resize", "args": args});
    Message::text(message.to_string())
}

// The driver's part

/// The shell of the open page. At most one is open.
pub struct Shells {
    held: Option<Held>,
    pace: Pace,
}

struct Held {
    request: Request,
    shown: Option<ShellState>,
    state: ShellState,
    paused: bool,
    job: Option<Job<Step>>,
    /// When it ended.
    ended: Option<Instant>,
}

impl Held {
    fn end(&mut self, why: ShellEnd) {
        self.request.gate.finish();
        self.state = ShellState::Ended(why);
        self.ended.get_or_insert_with(Instant::now);
    }
}

/// Nothing is sent or read any more.
impl Drop for Held {
    fn drop(&mut self) {
        self.job = None;
        self.request.gate.finish();
        self.request.output.close();
        self.request.states.close();
    }
}

/// What [`Shells::next`] waited for.
pub struct Next(Option<Step>);

impl Shells {
    pub fn new() -> Self {
        Self {
            held: None,
            pace: PACE,
        }
    }

    /// Open the shell that the owner asked for, once. `None` ends the shell:
    /// its page was left.
    pub fn follow(
        &mut self,
        wanted: Option<&Request>,
        roster: &Roster,
        endpoint: Option<&Endpoint>,
        store: &Store,
        tasks: &mut JoinSet<()>,
    ) {
        if wanted == self.held.as_ref().map(|held| &held.request) {
            return;
        }
        self.held = None;
        let Some(request) = wanted.cloned() else {
            return;
        };
        let mut held = Held {
            request: request.clone(),
            shown: None,
            state: ShellState::Opening,
            paused: false,
            job: None,
            ended: None,
        };
        let open = roster.shell(&request.key).map_err(ShellEnd::Unavailable);
        let open = open.and_then(|()| {
            let reach = endpoint.cloned().zip(store.load().ok());
            reach.ok_or(ShellEnd::NotOpened)
        });
        match open {
            Ok((endpoint, identity)) => {
                let kind = roster.get(&request.key).map(|now| now.kind.as_str());
                let machine = kind == Some("virtual-machine");
                let pace = self.pace;
                held.job = Some(spawn(tasks, |steps| {
                    Work {
                        endpoint,
                        identity,
                        request,
                        machine,
                        steps,
                        pace,
                    }
                    .carry_out()
                }));
            }
            Err(why) => held.end(why),
        }
        self.held = Some(held);
    }

    /// Wait for the next step, or forever without a shell.
    pub async fn next(&mut self) -> Next {
        let drain = self.pace.drain;
        match &mut self.held {
            Some(Held {
                job: Some(job),
                ended,
                ..
            }) => {
                let late = ended.map(|at| at + drain);
                tokio::select! {
                    step = job.steps.recv() => Next(step),
                    () = sleep_until(late.unwrap_or_else(Instant::now)), if late.is_some() => Next(None),
                }
            }
            _ => std::future::pending().await,
        }
    }

    pub fn take(&mut self, Next(step): Next) {
        let Some(held) = &mut self.held else {
            return;
        };
        let ended = held.ended.is_some();
        match step {
            Some(Step::Open) if !ended => {
                held.request.gate.open(held.paused);
                held.state = ShellState::Open {
                    paused: held.paused,
                };
            }
            Some(Step::Open) => {}
            step => {
                held.job = None;
                held.request.output.close();
                // The list may have said why already.
                if !ended {
                    held.end(match step {
                        Some(Step::Ended(why)) => why,
                        _ => ShellEnd::Lost,
                    });
                }
            }
        }
    }

    /// Access was removed, or another installation was selected. This holds
    /// for an ended shell as well, whose text is still there.
    pub fn withdraw(&mut self) {
        if let Some(held) = &mut self.held {
            held.job = None;
            held.request.output.close();
            held.end(ShellEnd::Withdrawn);
        }
    }

    /// The app quits.
    pub fn quit(&mut self) {
        self.held = None;
    }

    /// Follow the list and show what changed.
    pub fn publish(&mut self, roster: &Roster) {
        let Some(held) = &mut self.held else {
            return;
        };
        held.follow(roster, self.pace.explain);
        if held.shown != Some(held.state) {
            held.shown = Some(held.state);
            let _ = held.request.states.force_send(held.state);
        }
    }
}

impl Held {
    /// Only a current list says that the instance stopped, was removed or is
    /// paused.
    fn follow(&mut self, roster: &Roster, explain: Duration) {
        let why = match roster.shell(&self.request.key) {
            Err(NoShell::NotCurrent) => return,
            Err(NoShell::Gone) => Some(ShellEnd::Gone),
            _ if roster
                .get(&self.request.key)
                .is_some_and(|now| now.status == "Stopped") =>
            {
                Some(ShellEnd::Stopped)
            }
            open => {
                self.paused = open == Err(NoShell::Paused);
                None
            }
        };
        match (self.state, why) {
            (ShellState::Ended(end), Some(why)) => {
                let soon = self.ended.is_some_and(|at| at.elapsed() < explain);
                if end.may_be_a_stop() && soon {
                    self.state = ShellState::Ended(why);
                }
            }
            (ShellState::Ended(_), None) => {}
            (ShellState::Opening, Some(why)) => {
                self.job = None;
                self.request.output.close();
                self.end(why);
            }
            // Its last output may still come.
            (ShellState::Open { .. }, Some(why)) => self.end(why),
            (ShellState::Opening, None) => {}
            (ShellState::Open { .. }, None) => {
                self.request.gate.open(self.paused);
                self.state = ShellState::Open {
                    paused: self.paused,
                };
            }
        }
    }
}

#[cfg(test)]
#[path = "shell_tests.rs"]
mod tests;
