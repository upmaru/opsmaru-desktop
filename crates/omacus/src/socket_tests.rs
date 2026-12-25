//! Checks the adapter over real Unix sockets in a temporary directory, with
//! the published samples. The test process plays the service, so the account
//! list gives its own user ID to `omacus`. No installed Omacus takes part.
use crate::{
    Client, Connection as _, Failure, Service as _, Status, Trust, observe,
    protocol::{MAX_LINE, VERSION, WATCH},
    socket::{Open, ServiceAccount, Socket},
};
use observation::{Connection, Health, Reason, Stale, Update};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, Permissions},
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    time::Duration,
};
use tempfile::TempDir;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{UnixListener, UnixStream},
    time::{sleep, timeout},
};

const HELLO: &str =
    r#"{"type":"hello","protocol":1,"service_version":"0.1.0","capabilities":["status"]}"#;
const NOT_RUNNING: &str = "The Omacus service is not running";
const UNVERIFIED: &str = "Another program may be answering in place of the Omacus service";

fn uid() -> u32 {
    rustix::process::geteuid().as_raw()
}

fn status(target: &str, health: &str) -> String {
    json!({"type": "status", "target": target, "health": health}).to_string()
}

fn mode(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

fn directory(path: &Path) {
    fs::create_dir(path).unwrap();
    mode(path, 0o755);
}

/// A stand-in for `/run` and `/etc/passwd`.
struct Place {
    root: PathBuf,
    _temp: TempDir,
}

impl Place {
    /// Nothing is set up.
    fn empty() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        fs::write(root.join("passwd"), "root:x:0:0::/root:/bin/sh\n").unwrap();
        Self { root, _temp: temp }
    }

    /// The account and an empty directory exist.
    fn new() -> Self {
        let place = Self::empty();
        place.account(uid());
        directory(&place.root.join("run"));
        directory(&place.directory());
        place
    }

    fn account(&self, uid: u32) {
        let list = format!("root:x:0:0::/root:/bin/sh\nomacus:x:{uid}:{uid}::/:/bin/false\n");
        fs::write(self.root.join("passwd"), list).unwrap();
    }

    fn directory(&self) -> PathBuf {
        self.root.join("run/omacus")
    }

    fn path(&self) -> PathBuf {
        self.directory().join("owner.sock")
    }

    /// As the contract asks: listen first, then rename into place.
    fn publish(&self) -> UnixListener {
        let new = self.directory().join("owner.sock.new");
        let listener = UnixListener::bind(&new).unwrap();
        mode(&new, 0o666);
        fs::rename(&new, self.path()).unwrap();
        listener
    }

    /// Another user's client, since a client never accepts itself.
    fn socket(&self) -> Socket {
        Socket::new(self.directory(), self.root.join("passwd"), uid() + 1)
    }
}

/// The service's side of one connection.
struct Peer(BufReader<UnixStream>);

impl Peer {
    async fn accept(listener: &UnixListener) -> Self {
        let (stream, _) = timeout(Duration::from_secs(20), listener.accept())
            .await
            .expect("no connection")
            .unwrap();
        Self(BufReader::new(stream))
    }

    /// Accept, and take the request.
    async fn greet(listener: &UnixListener) -> Self {
        let mut peer = Self::accept(listener).await;
        peer.send(HELLO).await;
        assert_eq!(peer.receive().await.as_bytes(), WATCH);
        peer
    }

    async fn send(&mut self, line: &str) {
        let line = format!("{line}\n");
        self.0.get_mut().write_all(line.as_bytes()).await.unwrap();
    }

    async fn receive(&mut self) -> String {
        let mut line = String::new();
        self.0.read_line(&mut line).await.unwrap();
        line
    }

    /// The client has closed without saying anything else.
    async fn ended(mut self) {
        let mut rest = Vec::new();
        let end = timeout(Duration::from_secs(20), self.0.read_to_end(&mut rest))
            .await
            .expect("still open");
        // Linux reports a reset if the client left something unread.
        if let Err(e) = end {
            assert_eq!(e.kind(), std::io::ErrorKind::ConnectionReset);
        }
        assert!(rest.is_empty(), "{}", String::from_utf8_lossy(&rest));
    }
}

struct Session {
    client: Client,
    updates: async_channel::Receiver<Update>,
}

impl Session {
    fn open(service: impl crate::Service<Peer = ServiceAccount> + 'static) -> Self {
        let trust = Trust {
            peer: ServiceAccount,
            protocols: VERSION..=VERSION,
        };
        let (client, updates, run) = observe("Default".into(), service, trust);
        // The service is not Send in every test, and need not be.
        tokio::task::spawn_local(run);
        client.window(true);
        Self { client, updates }
    }

    async fn until(&self, connection: Connection, detail: &str) -> Update {
        loop {
            let update = timeout(Duration::from_secs(20), self.updates.recv())
                .await
                .unwrap_or_else(|_| panic!("never {connection:?} {detail}"))
                .unwrap();
            if update.observation.connection() == connection && update.detail == detail {
                return update;
            }
        }
    }

    async fn live(&self) -> (String, Health) {
        reading(&self.until(Connection::Live, "").await)
    }
}

fn reading(update: &Update) -> (String, Health) {
    let snapshot = update.observation.snapshot().unwrap();
    (snapshot.target.clone(), snapshot.health)
}

/// Runs a test with tasks that stay on its thread.
macro_rules! local {
    ($body:block) => {
        tokio::task::LocalSet::new().run_until(async $body).await
    };
}

fn samples() -> BTreeMap<String, String> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/owner-v1");
    fs::read_dir(directory)
        .unwrap()
        .map(|file| file.unwrap())
        .map(|file| {
            let name = file.file_name().into_string().unwrap();
            (name, fs::read_to_string(file.path()).unwrap())
        })
        .collect()
}

fn lines(text: &str) -> Vec<Value> {
    text.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn the_samples_are_the_pinned_ones() {
    let mut samples = samples();
    let source: Value = serde_json::from_str(&samples.remove("source.json").unwrap()).unwrap();
    let found = samples
        .iter()
        .map(|(name, text)| {
            let digest = Sha256::digest(text.as_bytes());
            let hex = digest
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>();
            (name.clone(), Value::from(hex))
        })
        .collect::<serde_json::Map<_, _>>();
    assert_eq!(source["files"], Value::Object(found));
    assert_eq!(source["repository"], "upmaru/omacus");
    assert_eq!(source["revision"].as_str().unwrap().len(), 64);
}

/// What a client makes of one line while it waits for `expects`.
async fn read(expects: &str, line: &str) -> Result<Option<Status>, Failure> {
    let (ours, theirs) = UnixStream::pair().unwrap();
    let mut client = Open::new(ours, uid(), uid() + 1);
    let mut service = Peer(BufReader::new(theirs));
    if expects == "status" {
        service.send(HELLO).await;
        client.protocol().await?;
        let (status, _) = tokio::join!(client.status(), async {
            assert_eq!(service.receive().await.as_bytes(), WATCH);
            service.send(line).await;
        });
        status.map(Some)
    } else {
        assert_eq!(expects, "hello");
        service.send(line).await;
        client.protocol().await.map(|version| {
            assert_eq!(version, VERSION);
            None
        })
    }
}

#[tokio::test]
async fn every_single_line_sample_is_read_as_recorded() {
    let samples = samples();
    let mut count = 0;
    for (file, accepted) in [("accepted.jsonl", true), ("rejected.jsonl", false)] {
        for case in lines(&samples[file]) {
            let (line, why) = (case["line"].as_str().unwrap(), &case["why"]);
            let result = read(case["expects"].as_str().unwrap(), line).await;
            if !accepted {
                assert_eq!(result, Err(Failure::Malformed), "{why}");
            } else if let Some(status) = result.unwrap_or_else(|e| panic!("{why}: {e:?}")) {
                let message: Value = serde_json::from_str(line).unwrap();
                assert_eq!(status.target, message["target"], "{why}");
                let health = format!("{:?}", status.health).to_lowercase();
                assert_eq!(health, message["health"], "{why}");
            }
            count += 1;
        }
    }
    assert_eq!(count, 35);
}

/// The same samples through the whole adapter, up to what a window receives.
#[tokio::test]
async fn every_single_line_sample_ends_with_its_reason() {
    let samples = samples();
    let mut count = 0;
    for (file, accepted) in [("accepted.jsonl", true), ("rejected.jsonl", false)] {
        for case in lines(&samples[file]) {
            let (line, why) = (case["line"].as_str().unwrap(), &case["why"]);
            let greeting = case["expects"] == "hello";
            local!({
                let place = Place::new();
                let listener = place.publish();
                let session = Session::open(place.socket());
                let mut peer = Peer::accept(&listener).await;
                peer.send(if greeting { line } else { HELLO }).await;
                if accepted || !greeting {
                    assert_eq!(peer.receive().await.as_bytes(), WATCH, "{why}");
                    let good = status("exos-example-1", "ready");
                    peer.send(if greeting { &good } else { line }).await;
                }
                let (connection, detail, reason) = if accepted {
                    (Connection::Live, "", None)
                } else {
                    let detail = "Unreadable reply from the Omacus service";
                    (Connection::Incompatible, detail, Some(Reason::Reply))
                };
                let update = session.until(connection, detail).await;
                assert_eq!(update.observation.reason(), reason, "{why}");
                assert_eq!(update.observation.stale(), None, "{why}");
            });
            count += 1;
        }
    }
    assert_eq!(count, 35);
}

/// The word that the samples use for what the client reports. The reason has
/// to agree with the text.
fn reported(update: &Update) -> &'static str {
    let obs = &update.observation;
    let stale = obs.stale();
    let word = match (obs.connection(), obs.reason(), update.detail.as_str()) {
        (Connection::Live, None, "") => return "current",
        (Connection::Stale, Some(Reason::NoResponse), "Waiting for the Omacus service") => {
            assert!(matches!(stale, Some(Stale::Lost(_))));
            return "stale";
        }
        (Connection::Connecting, None, "The service changed its target") => "cleared",
        (
            Connection::Denied,
            Some(Reason::NotOwner),
            "This account is not the owner of the Omacus service",
        ) => "refused",
        (
            Connection::Incompatible,
            Some(Reason::Version),
            "The service uses another protocol version. Update Omacus.",
        ) => "unsupported",
        (
            Connection::Incompatible,
            Some(Reason::Reply),
            "Unreadable reply from the Omacus service",
        ) => "unreadable",
        other => panic!("{other:?}"),
    };
    assert!(obs.snapshot().is_none(), "{word} still shows a status");
    word
}

/// Time is paused, so it passes only once both sides wait for something.
async fn converse(file: &str, steps: &[Value]) {
    let place = Place::new();
    let listener = place.publish();
    let session = Session::open(place.socket());
    let connecting = session.until(Connection::Connecting, "").await;
    assert!(connecting.observation.snapshot().is_none());
    let mut peer = Some(Peer::accept(&listener).await);
    let mut last: Option<Update> = None;
    let latest = async || {
        sleep(Duration::from_millis(1)).await;
        let update = session.updates.try_recv().ok();
        assert!(session.updates.is_empty());
        update
    };
    for step in steps {
        let at = format!("{file}: {step}");
        let message = &step["message"];
        if step["from"] == "service" {
            peer.as_mut().unwrap().send(&message.to_string()).await;
            let next = latest().await;
            if message["type"] == "status" {
                let shown = last.as_ref().map(reading);
                let expected = (
                    message["target"].as_str().unwrap().to_owned(),
                    match message["health"].as_str().unwrap() {
                        "starting" => Health::Starting,
                        "ready" => Health::Ready,
                        _ => Health::Failed,
                    },
                );
                if shown.as_ref() == Some(&expected) {
                    assert!(next.is_none(), "a repeated status is no change: {at}");
                } else if shown.is_none_or(|(target, _)| target == expected.0) {
                    assert_eq!(reading(next.as_ref().unwrap()), expected, "{at}");
                }
            }
            last = next.or(last);
        } else if step["from"] == "client" {
            let sent = peer.as_mut().unwrap().receive().await;
            assert_eq!(sent.as_bytes(), WATCH, "{at}");
            // This client has no other request. That sample still shows how it
            // takes the answer.
            assert!(*message == json!({"type": "watch"}) || file == "bad-request.jsonl");
        } else if let Some(seconds) = step["wait_seconds"].as_u64() {
            sleep(Duration::from_secs(seconds) - Duration::from_millis(10)).await;
            assert!(session.updates.is_empty(), "too early: {at}");
            sleep(Duration::from_millis(10)).await;
            last = latest().await.or(last);
        } else if step["closes"] == "client" {
            // Only the owner ends a connection that works.
            if last.as_ref().is_some_and(|u| reported(u) == "current") {
                session.client.window(false);
            }
            peer.take().unwrap().ended().await;
        } else if step["closes"] == "service" {
            peer = None;
        } else {
            let word = step["client"].as_str().expect("an unknown step");
            assert_eq!(last.as_ref().map(reported), Some(word), "{at}");
        }
    }
    assert!(peer.is_none(), "{file} ends with a closed connection");
    if file == "bad-request.jsonl" {
        assert_eq!(last.as_ref().map(reported), Some("unreadable"));
    }
}

#[tokio::test(start_paused = true)]
async fn every_conversation_sample_ends_as_recorded() {
    let mut names = Vec::new();
    for (file, text) in samples() {
        if ["accepted.jsonl", "rejected.jsonl", "source.json"].contains(&file.as_str()) {
            continue;
        }
        local!({ converse(&file, &lines(&text)).await });
        names.push(file);
    }
    assert_eq!(names.len(), 6, "{names:?}");
}

#[tokio::test]
async fn a_line_is_bounded_with_its_line_feed() {
    for (expects, line) in [("hello", HELLO.into()), ("status", status("a", "ready"))] {
        let pad = |size: usize| format!("{line}{}", " ".repeat(size - 1 - line.len()));
        assert!(read(expects, &pad(MAX_LINE)).await.is_ok());
        let long = read(expects, &pad(MAX_LINE + 1)).await;
        assert_eq!(long, Err(Failure::Malformed));
    }
}

#[tokio::test(start_paused = true)]
async fn messages_survive_any_split_and_an_abandoned_read() {
    let (ours, mut service) = UnixStream::pair().unwrap();
    let mut client = Open::new(ours, uid(), uid() + 1);
    for part in HELLO.as_bytes().chunks(7) {
        service.write_all(part).await.unwrap();
        let unfinished = timeout(Duration::from_secs(1), client.protocol()).await;
        assert!(unfinished.is_err());
    }
    service.write_all(b"\n").await.unwrap();
    assert_eq!(client.protocol().await, Ok(1));

    let unanswered = timeout(Duration::from_secs(1), client.status()).await;
    assert!(unanswered.is_err());
    let both = [status("a", "ready"), status("a", "failed")].join("\n") + "\n";
    service.write_all(both.as_bytes()).await.unwrap();
    for health in [Health::Ready, Health::Failed] {
        assert_eq!(client.status().await.unwrap().health, health);
    }
    // The request was sent once.
    drop(client);
    let mut sent = Vec::new();
    service.read_to_end(&mut sent).await.unwrap();
    assert_eq!(sent, WATCH);
}

#[tokio::test(start_paused = true)]
async fn only_a_whole_message_ends_the_silence() {
    let (ours, mut service) = UnixStream::pair().unwrap();
    let mut client = Open::new(ours, uid(), uid() + 1);
    service.write_all(HELLO.as_bytes()).await.unwrap();
    service.write_all(b"\n").await.unwrap();
    client.protocol().await.unwrap();
    let heard = tokio::time::Instant::now();
    let (lost, _) = tokio::join!(client.status(), async {
        for _ in 0..5 {
            sleep(Duration::from_secs(5)).await;
            service.write_all(b" ").await.unwrap();
        }
    });
    assert_eq!(lost, Err(Failure::Closed));
    assert_eq!(heard.elapsed().as_secs(), 30);
}

#[tokio::test]
async fn a_status_before_the_request_is_out_of_order() {
    let (ours, mut service) = UnixStream::pair().unwrap();
    let mut client = Open::new(ours, uid(), uid() + 1);
    let early = format!("{HELLO}\n{}\n", status("a", "ready"));
    service.write_all(early.as_bytes()).await.unwrap();
    client.protocol().await.unwrap();
    assert_eq!(client.status().await, Err(Failure::Malformed));
}

#[tokio::test]
async fn an_unsafe_path_is_never_connected_to() {
    type Break = fn(&Place);
    let cases: [(&str, Break); 9] = [
        ("socket is a link", |p| {
            fs::rename(p.path(), p.root.join("real")).unwrap();
            symlink(p.root.join("real"), p.path()).unwrap();
        }),
        ("socket is a file", |p| {
            fs::remove_file(p.path()).unwrap();
            fs::write(p.path(), "").unwrap();
        }),
        ("directory is a link", |p| {
            fs::rename(p.directory(), p.root.join("real")).unwrap();
            symlink(p.root.join("real"), p.directory()).unwrap();
        }),
        ("group can write", |p| mode(&p.directory(), 0o775)),
        ("others can write", |p| mode(&p.directory(), 0o757)),
        ("others can write, sticky", |p| {
            mode(&p.directory(), 0o1777);
        }),
        ("others can replace the directory", |p| {
            mode(&p.root.join("run"), 0o777);
        }),
        ("another account owns it", |p| p.account(uid() + 2)),
        ("the account is this user", |p| p.account(uid() + 1)),
    ];
    for (why, unsafe_change) in cases {
        let place = Place::new();
        let listener = place.publish();
        unsafe_change(&place);
        let found = place.socket().connect().await.err();
        assert_eq!(found, Some(Failure::Untrusted), "{why}");
        let connection = timeout(Duration::from_millis(20), listener.accept()).await;
        assert!(connection.is_err(), "connected although {why}");
    }
    // The same place without a fault.
    let place = Place::new();
    let _listener = place.publish();
    let open = place.socket().connect().await.ok().unwrap();
    assert_eq!(open.peer(), Some(ServiceAccount));
}

#[tokio::test]
async fn only_the_service_account_is_a_valid_peer() {
    let peer = |service, own| {
        let (ours, _) = UnixStream::pair().unwrap();
        Open::new(ours, service, own).peer()
    };
    assert_eq!(peer(uid(), uid() + 1), Some(ServiceAccount));
    assert_eq!(peer(uid() + 2, uid() + 1), None, "another account");
    assert_eq!(peer(uid(), uid()), None, "this user");
}

#[tokio::test]
async fn an_impostor_is_reported_without_a_word() {
    /// The path is safe, but another account answers.
    struct Impostor(Socket);
    impl crate::Service for Impostor {
        type Peer = ServiceAccount;
        type Connection = Open;
        async fn connect(&mut self) -> Result<Open, Failure> {
            let path = self.0.directory.join("owner.sock");
            self.0.connect().await?;
            let stream = UnixStream::connect(path).await.unwrap();
            Ok(Open::new(stream, uid() + 2, self.0.own))
        }
        async fn changed(&mut self) {
            self.0.changed().await;
        }
    }
    local!({
        let place = Place::new();
        let listener = place.publish();
        let session = Session::open(Impostor(place.socket()));
        // The first connection only checked the path.
        Peer::accept(&listener).await.ended().await;
        let mut impostor = Peer::accept(&listener).await;
        impostor.send(HELLO).await;
        let denied = session.until(Connection::Denied, UNVERIFIED).await;
        assert!(denied.observation.snapshot().is_none());
        assert_eq!(denied.observation.reason(), Some(Reason::NotVerified));
        impostor.ended().await;
    });
}

#[tokio::test]
async fn not_set_up_and_not_running_are_told_apart() {
    local!({
        let place = Place::empty();
        let session = Session::open(place.socket());
        session
            .until(Connection::Missing, "Omacus is not set up on this device")
            .await;

        // No retry follows, so only the socket itself can bring this about.
        place.account(uid());
        directory(&place.root.join("run"));
        let offline = session.until(Connection::Offline, NOT_RUNNING).await;
        assert_eq!(offline.observation.reason(), Some(Reason::NotRunning));
        directory(&place.directory());
        let listener = place.publish();
        let mut peer = Peer::greet(&listener).await;
        peer.send(&status("exos-example-1", "ready")).await;
        assert_eq!(
            session.live().await,
            ("exos-example-1".into(), Health::Ready)
        );
    });
}

#[tokio::test]
async fn a_socket_that_nothing_listens_on_is_not_running() {
    let place = Place::new();
    let mut socket = place.socket();
    assert_eq!(socket.connect().await.err(), Some(Failure::Stopped));
    drop(place.publish());
    assert!(place.path().exists());
    assert_eq!(socket.connect().await.err(), Some(Failure::Stopped));
}

/// Each step must be noticed on its own. Nothing here tries again after a delay.
#[tokio::test]
async fn every_change_of_the_endpoint_is_noticed() {
    async fn noticed(socket: &mut Socket, what: &str) {
        timeout(Duration::from_secs(10), socket.changed())
            .await
            .unwrap_or_else(|_| panic!("missed: {what}"));
    }
    let place = Place::empty();
    place.account(uid());
    let mut socket = place.socket();
    let stopped = Some(Failure::Stopped);
    assert_eq!(socket.connect().await.err(), stopped);
    directory(&place.root.join("run"));
    noticed(&mut socket, "parent created").await;
    assert_eq!(socket.connect().await.err(), stopped);
    directory(&place.directory());
    noticed(&mut socket, "directory created").await;
    assert_eq!(socket.connect().await.err(), stopped);

    let first = place.publish();
    noticed(&mut socket, "socket published").await;
    let open = socket.connect().await.ok();
    assert!(open.is_some());
    // What does not concern the socket is ignored.
    fs::write(place.directory().join("owner.sock.new"), "").unwrap();
    fs::remove_file(place.directory().join("owner.sock.new")).unwrap();
    fs::write(place.root.join("run/other"), "").unwrap();
    let nothing = timeout(Duration::from_millis(300), socket.changed()).await;
    assert!(nothing.is_err());

    let _second = place.publish();
    noticed(&mut socket, "socket replaced").await;
    drop(first);
    assert!(socket.connect().await.is_ok());
    mode(&place.directory(), 0o777);
    noticed(&mut socket, "directory opened to others").await;
    assert_eq!(socket.connect().await.err(), Some(Failure::Untrusted));
    mode(&place.directory(), 0o755);
    noticed(&mut socket, "directory closed again").await;
    assert!(socket.connect().await.is_ok());

    fs::remove_file(place.path()).unwrap();
    noticed(&mut socket, "socket removed").await;
    assert_eq!(socket.connect().await.err(), stopped);
    fs::remove_dir(place.directory()).unwrap();
    noticed(&mut socket, "directory removed").await;
    // systemd creates the directory again, and the service publishes at once.
    directory(&place.directory());
    let _third = place.publish();
    noticed(&mut socket, "directory and socket created").await;
    assert!(socket.connect().await.is_ok());
}

/// The new directory is not the one that is watched, so nothing would report
/// what happens in it later.
#[tokio::test]
async fn a_directory_that_appears_between_watching_and_looking_is_noticed() {
    for existed in [false, true] {
        let place = Place::new();
        if !existed {
            fs::remove_dir(place.directory()).unwrap();
        }
        let mut socket = place.socket();
        socket.watch().unwrap();
        if existed {
            fs::rename(place.directory(), place.root.join("old")).unwrap();
        }
        directory(&place.directory());
        let _listener = place.publish();
        socket.look();
        timeout(Duration::from_secs(5), socket.changed())
            .await
            .unwrap_or_else(|_| panic!("missed, existed: {existed}"));
    }
}

#[tokio::test]
async fn a_restarted_service_is_verified_again() {
    local!({
        let place = Place::new();
        let listener = place.publish();
        let session = Session::open(place.socket());
        let mut first = Peer::greet(&listener).await;
        first.send(&status("exos-example-1", "ready")).await;
        session.live().await;

        // Replaced while the old service still answers.
        let next = place.publish();
        first.ended().await;
        let replaced = session.until(Connection::Stale, "").await;
        assert_eq!(replaced.observation.stale(), Some(Stale::Rechecking));
        let mut second = Peer::greet(&next).await;
        second.send(&status("exos-example-1", "starting")).await;
        assert_eq!(session.live().await.1, Health::Starting);

        // Stopped. The last status stays, marked as stale.
        fs::remove_file(place.path()).unwrap();
        drop((second, next));
        let stopped = session.until(Connection::Stale, NOT_RUNNING).await;
        assert_eq!(reading(&stopped).1, Health::Starting);
        assert_eq!(stopped.observation.reason(), Some(Reason::NotRunning));
        assert!(matches!(stopped.observation.stale(), Some(Stale::Lost(_))));
        let last = place.publish();
        let mut third = Peer::greet(&last).await;
        third.send(&status("exos-example-1", "ready")).await;
        assert_eq!(session.live().await.1, Health::Ready);
    });
}

#[tokio::test]
async fn another_target_needs_another_connection() {
    local!({
        let place = Place::new();
        let listener = place.publish();
        let session = Session::open(place.socket());
        let mut first = Peer::greet(&listener).await;
        first.send(&status("exos-example-1", "ready")).await;
        session.live().await;
        first.send(&status("exos-example-2", "failed")).await;
        let cleared = "The service changed its target";
        let update = session.until(Connection::Connecting, cleared).await;
        assert!(update.observation.snapshot().is_none());
        first.ended().await;
        let mut second = Peer::greet(&listener).await;
        while let Ok(update) = session.updates.try_recv() {
            assert!(update.observation.snapshot().is_none());
        }
        second.send(&status("exos-example-2", "failed")).await;
        let shown = session.live().await;
        assert_eq!(shown, ("exos-example-2".into(), Health::Failed));
    });
}

/// Opt in with `--ignored` where Omacus is set up and running for this user.
#[test]
#[ignore = "needs a running Omacus service"]
fn reads_the_installed_service() {
    let (client, _, updates) = crate::start();
    client.window(true);
    let live = std::iter::from_fn(|| updates.recv_blocking().ok()).find(|update| {
        println!("{:?} {}", update.observation.connection(), update.detail);
        update.observation.connection() == Connection::Live
    });
    println!("{:?}", reading(&live.unwrap()));
}
