use super::*;
use crate::{
    Client,
    actions::tests::request,
    identity::tests::Account,
    instances_tests::{Home, admit, answer, bounded, home, live},
    tests::{Peer, Served, Stream, presented, publish, until},
    transport::tests::server,
};
use observation::{Connection, Instance, InstanceState, Outdated, Page, Update};
use serde_json::Value;
use std::sync::Mutex as Shared;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_tungstenite::{
    WebSocketStream, accept_hdr_async,
    tungstenite::handshake::server::{ErrorResponse, Request as Asked, Response},
};

const ID: &str = "0b9f1c52-1111-4222-8333-444455556666";
/// The secrets of the two connections.
const TERMINAL: &str = "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
const CONTROL: &str = "c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2";
const SIZE: ShellSize = ShellSize {
    columns: 90,
    rows: 24,
};
/// A limit that a test waits for.
const SHORT: Duration = Duration::from_millis(300);
const DEADLINE: &str = "Gateway WebSocket deadline";

fn key() -> InstanceKey {
    ("default".into(), "c1".into())
}

fn root() -> ShellUser {
    ShellUser::new("root").unwrap()
}

fn text(status: u16, body: &str) -> String {
    format!(
        "HTTP/1.1 {status} Synthetic\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

/// The answer of Incus to the request, with one value changed.
fn started(pointer: &str, value: &str) -> String {
    let mut body = json!({
        "type": "async",
        "status_code": 100,
        "operation": format!("/1.0/operations/{ID}"),
        "metadata": {
            "id": ID,
            "class": "websocket",
            "status_code": 103,
            "metadata": {
                "command": ["sh"],
                "environment": {"TERM": "xterm-256color"},
                "fds": {"0": TERMINAL, "control": CONTROL},
                "interactive": true,
            },
        },
    });
    if !pointer.is_empty() {
        *body.pointer_mut(pointer).unwrap() = value.into();
    }
    body.to_string()
}

/// The answer to the question about the end, in chunks as the gateway relays
/// it.
fn ended(status_code: u16, code: Option<i64>) -> String {
    let mut data = json!({"fds": {"0": TERMINAL, "control": CONTROL}});
    if let Some(code) = code {
        data["return"] = code.into();
    }
    let operation = json!({"id": ID, "status_code": status_code, "err": "", "metadata": data});
    let body = json!({"type": "sync", "metadata": operation}).to_string();
    let (first, second) = body.split_at(20);
    format!(
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{first}\r\n{:x}\r\n{second}\r\n0\r\n\r\n",
        first.len(),
        second.len()
    )
}

type Wire = WebSocketStream<Stream>;

/// Open one of the two connections, or refuse it with this status.
async fn wire(peer: &Peer, refuse: Option<u16>) -> (Option<Wire>, String) {
    let stream = peer.stream().await;
    assert!(presented(&stream).is_some(), "the app's certificate");
    let mut target = String::new();
    let accept = |asked: &Asked, reply: Response| {
        target = asked.uri().to_string();
        for header in ["authorization", "sec-websocket-protocol", "cookie"] {
            assert!(!asked.headers().contains_key(header), "{header}");
        }
        match refuse {
            Some(status) => {
                let mut refusal = ErrorResponse::new(Some(TERMINAL.into()));
                *refusal.status_mut() = status.try_into().unwrap();
                Err(refusal)
            }
            None => Ok(reply),
        }
    };
    let wire = accept_hdr_async(stream, accept).await.ok();
    (wire, target)
}

/// The server's end of an open shell.
struct Wires {
    control: Wire,
    terminal: Wire,
}

async fn wires(peer: &Peer) -> Wires {
    let mut both = [wire(peer, None).await, wire(peer, None).await];
    both.sort_by_key(|(_, target)| target.contains(TERMINAL));
    let [(control, first), (terminal, second)] = both;
    let path = format!("/1.0/operations/{ID}/websocket?secret=");
    assert_eq!(first, format!("{path}{CONTROL}"));
    assert_eq!(second, format!("{path}{TERMINAL}"));
    Wires {
        control: control.unwrap(),
        terminal: terminal.unwrap(),
    }
}

/// Answer the next request. Returns the request.
async fn say(peer: &Peer, reply: &str) -> String {
    let mut stream = peer.stream().await;
    assert!(presented(&stream).is_some(), "the app's certificate");
    let text = request(&mut stream).await;
    let _ = stream.write_all(reply.as_bytes()).await;
    let _ = stream.shutdown().await;
    text
}

async fn close(wire: &mut Wire, code: u16, reason: &str) {
    let frame = CloseFrame {
        code: code.into(),
        reason: reason.into(),
    };
    wire.close(Some(frame)).await.unwrap();
}

/// Read until the other side has closed.
async fn gone(wire: &mut Wire) -> Vec<Message> {
    let mut rest = Vec::new();
    while let Some(Ok(message)) = wire.next().await {
        if !message.is_close() {
            rest.push(message);
        }
    }
    rest
}

/// This much input, in binary messages.
async fn typed(wire: &mut Wire, size: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    while bytes.len() < size {
        match wire.next().await.unwrap().unwrap() {
            Message::Binary(part) => {
                assert!(part.len() <= INPUT_MESSAGE);
                bytes.extend_from_slice(&part);
            }
            other => panic!("not input: {}", other.len()),
        }
    }
    bytes
}

async fn silent(peer: &Peer) {
    let extra = timeout(SHORT, peer.listener.accept()).await;
    assert!(extra.is_err(), "another connection");
}

/// The driver's part with one shell, a list and a server.
struct Rig {
    peer: Peer,
    endpoint: Endpoint,
    account: Account,
    roster: Roster,
    shells: Shells,
    tasks: JoinSet<()>,
    wanted: Option<Request>,
    shell: Option<Shell>,
}

fn instance(key: &InstanceKey, kind: &str, status: &str) -> Instance {
    Instance {
        project: key.0.clone(),
        name: key.1.clone(),
        kind: kind.into(),
        status: status.into(),
        image: None,
    }
}

impl Rig {
    async fn new() -> Self {
        let (endpoint, listener, tls) = server().await;
        let account = Account::ready();
        let mut roster = Roster::default();
        roster.complete(vec![instance(&key(), "container", "Running")]);
        Self {
            peer: Peer { listener, tls },
            endpoint,
            account,
            roster,
            shells: Shells::new(),
            tasks: JoinSet::new(),
            wanted: None,
            shell: None,
        }
    }
    fn paced(mut self, change: impl FnOnce(&mut Pace)) -> Self {
        change(&mut self.shells.pace);
        self
    }
    fn machine(mut self) -> Self {
        let machine = instance(&key(), "virtual-machine", "Running");
        self.roster.complete(vec![machine]);
        self
    }
    fn click(&mut self) {
        self.click_for(key(), root());
    }
    fn click_for(&mut self, key: InstanceKey, user: ShellUser) {
        let id = self.wanted.as_ref().map_or(1, |request| request.id + 1);
        let (request, shell) = Request::new(id, key, user, SIZE);
        self.wanted = Some(request);
        self.follow();
        self.shell = Some(shell);
        self.shells.publish(&self.roster);
    }
    /// What the driver does for each change of the owner's view.
    fn follow(&mut self) {
        self.shells.follow(
            self.wanted.as_ref(),
            &self.roster,
            Some(&self.endpoint),
            &self.account.store,
            &mut self.tasks,
        );
    }
    fn shell(&self) -> &Shell {
        self.shell.as_ref().unwrap()
    }
    async fn step(&mut self) {
        let step = self.shells.next().await;
        self.shells.take(step);
        self.shells.publish(&self.roster);
    }
    /// The next state.
    async fn state(&mut self) -> ShellState {
        loop {
            if let Ok(state) = self.shell().states.try_recv() {
                return state;
            }
            self.step().await;
        }
    }
    async fn end(&mut self) -> ShellEnd {
        loop {
            if let ShellState::Ended(end) = self.state().await {
                return end;
            }
        }
    }
    /// Click, answer and open both connections.
    async fn open(&mut self) -> Wires {
        self.click();
        assert_eq!(self.state().await, ShellState::Opening);
        say(&self.peer, &text(202, &started("", ""))).await;
        let wires = wires(&self.peer).await;
        assert_eq!(self.state().await, ShellState::Open { paused: false });
        wires
    }
    /// The list changes.
    fn list(&mut self, status: &str) {
        let kind = self.roster.get(&key()).map(|now| now.kind.clone());
        let kind = kind.unwrap_or_else(|| "container".into());
        self.roster.upsert(vec![instance(&key(), &kind, status)]);
        self.shells.publish(&self.roster);
    }
    fn send(&self, bytes: impl Into<Vec<u8>>) -> Result<(), Untaken> {
        self.shell().send(Content::new(bytes))
    }
    /// Everything shown until the end of the output.
    async fn shown(&self) -> Vec<u8> {
        let output = self.shell().output();
        let mut all = Vec::new();
        while let Ok(part) = output.recv().await {
            all.extend(part.into_bytes());
        }
        all
    }
}

/// Let the program end: say so, and answer the question about the status.
async fn finish(peer: &Peer, wires: &mut Wires, status: &str) {
    wires.terminal.send(Message::text("")).await.unwrap();
    // Incus waits for both before it ends the operation.
    gone(&mut wires.terminal).await;
    gone(&mut wires.control).await;
    let asked = say(peer, status).await;
    let line = format!("GET /1.0/operations/{ID}/wait?timeout=5 HTTP/1.1\r\n");
    assert!(asked.starts_with(&line), "{asked}");
}

// The request, its answer and the two connections

#[tokio::test]
async fn a_click_sends_one_exact_request() {
    bounded(async {
        for (key, user, path) in [
            (key(), "root", "/1.0/instances/c1/exec?project=default"),
            (
                ("team a&b".into(), "web?x#1".into()),
                "www-data",
                "/1.0/instances/web%3Fx%231/exec?project=team%20a%26b",
            ),
        ] {
            let mut rig = Rig::new().await;
            rig.roster
                .complete(vec![instance(&key, "container", "Running")]);
            rig.click_for(key, ShellUser::new(user).unwrap());
            // The driver looks at the same click again and again.
            rig.follow();
            let asked = say(&rig.peer, &text(202, &started("", ""))).await;
            rig.follow();
            let (head, body) = asked.split_once("\r\n\r\n").unwrap();
            assert_eq!(
                head,
                format!(
                    "POST {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close",
                    rig.endpoint.authority(),
                    body.len()
                )
            );
            assert_eq!(
                serde_json::from_str::<Value>(body).unwrap(),
                json!({
                    "command": ["sh", "-c", SCRIPT, "macus-shell", user],
                    "environment": {"TERM": "xterm-256color"},
                    "interactive": true,
                    "wait-for-websocket": true,
                    "width": 90,
                    "height": 24,
                })
            );
            assert!(!asked.contains(&rig.endpoint.token));
            // These check their address and headers.
            let _wires = wires(&rig.peer).await;
            assert_eq!(rig.state().await, ShellState::Opening);
            assert_eq!(rig.state().await, ShellState::Open { paused: false });
            rig.follow();
            silent(&rig.peer).await;
        }
    })
    .await;
}

/// The script runs here with invented programs instead of `su` and `sh`.
#[test]
fn the_script_opens_no_root_shell_for_another_user() {
    use std::{fs, os::unix::fs::PermissionsExt, process::Command};
    let folder = tempfile::tempdir().unwrap();
    let program = |name: &str| {
        let path = folder.path().join(name);
        fs::write(&path, format!("#!/bin/sh\necho {name} \"$@\"\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    };
    let run = |user: &str| {
        let output = Command::new("/bin/sh")
            .args(["-c", SCRIPT, "macus-shell", user])
            .env_clear()
            .env("PATH", folder.path())
            .env("HOME", folder.path())
            .output()
            .unwrap();
        assert!(output.stderr.is_empty());
        (
            output.status.code(),
            String::from_utf8(output.stdout).unwrap(),
        )
    };
    program("sh");
    assert_eq!(run("root"), (Some(0), "sh -l\n".into()));
    assert_eq!(run("alice"), (Some(125), String::new()));
    program("su");
    for user in ["root", "alice"] {
        assert_eq!(run(user), (Some(0), format!("su -l {user}\n")));
    }
}

#[tokio::test]
async fn an_answer_can_come_in_chunks() {
    bounded(async {
        let mut rig = Rig::new().await;
        rig.click();
        let body = started("", "");
        let (first, second) = body.split_at(77);
        let answer = format!(
            "HTTP/1.1 202 Accepted\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{first}\r\n{:x}\r\n{second}\r\n0\r\n\r\n",
            first.len(),
            second.len()
        );
        say(&rig.peer, &answer).await;
        let _wires = wires(&rig.peer).await;
        assert_eq!(rig.state().await, ShellState::Opening);
        assert_eq!(rig.state().await, ShellState::Open { paused: false });
    })
    .await;
}

#[tokio::test]
async fn any_other_answer_opens_nothing_and_is_not_asked_again() {
    let long = "f".repeat(65);
    let query = format!("{}&x=1", "f".repeat(60));
    let good = started("", "");
    let large = format!("{good}{}", " ".repeat(ANSWER_LIMIT));
    let mut cases = vec![
        (text(503, &good), ShellEnd::Busy),
        (text(404, &good), ShellEnd::Gone),
        (text(202, &large), ShellEnd::NotOpened),
        (text(202, &good[..90]), ShellEnd::NotOpened),
        (text(202, "[]"), ShellEnd::NotOpened),
        (text(202, ""), ShellEnd::NotOpened),
        // Lost on the way.
        (String::new(), ShellEnd::NotOpened),
        (text(202, &good)[..200].into(), ShellEnd::NotOpened),
        ("HTTP/1.1 202 Accep".into(), ShellEnd::NotOpened),
        ("nonsense\r\n\r\n".into(), ShellEnd::NotOpened),
    ];
    for status in [200, 301, 400, 401, 403, 409, 500, 502] {
        cases.push((text(status, &good), ShellEnd::NotOpened));
    }
    for (pointer, value) in [
        ("/type", "sync"),
        ("/metadata/id", "../../instances"),
        ("/metadata/id", ""),
        ("/metadata/metadata/fds/0", ""),
        ("/metadata/metadata/fds/0", &long),
        ("/metadata/metadata/fds/0", &query),
        ("/metadata/metadata/fds/control", "\r\nX: y"),
    ] {
        cases.push((text(202, &started(pointer, value)), ShellEnd::NotOpened));
    }
    for (reply, expected) in cases {
        bounded(async {
            let mut rig = Rig::new().await;
            rig.click();
            say(&rig.peer, &reply).await;
            assert_eq!(rig.end().await, expected, "{reply}");
            assert_eq!(rig.send("x"), Err(Untaken::NotOpen));
            let extra = timeout(SHORT / 6, rig.peer.listener.accept()).await;
            assert!(extra.is_err(), "{reply}");
        })
        .await;
    }
}

#[tokio::test]
async fn a_silent_server_and_a_wrong_certificate_open_nothing() {
    bounded(async {
        let mut rig = Rig::new().await.paced(|pace| pace.answer = SHORT);
        rig.click();
        let mut stream = rig.peer.stream().await;
        assert!(request(&mut stream).await.starts_with("POST"));
        assert_eq!(rig.end().await, ShellEnd::NotOpened);
        silent(&rig.peer).await;

        let mut rig = Rig::new().await;
        rig.endpoint.fingerprint = "00".repeat(32);
        rig.click();
        let (tcp, _) = rig.peer.listener.accept().await.unwrap();
        assert!(rig.peer.tls.accept(tcp).await.is_err());
        assert_eq!(rig.end().await, ShellEnd::NotOpened);
        silent(&rig.peer).await;

        // Without a certificate of its own the app does not even connect.
        let mut rig = Rig::new().await;
        rig.account = Account::new();
        rig.click();
        assert_eq!(rig.end().await, ShellEnd::NotOpened);
        silent(&rig.peer).await;
    })
    .await;
}

#[tokio::test]
async fn both_connections_must_open() {
    bounded(async {
        for (refuse, expected) in [
            (Some(503), ShellEnd::Busy),
            (Some(403), ShellEnd::NotOpened),
            (Some(302), ShellEnd::NotOpened),
            (None, ShellEnd::NotOpened),
        ] {
            let mut rig = Rig::new().await.paced(|pace| pace.join = SHORT);
            rig.click();
            say(&rig.peer, &text(202, &started("", ""))).await;
            let (first, _) = wire(&rig.peer, None).await;
            // The other one is refused or never answered.
            let held = match refuse {
                Some(status) => {
                    assert!(wire(&rig.peer, Some(status)).await.0.is_none());
                    None
                }
                None => Some(rig.peer.stream().await),
            };
            assert_eq!(rig.end().await, expected);
            assert!(gone(&mut first.unwrap()).await.is_empty());
            silent(&rig.peer).await;
            drop(held);
        }
    })
    .await;
}

#[tokio::test]
async fn nothing_is_sent_without_a_current_running_instance() {
    bounded(async {
        let mut rig = Rig::new().await;
        for (status, why) in [
            ("Stopped", NoShell::NotRunning),
            ("Frozen", NoShell::Paused),
        ] {
            rig.roster
                .upsert(vec![instance(&key(), "container", status)]);
            rig.click();
            assert_eq!(
                rig.state().await,
                ShellState::Ended(ShellEnd::Unavailable(why))
            );
        }
        rig.roster.remove(&[key()]);
        rig.click();
        let gone = ShellEnd::Unavailable(NoShell::Gone);
        assert_eq!(rig.state().await, ShellState::Ended(gone));
        rig.roster
            .complete(vec![instance(&key(), "container", "Running")]);
        rig.roster.outdated(Outdated::Interrupted);
        rig.click();
        let old = ShellEnd::Unavailable(NoShell::NotCurrent);
        assert_eq!(rig.state().await, ShellState::Ended(old));
        // It runs again. That opens nothing.
        rig.roster
            .complete(vec![instance(&key(), "container", "Running")]);
        rig.follow();
        rig.shells.publish(&rig.roster);
        assert!(rig.shell().states.try_recv().is_err());
        silent(&rig.peer).await;
    })
    .await;
}

// Input, size and output

#[tokio::test]
async fn every_byte_passes_in_both_directions() {
    bounded(async {
        let mut rig = Rig::new().await;
        assert!(rig.shell.is_none());
        let mut wires = rig.open().await;
        let every: Vec<u8> = (0..=255).collect();
        rig.send(every.clone()).unwrap();
        assert_eq!(typed(&mut wires.terminal, 256).await, every);
        // Nothing typed is no message. Text would be the end of input.
        rig.send("").unwrap();
        let paste = "\u{e9}\n".repeat(20_000);
        rig.send(paste.clone()).unwrap();
        let read = typed(&mut wires.terminal, paste.len()).await;
        assert!(read == paste.as_bytes());

        let output = rig.shell().output();
        for part in [&every[..], b"", b"\x1b[31mred"] {
            let part = Message::binary(part.to_vec());
            wires.terminal.send(part).await.unwrap();
        }
        let mut seen = Vec::new();
        while seen.len() < 256 + 8 {
            seen.extend(output.recv().await.unwrap().into_bytes());
        }
        assert_eq!(seen, [&every[..], b"\x1b[31mred"].concat());
    })
    .await;
}

#[tokio::test]
async fn only_the_latest_size_is_told_as_text() {
    bounded(async {
        let mut rig = Rig::new().await;
        let mut wires = rig.open().await;
        let begun = Instant::now();
        rig.shell().resize(SIZE);
        let mut told = Vec::new();
        for columns in 91..=130 {
            rig.shell().resize(ShellSize { columns, ..SIZE });
            // The program prints meanwhile.
            let part = Message::binary(vec![b'x'; 100]);
            wires.terminal.send(part).await.unwrap();
            rig.shell().output().recv().await.unwrap();
            sleep(Duration::from_millis(5)).await;
        }
        // The order of the keys depends on how the whole workspace is built.
        let last = json!({
            "command": "window-resize",
            "args": {"width": "130", "height": "24"},
        });
        while told.last() != Some(&last) {
            let message = wires.control.next().await.unwrap().unwrap();
            assert!(message.is_text());
            told.push(serde_json::from_str::<Value>(message.to_text().unwrap()).unwrap());
        }
        let most = begun.elapsed().as_millis() / 50 + 2;
        assert!(told.len() as u128 <= most, "{told:?}");
        // The same size again is no news.
        rig.shell().resize(ShellSize {
            columns: 130,
            ..SIZE
        });
        assert!(timeout(SHORT, wires.control.next()).await.is_err());
        // Nothing of it is input.
        assert!(timeout(SHORT, wires.terminal.next()).await.is_err());
    })
    .await;
}

#[tokio::test]
async fn a_size_from_before_the_opening_is_told() {
    bounded(async {
        let mut rig = Rig::new().await;
        rig.click();
        let asked = say(&rig.peer, &text(202, &started("", ""))).await;
        assert!(asked.contains(r#""width":90"#));
        rig.shell().resize(ShellSize { rows: 50, ..SIZE });
        let mut wires = wires(&rig.peer).await;
        let message = wires.control.next().await.unwrap().unwrap();
        assert!(message.to_text().unwrap().contains(r#""height":"50""#));
    })
    .await;
}

#[tokio::test]
async fn the_program_waits_while_nobody_reads_and_control_c_arrives() {
    bounded(async {
        let mut rig = Rig::new().await;
        let mut wires = rig.open().await;
        // Numbered, so that a lost or doubled part shows.
        let part = |n: usize| (n as u32).to_be_bytes().repeat(16 << 10);
        let mut sent = 0;
        while timeout(SHORT, wires.terminal.feed(Message::binary(part(sent))))
            .await
            .is_ok()
        {
            sent += 1;
            assert!(sent < 2_000, "the program never waits");
        }
        // The part that timed out is kept or not, so end with the rest.
        rig.send("\x03").unwrap();
        assert_eq!(typed(&mut wires.terminal, 1).await, b"\x03");

        let output = rig.shell().output();
        let reader = tokio::spawn(async move {
            let mut next = 0;
            while let Ok(bytes) = output.recv().await {
                for word in bytes.into_bytes().chunks(4) {
                    assert_eq!(word, ((next / (16 << 10)) as u32).to_be_bytes());
                    next += 1;
                }
            }
            next / (16 << 10)
        });
        wires.terminal.flush().await.unwrap();
        finish(&rig.peer, &mut wires, &ended(200, Some(130))).await;
        assert_eq!(rig.end().await, ShellEnd::Exited(Some(130)));
        assert!(reader.await.unwrap() >= sent);
    })
    .await;
}

#[tokio::test]
async fn a_full_queue_refuses_input_as_a_whole() {
    bounded(async {
        let mut rig = Rig::new().await;
        let mut wires = rig.open().await;
        assert_eq!(
            rig.send(vec![b'x'; INPUT_LIMIT + 1]),
            Err(Untaken::Full),
            "never fits"
        );
        // The program does not read.
        let paste = |n: u8| vec![n; 1 << 20];
        let mut taken = Vec::new();
        for n in 0..200 {
            match rig.send(paste(n)) {
                Ok(()) => taken.extend(paste(n)),
                Err(why) => {
                    assert_eq!(why, Untaken::Full);
                    break;
                }
            }
            // Some of it goes into the buffers of the system.
            sleep(Duration::from_millis(20)).await;
        }
        assert!(taken.len() < 200 << 20);
        // Nothing waits for nothing.
        let waiting = rig.shell().input.len();
        for _ in 0..1000 {
            assert_eq!(rig.send([]), Ok(()));
        }
        assert!(rig.shell().input.len() <= waiting);
        let read = typed(&mut wires.terminal, taken.len()).await;
        assert!(read == taken, "a part is missing or came twice");
        // There is room again.
        while rig.send(vec![b'y'; INPUT_LIMIT]).is_err() {
            tokio::task::yield_now().await;
        }
        typed(&mut wires.terminal, INPUT_LIMIT).await;
        assert_eq!(rig.shell().gate.0.lock().unwrap().waiting, 0);
    })
    .await;
}

#[tokio::test]
async fn a_message_above_the_limit_ends_the_shell() {
    bounded(async {
        let mut rig = Rig::new().await;
        let mut wires = rig.open().await;
        let output = rig.shell().output();
        let reader = tokio::spawn(async move {
            let mut size = 0;
            while let Ok(part) = output.recv().await {
                size += part.into_bytes().len();
            }
            size
        });
        for size in [OUTPUT_LIMIT, OUTPUT_LIMIT + 1] {
            let message = Message::binary(vec![b'x'; size]);
            let _ = wires.terminal.send(message).await;
        }
        assert_eq!(rig.end().await, ShellEnd::Lost);
        assert_eq!(reader.await.unwrap(), OUTPUT_LIMIT);
        silent(&rig.peer).await;
    })
    .await;
}

// The end

#[test]
fn each_end_has_its_reason() {
    use Last::{Cut as By, Finished};
    let status = |code: i64, failed| {
        Some(Status {
            code: u8::try_from(code).ok(),
            failed,
        })
    };
    let facts = |last, control, status, quiet, machine| Facts {
        last,
        control,
        status,
        quiet,
        machine,
    };
    let done = |code| status(code, false);
    let lost = status(-1, true);
    for (facts, expected) in [
        (
            facts(Finished, None, done(0), false, false),
            ShellEnd::Exited(Some(0)),
        ),
        (
            facts(Finished, Some(Cut::Closed), done(3), false, false),
            ShellEnd::Exited(Some(3)),
        ),
        (
            facts(Finished, Some(Cut::Lost), None, false, false),
            ShellEnd::Exited(None),
        ),
        // Before any output, and after some.
        (
            facts(Finished, None, done(127), true, false),
            ShellEnd::NoSh,
        ),
        (facts(Finished, None, done(126), true, true), ShellEnd::NoSh),
        (
            facts(Finished, None, done(125), true, false),
            ShellEnd::NoSu,
        ),
        (
            facts(Finished, None, done(127), false, false),
            ShellEnd::Exited(Some(127)),
        ),
        (
            facts(Finished, None, done(126), false, false),
            ShellEnd::Exited(Some(126)),
        ),
        (
            facts(Finished, None, done(125), false, false),
            ShellEnd::Exited(Some(125)),
        ),
        (
            facts(Finished, None, done(129), true, false),
            ShellEnd::Exited(Some(129)),
        ),
        // Only a virtual machine has an agent.
        (
            facts(By(Cut::Closed), Some(Cut::Closed), lost, true, true),
            ShellEnd::AgentSilent,
        ),
        (
            facts(By(Cut::Closed), None, lost, true, false),
            ShellEnd::Closed,
        ),
        (
            facts(By(Cut::Closed), None, lost, false, true),
            ShellEnd::Closed,
        ),
        (
            facts(By(Cut::Closed), None, None, true, true),
            ShellEnd::Closed,
        ),
        (
            facts(By(Cut::Deadline), None, None, false, false),
            ShellEnd::TimeLimit,
        ),
        // The control connection opens and so expires first. Incus then ends
        // the program.
        (
            facts(Finished, Some(Cut::Deadline), done(137), false, false),
            ShellEnd::TimeLimit,
        ),
        (
            facts(By(Cut::Closed), Some(Cut::Deadline), None, false, false),
            ShellEnd::TimeLimit,
        ),
        (
            facts(By(Cut::Policy), None, None, false, false),
            ShellEnd::Closed,
        ),
        (
            facts(Finished, Some(Cut::Policy), done(137), false, false),
            ShellEnd::Closed,
        ),
        (facts(By(Cut::Lost), None, None, true, true), ShellEnd::Lost),
    ] {
        assert_eq!(facts.reason(), expected);
    }
}

#[tokio::test]
async fn an_exit_shows_the_last_output_and_the_status() {
    bounded(async {
        for (status, code) in [(200, 0), (200, 1), (200, 255)] {
            let mut rig = Rig::new().await;
            let mut wires = rig.open().await;
            rig.send("exit\r").unwrap();
            typed(&mut wires.terminal, 5).await;
            // Control ends first, and output still comes.
            close(&mut wires.control, 1011, "Backend WebSocket ended").await;
            for part in ["exit\r\n", "logout\r\n"] {
                let part = Message::binary(part.as_bytes().to_vec());
                wires.terminal.send(part).await.unwrap();
            }
            finish(&rig.peer, &mut wires, &ended(status, Some(code))).await;
            let end = ShellEnd::Exited(Some(code as u8));
            assert_eq!(rig.end().await, end);
            assert_eq!(rig.shown().await, b"exit\r\nlogout\r\n");
            // Nothing opens again or is sent later.
            assert_eq!(rig.send("x"), Err(Untaken::NotOpen));
            rig.shell().resize(ShellSize { rows: 9, ..SIZE });
            rig.follow();
            silent(&rig.peer).await;
        }
    })
    .await;
}

#[tokio::test]
async fn special_statuses_count_only_before_anything_happened() {
    for (code, early) in [
        (125, ShellEnd::NoSu),
        (126, ShellEnd::NoSh),
        (127, ShellEnd::NoSh),
        (129, ShellEnd::Exited(Some(129))),
    ] {
        // Nothing happened, the program printed, or the owner typed.
        for case in 0..3 {
            bounded(async {
                let mut rig = Rig::new().await;
                let mut wires = rig.open().await;
                match case {
                    0 => {}
                    1 => {
                        let output = Message::binary(&b"$ "[..]);
                        wires.terminal.send(output).await.unwrap();
                    }
                    _ => {
                        rig.send("exit 12").unwrap();
                        typed(&mut wires.terminal, 7).await;
                    }
                }
                finish(&rig.peer, &mut wires, &ended(200, Some(code))).await;
                let exit = ShellEnd::Exited(Some(code as u8));
                let expected = if case == 0 { early } else { exit };
                assert_eq!(rig.end().await, expected, "{code} {case}");
                // The instance still runs.
                rig.list("Running");
                assert!(rig.shell().states.try_recv().is_err());
            })
            .await;
        }
    }
}

/// Only what came before the end says that something happened.
#[tokio::test]
async fn nothing_is_taken_while_the_status_is_read() {
    bounded(async {
        for (typed_before, expected) in
            [(false, ShellEnd::NoSh), (true, ShellEnd::Exited(Some(127)))]
        {
            let mut rig = Rig::new().await;
            let mut wires = rig.open().await;
            if typed_before {
                rig.send("x").unwrap();
                typed(&mut wires.terminal, 1).await;
            }
            wires.terminal.send(Message::text("")).await.unwrap();
            gone(&mut wires.terminal).await;
            gone(&mut wires.control).await;
            let mut stream = rig.peer.stream().await;
            request(&mut stream).await;
            assert_eq!(rig.send("y"), Err(Untaken::NotOpen));
            // The reason is not known yet, and the list says that it runs.
            for status in ["Running", "Frozen", "Running"] {
                rig.list(status);
                assert_eq!(rig.send("y"), Err(Untaken::NotOpen), "{status}");
            }
            let status = ended(200, Some(127));
            stream.write_all(status.as_bytes()).await.unwrap();
            stream.shutdown().await.unwrap();
            assert_eq!(rig.end().await, expected);
        }
    })
    .await;
}

/// Saying goodbye is too short to type in it, so this is about the gate alone.
#[test]
fn a_finished_gate_stays_closed() {
    let (request, shell) = Request::new(1, key(), root(), SIZE);
    request.gate.open(false);
    assert!(!request.gate.finish(), "nothing was typed");
    request.gate.open(false);
    assert_eq!(shell.send(Content::new("x")), Err(Untaken::NotOpen));
    assert!(!request.gate.finish(), "typed too late");
}

#[tokio::test]
async fn a_missing_or_malformed_status_is_unknown() {
    let other = ended(200, Some(0)).replace(ID, "0b9f1c52-1111-4222-8333-000000000000");
    for reply in [
        text(404, r#"{"type":"error","error":"Operation not found"}"#),
        text(200, "{}"),
        String::new(),
        ended(200, None),
        ended(200, Some(-1)),
        ended(200, Some(256)),
        // Still running after 5 seconds.
        ended(103, None),
        other,
    ] {
        bounded(async {
            let mut rig = Rig::new().await;
            let mut wires = rig.open().await;
            finish(&rig.peer, &mut wires, &reply).await;
            assert_eq!(rig.end().await, ShellEnd::Exited(None), "{reply}");
        })
        .await;
    }
}

#[tokio::test]
async fn the_gateway_says_why_it_closed() {
    let ended_access = "Gateway authorization ended";
    for (code, reason, expected) in [
        (1008, DEADLINE, ShellEnd::TimeLimit),
        (1008, ended_access, ShellEnd::Closed),
        (1011, "Backend WebSocket ended", ShellEnd::Closed),
        // The same words with another code.
        (1000, DEADLINE, ShellEnd::Closed),
    ] {
        for control in [false, true] {
            bounded(async {
                let mut rig = Rig::new().await;
                let mut wires = rig.open().await;
                let output = Message::binary(&b"$ "[..]);
                wires.terminal.send(output).await.unwrap();
                if control {
                    close(&mut wires.control, code, reason).await;
                    gone(&mut wires.control).await;
                    // Incus ends the program because of it.
                    let expected = if code == 1008 {
                        let end = Message::text("");
                        wires.terminal.send(end).await.unwrap();
                        expected
                    } else {
                        finish(&rig.peer, &mut wires, &ended(200, Some(137))).await;
                        ShellEnd::Exited(Some(137))
                    };
                    assert_eq!(rig.end().await, expected);
                } else {
                    close(&mut wires.terminal, code, reason).await;
                    assert_eq!(rig.end().await, expected);
                }
                assert_eq!(rig.shown().await, b"$ ");
                silent(&rig.peer).await;
            })
            .await;
        }
    }
}

#[tokio::test]
async fn a_lost_connection_is_not_opened_again() {
    bounded(async {
        let mut rig = Rig::new().await;
        let wires = rig.open().await;
        drop(wires);
        assert_eq!(rig.end().await, ShellEnd::Lost);
        silent(&rig.peer).await;
    })
    .await;
}

#[tokio::test]
async fn a_machine_whose_agent_is_silent_says_so() {
    bounded(async {
        let mut rig = Rig::new().await.machine();
        let mut wires = rig.open().await;
        // Incus closes both without a word, and the operation failed.
        close(&mut wires.control, 1011, "Backend WebSocket ended").await;
        close(&mut wires.terminal, 1011, "Backend WebSocket ended").await;
        say(&rig.peer, &ended(400, Some(-1))).await;
        assert_eq!(rig.end().await, ShellEnd::AgentSilent);
        silent(&rig.peer).await;
    })
    .await;
}

// The list

#[tokio::test]
async fn a_listed_stop_ends_the_shell_after_its_last_output() {
    bounded(async {
        let mut rig = Rig::new().await.paced(|pace| pace.drain = SHORT);
        let mut wires = rig.open().await;
        rig.list("Stopping");
        assert!(rig.shell().states.try_recv().is_err());
        rig.list("Stopped");
        assert_eq!(rig.end().await, ShellEnd::Stopped);
        assert_eq!(rig.send("x"), Err(Untaken::NotOpen));
        let last = Message::binary(&b"going down"[..]);
        wires.terminal.send(last).await.unwrap();
        // It starts again. The shell stays ended and lets go.
        rig.list("Running");
        assert_eq!(rig.send("x"), Err(Untaken::NotOpen));
        rig.step().await;
        assert_eq!(rig.shown().await, b"going down");
        assert!(gone(&mut wires.terminal).await.is_empty());
        assert!(gone(&mut wires.control).await.is_empty());
        assert!(rig.shell().states.try_recv().is_err());
        silent(&rig.peer).await;
    })
    .await;
}

#[tokio::test]
async fn the_list_explains_an_end_only_for_a_while() {
    for (explain, code, late) in [
        (Duration::from_secs(5), Some(129), false),
        (Duration::from_secs(5), None, false),
        (Duration::ZERO, Some(129), true),
        // The owner's own `exit 0` stays what it was.
        (Duration::from_secs(5), Some(0), true),
    ] {
        bounded(async {
            let mut rig = Rig::new().await.paced(|pace| pace.explain = explain);
            let mut wires = rig.open().await;
            let output = Message::binary(&b"$ "[..]);
            wires.terminal.send(output).await.unwrap();
            finish(&rig.peer, &mut wires, &ended(200, code)).await;
            let first = ShellEnd::Exited(code.map(|code| code as u8));
            assert_eq!(rig.end().await, first);
            // A list that is not current says nothing.
            rig.roster.outdated(Outdated::Interrupted);
            rig.shells.publish(&rig.roster);
            assert!(rig.shell().states.try_recv().is_err());
            rig.roster
                .complete(vec![instance(&key(), "container", "Stopped")]);
            rig.shells.publish(&rig.roster);
            let next = rig.shell().states.try_recv().ok();
            let stopped = ShellState::Ended(ShellEnd::Stopped);
            assert_eq!(next, (!late).then_some(stopped), "{code:?}");
            silent(&rig.peer).await;
        })
        .await;
    }
}

#[tokio::test]
async fn a_restart_that_the_list_never_shows_claims_no_stop() {
    bounded(async {
        for lost in [false, true] {
            let mut rig = Rig::new().await;
            let mut wires = rig.open().await;
            let expected = if lost {
                drop(wires);
                ShellEnd::Lost
            } else {
                let output = Message::binary(&b"$ "[..]);
                wires.terminal.send(output).await.unwrap();
                finish(&rig.peer, &mut wires, &ended(200, Some(129))).await;
                ShellEnd::Exited(Some(129))
            };
            assert_eq!(rig.end().await, expected);
            rig.list("Running");
            assert!(rig.shell().states.try_recv().is_err());
            silent(&rig.peer).await;
        }
    })
    .await;
}

#[tokio::test]
async fn keys_typed_while_paused_are_never_sent() {
    bounded(async {
        let mut rig = Rig::new().await;
        let mut wires = rig.open().await;
        rig.send("a").unwrap();
        rig.list("Frozen");
        assert_eq!(rig.state().await, ShellState::Open { paused: true });
        assert_eq!(rig.send("b"), Err(Untaken::Paused));
        // Without a current list nobody knows that it goes on.
        rig.roster.outdated(Outdated::Interrupted);
        rig.shells.publish(&rig.roster);
        assert_eq!(rig.send("c"), Err(Untaken::Paused));
        rig.roster
            .complete(vec![instance(&key(), "container", "Running")]);
        rig.shells.publish(&rig.roster);
        assert_eq!(rig.state().await, ShellState::Open { paused: false });
        rig.send("d").unwrap();
        assert_eq!(typed(&mut wires.terminal, 2).await, b"ad");
        silent(&rig.peer).await;
    })
    .await;
}

#[tokio::test]
async fn a_pause_while_opening_holds_from_the_start() {
    bounded(async {
        let mut rig = Rig::new().await;
        rig.click();
        rig.list("Frozen");
        say(&rig.peer, &text(202, &started("", ""))).await;
        let _wires = wires(&rig.peer).await;
        assert_eq!(rig.state().await, ShellState::Opening);
        assert_eq!(rig.state().await, ShellState::Open { paused: true });
        assert_eq!(rig.send("x"), Err(Untaken::Paused));
    })
    .await;
}

#[tokio::test]
async fn a_shell_never_moves_to_another_instance_of_that_name() {
    bounded(async {
        let mut rig = Rig::new().await.paced(|pace| pace.drain = SHORT);
        let mut wires = rig.open().await;
        rig.roster.remove(&[key()]);
        rig.shells.publish(&rig.roster);
        assert_eq!(rig.end().await, ShellEnd::Gone);
        rig.list("Running");
        rig.step().await;
        assert!(gone(&mut wires.terminal).await.is_empty());
        assert!(rig.shell().states.try_recv().is_err());
        silent(&rig.peer).await;

        // Before it is open.
        let mut rig = Rig::new().await;
        rig.click();
        let mut stream = rig.peer.stream().await;
        request(&mut stream).await;
        rig.roster.remove(&[key()]);
        rig.shells.publish(&rig.roster);
        assert_eq!(rig.end().await, ShellEnd::Gone);
        let _ = stream
            .write_all(text(202, &started("", "")).as_bytes())
            .await;
        silent(&rig.peer).await;
    })
    .await;
}

#[tokio::test]
async fn another_click_opens_another_shell_and_ends_the_first() {
    bounded(async {
        let mut rig = Rig::new().await;
        let mut first = rig.open().await;
        let old = rig.shell.take().unwrap();
        let mut second = rig.open().await;
        assert!(gone(&mut first.terminal).await.is_empty());
        assert_eq!(
            old.send(Content::new("x")),
            Err(Untaken::NotOpen),
            "the old one"
        );
        while old.states().recv().await.is_ok() {}
        rig.send("y").unwrap();
        assert_eq!(typed(&mut second.terminal, 1).await, b"y");
    })
    .await;
}

// The client

struct App {
    home: Home,
    peer: Peer,
    client: Client,
    updates: async_channel::Receiver<Update>,
    /// The live connection.
    ws: Option<Served>,
    shell: Shell,
    wires: Wires,
}

/// An app with an open shell in `c1`.
async fn app() -> App {
    let (mut home, peer) = home().await;
    home.account = Account::ready();
    let (client, updates) = home.launch_with(crate::enrollment::tests::unused());
    client.window(true, Page::Instances);
    let mut ws = admit(&peer).await;
    answer(&mut ws, "list").await;
    live(&updates, InstanceState::Current).await;
    assert!(client.open_shell(root(), SIZE).is_none(), "no open page");
    client.select(Some(key()));
    assert!(client.open_shell(root(), SIZE).is_none(), "only details");
    client.open(Some(key()));
    let shell = client.open_shell(root(), SIZE).unwrap();
    let asked = say(&peer, &text(202, &started("", ""))).await;
    assert!(asked.starts_with("POST /1.0/instances/c1/exec?project=default "));
    let wires = wires(&peer).await;
    let app = App {
        home,
        peer,
        client,
        updates,
        ws: Some(ws),
        shell,
        wires,
    };
    app.state(ShellState::Open { paused: false }).await;
    app
}

impl App {
    async fn state(&self, wanted: ShellState) {
        while self.shell.states().recv().await.unwrap() != wanted {}
    }
    /// Input still arrives.
    async fn works(&mut self) {
        self.shell.send(Content::new("ok")).unwrap();
        assert_eq!(typed(&mut self.wires.terminal, 2).await, b"ok");
    }
    /// Both connections have ended without another word.
    async fn closed(&mut self) {
        assert!(gone(&mut self.wires.terminal).await.is_empty());
        assert!(gone(&mut self.wires.control).await.is_empty());
        let refused = self.shell.send(Content::new("x"));
        assert_eq!(refused, Err(Untaken::NotOpen));
    }
}

#[tokio::test]
async fn a_shell_ends_with_its_page() {
    type Leaving = fn(&Client);
    // The host leaves the instance when the owner opens another page.
    let leavings: [Leaving; 4] = [
        |client| client.open(None),
        |client| client.open(Some(key())),
        |client| client.select(Some(key())),
        // There and back before the driver looks.
        |client| {
            client.open(None);
            client.window(true, Page::History);
            client.window(true, Page::Instances);
            client.open(Some(key()));
        },
    ];
    for leave in leavings {
        bounded(async {
            let mut app = app().await;
            leave(&app.client);
            app.closed().await;
            silent(&app.peer).await;
        })
        .await;
    }
}

#[tokio::test]
async fn a_hidden_window_keeps_the_shell() {
    bounded(async {
        let mut app = app().await;
        app.client.menu(true);
        app.client.window(false, Page::Instances);
        app.works().await;
        app.client.window(true, Page::Instances);
        app.works().await;
        assert!(app.shell.states().try_recv().is_err());
    })
    .await;
}

#[tokio::test]
async fn letting_go_or_quitting_ends_the_shell() {
    bounded(async {
        let App {
            shell,
            mut wires,
            peer,
            client,
            ..
        } = app().await;
        drop(shell);
        assert!(gone(&mut wires.terminal).await.is_empty());
        assert!(gone(&mut wires.control).await.is_empty());
        silent(&peer).await;
        drop(client);
    })
    .await;
    bounded(async {
        let App {
            shell,
            mut wires,
            client,
            updates,
            ..
        } = app().await;
        drop(client);
        assert!(gone(&mut wires.terminal).await.is_empty());
        assert!(gone(&mut wires.control).await.is_empty());
        while updates.recv().await.is_ok() {}
        assert_eq!(shell.send(Content::new("x")), Err(Untaken::NotOpen));
    })
    .await;
}

#[tokio::test]
async fn letting_go_of_an_opening_shell_starts_nothing() {
    bounded(async {
        // Before the request.
        let mut rig = Rig::new().await;
        rig.click();
        rig.shell = None;
        silent(&rig.peer).await;

        // Before its answer, which then opens nothing.
        let mut rig = Rig::new().await;
        rig.click();
        let mut stream = rig.peer.stream().await;
        request(&mut stream).await;
        rig.shell().resize(ShellSize { rows: 50, ..SIZE });
        rig.shell = None;
        assert_eq!(stream.read(&mut [0]).await.unwrap_or(0), 0);
        silent(&rig.peer).await;

        // Between the two connections. Incus starts nothing with one.
        let mut rig = Rig::new().await;
        rig.click();
        say(&rig.peer, &text(202, &started("", ""))).await;
        let (first, _) = wire(&rig.peer, None).await;
        let waiting = rig.peer.listener.accept().await.unwrap();
        rig.shell = None;
        assert!(gone(&mut first.unwrap()).await.is_empty());
        drop(waiting);
        silent(&rig.peer).await;
    })
    .await;
}

#[tokio::test]
async fn a_lost_live_connection_leaves_the_shell_open() {
    bounded(async {
        let mut app = app().await;
        drop(app.ws.take());
        until(&app.updates, Connection::Stale).await;
        app.works().await;
        // It comes back with a list that has the instance.
        let mut ws = admit(&app.peer).await;
        answer(&mut ws, "list").await;
        live(&app.updates, InstanceState::Current).await;
        app.works().await;
    })
    .await;
}

#[tokio::test]
async fn a_restarted_server_ends_the_shell_as_a_lost_connection() {
    bounded(async {
        let mut app = app().await;
        let output = Message::binary(&b"last words"[..]);
        app.wires.terminal.send(output).await.unwrap();
        let App {
            home,
            peer,
            client,
            updates,
            ws,
            shell,
            wires,
        } = app;
        let tls = peer.tls.clone();
        drop((ws, wires, peer));
        while shell.states().recv().await.unwrap() != ShellState::Ended(ShellEnd::Lost) {}
        // The same server, elsewhere.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut endpoint = crate::discovery::discover(&home.state).ok().unwrap();
        let address = listener.local_addr().unwrap();
        endpoint.url = format!("https://{address}").parse().unwrap();
        publish(&home.state, &endpoint);
        let moved = Peer { listener, tls };
        let mut ws = admit(&moved).await;
        answer(&mut ws, "list").await;
        live(&updates, InstanceState::Current).await;
        silent(&moved).await;
        assert!(shell.states().try_recv().is_err());
        assert_eq!(shell.send(Content::new("x")), Err(Untaken::NotOpen));
        let shown = shell.output().recv().await.unwrap();
        assert_eq!(shown.into_bytes(), b"last words");
        drop(client);
    })
    .await;
}

#[tokio::test]
async fn lost_access_and_another_installation_withdraw_the_shell() {
    let withdrawn = ShellState::Ended(ShellEnd::Withdrawn);
    // The gateway may close the shell before the app learns why.
    for first in [false, true] {
        bounded(async {
            let mut app = app().await;
            if first {
                close(&mut app.wires.terminal, 1008, "Gateway authorization ended").await;
                app.state(ShellState::Ended(ShellEnd::Closed)).await;
            }
            app.ws.take().unwrap().close().await;
            let mut ws = admit(&app.peer).await;
            answer(&mut ws, "unauthorized").await;
            app.state(withdrawn).await;
            app.closed().await;
            silent(&app.peer).await;
        })
        .await;
    }
    bounded(async {
        let mut app = app().await;
        let (endpoint, listener, tls) = server().await;
        let other = Peer { listener, tls };
        publish(&app.home.state, &endpoint);
        app.state(withdrawn).await;
        app.closed().await;
        let _ws = admit(&other).await;
        silent(&other).await;
    })
    .await;
}

// Private content

/// Stands for anything typed or shown.
const PRIVATE: &str = "synthetic-private-words";

/// Every way through a shell with marked text and secrets.
async fn marked() -> String {
    let printed = Shared::new(String::new());
    let print = |text: String| {
        println!("{text}");
        eprintln!("{text}");
        printed.lock().unwrap().push_str(&text);
    };
    let words = || Message::binary(PRIVATE.as_bytes().to_vec());
    // Answers that are refused, with the marks in every part.
    for (status, body) in [
        (202, started("/metadata/id", PRIVATE)),
        (202, started("/metadata/metadata/fds/0", PRIVATE)),
        (400, format!(r#"{{"type":"error","error":"{PRIVATE}"}}"#)),
        (503, PRIVATE.into()),
    ] {
        let mut rig = Rig::new().await;
        rig.click();
        say(&rig.peer, &text(status, &body)).await;
        print(format!("{:?} {:?}", rig.end().await, rig.wanted));
    }
    let mut rig = Rig::new().await;
    rig.click();
    say(&rig.peer, &text(202, &started("", ""))).await;
    wire(&rig.peer, Some(500)).await;
    print(format!("{:?}", rig.end().await));
    // Ends of an open shell.
    for case in 0..5 {
        let mut rig = Rig::new().await;
        let mut wires = rig.open().await;
        rig.send(PRIVATE).unwrap();
        typed(&mut wires.terminal, PRIVATE.len()).await;
        wires.terminal.send(words()).await.unwrap();
        let shown = rig.shell().output().recv().await.unwrap();
        print(format!("{shown:?} {:?}", rig.wanted));
        match case {
            0 => finish(&rig.peer, &mut wires, &ended(400, Some(1))).await,
            1 => finish(&rig.peer, &mut wires, &text(200, PRIVATE)).await,
            2 => close(&mut wires.terminal, 1011, PRIVATE).await,
            3 => {
                close(&mut wires.control, 1008, PRIVATE).await;
                gone(&mut wires.control).await;
                drop(wires);
            }
            _ => {
                rig.list("Frozen");
                print(format!("{:?}", rig.send(PRIVATE)));
                drop(wires);
            }
        }
        print(format!("{:?}", rig.end().await));
    }
    // The client, with its files.
    let mut app = app().await;
    app.shell.send(Content::new(PRIVATE)).unwrap();
    app.wires.terminal.send(words()).await.unwrap();
    app.shell.output().recv().await.unwrap();
    print(format!("{:?}", app.client.0.borrow()));
    drop(app.wires);
    while !matches!(
        app.shell.states().recv().await.unwrap(),
        ShellState::Ended(_)
    ) {}
    while let Ok(update) = app.updates.try_recv() {
        print(update.detail);
    }
    let account = app.home.account.folder();
    let mut pending = vec![app.home.state.clone(), account];
    while let Some(path) = pending.pop() {
        for entry in std::fs::read_dir(&path).unwrap().flatten() {
            if entry.file_type().unwrap().is_dir() {
                pending.push(entry.path());
                continue;
            }
            let bytes = std::fs::read(entry.path()).unwrap();
            for mark in [PRIVATE, TERMINAL, CONTROL] {
                let found = bytes
                    .windows(mark.len())
                    .any(|part| part == mark.as_bytes());
                assert!(!found, "a file holds a mark");
            }
        }
    }
    printed.into_inner().unwrap()
}

const CHILD: &str = "MACUS_SHELL_PRIVATE";

/// Runs only in a process of its own, below.
#[tokio::test]
async fn private_child() {
    if std::env::var_os(CHILD).is_some() {
        println!("begun");
        bounded(async { assert!(!marked().await.is_empty()) }).await;
        println!("done");
    }
}

#[test]
fn nothing_private_is_printed_or_written() {
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "shell::tests::private_child", "--nocapture"])
        .env(CHILD, "1")
        .env("RUST_LOG", "trace")
        .env("RUST_BACKTRACE", "full")
        .output()
        .unwrap();
    let all = [&output.stdout[..], &output.stderr[..]].concat();
    let all = String::from_utf8_lossy(&all);
    for mark in [PRIVATE, TERMINAL, CONTROL] {
        assert!(!all.contains(mark), "a mark was printed");
    }
    assert!(output.status.success(), "{all}");
    assert!(all.contains("begun") && all.contains("done"));
}
