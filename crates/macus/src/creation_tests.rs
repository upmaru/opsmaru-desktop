use super::*;
use crate::{
    Client,
    actions::tests::{Act, ID, PRIVATE, SHORT, after, operation, reply, request, waited},
    identity::tests::Account,
    instances_tests::{Home, bounded, home, shown, state},
    tests::{Peer, Served, Stream, presented, publish},
    transport::tests::server,
};
use futures_util::SinkExt;
use observation::{
    Action, Actions, AskState, Blocked, FormFacts, InstanceName, InstanceState, NoShell, Page,
    ShellEnd, ShellSize, ShellState, ShellUser, Update,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::Mutex;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{handshake::derive_accept_key, protocol::Role},
};

const OTHER: &str = "5c5c5c5c-1111-4222-8333-444455556666";
const MARKER: &str = "7a1d2c3b-5555-4666-8777-88889999aaaa";
const GIB: u64 = 1 << 30;

// A synthetic Macus

fn sync(value: &Value) -> Act {
    reply(200, &json!({"type": "sync", "metadata": value}))
}

fn refused(status: u16) -> Act {
    reply(status, &json!({"type": "error", "error": "no"}))
}

/// The same reply with an ETag.
fn tagged(act: Act, tag: &str) -> Act {
    match act {
        Act::Say(text) => Act::Say(text.replacen("\r\n", &format!("\r\nETag: {tag}\r\n"), 1)),
        other => other,
    }
}

/// The ETag that Incus 7.0.2 makes of a profile. The users of the profile are
/// not in it, so a new instance does not change it.
fn etag(profile: &Value) -> String {
    let parts = json!([
        profile["config"],
        profile["description"],
        profile["devices"]
    ]);
    let hash = Sha256::digest(format!("{parts}\n"));
    format!("\"{}\"", hex::encode(hash))
}

fn given(profile: &Value) -> Act {
    tagged(sync(profile), &etag(profile))
}

/// The default profile of a fresh Macus, with other parts.
fn defaults(config: Value, devices: &Value) -> Act {
    given(&profile_with(config, devices))
}

fn profile_with(config: Value, devices: &Value) -> Value {
    let mut all = json!({
        "root": {"type": "disk", "path": "/", "pool": "default", "size": "2GiB"},
        "eth0": {"type": "nic", "network": "incusbr0"},
    });
    for (name, device) in devices.as_object().unwrap() {
        all[name] = device.clone();
    }
    json!({
        "name": "default",
        "description": PRIVATE,
        "config": config,
        "devices": all,
        "used_by": [PRIVATE],
    })
}

fn fresh() -> Act {
    defaults(json!({}), &json!({}))
}

fn space(used: u64, total: u64) -> Act {
    sync(&json!({"space": {"used": used, "total": total}, "inodes": {"used": 1, "total": 2}}))
}

fn drivers(names: &str) -> Act {
    sync(&json!({
        "config": {"user.note": PRIVATE},
        "environment": {"driver": names, "server_name": PRIVATE},
    }))
}

fn started() -> Act {
    reply(202, &operation("async", 103, ""))
}

/// The new instance with this mark, which stays there.
fn made(mark: &Value) -> Act {
    sync(&json!({
        "name": "debian",
        "status": "Stopped",
        "config": {MARK: mark, "environment.TOKEN": PRIVATE},
    }))
}

fn none() -> Act {
    sync(&json!({}))
}

/// One operation in the list of them, with a few fields changed.
fn listed(id: &str, changes: &Value) -> Value {
    let mut operation = json!({
        "id": id,
        "class": "task",
        "description": "Creating instance",
        "status_code": 103,
        "resources": {"instances": ["/1.0/instances/debian"]},
        "metadata": {"command": [PRIVATE]},
        "err": "",
    });
    for (name, value) in changes.as_object().unwrap() {
        operation[name] = value.clone();
    }
    operation
}

/// An event about an operation.
fn event(id: &str, details: Value) -> String {
    json!({
        "type": "operation",
        "project": "default",
        "metadata": {"id": id, "class": "task", "status_code": 103, "metadata": details},
    })
    .to_string()
}

fn text(progress: &str) -> String {
    event(ID, json!({"download_progress": progress}))
}

const PROFILE: &str = "GET /1.0/profiles/default?project=default ";
const SPACE: &str = "GET /1.0/storage-pools/default/resources ";
const SERVER: &str = "GET /1.0 ";
const NAME: &str = "GET /1.0/instances/debian?project=default ";
const POST: &str = "POST /1.0/instances?project=default ";
const OPERATIONS: &str = "GET /1.0/operations?recursion=1&project=default ";
const EVENTS: &str = "GET /1.0/events?type=operation&project=default ";
const WAIT: &str =
    "GET /1.0/operations/0b9f1c52-1111-4222-8333-444455556666/wait?project=default&timeout=30 ";
const LIVE: &str = "GET /live/websocket?vsn=2.0.0 ";

/// Something for the live connection to do.
enum Live {
    Push(&'static str, Value),
    /// End the session, as after a credential was removed.
    Close,
}

struct Script {
    /// What each request gets, in order. The last answer is repeated.
    answers: Vec<(&'static str, Vec<Act>)>,
    /// What the connection with this number gets before its request is read.
    raw: Option<(usize, Act)>,
    /// Every request, whole and in order.
    seen: Vec<String>,
    connections: usize,
    /// Whether the certificate is trusted with the list.
    trusted: bool,
    /// Requests that no test knows of.
    unexpected: Vec<String>,
}

/// A server that answers each path for itself.
struct Macus {
    script: Arc<Mutex<Script>>,
    /// Closing it ends the event stream.
    events: async_channel::Sender<String>,
    live: async_channel::Sender<Live>,
    tls: tokio_rustls::TlsAcceptor,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Macus {
    fn drop(&mut self) {
        self.task.abort();
        if !std::thread::panicking() {
            assert_eq!(self.script.lock().unwrap().unexpected, [""; 0]);
        }
    }
}

impl Macus {
    fn new(peer: Peer) -> Self {
        let script = Arc::new(Mutex::new(Script {
            answers: vec![
                (SERVER, vec![drivers("lxc | qemu")]),
                (PROFILE, vec![fresh()]),
                (SPACE, vec![space(GIB, 32 * GIB)]),
                (NAME, vec![refused(404)]),
                (POST, vec![started()]),
                (OPERATIONS, vec![none()]),
                (WAIT, vec![waited(200, "")]),
            ],
            raw: None,
            seen: Vec::new(),
            connections: 0,
            trusted: true,
            unexpected: Vec::new(),
        }));
        let (events, stream) = async_channel::unbounded();
        let (live, orders) = async_channel::unbounded();
        let shared = script.clone();
        let tls = peer.tls.clone();
        let task = tokio::spawn(async move {
            let mut open = JoinSet::new();
            loop {
                let (tcp, _) = peer.listener.accept().await.unwrap();
                let raw = {
                    let mut script = shared.lock().unwrap();
                    script.connections += 1;
                    let now = script.connections - 1;
                    script.raw.take_if(|(at, _)| *at == now).map(|(_, act)| act)
                };
                if matches!(raw, Some(Act::Refuse)) {
                    drop(tcp);
                    continue;
                }
                let tls = peer.tls.clone();
                let (script, stream, orders) = (shared.clone(), stream.clone(), orders.clone());
                open.spawn(async move {
                    let Ok(mut connection) = tls.accept(tcp).await else {
                        return;
                    };
                    assert!(presented(&connection).is_some(), "the app's certificate");
                    if let Some(Act::Cut(length)) = raw {
                        let mut part = vec![0; length];
                        let _ = connection.read_exact(&mut part).await;
                        let part = String::from_utf8(part).unwrap();
                        script.lock().unwrap().seen.push(part);
                        return;
                    }
                    serve(connection, &script, &stream, &orders).await;
                });
            }
        });
        Self {
            script,
            events,
            live,
            tls,
            task,
        }
    }
    /// Answer this path so from now on.
    fn set(&self, path: &'static str, answers: impl Into<Vec<Act>>) {
        let mut script = self.script.lock().unwrap();
        script.answers.retain(|(known, _)| *known != path);
        script.answers.push((path, answers.into()));
    }
    fn seen(&self) -> Vec<String> {
        self.script.lock().unwrap().seen.clone()
    }
    fn count(&self, start: &str) -> usize {
        let seen = self.seen();
        seen.iter().filter(|text| text.starts_with(start)).count()
    }
    /// The bodies of all creation requests.
    fn bodies(&self) -> Vec<Value> {
        let seen = self.seen();
        let bodies = seen.iter().filter(|text| text.starts_with(POST));
        let body = |text: &String| text.split_once("\r\n\r\n").unwrap().1.to_owned();
        bodies
            .map(|text| serde_json::from_str(&body(text)).unwrap())
            .collect()
    }
    async fn asked(&self, start: &str) {
        self.asked_times(start, 1).await;
    }
    async fn asked_times(&self, start: &str, times: usize) {
        while self.count(start) < times {
            sleep(Duration::from_millis(5)).await;
        }
    }
}

async fn serve(
    mut connection: Stream,
    script: &Mutex<Script>,
    events: &async_channel::Receiver<String>,
    orders: &async_channel::Receiver<Live>,
) {
    let text = request(&mut connection).await;
    let act = {
        let mut script = script.lock().unwrap();
        script.seen.push(text.clone());
        let answers = script.answers.iter_mut();
        let known = answers.into_iter().find(|(path, _)| text.starts_with(path));
        known.map(|(_, answers)| match answers.len() {
            1 => answers[0].clone(),
            _ => answers.remove(0),
        })
    };
    let mut act = match act {
        Some(act) => act,
        None if text.starts_with(EVENTS) => {
            let mut socket = upgrade(connection, &text, None).await;
            while let Ok(event) = events.recv().await {
                if socket
                    .send(tungstenite::Message::text(event))
                    .await
                    .is_err()
                {
                    return;
                }
            }
            return;
        }
        None if text.starts_with(LIVE) => {
            let socket = upgrade(connection, &text, Some("phoenix")).await;
            return live(Served::new(socket), script, orders).await;
        }
        None => {
            let line = text.lines().next().unwrap().to_owned();
            return script.lock().unwrap().unexpected.push(line);
        }
    };
    while let Act::After(delay, next) = act {
        sleep(delay).await;
        act = *next;
    }
    match act {
        Act::Say(answer) => {
            let _ = connection.write_all(answer.as_bytes()).await;
            let _ = connection.shutdown().await;
        }
        Act::Hold => std::future::pending().await,
        _ => {}
    }
}

async fn upgrade(
    mut connection: Stream,
    request: &str,
    protocol: Option<&str>,
) -> WebSocketStream<Stream> {
    let key = request
        .lines()
        .find_map(|line| {
            line.split_once(": ")
                .filter(|(name, _)| name.eq_ignore_ascii_case("sec-websocket-key"))
        })
        .unwrap()
        .1;
    let protocol = protocol.map(|name| format!("Sec-WebSocket-Protocol: {name}\r\n"));
    let answer = format!(
        "HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Accept: {}\r\n{}\r\n",
        derive_accept_key(key.as_bytes()),
        protocol.unwrap_or_default()
    );
    connection.write_all(answer.as_bytes()).await.unwrap();
    WebSocketStream::from_raw_socket(connection, Role::Server, None).await
}

/// Answer joins, and do what the test wants.
async fn live(mut served: Served, script: &Mutex<Script>, orders: &async_channel::Receiver<Live>) {
    let mut joined = Value::Null;
    loop {
        let frame = tokio::select! {
            frame = served.next() => match frame {
                Some(frame) => frame,
                None => return,
            },
            order = orders.recv(), if !joined.is_null() => match order {
                Ok(Live::Push(event, payload)) => {
                    served.push(json!([joined, null, "instances", event, payload])).await;
                    continue;
                }
                _ => return served.close().await,
            },
        };
        let answer = match (frame[2].as_str().unwrap(), frame[3].as_str().unwrap()) {
            ("runtime", "phx_join") => json!({"status": "ok", "response": {
                "v": 1,
                "status": {"state": "ready", "ready": true, "incus_access": "open"},
                "incus": {"state": "reading"},
            }}),
            ("instances", "phx_join") if script.lock().unwrap().trusted => {
                joined = frame[0].clone();
                let rows = [("web", "Running"), ("debian", "Stopped")].map(|(name, status)| {
                    json!({"project": "default", "name": name, "type": "container",
                        "status": status, "image": null})
                });
                // The new instance is listed before it is complete.
                let known = usize::from(
                    script
                        .lock()
                        .unwrap()
                        .seen
                        .iter()
                        .any(|t| t.starts_with(POST)),
                );
                json!({"status": "ok", "response": {"v": 1, "instances": rows[..=known]}})
            }
            ("instances", "phx_join") => {
                json!({"status": "error", "response": {"reason": "unauthorized"}})
            }
            (_, "phx_join") => json!({"status": "error", "response": {"reason": "unavailable"}}),
            _ => json!({"status": "ok", "response": {}}),
        };
        served
            .push(json!([frame[0], frame[1], frame[2], "phx_reply", answer]))
            .await;
    }
}

// One click without the app

fn order(name: &str, kind: InstanceKind, image: Image) -> Order {
    let name = InstanceName::new(name).unwrap();
    Order { name, kind, image }
}

fn debian() -> Order {
    order("debian", InstanceKind::Container, Image::Debian)
}

struct Bench {
    macus: Macus,
    endpoint: Endpoint,
    account: Account,
    pace: Pace,
    current: bool,
}

impl Bench {
    async fn new() -> Self {
        let (endpoint, listener, tls) = server().await;
        let account = Account::new();
        assert!(account.store.load_or_create().is_ok());
        Self {
            macus: Macus::new(Peer { listener, tls }),
            endpoint,
            account,
            pace: PACE,
            current: true,
        }
    }
    fn identity(&self) -> Identity {
        self.account.store.load().ok().unwrap()
    }
    async fn facts(&self) -> Option<Facts> {
        self.offer().await.map(|offer| offer.facts)
    }
    async fn offer(&self) -> Option<Offer> {
        let identity = self.identity();
        let reader = Reader {
            endpoint: &self.endpoint,
            identity: &identity,
            deadline: Instant::now() + self.pace.read,
        };
        reader.offer().await
    }
    /// Send the order for this offer and see it through.
    async fn create_with(&self, order: Order, offer: Offer) -> (CreationOutcome, Vec<Step>) {
        let (_place, place) = signal::channel(self.endpoint.clone());
        let (_current, current) = signal::channel(self.current);
        let (steps, mut done) = mpsc::unbounded_channel();
        let work = Work {
            place,
            identity: Arc::new(self.identity()),
            order,
            offer,
            mark: MARKER.into(),
            current,
            steps,
            pace: self.pace,
        };
        work.carry_out().await;
        let mut steps = Vec::new();
        while let Some(step) = done.recv().await {
            steps.push(step);
        }
        let Some(Step::Ended(outcome)) = steps.pop() else {
            panic!("no outcome")
        };
        (outcome, steps)
    }
    async fn create(&self) -> CreationOutcome {
        self.create_with(debian(), plain_offer()).await.0
    }
    /// The operation was started, and these are the answers to the waits.
    fn waits(&self, answers: impl Into<Vec<Act>>) {
        self.macus.set(WAIT, answers);
    }
}

/// What a fresh Macus gives.
fn plain() -> Facts {
    Facts {
        machines: true,
        defaults: Defaults {
            root_disk: true,
            ..Default::default()
        },
        free: 31 * GIB,
    }
}

fn offer(facts: Facts, profile: &Value) -> Offer {
    let revision = Revision::new(etag(profile).as_bytes()).unwrap();
    Offer { facts, revision }
}

fn plain_offer() -> Offer {
    offer(plain(), &profile_with(json!({}), &json!({})))
}

fn message(text: &str) -> Option<Message> {
    Message::new(text)
}

fn unsent(why: Unsent) -> CreationOutcome {
    CreationOutcome::NotSent(why)
}

fn blocked(why: Obstacle) -> CreationOutcome {
    unsent(Unsent::Obstacle(why))
}

fn stages(steps: &[Step]) -> Vec<CreationStage> {
    let stage = |step: &Step| match step {
        Step::Stage(stage) => Some(stage.clone()),
        _ => None,
    };
    steps.iter().filter_map(stage).collect()
}

// Reads

#[tokio::test]
async fn the_form_shows_what_the_default_profile_gives() {
    let extra = |name: &str, device: Option<&str>| Extra {
        name: name.into(),
        device: device.map(Into::into),
    };
    let base = plain().defaults;
    for (profile, expected) in [
        (fresh(), base.clone()),
        (
            defaults(json!({"limits.cpu": "2"}), &json!({})),
            Defaults {
                cpu: Some("2".into()),
                ..base.clone()
            },
        ),
        (
            defaults(json!({"limits.memory": "2GiB"}), &json!({})),
            Defaults {
                memory: Some("2GiB".into()),
                ..base.clone()
            },
        ),
        (
            defaults(
                json!({"limits.cpu": "0-1", "limits.memory": "50%", "limits.processes": "9",
                    "environment.TOKEN": PRIVATE, "limits.cpu.allowance": "10%"}),
                &json!({"projects": {"type": "disk", "path": "/srv", "source": PRIVATE}}),
            ),
            Defaults {
                root_disk: true,
                cpu: Some("0-1".into()),
                memory: Some("50%".into()),
                extras: vec![
                    extra("projects", Some("disk")),
                    extra("environment.TOKEN", None),
                    extra("limits.cpu.allowance", None),
                    extra("limits.processes", None),
                ],
            },
        ),
        // A second network is not the usual one, so both are named.
        (
            defaults(
                json!({}),
                &json!({"lan": {"type": "nic", "parent": PRIVATE}}),
            ),
            Defaults {
                extras: vec![extra("eth0", Some("nic")), extra("lan", Some("nic"))],
                ..base.clone()
            },
        ),
        // Without the network there is nothing more to name.
        (
            given(&json!({"name": "default", "config": null, "devices": {
                "system": {"type": "disk", "path": "/", "pool": "default"}}})),
            base.clone(),
        ),
        // No root disk: none at all, one without a pool, and a shared folder.
        (
            given(&json!({"name": "default", "config": {}, "devices": {}})),
            Defaults::default(),
        ),
        (
            given(&json!({"name": "default", "devices": {"root": {"type": "disk", "path": "/"}}})),
            Defaults {
                extras: vec![extra("root", Some("disk"))],
                ..Default::default()
            },
        ),
        (
            given(&json!({"name": "default", "devices": {
                "root": {"type": "disk", "path": "/", "pool": "default", "source": PRIVATE}}})),
            Defaults {
                extras: vec![extra("root", Some("disk"))],
                ..Default::default()
            },
        ),
    ] {
        let bench = Bench::new().await;
        bench.macus.set(PROFILE, [profile]);
        let facts = bench.facts().await.unwrap();
        assert_eq!(facts.defaults, expected);
        assert_eq!(facts.free, if expected.root_disk { 31 * GIB } else { 0 });
        // Only what the form shows can be printed.
        assert!(!format!("{facts:?}").contains(PRIVATE));
        assert_eq!(
            bench.macus.count("GET"),
            2 + usize::from(expected.root_disk)
        );
    }
}

#[tokio::test]
async fn another_pool_is_the_one_that_is_asked() {
    let bench = Bench::new().await;
    let root = json!({"type": "disk", "path": "/", "pool": "fast pool/2"});
    bench
        .macus
        .set(PROFILE, [defaults(json!({}), &json!({"root": root}))]);
    bench.macus.set(
        "GET /1.0/storage-pools/fast%20pool%2F2/resources ",
        [space(0, 7 * GIB)],
    );
    assert_eq!(bench.facts().await.unwrap().free, 7 * GIB);
}

#[tokio::test]
async fn only_qemu_among_the_drivers_allows_virtual_machines() {
    for (names, expected) in [
        ("lxc | qemu", true),
        ("qemu", true),
        ("qemu | lxc", true),
        ("lxc", false),
        ("", false),
        ("lxc | qemulator", false),
    ] {
        let bench = Bench::new().await;
        bench.macus.set(SERVER, [drivers(names)]);
        assert_eq!(bench.facts().await.unwrap().machines, expected, "{names}");
    }
}

#[test]
fn free_space_is_never_negative() {
    let read = |value: Value| {
        let body = json!({"type": "sync", "metadata": {"space": value}});
        free(body.to_string().as_bytes())
    };
    assert_eq!(read(json!({"used": 3, "total": 10})), Some(7));
    assert_eq!(read(json!({"total": 10})), Some(10));
    assert_eq!(read(json!({"used": 11, "total": 10})), Some(0));
    assert_eq!(read(json!({"used": 1})), None);
    assert_eq!(read(json!({"used": -1, "total": 10})), None);
}

/// Answers that say nothing.
fn unreadable() -> Vec<Act> {
    vec![
        refused(403),
        refused(500),
        refused(503),
        reply(200, &json!({"type": "sync"})),
        reply(200, &json!({"type": "error", "error": PRIVATE})),
        sync(&json!([PRIVATE])),
        sync(&json!({"name": "other", "devices": {}, "space": 1, "environment": {}})),
        Act::Say("HTTP/1.1 200 OK\r\nContent-Length: 99\r\n\r\n{}".into()),
        Act::Say(format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
            INSTANCE_LIMIT + 1
        )),
        Act::Say("HTTP/1.1 302 Found\r\nLocation: /1.0\r\nContent-Length: 0\r\n\r\n".into()),
        Act::Cut(0),
    ]
}

#[tokio::test]
async fn a_read_that_fails_leaves_the_form_without_facts() {
    for path in [SERVER, PROFILE, SPACE] {
        let bench = Bench::new().await;
        // The ETag alone makes no profile.
        for answer in unreadable() {
            bench.macus.set(path, [tagged(answer, "\"1\"")]);
            assert_eq!(bench.facts().await, None, "{path}");
        }
        // One that is too slow.
        let mut bench = Bench::new().await;
        bench.pace.read = SHORT;
        bench.macus.set(path, [Act::Hold]);
        let begun = Instant::now();
        assert_eq!(bench.facts().await, None);
        assert!(begun.elapsed() < 3 * SHORT);
    }
}

// The request

#[tokio::test]
async fn each_image_and_type_has_one_exact_request() {
    use InstanceKind::{Container, Machine};
    for (kind, image, alias) in [
        (Container, Image::Debian, "debian/trixie"),
        (Container, Image::Ubuntu, "ubuntu/resolute"),
        (Container, Image::Alpine, "alpine/3.25"),
        (Machine, Image::Debian, "debian/trixie"),
        (Machine, Image::Ubuntu, "ubuntu/resolute"),
    ] {
        let bench = Bench::new().await;
        let (outcome, steps) = bench
            .create_with(order("debian", kind, image), plain_offer())
            .await;
        assert_eq!(outcome, CreationOutcome::Done);
        let stages = stages(&steps);
        assert_eq!(
            stages[..2],
            [CreationStage::Sending, CreationStage::Preparing]
        );
        let mut config = json!({"user.macus.request": MARKER});
        let (name, size) = match kind {
            Container => ("container", "5GiB"),
            Machine => {
                config["limits.cpu"] = json!("2");
                config["limits.memory"] = json!("1GiB");
                ("virtual-machine", "10GiB")
            }
        };
        let expected = json!({
            "name": "debian",
            "type": name,
            "start": true,
            "profiles": ["default"],
            "source": {
                "type": "image", "mode": "pull", "protocol": "simplestreams",
                "server": "https://images.linuxcontainers.org",
                "alias": alias,
            },
            "config": config,
            "devices": {
                "root": {"type": "disk", "path": "/", "pool": "default", "size": size}
            },
        });
        assert_eq!(bench.macus.bodies(), [expected]);

        // Four connections before the operation, in this order.
        let seen = bench.macus.seen();
        for (request, start) in seen.iter().zip([PROFILE, SPACE, NAME, POST]) {
            assert!(request.starts_with(start), "{start}");
        }
        let (head, body) = seen[3].split_once("\r\n\r\n").unwrap();
        assert_eq!(
            head,
            format!(
                "{POST}HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close",
                bench.endpoint.authority(),
                body.len()
            )
        );
        for request in seen {
            assert!(!request.contains(&bench.endpoint.token));
            assert!(!request.to_lowercase().contains("authorization"));
            assert!(!request.to_lowercase().contains("sec-websocket-protocol"));
        }
    }
}

#[tokio::test]
async fn limits_of_the_profile_stay_with_the_profile() {
    let cpu = json!({"limits.cpu": "4"});
    let memory = json!({"limits.memory": "2GiB"});
    let both = json!({"limits.cpu": "4", "limits.memory": "2GiB"});
    for kind in [InstanceKind::Container, InstanceKind::Machine] {
        for (config, sent) in [
            (&cpu, json!({"limits.memory": "1GiB"})),
            (&memory, json!({"limits.cpu": "2"})),
            (&both, json!({})),
        ] {
            let bench = Bench::new().await;
            bench
                .macus
                .set(PROFILE, [defaults(config.clone(), &json!({}))]);
            let offer = bench.offer().await.unwrap();
            let order = order("debian", kind, Image::Debian);
            let (outcome, _) = bench.create_with(order, offer).await;
            assert_eq!(outcome, CreationOutcome::Done);
            let mut expected = match kind {
                InstanceKind::Container => json!({}),
                InstanceKind::Machine => sent,
            };
            expected[MARK] = json!(MARKER);
            assert_eq!(bench.macus.bodies()[0]["config"], expected);
        }
    }
}

#[tokio::test]
async fn only_the_size_of_the_root_disk_differs() {
    let bench = Bench::new().await;
    let disk = json!({"type": "disk", "path": "/", "pool": "fast", "size": "2GiB",
        "io.cache": "writeback", "limits.read": "9MB"});
    let folder = json!({"type": "disk", "path": "/srv", "source": PRIVATE});
    let profile = json!({"name": "default", "config": {"environment.TOKEN": PRIVATE},
        "devices": {"system-disk": disk, "projects": folder}});
    bench.macus.set(PROFILE, [given(&profile)]);
    bench.macus.set(
        "GET /1.0/storage-pools/fast/resources ",
        [space(0, 9 * GIB)],
    );
    let offer = bench.offer().await.unwrap();
    let (outcome, _) = bench.create_with(debian(), offer).await;
    assert_eq!(outcome, CreationOutcome::Done);
    let mut expected = disk;
    expected["size"] = json!("5GiB");
    let bodies = bench.macus.bodies();
    assert_eq!(bodies[0]["devices"], json!({"system-disk": expected}));
    assert!(!bodies[0].to_string().contains(PRIVATE));
}

#[test]
fn each_click_has_a_mark_of_its_own() {
    let marks: std::collections::BTreeSet<_> = (0..100).map(|_| mark().unwrap()).collect();
    assert_eq!(marks.len(), 100);
    for mark in marks {
        assert!(crate::actions::is_uuid(&mark), "{mark}");
        assert_eq!(&mark[14..15], "4");
        assert!("89ab".contains(&mark[19..20]));
        assert_eq!(mark, mark.to_lowercase());
    }
}

#[tokio::test]
async fn nothing_is_asked_of_a_server_with_another_certificate() {
    let mut bench = Bench::new().await;
    bench.endpoint.fingerprint = "00".repeat(32);
    assert_eq!(bench.facts().await, None);
    assert_eq!(bench.create().await, blocked(Obstacle::Unread));
    assert!(bench.macus.seen().is_empty());
}

// Check before sending

#[tokio::test]
async fn nothing_is_sent_if_macus_gives_something_else_now() {
    let machine = || order("debian", InstanceKind::Machine, Image::Debian);
    let changed = || unsent(Unsent::Changed);
    let short = |free, needed| {
        blocked(Obstacle::NoSpace {
            free: free * GIB - 1,
            needed: needed * GIB,
        })
    };
    let limited = defaults(json!({"limits.cpu": "1"}), &json!({}));
    let folder = json!({"projects": {"type": "disk", "path": "/srv", "source": PRIVATE}});
    for (order, path, answer, expected) in [
        (debian(), PROFILE, limited, changed()),
        (
            debian(),
            PROFILE,
            defaults(json!({"limits.processes": "9"}), &json!({})),
            changed(),
        ),
        (debian(), PROFILE, defaults(json!({}), &folder), changed()),
        (
            debian(),
            PROFILE,
            given(&json!({"name": "default", "devices": {}})),
            changed(),
        ),
        (debian(), SPACE, space(1, 5 * GIB), short(5, 5)),
        (machine(), SPACE, space(1, 10 * GIB), short(10, 10)),
        (
            debian(),
            NAME,
            made(&json!(OTHER)),
            blocked(Obstacle::Taken),
        ),
        (debian(), NAME, refused(403), blocked(Obstacle::Unread)),
        (debian(), NAME, refused(500), blocked(Obstacle::Unread)),
        (debian(), NAME, Act::Cut(0), blocked(Obstacle::Unread)),
        (
            debian(),
            PROFILE,
            tagged(refused(503), &etag(&profile_with(json!({}), &json!({})))),
            blocked(Obstacle::Unread),
        ),
        (debian(), SPACE, Act::Cut(0), blocked(Obstacle::Unread)),
    ] {
        let differs = path != NAME && expected != blocked(Obstacle::Unread);
        let bench = Bench::new().await;
        bench.macus.set(path, [answer]);
        let (outcome, steps) = bench.create_with(order, plain_offer()).await;
        assert_eq!(outcome, expected);
        assert_eq!(bench.macus.count("POST"), 0);
        // The form then shows the new facts.
        assert_eq!(steps.len(), usize::from(differs));
        assert!(steps.iter().all(|step| matches!(step, Step::Differs(_))));
    }
    // Exactly enough.
    let bench = Bench::new().await;
    bench.macus.set(SPACE, [space(GIB, 6 * GIB)]);
    assert_eq!(bench.create().await, CreationOutcome::Done);
}

/// A disk, a network and a folder of the Mac.
fn usual() -> Value {
    json!({
        "root": {"type": "disk", "path": "/", "pool": "default", "size": "2GiB"},
        "eth0": {"type": "nic", "network": "incusbr0"},
        "projects": {"type": "disk", "path": "/srv", "source": "/before"},
    })
}

#[tokio::test]
async fn a_change_that_the_form_does_not_show_needs_a_new_click() {
    let before = json!({
        "name": "default",
        "description": "",
        "config": {"environment.TOKEN": "before"},
        "devices": usual(),
    });
    let lan = json!({"type": "nic", "network": "lan"});
    for (part, value) in [
        ("/devices/projects/source", json!("/after")),
        ("/devices/projects/path", json!("/home")),
        ("/devices/root/pool", json!("fast")),
        ("/devices/root/size", json!("3GiB")),
        ("/devices/eth0/network", json!("lan")),
        ("/devices/eth0", lan),
        ("/config/environment.TOKEN", json!("after")),
        ("/description", json!("after")),
    ] {
        let mut after = before.clone();
        *after.pointer_mut(part).unwrap() = value;
        let bench = Bench::new().await;
        bench.macus.set(
            "GET /1.0/storage-pools/fast/resources ",
            [space(GIB, 32 * GIB)],
        );
        bench.macus.set(PROFILE, [given(&before)]);
        let first = bench.offer().await.unwrap();
        bench.macus.set(PROFILE, [given(&after)]);
        let (outcome, mut steps) = bench.create_with(debian(), first.clone()).await;
        assert_eq!(outcome, unsent(Unsent::Changed), "{part}");
        assert_eq!(bench.macus.count("POST"), 0, "{part}");
        let Some(Step::Differs(second)) = steps.pop() else {
            panic!("no new offer")
        };
        assert!(steps.is_empty());
        // The form looks the same.
        assert_eq!(second.facts, first.facts);

        // The next click is for what was found now, and for that only.
        let (outcome, _) = bench.create_with(debian(), second).await;
        assert_eq!(outcome, CreationOutcome::Done);
        let mut root = after["devices"]["root"].clone();
        root["size"] = json!("5GiB");
        let bodies = bench.macus.bodies();
        assert_eq!(bodies.len(), 1);
        assert_eq!(bodies[0]["devices"], json!({"root": root}));
    }
    // Nothing changed besides the instances that use the profile.
    let bench = Bench::new().await;
    bench.macus.set(PROFILE, [given(&before)]);
    let first = bench.offer().await.unwrap();
    let mut used = before.clone();
    used["used_by"] = json!(["/1.0/instances/web"]);
    bench.macus.set(PROFILE, [given(&used)]);
    let (outcome, _) = bench.create_with(debian(), first).await;
    assert_eq!(outcome, CreationOutcome::Done);
    assert_eq!(bench.macus.count("POST"), 1);
}

#[tokio::test]
async fn a_profile_without_a_revision_was_not_read() {
    let profile = sync(&profile_with(json!({}), &json!({})));
    let tag = etag(&profile_with(json!({}), &json!({})));
    let weak = format!("W/{tag}");
    let failed = json!({"type": "sync", "metadata": profile_with(json!({}), &json!({}))});
    for answer in [
        // An error is no profile either, whatever it holds.
        tagged(reply(500, &failed), &tag),
        profile.clone(),
        tagged(profile.clone(), "\"\""),
        tagged(profile, &weak),
    ] {
        let bench = Bench::new().await;
        bench.macus.set(PROFILE, [answer]);
        assert!(bench.offer().await.is_none());
        let (outcome, steps) = bench.create_with(debian(), plain_offer()).await;
        assert_eq!(outcome, blocked(Obstacle::Unread));
        assert!(steps.is_empty());
        assert_eq!(bench.macus.count("POST"), 0);
    }
}

#[tokio::test]
async fn nothing_is_sent_while_the_list_is_not_current() {
    let mut bench = Bench::new().await;
    bench.current = false;
    assert_eq!(bench.create().await, blocked(Obstacle::NotCurrent));
    assert_eq!(bench.macus.count("POST"), 0);
}

// At most once

/// The request is the fourth connection.
const FOURTH: usize = 3;

#[tokio::test]
async fn a_request_that_never_left_is_not_sent() {
    let bench = Bench::new().await;
    bench.macus.script.lock().unwrap().raw = Some((FOURTH, Act::Refuse));
    let (outcome, steps) = bench.create_with(debian(), plain_offer()).await;
    assert_eq!(outcome, unsent(Unsent::NoConnection));
    assert!(steps.is_empty());
    assert_eq!(bench.macus.seen().len(), 3);
}

#[tokio::test]
async fn a_request_without_a_clear_answer_is_never_repeated() {
    let mut no_id = operation("async", 103, "");
    no_id["metadata"]["id"] = json!("../../instances/debian");
    let mut answers = vec![
        Act::Say(String::new()),
        Act::Say("HTTP/1.1 202 Acc".into()),
        Act::Say("HTTP/1.1 202 Accepted\r\nContent-Length: 500\r\n\r\n{\"type\"".into()),
        Act::Say(format!(
            "HTTP/1.1 202 Accepted\r\nContent-Length: {}\r\n\r\n",
            OPERATION_LIMIT + 1
        )),
        Act::Hold,
        reply(202, &no_id),
        reply(202, &json!({"type": "async"})),
        reply(200, &operation("async", 103, "")),
        reply(201, &json!({})),
        Act::Say(format!(
            "HTTP/1.1 307 Again\r\nLocation: {}\r\nContent-Length: 0\r\n\r\n",
            "/1.0/instances?project=default"
        )),
    ];
    answers.extend([500, 502, 503, 504].map(refused));
    let check = async |bench: Bench| {
        // The instance appears between the two looks.
        bench
            .macus
            .set(NAME, [refused(404), refused(404), made(&json!(MARKER))]);
        let work = bench.create_with(debian(), plain_offer());
        let (outcome, steps) = timeout(20 * SHORT, work).await.expect("a limit");
        assert_eq!(outcome, CreationOutcome::Exists);
        let looks = CreationStage::FindingOut;
        assert_eq!(
            stages(&steps),
            [CreationStage::Sending, looks.clone(), looks]
        );
        bench
    };
    for answer in answers {
        let mut bench = Bench::new().await;
        if matches!(answer, Act::Hold) {
            bench.pace.answer = SHORT;
        }
        bench.macus.set(POST, [answer]);
        assert_eq!(check(bench).await.macus.count("POST"), 1);
    }
    // Cut before the first byte is read, after it and within the body.
    for length in [0, 1, 300] {
        let bench = Bench::new().await;
        bench.macus.script.lock().unwrap().raw = Some((FOURTH, Act::Cut(length)));
        let bench = check(bench).await;
        let seen = bench.macus.seen();
        let request = &seen[FOURTH];
        assert_eq!(
            (request.len(), POST.starts_with(&request[..length.min(4)])),
            (length, true)
        );
        // No other request sends anything.
        assert_eq!(bench.macus.count("POST"), usize::from(length > 4));
    }
}

#[tokio::test]
async fn every_4xx_is_a_refusal() {
    for status in [400, 401, 403, 404, 409, 412, 429, 499] {
        let bench = Bench::new().await;
        let why = json!({"type": "error", "error": format!("no\u{7} {status}")});
        bench.macus.set(POST, [reply(status, &why)]);
        let refusal = message(&format!("no {status}"));
        assert_eq!(bench.create().await, CreationOutcome::Refused(refusal));
        assert_eq!(bench.macus.seen().len(), 4);
    }
    // Without a readable reason it is a refusal all the same.
    let bench = Bench::new().await;
    let cut = "HTTP/1.1 403 No\r\nContent-Length: 9\r\n\r\nno";
    bench.macus.set(POST, [Act::Say(cut.into())]);
    assert_eq!(bench.create().await, CreationOutcome::Refused(None));
}

// Follow the operation

#[tokio::test]
async fn the_end_of_the_operation_and_the_mark_decide() {
    let ours = || made(&json!(MARKER));
    let why = || message("no such image");
    for (code, instance, expected) in [
        (200, refused(500), CreationOutcome::Done),
        (400, refused(404), CreationOutcome::NotCreated(why())),
        (401, refused(404), CreationOutcome::NotCreated(why())),
        (400, ours(), CreationOutcome::NotStarted(why())),
        (
            400,
            made(&json!(OTHER)),
            CreationOutcome::MadeByAnother(why()),
        ),
        (
            400,
            made(&Value::Null),
            CreationOutcome::MadeByAnother(why()),
        ),
        (400, refused(500), CreationOutcome::Failed(why())),
        (400, Act::Cut(0), CreationOutcome::Failed(why())),
        // Another instance than the one that was asked for.
        (
            400,
            sync(&json!({"name": "web"})),
            CreationOutcome::Failed(why()),
        ),
    ] {
        let bench = Bench::new().await;
        bench.waits([waited(103, ""), waited(code, "no such image")]);
        bench.macus.set(NAME, [refused(404), instance]);
        assert_eq!(bench.create().await, expected);
        assert_eq!(bench.macus.count("POST"), 1);
        // The mark is read only after a failure.
        assert_eq!(bench.macus.count(NAME), 1 + usize::from(code != 200));
    }
}

#[tokio::test]
async fn a_lost_wait_is_asked_again_and_the_request_is_not() {
    let bench = Bench::new().await;
    bench.waits([
        Act::Cut(0),
        refused(503),
        refused(403),
        reply(200, &json!({"type": "error", "error": "no"})),
        waited(103, ""),
        waited(200, ""),
    ]);
    assert_eq!(bench.create().await, CreationOutcome::Done);
    assert_eq!((bench.macus.count("POST"), bench.macus.count(WAIT)), (1, 6));
}

#[tokio::test]
async fn a_long_operation_is_followed_as_long_as_macus_answers() {
    // Together the waits take several times as long as Macus may be silent.
    let mut bench = Bench::new().await;
    bench.pace.silence = SHORT;
    let mut waits = vec![after(400, waited(103, "")); 8];
    waits.push(waited(200, ""));
    bench.waits(waits);
    let begun = Instant::now();
    assert_eq!(bench.create().await, CreationOutcome::Done);
    assert!(begun.elapsed() > 3 * SHORT);
    assert_eq!(bench.macus.count("POST"), 1);

    // Without an answer it ends, and what Macus then shows counts.
    for wait in [Act::Hold, refused(503)] {
        let mut bench = Bench::new().await;
        bench.pace.silence = SHORT;
        bench.waits([wait]);
        bench.macus.set(NAME, [refused(404), made(&json!(MARKER))]);
        assert_eq!(bench.create().await, CreationOutcome::Exists);
        assert_eq!(bench.macus.count("POST"), 1);
    }
}

#[test]
fn the_real_limits_are_the_approved_ones() {
    let real = &Pace::REAL;
    let seconds = Duration::from_secs;
    assert_eq!(real.read, seconds(10));
    assert_eq!(real.answer, seconds(15));
    assert_eq!(real.again, seconds(15));
    assert_eq!(real.silence, seconds(600));
    assert_eq!(real.still, seconds(120));
    // Longer than the wait asks Incus to hold, shorter than the gateway's
    // limit for a silent stream.
    assert!(seconds(30) < real.held && real.held < seconds(60));
    assert!(real.connect <= real.read);
}

// Progress

fn downloading(percent: u8, speed: &str, still: bool) -> CreationStage {
    let speed = speed.into();
    CreationStage::Downloading {
        progress: Some(DownloadProgress { percent, speed }),
        still,
    }
}

const UNNUMBERED: CreationStage = CreationStage::Downloading {
    progress: None,
    still: false,
};

#[test]
fn only_the_text_of_incus_gives_a_number() {
    let progress = |text: &str| download(text).map(|p| (p.percent, p.speed));
    assert_eq!(
        progress("rootfs: 42% (3.10MB/s)"),
        Some((42, "3.10MB/s".into()))
    );
    assert_eq!(progress("rootfs: 1% (900B/s)"), Some((1, "900B/s".into())));
    for other in [
        "",
        "rootfs: ",
        "rootfs: 42%",
        "rootfs: 101% (1MB/s)",
        "rootfs: 4200% (1MB/s)",
        "rootfs: -1% (1MB/s)",
        "rootfs: +1% (1MB/s)",
        "rootfs: 42% (1MB/s",
        "rootfs: 42% (fast)",
        "rootfs: 42% (1 MB/s)",
        "rootfs: 42% (1MB/s) more)",
        "rootfs: 42% (11111111111111MB/s)",
        "rootfs: 300.10MB (3.10MB/s)",
        "rootfs delta: 42% (3.10MB/s)",
        "image: 42% (3.10MB/s)",
        PRIVATE,
    ] {
        assert_eq!(progress(other), None, "{other}");
    }
}

#[test]
fn an_event_gives_the_step_of_this_operation_only() {
    let unpacking = |name: &str| {
        event(
            ID,
            json!({"download_progress": "rootfs: 100% (3MB/s)",
            "progress": {"stage": name, "percent": "7", "speed": "1"}}),
        )
    };
    for (text, expected) in [
        (event(ID, Value::Null), Some(CreationStage::Preparing)),
        (event(ID, json!({})), Some(CreationStage::Preparing)),
        (
            text("metadata: 100% (9MB/s)"),
            Some(CreationStage::Preparing),
        ),
        (
            text("rootfs: 42% (3.10MB/s)"),
            Some(downloading(42, "3.10MB/s", false)),
        ),
        (
            text("rootfs: 99% (1MB/s)"),
            Some(downloading(99, "1MB/s", false)),
        ),
        (text("rootfs: 100% (1MB/s)"), Some(CreationStage::Creating)),
        (text("something new"), Some(UNNUMBERED)),
        (
            unpacking("create_instance_from_image_unpack"),
            Some(CreationStage::Creating),
        ),
        (
            event(OTHER, json!({"download_progress": "rootfs: 9% (1MB/s)"})),
            None,
        ),
        (event("", json!({})), None),
        ("{}".into(), None),
        ("no JSON".into(), None),
        (
            json!({"type": "lifecycle", "metadata": {"action": PRIVATE}}).to_string(),
            None,
        ),
    ] {
        assert_eq!(stage(&text, ID), expected, "{text}");
    }
}

#[tokio::test]
async fn progress_is_shown_and_other_operations_are_not() {
    let bench = Bench::new().await;
    // The wait ends after the stream was read.
    bench.waits([after(700, waited(200, ""))]);
    let foreign = event(
        OTHER,
        json!({"command": [PRIVATE], "download_progress": PRIVATE}),
    );
    for event in [
        foreign.clone(),
        text("metadata: 100% (1MB/s)"),
        text("rootfs: 1% (1MB/s)"),
        text("rootfs: 1% (1MB/s)"),
        foreign,
        "no JSON".into(),
        text("rootfs: 60% (2MB/s)"),
        // Fetched again from the start.
        text("rootfs: 1% (2MB/s)"),
        text("rootfs: 100% (2MB/s)"),
    ] {
        bench.macus.events.try_send(event).unwrap();
    }
    let (outcome, steps) = bench.create_with(debian(), plain_offer()).await;
    assert_eq!(outcome, CreationOutcome::Done);
    assert_eq!(
        stages(&steps)[2..],
        [
            downloading(1, "1MB/s", false),
            downloading(60, "2MB/s", false),
            downloading(1, "2MB/s", false),
            CreationStage::Creating,
        ]
    );
    assert!(!format!("{steps:?}").contains(PRIVATE));
    assert_eq!(bench.macus.count(EVENTS), 1);
}

#[tokio::test]
async fn without_a_stream_there_is_no_number_and_the_result_is_the_same() {
    // Refused, cut, and one that ends during the download.
    for (events, answer) in [
        (vec![], Some(refused(503))),
        (vec![], Some(Act::Cut(0))),
        (vec![], None),
        (vec![text("rootfs: 42% (3.10MB/s)")], None),
        (vec!["x".repeat(EVENT_LIMIT + 1)], None),
    ] {
        let bench = Bench::new().await;
        bench.waits([after(500, waited(200, ""))]);
        if let Some(answer) = answer {
            bench.macus.set(EVENTS, [answer]);
        }
        for event in events {
            bench.macus.events.try_send(event).unwrap();
        }
        bench.macus.events.close();
        let (outcome, steps) = bench.create_with(debian(), plain_offer()).await;
        assert_eq!(outcome, CreationOutcome::Done);
        assert_eq!(stages(&steps).last(), Some(&UNNUMBERED));
    }
    // Once the image is there, the lost stream changes nothing.
    let bench = Bench::new().await;
    bench.waits([after(500, waited(200, ""))]);
    let done = text("rootfs: 100% (1MB/s)");
    bench.macus.events.try_send(done).unwrap();
    bench.macus.events.close();
    let (_, steps) = bench.create_with(debian(), plain_offer()).await;
    assert_eq!(stages(&steps).last(), Some(&CreationStage::Creating));
}

#[tokio::test]
async fn a_download_that_stands_still_says_so_until_it_moves() {
    let mut bench = Bench::new().await;
    bench.pace.still = Duration::from_millis(300);
    bench.waits([after(1800, waited(200, ""))]);
    let events = bench.macus.events.clone();
    let sent = async {
        events.try_send(text("rootfs: 7% (2MB/s)")).unwrap();
        sleep(Duration::from_millis(900)).await;
        // Only the speed changes, so it still stands.
        events.try_send(text("rootfs: 7% (1MB/s)")).unwrap();
        sleep(Duration::from_millis(200)).await;
        events.try_send(text("rootfs: 8% (1MB/s)")).unwrap();
    };
    let ((outcome, steps), ()) = tokio::join!(bench.create_with(debian(), plain_offer()), sent);
    assert_eq!(outcome, CreationOutcome::Done);
    assert_eq!(
        stages(&steps)[2..],
        [
            downloading(7, "2MB/s", false),
            downloading(7, "2MB/s", true),
            downloading(7, "1MB/s", true),
            downloading(8, "1MB/s", false),
            downloading(8, "1MB/s", true),
        ]
    );
}

// Find out

#[test]
fn only_a_creation_of_this_name_counts() {
    let read = |operations: Value| {
        let body = json!({"type": "sync", "metadata": operations});
        running(body.to_string().as_bytes(), "debian")
    };
    let one = |changes: Value| read(json!({"running": [listed(ID, &changes)]}));
    let found = Some(Some(ID.to_owned()));
    assert_eq!(one(json!({})), found);
    let names = |names: Value| json!({"resources": {"instances": names}});
    assert_eq!(
        one(names(json!(["/1.0/instances/debian?project=default"]))),
        found
    );
    for other in [
        json!({"class": "websocket", "description": "Executing command"}),
        json!({"description": "Starting instance"}),
        json!({"description": "Executing command"}),
        json!({"class": "token"}),
        json!({"status_code": 200}),
        json!({"status_code": 400}),
        json!({"resources": null}),
        json!({"resources": {}}),
        json!({"resources": {"images": ["/1.0/instances/debian"]}}),
        names(json!([])),
        names(json!(["/1.0/instances/debian-2"])),
        // A copy of an instance with this name.
        names(json!(["/1.0/instances/copy", "/1.0/instances/debian"])),
        json!({"id": "../../x"}),
    ] {
        assert_eq!(one(other.clone()), Some(None), "{other}");
    }
    assert_eq!(read(json!({})), Some(None));
    let both = json!({"success": [listed(OTHER, &json!({"status_code": 200}))],
        "running": [listed(OTHER, &json!({"description": "Executing command"})),
            listed(ID, &json!({}))]});
    assert_eq!(read(both), found);
    assert_eq!(read(json!([])), None);
    assert_eq!(read(json!({"running": [{"id": ID}]})), None);
}

/// A click whose answer was lost.
async fn lost() -> Bench {
    let bench = Bench::new().await;
    bench.macus.set(POST, [Act::Cut(0)]);
    bench
}

#[tokio::test]
async fn a_lost_answer_is_settled_by_the_mark() {
    let ours = || made(&json!(MARKER));
    let another = || made(&json!(OTHER));
    let free = || refused(404);
    for (answers, expected) in [
        (vec![ours()], CreationOutcome::Exists),
        (vec![another()], CreationOutcome::MadeByAnother(None)),
        (
            vec![made(&Value::Null)],
            CreationOutcome::MadeByAnother(None),
        ),
        (vec![free(), free()], CreationOutcome::NotFound),
        // It arrived late.
        (vec![free(), ours()], CreationOutcome::Exists),
        (
            vec![free(), another()],
            CreationOutcome::MadeByAnother(None),
        ),
        // Reads that fail, once and always.
        (vec![refused(500), ours()], CreationOutcome::Exists),
        (vec![refused(500), free()], CreationOutcome::NotFound),
        (vec![free(), refused(500)], CreationOutcome::Unknown),
        (vec![refused(500)], CreationOutcome::Unknown),
    ] {
        let bench = lost().await;
        let mut names = vec![free()];
        names.extend(answers);
        bench.macus.set(NAME, names);
        assert_eq!(bench.create().await, expected);
        assert_eq!(bench.macus.count("POST"), 1);
        // Operations come before the instance each time.
        let seen = bench.macus.seen();
        for pair in seen[4..].chunks(2) {
            assert!(pair[0].starts_with(OPERATIONS) && pair[1].starts_with(NAME));
        }
    }
    // Without the operations only the last look decides, and an absence says
    // nothing.
    for (instance, expected) in [
        (ours(), CreationOutcome::Exists),
        (another(), CreationOutcome::MadeByAnother(None)),
        (free(), CreationOutcome::Unknown),
    ] {
        let bench = lost().await;
        bench.macus.set(OPERATIONS, [refused(500)]);
        bench.macus.set(NAME, [free(), instance]);
        assert_eq!(bench.create().await, expected);
        assert_eq!(bench.macus.count(OPERATIONS), 2);
    }
}

#[tokio::test]
async fn a_running_creation_is_followed_and_the_mark_decides_at_its_end() {
    let why = "cannot start";
    for (code, instance, expected) in [
        (200, made(&json!(MARKER)), CreationOutcome::Done),
        (
            200,
            made(&json!(OTHER)),
            CreationOutcome::MadeByAnother(None),
        ),
        (200, refused(404), CreationOutcome::NotFound),
        (200, refused(500), CreationOutcome::Unknown),
        (
            400,
            made(&json!(MARKER)),
            CreationOutcome::NotStarted(message(why)),
        ),
        // The message may be another client's.
        (
            400,
            made(&json!(OTHER)),
            CreationOutcome::MadeByAnother(None),
        ),
        (400, refused(404), CreationOutcome::NotCreated(None)),
    ] {
        let bench = lost().await;
        let running = json!({"running": [listed(ID, &json!({}))]});
        bench.macus.set(OPERATIONS, [sync(&running)]);
        bench.waits([waited(103, ""), waited(code, why)]);
        bench.macus.set(NAME, [refused(404), instance]);
        assert_eq!(bench.create().await, expected);
        assert_eq!(bench.macus.count("POST"), 1);
        assert_eq!(bench.macus.count(WAIT), 2);
    }
    // Its end is lost as well. The list may still have it for a moment, and
    // it is not followed again.
    let bench = lost().await;
    let running = json!({"running": [listed(ID, &json!({}))]});
    bench
        .macus
        .set(OPERATIONS, [sync(&running), sync(&running), none()]);
    bench.waits([refused(404)]);
    bench.macus.set(NAME, [refused(404), made(&json!(MARKER))]);
    assert_eq!(bench.create().await, CreationOutcome::Exists);
    assert_eq!(bench.macus.count(WAIT), 1);
}

#[tokio::test]
async fn a_forgotten_operation_is_looked_up() {
    let bench = Bench::new().await;
    bench.waits([refused(404)]);
    bench.macus.set(NAME, [refused(404), made(&json!(MARKER))]);
    let (outcome, steps) = bench.create_with(debian(), plain_offer()).await;
    assert_eq!(outcome, CreationOutcome::Exists);
    assert_eq!(stages(&steps).last(), Some(&CreationStage::FindingOut));
    assert_eq!(bench.macus.count("POST"), 1);
}

// The client

struct App {
    home: Home,
    macus: Macus,
    client: Client,
    updates: async_channel::Receiver<Update>,
    creations: async_channel::Receiver<Creations>,
    actions: async_channel::Receiver<Actions>,
}

/// An app with a current list and an open form.
async fn app() -> App {
    let (home, peer) = home().await;
    assert!(home.account.store.load_or_create().is_ok());
    let macus = Macus::new(peer);
    let (client, updates) = home.launch_with(crate::enrollment::tests::unused());
    client.window(true, Page::Instances);
    shown(&updates, state(InstanceState::Current)).await;
    let (creations, actions) = (client.creations(), client.actions());
    client.open_form();
    App {
        home,
        macus,
        client,
        updates,
        creations,
        actions,
    }
}

impl App {
    async fn shown(&self, wanted: impl Fn(&Creations) -> bool) -> Creations {
        loop {
            let creations = self.creations.recv().await.unwrap();
            if wanted(&creations) {
                return creations;
            }
        }
    }
    /// The ticket of a form that shows its facts.
    async fn ready(&self) -> u64 {
        let ready = |c: &Creations| {
            let form = c.form.as_ref();
            form.is_some_and(|form| matches!(form.facts, FormFacts::Ready(_)))
        };
        self.shown(ready).await.form.unwrap().ticket
    }
    async fn ended(&self) -> CreationOutcome {
        let ended = |c: &Creations| c.run.as_ref().is_some_and(|run| run.outcome.is_some());
        let run = self.shown(ended).await.run.unwrap();
        run.outcome.unwrap()
    }
    /// Send a creation that Macus accepts and goes on with.
    async fn creating(&self) {
        self.macus.set(WAIT, [Act::Hold]);
        let ticket = self.ready().await;
        self.client.create(ticket, debian());
        let preparing = |c: &Creations| {
            let run = c.run.as_ref();
            run.is_some_and(|run| run.stage == CreationStage::Preparing)
        };
        self.shown(preparing).await;
        self.macus.asked(WAIT).await;
    }
    /// Nothing more is sent for a while.
    async fn sent(&self, times: usize) {
        sleep(Duration::from_millis(300)).await;
        assert_eq!(self.macus.count("POST"), times);
    }
}

#[test]
fn an_old_ticket_never_replaces_a_newer_click() {
    let mut wish = super::Wish::default();
    // Without a form there is nothing to send.
    assert!(!wish.send(1, debian()));
    wish.open();
    assert!(wish.send(2, debian()));
    let sent = wish.clone();
    let other = order("other", InstanceKind::Container, Image::Alpine);
    for ticket in [1, 2] {
        assert!(!wish.send(ticket, other.clone()));
        assert_eq!(wish, sent);
    }
    assert!(wish.send(3, other));
}

#[tokio::test]
async fn a_late_check_never_changes_a_newer_form() {
    let list = Instances {
        state: InstanceState::Current,
        rows: Default::default(),
        more: false,
        making: None,
    };
    let less = |free| Facts { free, ..plain() };
    let first = json!({"description": "first"});
    let second = json!({"description": "second"});
    for reopened in [false, true] {
        let mut maker = super::Maker::new(async_channel::bounded(1).0);
        maker.state.open(1);
        maker.take(Next::Offer(Some(plain_offer())));
        assert!(maker.state.send(1, debian(), &list));
        let mut shows = less(20 * GIB);
        if reopened {
            maker.state.close();
            maker.state.open(2);
            // Before and after its own reads.
            let late = offer(less(20 * GIB), &first);
            maker.take(Next::Step(Some(Step::Differs(late))));
            let form = maker.state.form.clone().unwrap();
            assert_eq!(form.facts, FormFacts::Reading);
            shows = less(25 * GIB);
            maker.take(Next::Offer(Some(offer(shows.clone(), &second))));
        }
        let late = offer(less(20 * GIB), &first);
        maker.take(Next::Step(Some(Step::Differs(late))));
        // What the form shows and what a click agrees to stay together.
        let kept = maker.offer.unwrap();
        let expected = offer(shows.clone(), if reopened { &second } else { &first });
        assert_eq!(kept.facts, expected.facts);
        assert!(kept.revision == expected.revision);
        let form = maker.state.form.unwrap();
        assert_eq!(form.facts, FormFacts::Ready(shows), "{reopened}");
    }
}

#[tokio::test]
async fn a_double_click_sends_one_request() {
    // A ticket that was never given out.
    bounded(async {
        let app = app().await;
        let ticket = app.ready().await;
        app.client.create(ticket + 1, debian());
        app.sent(0).await;
        assert!(app.creations.is_empty());
    })
    .await;
    bounded(async {
        let app = app().await;
        let ticket = app.ready().await;
        for _ in 0..3 {
            app.client.create(ticket, debian());
        }
        app.macus.asked(POST).await;
        app.client.create(ticket, debian());
        assert_eq!(app.ended().await, CreationOutcome::Done);
        app.client.create(ticket, debian());
        app.sent(1).await;
    })
    .await;
}

#[tokio::test]
async fn the_form_can_be_sent_again_after_a_refusal() {
    bounded(async {
        let app = app().await;
        app.macus.set(POST, [refused(400), started()]);
        let first = app.ready().await;
        app.client.create(first, debian());
        let refused = app.shown(|c| !c.is_running() && c.run.is_some()).await;
        let form = refused.form.unwrap();
        assert_ne!(form.ticket, first);
        app.client.create(first, debian());
        app.sent(1).await;
        app.client.create(form.ticket, debian());
        assert_eq!(app.ended().await, CreationOutcome::Done);
        // Each click has another mark.
        let bodies = app.macus.bodies();
        let marks = [&bodies[0]["config"][MARK], &bodies[1]["config"][MARK]];
        assert!(marks.iter().all(|mark| mark.is_string()));
        assert_ne!(marks[0], marks[1]);
        app.sent(2).await;
    })
    .await;
}

#[tokio::test]
async fn a_hidden_change_of_the_profile_is_confirmed_again() {
    let folder = |source: &str| {
        let device = json!({"type": "disk", "path": "/srv", "source": source});
        defaults(json!({}), &json!({"projects": device}))
    };
    let pool = |pool: &str| {
        let root = json!({"type": "disk", "path": "/", "pool": pool});
        defaults(json!({}), &json!({"root": root}))
    };
    let network = |network: &str| {
        let device = json!({"type": "nic", "network": network});
        defaults(json!({}), &json!({"eth0": device}))
    };
    for (before, after, sent) in [
        (folder("/before"), folder("/after"), "default"),
        (pool("default"), pool("fast"), "fast"),
        (network("incusbr0"), network("lan"), "default"),
    ] {
        bounded(async {
            let app = app().await;
            app.ready().await;
            app.macus.set(
                "GET /1.0/storage-pools/fast/resources ",
                [space(GIB, 32 * GIB)],
            );
            app.macus.set(PROFILE, [before]);
            app.client.open_form();
            app.shown(|c| {
                c.form
                    .as_ref()
                    .is_some_and(|f| f.facts == FormFacts::Reading)
            })
            .await;
            let first = app.ready().await;
            app.macus.set(PROFILE, [after]);
            app.client.create(first, debian());
            let told = app.shown(|c| !c.is_running() && c.run.is_some()).await;
            let outcome = told.run.unwrap().outcome.unwrap();
            assert_eq!(outcome, unsent(Unsent::Changed));
            // The same click again does nothing.
            app.client.create(first, debian());
            app.sent(0).await;
            let second = told.form.unwrap().ticket;
            assert_ne!(second, first);
            app.client.create(second, debian());
            assert_eq!(app.ended().await, CreationOutcome::Done);
            app.sent(1).await;
            assert_eq!(app.macus.bodies()[0]["devices"]["root"]["pool"], sent);
        })
        .await;
    }
}

#[tokio::test]
async fn a_form_that_was_left_sends_nothing() {
    type Leaving = fn(&Client);
    // The host closes it when the owner opens another page.
    let ways: [Leaving; 2] = [Client::close_form, |client| {
        client.open(Some(("default".into(), "web".into())))
    }];
    for leave in ways {
        bounded(async {
            let app = app().await;
            let ticket = app.ready().await;
            leave(&app.client);
            app.client.create(ticket, debian());
            app.shown(|c| c.form.is_none()).await;
            app.sent(0).await;
        })
        .await;
    }
    // A click just before counts, and the hidden window keeps the form.
    bounded(async {
        let app = app().await;
        let ticket = app.ready().await;
        app.client.create(ticket, debian());
        app.client.close_form();
        app.client.window(true, Page::Overview);
        assert_eq!(app.ended().await, CreationOutcome::Done);
        app.sent(1).await;
    })
    .await;
    bounded(async {
        let app = app().await;
        let ticket = app.ready().await;
        app.client.menu(true);
        app.client.window(false, Page::Instances);
        while app.updates.recv().await.unwrap().instances.is_some() {}
        app.client.window(true, Page::Instances);
        shown(&app.updates, state(InstanceState::Current)).await;
        app.client.create(ticket, debian());
        assert_eq!(app.ended().await, CreationOutcome::Done);
    })
    .await;
}

#[tokio::test]
async fn a_failed_check_is_repeated_when_the_owner_asks() {
    bounded(async {
        let (home, peer) = home().await;
        assert!(home.account.store.load_or_create().is_ok());
        let macus = Macus::new(peer);
        macus.set(PROFILE, [refused(500), fresh()]);
        let (client, updates) = home.launch_with(crate::enrollment::tests::unused());
        client.window(true, Page::Instances);
        shown(&updates, state(InstanceState::Current)).await;
        let (creations, actions) = (client.creations(), client.actions());
        client.open_form();
        let app = App {
            home,
            macus,
            client,
            updates,
            creations,
            actions,
        };
        let facts = |c: &Creations| c.form.as_ref().map(|form| form.facts.clone());
        app.shown(|c| facts(c) == Some(FormFacts::Failed)).await;
        app.client.check_form();
        app.ready().await;
    })
    .await;
}

#[tokio::test]
async fn following_goes_on_out_of_sight_and_without_the_live_connection() {
    let slow = || {
        let running = after(400, waited(103, ""));
        [running.clone(), running, after(400, waited(200, ""))]
    };
    bounded(async {
        let app = app().await;
        app.macus.set(WAIT, slow());
        let ticket = app.ready().await;
        app.client.create(ticket, debian());
        app.macus.asked(WAIT).await;
        app.client.window(false, Page::Instances);
        assert_eq!(app.ended().await, CreationOutcome::Done);
        app.sent(1).await;
    })
    .await;
    bounded(async {
        let app = app().await;
        app.macus.set(WAIT, slow());
        let ticket = app.ready().await;
        app.client.create(ticket, debian());
        app.macus.asked(WAIT).await;
        app.macus.live.try_send(Live::Close).unwrap();
        app.macus.asked_times(LIVE, 2).await;
        assert_eq!(app.ended().await, CreationOutcome::Done);
        app.sent(1).await;
    })
    .await;
}

#[tokio::test]
async fn the_same_server_is_followed_to_its_new_address() {
    bounded(async {
        let app = app().await;
        app.creating().await;
        // The certificate stays the same when Macus restarts.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut endpoint = crate::discovery::discover(&app.home.state).ok().unwrap();
        let address = listener.local_addr().unwrap();
        endpoint.url = format!("https://{address}").parse().unwrap();
        let tls = app.macus.tls.clone();
        let moved = Macus::new(Peer { listener, tls });
        publish(&app.home.state, &endpoint);
        moved.asked(LIVE).await;
        // The connection to the old address ends with it.
        drop(app.macus);
        let ended = |c: &Creations| c.run.as_ref().is_some_and(|run| run.outcome.is_some());
        loop {
            let now = app.creations.recv().await.unwrap();
            if ended(&now) {
                let run = now.run.unwrap();
                assert_eq!(run.outcome, Some(CreationOutcome::Done));
                assert!(!run.elsewhere);
                break;
            }
        }
        assert_eq!((moved.count(WAIT), moved.count("POST")), (1, 0));
    })
    .await;
}

#[tokio::test]
async fn the_new_instance_is_left_alone_and_others_are_not() {
    bounded(async {
        let app = app().await;
        app.creating().await;
        // It is listed before it is complete.
        let row = json!({"project": "default", "name": "debian", "type": "container",
            "status": "Running", "image": null});
        let list = json!({"v": 1, "instances": [row]});
        app.macus.live.try_send(Live::Push("upsert", list)).unwrap();
        let there = |list: &Instances| list.rows.iter().any(|row| list.is_making(row));
        shown(&app.updates, there).await;

        let key = debian().name.key();
        app.client.ask(key.clone(), Action::Stop);
        let blocked = AskState::Blocked(Blocked::Creating);
        while app.actions.recv().await.unwrap().ask.unwrap().state != blocked {}
        app.client.open(Some(key));
        let user = ShellUser::new("root").unwrap();
        let size = ShellSize {
            columns: 80,
            rows: 24,
        };
        let shell = app.client.open_shell(user, size).unwrap();
        let ended = ShellState::Ended(ShellEnd::Unavailable(NoShell::Creating));
        assert_eq!(shell.states().recv().await, Ok(ended));

        // Another instance can be stopped, while no second one can be made.
        app.macus.set(
            "GET /1.0/instances/web?project=default ",
            [sync(&json!({
            "name": "web", "type": "container", "status": "Running", "stateful": false,
            "created_at": "2026-03-04T05:06:07Z", "ephemeral": false, "config": {}}))],
        );
        app.macus
            .set("PUT /1.0/instances/web/state?project=default ", [started()]);
        app.client.open(Some(("default".into(), "web".into())));
        let id = app
            .client
            .ask(("default".into(), "web".into()), Action::Stop);
        while !matches!(
            app.actions.recv().await.unwrap().ask.map(|ask| ask.state),
            Some(AskState::Ready(_))
        ) {}
        app.client.confirm(id);
        app.macus.asked("PUT").await;

        app.client.open(None);
        app.client.open_form();
        let form = app.shown(|c| {
            let facts = c.form.as_ref().map(|form| &form.facts);
            matches!(facts, Some(FormFacts::Ready(_)))
        });
        let form = form.await;
        assert!(form.is_running());
        let second = order("second", InstanceKind::Container, Image::Debian);
        app.client.create(form.form.unwrap().ticket, second);
        app.sent(1).await;
    })
    .await;
}

#[tokio::test]
async fn lost_access_ends_the_following() {
    bounded(async {
        let app = app().await;
        app.creating().await;
        app.macus.script.lock().unwrap().trusted = false;
        app.macus.live.try_send(Live::Close).unwrap();
        assert_eq!(app.ended().await, CreationOutcome::Unknown);
        app.sent(1).await;
    })
    .await;
    // Before sending, nothing is sent.
    bounded(async {
        let app = app().await;
        let ticket = app.ready().await;
        app.macus.set(NAME, [Act::Hold]);
        app.client.create(ticket, debian());
        app.macus.asked(NAME).await;
        app.macus.script.lock().unwrap().trusted = false;
        app.macus.live.try_send(Live::Close).unwrap();
        let ended = app.shown(|c| c.run.is_some() && !c.is_running()).await;
        let why = blocked(Obstacle::NoAccess);
        assert_eq!(ended.run.unwrap().outcome, Some(why));
        // What the owner typed stays with its form.
        assert!(ended.form.is_some());
        app.sent(0).await;
    })
    .await;
}

#[tokio::test]
async fn a_list_that_is_lost_before_sending_stops_the_request() {
    bounded(async {
        let app = app().await;
        let ticket = app.ready().await;
        app.macus.set(NAME, [after(500, refused(404))]);
        app.client.create(ticket, debian());
        app.macus.asked(NAME).await;
        let gone = json!({"v": 1, "reason": "incus_closed"});
        app.macus
            .live
            .try_send(Live::Push("unavailable", gone))
            .unwrap();
        assert_eq!(app.ended().await, blocked(Obstacle::NotCurrent));
        app.sent(0).await;
    })
    .await;
}

#[tokio::test]
async fn another_installation_learns_nothing() {
    for sent in [false, true] {
        bounded(async {
            let app = app().await;
            if sent {
                app.creating().await;
            } else {
                let ticket = app.ready().await;
                app.macus.set(NAME, [Act::Hold]);
                app.client.create(ticket, debian());
                app.macus.asked(NAME).await;
            }
            let (endpoint, listener, tls) = server().await;
            let other = Macus::new(Peer { listener, tls });
            publish(&app.home.state, &endpoint);
            let ended = app.shown(|c| c.run.is_some() && !c.is_running()).await;
            let run = ended.run.unwrap();
            let expected = match sent {
                true => CreationOutcome::Unknown,
                false => unsent(Unsent::OtherInstallation),
            };
            assert_eq!((run.outcome, run.elsewhere), (Some(expected), true));
            assert!(ended.form.is_none());
            other.asked(LIVE).await;
            app.sent(usize::from(sent)).await;
            assert_eq!(other.count("GET /1.0"), 0);
            assert_eq!(other.count("POST"), 0);
        })
        .await;
    }
}

#[tokio::test]
async fn quitting_sends_nothing_later() {
    bounded(async {
        let app = app().await;
        app.creating().await;
        let App {
            home,
            macus,
            client,
            updates,
            creations,
            ..
        } = app;
        drop(client);
        while updates.recv().await.is_ok() {}
        while creations.recv().await.is_ok() {}
        let before = macus.seen().len();
        // The next launch reads the list and nothing else.
        let (client, updates) = home.launch_with(crate::enrollment::tests::unused());
        client.window(true, Page::Instances);
        let list = shown(&updates, state(InstanceState::Current)).await;
        let rows = list.instances.unwrap().rows;
        assert!(rows.iter().any(|row| row.name == "debian"));
        sleep(Duration::from_millis(300)).await;
        let after = &macus.seen()[before..];
        assert!(after.iter().all(|text| text.starts_with(LIVE)));
        assert!(client.creations().is_empty());
    })
    .await;
}

// Private values

#[tokio::test]
async fn private_values_reach_no_output_or_file() {
    bounded(async {
        let app = app().await;
        let settings = json!({"environment.TOKEN": PRIVATE, "cloud-init.user-data": PRIVATE});
        let profile = profile_with(settings, &json!({}));
        app.macus.set(PROFILE, [given(&profile)]);
        app.client.open_form();
        let named = |c: &Creations| match c.form.as_ref().map(|form| &form.facts) {
            Some(FormFacts::Ready(facts)) => facts.defaults.extras.len() == 2,
            _ => false,
        };
        let form = app.shown(named).await;
        let mut printed = format!("{form:?}");
        let foreign = event(OTHER, json!({"command": [PRIVATE]}));
        app.macus.events.try_send(foreign).unwrap();
        let error = format!("cannot\u{1b}[2J open \"{PRIVATE}\"\n{}", "x".repeat(900));
        app.macus.set(WAIT, [after(300, waited(400, &error))]);
        app.macus.set(NAME, [refused(404), made(&json!(OTHER))]);
        app.client.create(form.form.unwrap().ticket, debian());
        let outcome = app.ended().await;
        printed += &format!("{outcome:?} {:?}", app.client.0.borrow());
        let CreationOutcome::MadeByAnother(Some(message)) = outcome else {
            panic!("no message")
        };
        // The screen gets it, short and clean.
        assert!(
            message
                .text()
                .starts_with(&format!("cannot[2J open \"{PRIVATE}\" x"))
        );
        assert_eq!(message.text().chars().count(), 301);
        // Someone who guesses a value could check it with the ETag.
        let tag = etag(&profile);
        let tag = tag.trim_matches('"');
        let secrets = [PRIVATE, tag];
        for secret in secrets {
            assert!(!printed.contains(secret), "{printed}");
        }
        assert!(!app.macus.seen().concat().contains(tag));
        let mut pending = vec![app.home.state.clone(), app.home.account.folder()];
        while let Some(path) = pending.pop() {
            for entry in std::fs::read_dir(&path).unwrap().flatten() {
                if entry.file_type().unwrap().is_dir() {
                    pending.push(entry.path());
                    continue;
                }
                let bytes = std::fs::read(entry.path()).unwrap();
                for secret in secrets {
                    let mut parts = bytes.windows(secret.len());
                    assert!(!parts.any(|part| part == secret.as_bytes()));
                }
            }
        }
    })
    .await;
}
