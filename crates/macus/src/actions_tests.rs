use super::*;
use crate::{
    Client,
    identity::tests::Account,
    instances_tests::{Home, admit, answer, bounded, home, live},
    tests::{Peer, Served, Stream, presented, publish, until},
    transport::tests::server,
};
use observation::{Ask, AskState, Connection, InstanceState, Page, Update};
use serde_json::{Value, json};
use std::{collections::VecDeque, sync::Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub(crate) const ID: &str = "0b9f1c52-1111-4222-8333-444455556666";
const UUID: &str = "7a1d2c3b-5555-4666-8777-88889999aaaa";
const CREATED: &str = "2026-03-04T05:06:07.123456789Z";
/// Stands for anything private in an instance's configuration.
pub(crate) const PRIVATE: &str = "synthetic-private-setting";
const LATE: &str =
    "Failed shutting down instance, status is \"Running\": context deadline exceeded";

fn key() -> InstanceKey {
    ("default".into(), "c1".into())
}

// Synthetic replies

pub(crate) fn reply(status: u16, body: &Value) -> Act {
    let body = body.to_string();
    Act::Say(format!(
        "HTTP/1.1 {status} Synthetic\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    ))
}

/// What Incus says about the instance, with a few fields changed.
fn instance(changes: &Value) -> Act {
    let mut body = json!({
        "name": "c1",
        "project": "default",
        "type": "container",
        "status": "Running",
        "status_code": 103,
        "created_at": CREATED,
        "ephemeral": false,
        "stateful": false,
        "description": PRIVATE,
        "config": {"volatile.uuid": UUID, "environment.TOKEN": PRIVATE},
        "expanded_config": {"cloud-init.user-data": PRIVATE},
        "devices": {"disk": {"source": PRIVATE}},
    });
    for (name, value) in changes.as_object().unwrap() {
        body[name] = value.clone();
    }
    reply(
        200,
        &json!({"type": "sync", "status_code": 200, "metadata": body}),
    )
}

fn unchanged() -> Act {
    instance(&json!({}))
}

fn stopped() -> Act {
    instance(&json!({"status": "Stopped"}))
}

pub(crate) fn operation(kind: &str, code: u16, error: &str) -> Value {
    json!({
        "type": kind,
        "operation": format!("/1.0/operations/{ID}"),
        "metadata": {"id": ID, "class": "task", "status_code": code, "err": error},
    })
}

fn started() -> Act {
    reply(202, &operation("async", 103, ""))
}

/// The answer to a wait. The gateway relays it in chunks.
pub(crate) fn waited(code: u16, error: &str) -> Act {
    let body = operation("sync", code, error).to_string();
    let (first, second) = body.split_at(20);
    Act::Say(format!(
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{first}\r\n{:x}\r\n{second}\r\n0\r\n\r\n",
        first.len(),
        second.len()
    ))
}

pub(crate) fn after(milliseconds: u64, act: Act) -> Act {
    Act::After(Duration::from_millis(milliseconds), act.into())
}

// A synthetic gateway

/// What the server does with one connection.
#[derive(Clone)]
pub(crate) enum Act {
    /// End the connection before TLS.
    Refuse,
    /// Read this much of the request and end the connection.
    Cut(usize),
    /// Read the request and say nothing.
    Hold,
    /// Read the request, send this and end the connection.
    Say(String),
    /// Do that later.
    After(Duration, Box<Act>),
}

/// Read one whole request.
pub(crate) async fn request(stream: &mut Stream) -> String {
    let mut bytes = Vec::new();
    while !bytes.ends_with(b"\r\n\r\n") {
        bytes.push(stream.read_u8().await.unwrap());
    }
    let head = String::from_utf8(bytes).unwrap();
    let length = head
        .lines()
        .find_map(|line| line.strip_prefix("Content-Length: "))
        .map_or(0, |length| length.parse().unwrap());
    let mut body = vec![0; length];
    stream.read_exact(&mut body).await.unwrap();
    head + std::str::from_utf8(&body).unwrap()
}

/// A limit that a test waits for. The server still has time to read the
/// request before it.
pub(crate) const SHORT: Duration = Duration::from_secs(1);

/// Do one act. Returns what was read of the request.
async fn act(peer: &Peer, act: Act, held: &mut Vec<Stream>) -> String {
    if matches!(act, Act::Refuse) {
        drop(peer.listener.accept().await.unwrap());
        return String::new();
    }
    let mut stream = peer.stream().await;
    assert!(presented(&stream).is_some(), "the app's certificate");
    if let Act::Cut(length) = act {
        let mut part = vec![0; length];
        stream.read_exact(&mut part).await.unwrap();
        return String::from_utf8(part).unwrap();
    }
    let text = request(&mut stream).await;
    let mut act = act;
    while let Act::After(delay, next) = act {
        tokio::time::sleep(delay).await;
        act = *next;
    }
    match act {
        Act::Say(answer) => {
            let _ = stream.write_all(answer.as_bytes()).await;
            let _ = stream.shutdown().await;
        }
        _ => held.push(stream),
    }
    text
}

/// Answer the next connection if it is a wait. Otherwise it is the live
/// connection, which ends here and tries again.
async fn waits(peer: &Peer, answer: &Act) -> bool {
    let mut stream = peer.stream().await;
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(stream.read_u8().await.unwrap());
    }
    let wait = String::from_utf8(head).unwrap().contains(ID);
    if wait {
        let Act::Say(text) = answer else {
            unreachable!()
        };
        stream.write_all(text.as_bytes()).await.unwrap();
    }
    wait
}

/// A server that does these acts in order and repeats the last one.
struct Host {
    endpoint: Endpoint,
    account: Account,
    seen: Arc<Mutex<Vec<String>>>,
    pace: Pace,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Host {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Host {
    async fn new(acts: impl IntoIterator<Item = Act>) -> Self {
        let (endpoint, listener, tls) = server().await;
        let account = Account::new();
        assert!(account.store.load_or_create().is_ok());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let record = seen.clone();
        let mut acts: VecDeque<_> = acts.into_iter().collect();
        let peer = Peer { listener, tls };
        let task = tokio::spawn(async move {
            let mut held = Vec::new();
            loop {
                let next = match acts.len() {
                    1 => acts[0].clone(),
                    _ => acts.pop_front().unwrap(),
                };
                let text = act(&peer, next, &mut held).await;
                record.lock().unwrap().push(text);
            }
        });
        Self {
            endpoint,
            account,
            seen,
            pace: PACE,
            task,
        }
    }
    /// The same with other limits.
    fn paced(mut self, change: impl FnOnce(&mut Pace)) -> Self {
        change(&mut self.pace);
        self
    }
    fn identity(&self) -> Identity {
        self.account.store.load().ok().unwrap()
    }
    /// The start line of each request, in order.
    fn lines(&self) -> Vec<String> {
        let seen = self.seen.lock().unwrap();
        let line = |text: &String| text.lines().next().unwrap_or_default().to_owned();
        seen.iter().map(line).collect()
    }
    fn count(&self, method: &str) -> usize {
        let lines = self.lines();
        lines.iter().filter(|line| line.starts_with(method)).count()
    }
    async fn read(&self, key: &InstanceKey) -> Result<Subject, Blocked> {
        read(&self.endpoint, &self.identity(), key, self.pace.read).await
    }
    /// Carry out an action confirmed for this subject.
    async fn carry_out(&self, action: Action, subject: Subject) -> (Outcome, Vec<Step>) {
        self.carry_out_for(key(), action, subject).await
    }
    async fn carry_out_for(
        &self,
        key: InstanceKey,
        action: Action,
        subject: Subject,
    ) -> (Outcome, Vec<Step>) {
        let (_place, place) = signal::channel(self.endpoint.clone());
        let (steps, mut done) = mpsc::unbounded_channel();
        let run = Run {
            key,
            action,
            subject,
            left: false,
            elsewhere: false,
            outcome: None,
        };
        let work = Work {
            place,
            identity: Arc::new(self.identity()),
            run,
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
}

fn confirmed(status: &str) -> Subject {
    let created = OffsetDateTime::parse(CREATED, &Rfc3339).unwrap();
    Subject {
        kind: "container".into(),
        status: status.into(),
        created: created.into(),
        uuid: Some(UUID.into()),
        temporary: false,
        saved_memory: false,
    }
}

// Requests

#[test]
fn there_are_five_requests_and_only_force_has_no_time() {
    for (action, saved, expected) in [
        (
            Action::Start,
            false,
            r#"{"action":"start","timeout":60,"force":false,"stateful":false}"#,
        ),
        (
            Action::Start,
            true,
            r#"{"action":"start","timeout":60,"force":false,"stateful":true}"#,
        ),
        (
            Action::Stop,
            true,
            r#"{"action":"stop","timeout":60,"force":false,"stateful":false}"#,
        ),
        (
            Action::Restart,
            true,
            r#"{"action":"restart","timeout":60,"force":false,"stateful":false}"#,
        ),
        (
            Action::ForceStop,
            true,
            r#"{"action":"stop","timeout":0,"force":true,"stateful":false}"#,
        ),
        (
            Action::ForceRestart,
            true,
            r#"{"action":"restart","timeout":0,"force":true,"stateful":false}"#,
        ),
    ] {
        let body = body(action, saved);
        assert_eq!(body, expected);
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(body["timeout"] == 0, body["force"] == true);
    }
}

#[test]
fn names_cannot_change_the_path() {
    let path = |project: &str, name: &str| path(&(project.into(), name.into()), "/state");
    assert_eq!(
        path("my project", "a?b#c%2F&d=é").unwrap(),
        "/1.0/instances/a%3Fb%23c%252F%26d%3D%C3%A9/state?project=my%20project"
    );
    assert_eq!(
        path("a&recursion=1", "web\r\nX: y").unwrap(),
        "/1.0/instances/web%0D%0AX%3A%20y/state?project=a%26recursion%3D1"
    );
    for bad in ["", ".", "..", "a/b", "/"] {
        assert_eq!(path(bad, "web"), None);
        assert_eq!(path("default", bad), None);
    }
}

#[tokio::test]
async fn each_action_is_two_reads_one_change_and_one_wait() {
    for (action, status) in [
        (Action::Start, "Stopped"),
        (Action::Stop, "Running"),
        (Action::Restart, "Ready"),
        (Action::ForceStop, "Running"),
        (Action::ForceRestart, "Running"),
    ] {
        let name = "web one";
        let now = instance(&json!({"name": name, "status": status}));
        let host = Host::new([now.clone(), now, started(), waited(200, "")]).await;
        let key = ("team a".into(), name.into());
        let subject = host.read(&key).await.unwrap();
        assert_eq!(subject, confirmed(status));
        let (outcome, steps) = host.carry_out_for(key, action, subject).await;
        assert_eq!(outcome, Outcome::Done);
        assert!(matches!(steps[..], [Step::Sending, Step::Accepted]));

        let read = "GET /1.0/instances/web%20one?project=team%20a HTTP/1.1";
        let change = "PUT /1.0/instances/web%20one/state?project=team%20a HTTP/1.1";
        let wait = format!("GET /1.0/operations/{ID}/wait?project=team%20a&timeout=30 HTTP/1.1");
        assert_eq!(host.lines(), [read, read, change, &wait]);
        let seen = host.seen.lock().unwrap();
        let body = body(action, false);
        assert_eq!(
            seen[2],
            format!(
                "{change}\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                host.endpoint.authority(),
                body.len()
            )
        );
        for request in seen.iter() {
            assert!(request.contains("\r\nConnection: close\r\n"));
            assert!(!request.contains(&host.endpoint.token));
            assert!(!request.to_lowercase().contains("authorization"));
        }
    }
}

#[tokio::test]
async fn nothing_is_asked_of_a_server_with_another_certificate() {
    let mut host = Host::new([unchanged()]).await;
    host.endpoint.fingerprint = "00".repeat(32);
    let (_, place) = signal::channel(host.endpoint.clone());
    assert_eq!(host.read(&key()).await, Err(Blocked::Unreadable));
    drop(place);
    let (outcome, _) = host.carry_out(Action::Stop, confirmed("Running")).await;
    assert_eq!(outcome, Outcome::NotSent(Blocked::Unreadable));
    assert!(host.lines().is_empty());
}

// Replies

#[tokio::test]
async fn only_a_complete_description_is_read() {
    let field = |name: &str, value: Value| instance(&json!({ name: value }));
    for (act, expected) in [
        (unchanged(), Ok(confirmed("Running"))),
        // An instance that has never started.
        (
            field("config", json!({"environment.TOKEN": PRIVATE})),
            Ok(Subject {
                uuid: None,
                ..confirmed("Running")
            }),
        ),
        (
            field("ephemeral", json!(true)),
            Ok(Subject {
                temporary: true,
                ..confirmed("Running")
            }),
        ),
        (
            field("stateful", json!(true)),
            Ok(Subject {
                saved_memory: true,
                ..confirmed("Running")
            }),
        ),
        (field("name", json!("c2")), Err(Blocked::Unreadable)),
        (field("created_at", json!("soon")), Err(Blocked::Unreadable)),
        (field("ephemeral", Value::Null), Err(Blocked::Unreadable)),
        (field("stateful", json!("no")), Err(Blocked::Unreadable)),
        (field("config", json!([PRIVATE])), Err(Blocked::Unreadable)),
        (
            field("config", json!({"volatile.uuid": PRIVATE})),
            Err(Blocked::Unreadable),
        ),
        (
            reply(200, &json!({"type": "error", "metadata": {}})),
            Err(Blocked::Unreadable),
        ),
        (
            reply(200, &json!({"type": "sync"})),
            Err(Blocked::Unreadable),
        ),
        (
            Act::Say("HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\n{".into()),
            Err(Blocked::Unreadable),
        ),
        (
            Act::Say("HTTP/1.1 200 OK\r\nContent-Length: 99\r\n\r\n{}".into()),
            Err(Blocked::Unreadable),
        ),
        (
            Act::Say(format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
                INSTANCE_LIMIT + 1
            )),
            Err(Blocked::Unreadable),
        ),
        (
            Act::Say(
                "HTTP/1.1 302 Found\r\nLocation: /1.0/instances/c2\r\nContent-Length: 0\r\n\r\n"
                    .into(),
            ),
            Err(Blocked::Unreadable),
        ),
        (reply(404, &json!({})), Err(Blocked::Gone)),
        (reply(403, &json!({})), Err(Blocked::Unreadable)),
        (reply(503, &json!({})), Err(Blocked::Unreadable)),
        (Act::Refuse, Err(Blocked::Unreadable)),
        (Act::Hold, Err(Blocked::Unreadable)),
    ] {
        let silent = matches!(act, Act::Hold);
        let mut host = Host::new([act]).await;
        if silent {
            host = host.paced(|pace| pace.read = SHORT);
        }
        assert_eq!(host.read(&key()).await, expected);
        // A redirect or a failure is not followed by another request.
        assert_eq!(host.lines().len(), 1);
    }
}

#[test]
fn an_operation_needs_a_valid_id() {
    let id = |id: Value| {
        let mut body = operation("async", 103, "");
        body["metadata"]["id"] = id;
        accepted(body.to_string().as_bytes())
    };
    assert_eq!(id(json!(ID)).as_deref(), Some(ID));
    for bad in [
        json!(""),
        json!(7),
        Value::Null,
        json!("../../instances/c1?project=default#"),
        json!(ID.replace('-', "a")),
        json!(format!("{ID}0")),
        json!(ID.replace('0', "g")),
    ] {
        assert_eq!(id(bad.clone()), None, "{bad}");
    }
    let sync = operation("sync", 103, "").to_string();
    assert_eq!(accepted(sync.as_bytes()), None);
}

#[test]
fn an_operation_ends_only_with_a_final_status() {
    let read = |code: u16| {
        let body = operation("sync", code, "why").to_string();
        progress(body.as_bytes(), ID)
    };
    for code in [100, 103, 104, 105, 112] {
        assert_eq!(read(code), Some(Progress::Running));
    }
    assert_eq!(read(200), Some(Progress::Success));
    for code in [400, 401] {
        assert_eq!(read(code), Some(Progress::Failure("why".into())));
    }
    // Another operation, or an error after the head was sent.
    let body = operation("sync", 200, "").to_string();
    assert_eq!(progress(body.as_bytes(), UUID), None);
    let error = json!({"type": "error", "error": "no", "error_code": 500});
    assert_eq!(progress(error.to_string().as_bytes(), ID), None);
}

// At most once

#[tokio::test]
async fn a_request_that_never_left_is_not_sent() {
    let host = Host::new([unchanged(), Act::Refuse]).await;
    let (outcome, steps) = host.carry_out(Action::Stop, confirmed("Running")).await;
    assert_eq!(outcome, Outcome::NotSent(Blocked::NoConnection));
    assert!(steps.is_empty());
    assert_eq!(host.count("PUT"), 0);
}

#[tokio::test]
async fn a_request_without_a_clear_answer_is_unknown_and_never_repeated() {
    let mut no_id = operation("async", 103, "");
    no_id["metadata"]["id"] = json!("");
    let mut answers = vec![
        Act::Cut(1),
        Act::Cut(40),
        Act::Say(String::new()),
        Act::Say("HTTP/1.1 202 Acc".into()),
        Act::Say("HTTP/1.1 202 Accepted\r\nContent-Length: 500\r\n\r\n{\"type\"".into()),
        Act::Say("HTTP/1.1 202 Accepted\r\nContent-Length: 1\r\n\r\n{".into()),
        Act::Say(format!(
            "HTTP/1.1 202 Accepted\r\nContent-Length: {}\r\n\r\n",
            OPERATION_LIMIT + 1
        )),
        Act::Hold,
        reply(202, &no_id),
        reply(202, &json!({"type": "async"})),
        reply(200, &operation("async", 103, "")),
        reply(201, &json!({})),
        Act::Say(
            "HTTP/1.1 307 Again\r\nLocation: /1.0/instances/c1/state\r\nContent-Length: 0\r\n\r\n"
                .into(),
        ),
    ];
    answers.extend([500, 502, 503, 504].map(|status| reply(status, &json!({"error": "no"}))));
    for answer in answers {
        // The instance is read once more, and nothing else is asked.
        let silent = matches!(answer, Act::Hold);
        let mut host = Host::new([unchanged(), answer, stopped()]).await;
        if silent {
            host = host.paced(|pace| pace.answer = SHORT);
        }
        let work = host.carry_out(Action::Stop, confirmed("Running"));
        let (outcome, steps) = timeout(20 * SHORT, work).await.expect("a limit");
        let expected = Outcome::Unknown {
            accepted: false,
            status: Some("Stopped".into()),
        };
        assert_eq!(outcome, expected);
        assert!(matches!(steps[..], [Step::Sending]));
        let lines = host.lines();
        assert_eq!(lines.len(), 3);
        assert!(lines[1].starts_with('P') && host.count("P") == 1);
    }
}

#[tokio::test]
async fn after_an_unknown_result_only_the_same_instance_is_described() {
    let replaced = json!({"created_at": "2027-01-01T00:00:00Z"});
    for (last, status) in [
        (instance(&replaced), None),
        (reply(404, &json!({})), None),
        (Act::Refuse, None),
        (unchanged(), Some("Running".to_owned())),
    ] {
        let host = Host::new([unchanged(), Act::Cut(9), last]).await;
        let (outcome, _) = host.carry_out(Action::Stop, confirmed("Running")).await;
        let accepted = false;
        assert_eq!(outcome, Outcome::Unknown { accepted, status });
    }
}

#[tokio::test]
async fn every_4xx_is_a_refusal() {
    let codes = [400, 401, 403, 404, 409, 412, 429, 499];
    let host = Host::new(codes.into_iter().flat_map(|status| {
        let why = json!({"type": "error", "error": format!("no\u{7} {status}")});
        [unchanged(), reply(status, &why)]
    }))
    .await;
    for status in codes {
        let (outcome, _) = host.carry_out(Action::Stop, confirmed("Running")).await;
        let expected = Outcome::Refused {
            gone: status == 404,
            message: Message::new(&format!("no {status}")),
        };
        assert_eq!(outcome, expected);
    }
    assert_eq!(
        (host.count("PUT"), host.lines().len()),
        (codes.len(), 2 * codes.len())
    );

    // Without a readable reason it is a refusal all the same.
    for body in ["Content-Length: 2\r\n\r\nno", "Content-Length: 9\r\n\r\nno"] {
        let answer = Act::Say(format!("HTTP/1.1 403 No\r\n{body}"));
        let host = Host::new([unchanged(), answer]).await;
        let (outcome, _) = host.carry_out(Action::Stop, confirmed("Running")).await;
        let (gone, message) = (false, None);
        assert_eq!(outcome, Outcome::Refused { gone, message });
    }
}

// Compare before sending

#[tokio::test]
async fn nothing_is_sent_if_the_instance_is_not_the_confirmed_one() {
    let changed = |changes: Value| instance(&changes);
    let never_started = || Subject {
        uuid: None,
        ..confirmed("Running")
    };
    let other_time = json!({"created_at": "2026-03-04T05:06:08Z", "config": {}});
    for (before, now, why) in [
        (
            confirmed("Running"),
            changed(json!({"config": {"volatile.uuid": ID}})),
            Blocked::Replaced,
        ),
        (never_started(), changed(other_time), Blocked::Replaced),
        (
            confirmed("Running"),
            changed(json!({"type": "virtual-machine"})),
            Blocked::Replaced,
        ),
        (
            confirmed("Running"),
            changed(json!({"ephemeral": true})),
            Blocked::Replaced,
        ),
        (
            confirmed("Running"),
            changed(json!({"stateful": true})),
            Blocked::Replaced,
        ),
        (confirmed("Running"), stopped(), Blocked::Status),
        (
            confirmed("Running"),
            changed(json!({"status": "Frozen"})),
            Blocked::Status,
        ),
        (confirmed("Running"), reply(404, &json!({})), Blocked::Gone),
        (
            confirmed("Running"),
            reply(500, &json!({})),
            Blocked::Unreadable,
        ),
        (confirmed("Running"), Act::Hold, Blocked::Unreadable),
        (confirmed("Running"), Act::Cut(3), Blocked::Unreadable),
    ] {
        let silent = matches!(now, Act::Hold);
        let mut host = Host::new([now]).await;
        if silent {
            host = host.paced(|pace| pace.read = SHORT);
        }
        let (outcome, steps) = host.carry_out(Action::Restart, before).await;
        assert_eq!(outcome, Outcome::NotSent(why));
        assert!(steps.is_empty());
        assert_eq!((host.count("P"), host.lines().len()), (0, 1));
    }
}

#[tokio::test]
async fn saved_memory_is_restored_only_if_both_reads_show_it() {
    let saved = || instance(&json!({"status": "Stopped", "stateful": true}));
    let plain = Host::new([stopped(), saved()]).await;
    let subject = plain.read(&key()).await.unwrap();
    let (outcome, _) = plain.carry_out(Action::Start, subject).await;
    assert_eq!(outcome, Outcome::NotSent(Blocked::Replaced));
    assert_eq!(plain.count("PUT"), 0);

    let host = Host::new([saved(), saved(), started(), waited(200, "")]).await;
    let subject = host.read(&key()).await.unwrap();
    assert!(subject.saved_memory);
    let (outcome, _) = host.carry_out(Action::Start, subject).await;
    assert_eq!(outcome, Outcome::Done);
    assert!(host.seen.lock().unwrap()[2].ends_with(r#""stateful":true}"#));
}

// Follow the operation

#[test]
fn only_incus_can_say_that_a_shutdown_ran_out_of_time() {
    let clean = Pace::REAL.clean;
    assert_eq!(clean, Duration::from_secs(60));
    let long = clean + Duration::from_secs(5);
    for action in [Action::Stop, Action::Restart] {
        assert!(out_of_time(action, clean, clean, LATE));
        let early = clean - Duration::from_millis(1);
        assert!(!out_of_time(action, early, clean, LATE));
        for other in [
            "",
            "Failed starting instance: context deadline exceeded",
            "Failed shutting down instance, status is \"Running\": exit status 1",
            "Failed to unmount: context deadline exceeded",
            "Instance did not shut down in time",
        ] {
            assert!(!out_of_time(action, long, clean, other), "{other}");
        }
    }
    for action in [Action::Start, Action::ForceStop, Action::ForceRestart] {
        assert!(!out_of_time(action, long, clean, LATE));
    }
}

/// The start of every script: compared, sent and accepted.
fn accepted_then(acts: impl IntoIterator<Item = Act>, status: &str) -> Vec<Act> {
    let mut script = vec![instance(&json!({"status": status})), started()];
    script.extend(acts);
    script
}

#[tokio::test]
async fn a_late_failure_is_out_of_time_only_if_incus_says_so() {
    // Together longer than a clean shutdown may take.
    let late = |error: &str| [after(200, waited(103, "")), after(200, waited(400, error))];
    let failed = |error: &str| Outcome::Failed(Message::new(error));
    for (action, status, error) in [
        (Action::Start, "Stopped", LATE),
        (Action::Start, "Stopped", "Failed starting instance"),
        (Action::Restart, "Running", "Failed to start: no device"),
        (Action::Stop, "Running", "Failed to unmount the disk"),
        (Action::Stop, "Running", "The shutdown took too long"),
        (Action::ForceStop, "Running", LATE),
    ] {
        let host = Host::new(accepted_then(late(error), status)).await;
        let (outcome, _) = host.carry_out(action, confirmed(status)).await;
        assert_eq!(outcome, failed(error));
        assert_eq!((host.count("PUT"), host.lines().len()), (1, 4));
    }
    // The same words too early.
    let script = accepted_then([waited(400, LATE)], "Running");
    let host = Host::new(script).await;
    let host = host.paced(|pace| pace.clean = Pace::REAL.clean);
    let (outcome, _) = host.carry_out(Action::Stop, confirmed("Running")).await;
    assert_eq!(outcome, failed(LATE));

    // Force is possible if the same instance still runs.
    for (action, now, force) in [
        (Action::Stop, unchanged(), true),
        (Action::Restart, unchanged(), true),
        (Action::Stop, stopped(), false),
        (Action::Stop, instance(&json!({"ephemeral": true})), false),
        (Action::Stop, reply(404, &json!({})), false),
        (Action::Stop, Act::Refuse, false),
    ] {
        let mut script = accepted_then(late(LATE), "Running");
        script.push(now);
        let host = Host::new(script).await;
        let (outcome, _) = host.carry_out(action, confirmed("Running")).await;
        assert_eq!(outcome, Outcome::OutOfTime { force });
        assert_eq!((host.count("PUT"), host.lines().len()), (1, 5));
    }
}

#[tokio::test]
async fn a_lost_wait_is_asked_again_and_the_request_is_not() {
    let host = Host::new(accepted_then(
        [
            Act::Cut(5),
            Act::Refuse,
            reply(503, &json!({})),
            reply(403, &json!({})),
            reply(200, &json!({"type": "error", "error": "no"})),
            waited(103, ""),
            waited(200, ""),
        ],
        "Running",
    ))
    .await;
    let (outcome, _) = host.carry_out(Action::Stop, confirmed("Running")).await;
    assert_eq!(outcome, Outcome::Done);
    assert_eq!((host.count("PUT"), host.lines().len()), (1, 9));

    // One that is never answered.
    let host = Host::new(accepted_then([Act::Hold, waited(200, "")], "Running")).await;
    let host = host.paced(|pace| pace.held = SHORT);
    let (outcome, _) = host.carry_out(Action::Stop, confirmed("Running")).await;
    assert_eq!(outcome, Outcome::Done);
    assert_eq!(host.count("PUT"), 1);
}

#[tokio::test]
async fn an_operation_that_is_forgotten_or_never_ends_is_unknown() {
    for wait in [reply(404, &json!({})), waited(103, ""), Act::Hold] {
        let forgotten = matches!(&wait, Act::Say(text) if text.contains("404"));
        let mut script = accepted_then([wait], "Running");
        if matches!(script.last(), Some(Act::Hold)) {
            // Only the wait is not answered. The last read is.
            script.push(unchanged());
        }
        let mut host = Host::new(script).await;
        if !forgotten {
            let pause = SHORT / 5;
            host = host.paced(|pace| (pace.follow, pace.retry) = (SHORT, (pause, pause)));
        }
        let begun = Instant::now();
        let (outcome, steps) = host.carry_out(Action::Stop, confirmed("Running")).await;
        assert!(matches!(outcome, Outcome::Unknown { accepted: true, .. }));
        assert!(matches!(steps[..], [Step::Sending, Step::Accepted]));
        assert_eq!(host.count("PUT"), 1);
        assert!(forgotten || begun.elapsed() >= SHORT);
        // A server that answers at once is not asked in a tight loop: at
        // most once in each pause, besides the request and the two reads.
        assert!(host.lines().len() <= 3 + 6);
    }
}

#[test]
fn the_real_limits_are_the_approved_ones() {
    let real = &Pace::REAL;
    let seconds = |s| Duration::from_secs(s);
    assert_eq!(real.read, seconds(10));
    assert_eq!(real.answer, seconds(15));
    assert_eq!(real.retry, (seconds(1), seconds(30)));
    assert_eq!(real.follow, seconds(600));
    // Longer than the wait asks Incus to hold, shorter than the gateway's
    // limit for a silent stream.
    assert!(seconds(30) < real.held && real.held < seconds(60));
    assert!(real.connect <= real.read);
}

// The client

struct App {
    home: Home,
    peer: Peer,
    client: Client,
    updates: async_channel::Receiver<Update>,
    actions: async_channel::Receiver<Actions>,
    /// The live connection.
    ws: Option<Served>,
    held: Vec<Stream>,
}

/// An app with the page of `c1` open and a current list.
async fn app() -> App {
    let (home, peer) = home().await;
    assert!(home.account.store.load_or_create().is_ok());
    let (client, updates) = home.launch_with(crate::enrollment::tests::unused());
    client.window(true, Page::Instances);
    let mut ws = admit(&peer).await;
    answer(&mut ws, "list").await;
    live(&updates, InstanceState::Current).await;
    let actions = client.actions();
    App {
        home,
        peer,
        client,
        updates,
        actions,
        ws: Some(ws),
        held: Vec::new(),
    }
}

impl App {
    /// Answer the next connection. Returns the request's first line.
    async fn act(&mut self, next: Act) -> String {
        let text = act(&self.peer, next, &mut self.held).await;
        text.lines().next().unwrap_or_default().to_owned()
    }
    async fn shown(&self, wanted: impl Fn(&Actions) -> bool) -> Actions {
        loop {
            let actions = self.actions.recv().await.unwrap();
            if wanted(&actions) {
                return actions;
            }
        }
    }
    async fn asked(&self, wanted: impl Fn(&AskState) -> bool) -> Ask {
        let actions = self
            .shown(|actions| actions.ask.as_ref().is_some_and(|ask| wanted(&ask.state)))
            .await;
        actions.ask.unwrap()
    }
    async fn blocked(&self, why: Blocked) {
        self.asked(|state| *state == AskState::Blocked(why)).await;
    }
    async fn ended(&self) -> Outcome {
        let ended = |a: &Actions| a.run.as_ref().is_some_and(|run| run.outcome.is_some());
        let run = self.shown(ended).await.run.unwrap();
        run.outcome.unwrap()
    }
    /// Open a confirmation that the owner can confirm.
    async fn ready(&mut self, action: Action) -> u64 {
        let id = self.client.ask(key(), action);
        assert!(self.act(unchanged()).await.starts_with("GET"));
        let ready = |state: &AskState| matches!(state, AskState::Ready(_));
        assert_eq!(self.asked(ready).await.id, id);
        id
    }
    /// Confirm a stop that Incus accepts.
    async fn stopping(&mut self) {
        let id = self.ready(Action::Stop).await;
        self.client.confirm(id);
        self.act(unchanged()).await;
        assert!(self.act(started()).await.starts_with("PUT"));
    }
    /// Nothing connects for a while.
    async fn quiet(&self) {
        let next = self.peer.listener.accept();
        let extra = timeout(Duration::from_millis(300), next).await;
        assert!(extra.is_err(), "another connection");
    }
}

#[tokio::test]
async fn one_confirmation_sends_one_request() {
    bounded(async {
        let mut app = app().await;
        let id = app.client.ask(key(), Action::Stop);
        assert_eq!(id, 1);
        // Too early, and for a confirmation that never was.
        app.client.confirm(id + 1);
        app.asked(|state| *state == AskState::Checking).await;
        app.act(unchanged()).await;
        let ready = AskState::Ready(confirmed("Running"));
        app.asked(|state| *state == ready).await;
        for _ in 0..3 {
            app.client.confirm(id);
        }
        app.act(unchanged()).await;
        assert!(app.act(started()).await.starts_with("PUT"));
        app.client.confirm(id);
        app.act(waited(200, "")).await;
        assert_eq!(app.ended().await, Outcome::Done);
        app.quiet().await;
        // The live channel carried nothing of it.
        app.ws.as_mut().unwrap().silent().await;
    })
    .await;
}

#[tokio::test]
async fn a_dismissed_or_hidden_confirmation_sends_nothing() {
    type Closing = fn(&Client);
    // The host dismisses it when the owner opens another page.
    let closings: [Closing; 3] = [
        Client::dismiss,
        |client| client.window(false, Page::Instances),
        |client| client.open(Some(("macus-containers".into(), "docker-engine".into()))),
    ];
    for close in closings {
        bounded(async {
            let mut app = app().await;
            let id = app.ready(Action::Stop).await;
            close(&app.client);
            app.client.confirm(id);
            app.shown(|actions| actions.ask.is_none()).await;
            app.quiet().await;
        })
        .await;
    }
}

#[tokio::test]
async fn following_goes_on_out_of_sight_and_without_the_live_connection() {
    bounded(async {
        let mut app = app().await;
        app.stopping().await;
        // The menu does not hold the connection either.
        app.client.window(false, Page::Instances);
        app.act(waited(103, "")).await;
        app.act(waited(200, "")).await;
        assert_eq!(app.ended().await, Outcome::Done);
        app.quiet().await;
    })
    .await;
    bounded(async {
        let mut app = app().await;
        app.stopping().await;
        app.client.open(None);
        // Both the wait and the live connection are lost, in any order.
        app.act(Act::Cut(5)).await;
        drop(app.ws.take());
        while !waits(&app.peer, &waited(200, "")).await {}
        assert_eq!(app.ended().await, Outcome::Done);
        until(&app.updates, Connection::Stale).await;
    })
    .await;
}

#[tokio::test]
async fn a_confirmation_does_not_outlive_the_list() {
    bounded(async {
        let mut app = app().await;
        let id = app.ready(Action::Stop).await;
        app.ws
            .as_mut()
            .unwrap()
            .push(json!(["2", null, "instances", "remove",
                {"v": 1, "instances": [{"project": "default", "name": "c1"}]}]))
            .await;
        app.blocked(Blocked::Gone).await;
        // The owner confirms what they still see, and leaves at once.
        app.client.confirm(id);
        app.client.open(Some(key()));
        app.client.open(None);
        let left = |a: &Actions| a.run.as_ref().is_some_and(|run| run.left);
        let run = app.shown(left).await.run.unwrap();
        assert_eq!(run.outcome, Some(Outcome::NotSent(Blocked::Gone)));
        app.quiet().await;
    })
    .await;
}

#[tokio::test]
async fn lost_access_and_another_installation_end_an_action() {
    // Its certificate is refused.
    bounded(async {
        let mut app = app().await;
        app.stopping().await;
        let App { peer, ws, .. } = &mut app;
        let mut held = Vec::new();
        act(peer, Act::Hold, &mut held).await;
        ws.take().unwrap().close().await;
        let mut ws = admit(peer).await;
        answer(&mut ws, "unauthorized").await;
        let accepted = true;
        let status = None;
        assert_eq!(app.ended().await, Outcome::Unknown { accepted, status });
        app.quiet().await;
    })
    .await;
    // Another server is published in its place.
    for confirmed in [false, true] {
        bounded(async {
            let mut app = app().await;
            if confirmed {
                app.stopping().await;
                app.act(Act::Hold).await;
            } else {
                app.ready(Action::Stop).await;
            }
            let (endpoint, listener, tls) = server().await;
            let other = Peer { listener, tls };
            publish(&app.home.state, &endpoint);
            if confirmed {
                let ended = |a: &Actions| a.run.as_ref().is_some_and(|r| r.outcome.is_some());
                let run = app.shown(ended).await.run.unwrap();
                let (accepted, status) = (true, None);
                assert_eq!(run.outcome, Some(Outcome::Unknown { accepted, status }));
                assert!(run.elsewhere);
            } else {
                app.blocked(Blocked::OtherInstallation).await;
            }
            // It learns nothing about the action.
            let ws = admit(&other).await;
            app.quiet().await;
            let extra = timeout(Duration::from_millis(300), other.listener.accept());
            assert!(extra.await.is_err());
            drop(ws);
        })
        .await;
    }
}

#[tokio::test]
async fn a_confirmed_action_is_not_sent_once_the_installation_is_lost() {
    bounded(async {
        let mut app = app().await;
        let id = app.ready(Action::Stop).await;
        app.client.confirm(id);
        // The instance is compared just now, and the answer is on its way.
        app.act(Act::Hold).await;
        let (endpoint, listener, tls) = server().await;
        let other = Peer { listener, tls };
        publish(&app.home.state, &endpoint);
        assert!(matches!(app.ended().await, Outcome::NotSent(_)));
        let mut stream = app.held.pop().unwrap();
        let Act::Say(same) = unchanged() else {
            unreachable!()
        };
        // The app may have closed the connection already.
        let _ = stream.write_all(same.as_bytes()).await;
        let _ = stream.shutdown().await;
        let _ws = admit(&other).await;
        app.quiet().await;
        let extra = timeout(Duration::from_millis(300), other.listener.accept());
        assert!(extra.await.is_err());
    })
    .await;
}

#[tokio::test]
async fn the_same_server_is_followed_to_its_new_address() {
    bounded(async {
        let mut app = app().await;
        app.stopping().await;
        app.act(Act::Hold).await;
        // The certificate stays the same when Macus restarts.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut endpoint = crate::discovery::discover(&app.home.state).ok().unwrap();
        let address = listener.local_addr().unwrap();
        endpoint.url = format!("https://{address}").parse().unwrap();
        publish(&app.home.state, &endpoint);
        let tls = app.peer.tls.clone();
        let moved = Peer { listener, tls };
        // The app has the new address once anything connects there. Only then
        // is the wait at the old one lost, so that it is not repeated there.
        let done = waited(200, "");
        let mut answered = waits(&moved, &done).await;
        app.held.clear();
        while !answered {
            answered = waits(&moved, &done).await;
        }
        assert_eq!(app.ended().await, Outcome::Done);
    })
    .await;
}

#[tokio::test]
async fn quitting_stops_following_and_sends_nothing_later() {
    bounded(async {
        let mut app = app().await;
        app.stopping().await;
        app.act(Act::Hold).await;
        let App {
            home,
            peer,
            client,
            actions,
            updates,
            ..
        } = app;
        drop(client);
        while updates.recv().await.is_ok() {}
        while actions.recv().await.is_ok() {}
        // The next launch reads the list and nothing else.
        let (client, _updates) = home.launch_with(crate::enrollment::tests::unused());
        client.window(true, Page::Instances);
        let mut ws = admit(&peer).await;
        answer(&mut ws, "list").await;
        let extra = timeout(Duration::from_millis(300), peer.listener.accept());
        assert!(extra.await.is_err());
    })
    .await;
}

#[tokio::test]
async fn force_needs_its_own_confirmation() {
    bounded(async {
        let mut app = app().await;
        app.stopping().await;
        app.act(after(200, waited(103, ""))).await;
        app.act(after(200, waited(400, LATE))).await;
        app.act(unchanged()).await;
        assert_eq!(app.ended().await, Outcome::OutOfTime { force: true });
        app.quiet().await;
        let id = app.ready(Action::ForceStop).await;
        app.client.confirm(id);
        app.act(unchanged()).await;
        assert!(app.act(started()).await.starts_with("PUT"));
        app.act(waited(200, "")).await;
        assert_eq!(app.ended().await, Outcome::Done);
    })
    .await;
}

// Private values

#[tokio::test]
async fn private_settings_and_messages_reach_no_output_or_file() {
    bounded(async {
        let mut app = app().await;
        let mut printed = String::new();
        let id = app.client.ask(key(), Action::Stop);
        app.act(unchanged()).await;
        let ask = app.asked(|state| *state != AskState::Checking).await;
        printed += &format!("{ask:?}");
        app.client.confirm(id);
        app.act(unchanged()).await;
        app.act(started()).await;
        let error = format!("cannot\u{1b}[2J open \"{PRIVATE}\"\n{}", "x".repeat(900));
        app.act(waited(400, &error)).await;
        let outcome = app.ended().await;
        printed += &format!("{outcome:?}");
        let Outcome::Failed(Some(message)) = outcome else {
            panic!("no message")
        };
        // The screen gets it, short and clean.
        let text = message.text();
        assert!(text.starts_with(&format!("cannot[2J open \"{PRIVATE}\" x")));
        assert_eq!(text.chars().count(), 301);

        printed += &format!("{:?}", app.client.0.borrow());
        assert!(!printed.contains(PRIVATE), "{printed}");
        let account = app.home.account.folder();
        for root in [app.home.state.as_path(), &account] {
            let mut pending = vec![root.to_owned()];
            while let Some(path) = pending.pop() {
                for entry in std::fs::read_dir(&path).unwrap().flatten() {
                    if entry.file_type().unwrap().is_dir() {
                        pending.push(entry.path());
                        continue;
                    }
                    let bytes = std::fs::read(entry.path()).unwrap();
                    let found = bytes
                        .windows(PRIVATE.len())
                        .any(|part| part == PRIVATE.as_bytes());
                    assert!(!found, "{:?}", entry.path());
                }
            }
        }
    })
    .await;
}
