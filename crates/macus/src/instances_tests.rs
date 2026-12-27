use crate::{
    channels::{Channels, Event, Topic},
    identity::tests::Account,
    instances::Change,
    tests::{Peer, publish, until},
    transport,
};
use observation::{Connection, InstanceState, Instances, Outdated, Page, Update};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::time::{Instant, timeout};

pub(crate) fn fixture() -> Value {
    serde_json::from_str(include_str!("../tests/fixtures/instances-messages.json")).unwrap()
}

fn joining() -> Channels {
    let mut channels = Channels::default();
    assert_eq!(
        channels.subscribe(Topic::Instances).as_deref(),
        Some(r#"["1","1","instances","phx_join",{}]"#)
    );
    channels
}

fn reply(channels: &mut Channels, payload: &Value) -> Option<Event> {
    channels.receive(&json!(["1", "1", "instances", "phx_reply", payload]).to_string())
}

fn push(channels: &mut Channels, event: &str, payload: &Value) -> Option<Event> {
    channels.receive(&json!(["1", null, "instances", event, payload]).to_string())
}

fn joined() -> Channels {
    let mut channels = joining();
    let answer = reply(&mut channels, &fixture()["join"]["list"]);
    assert!(matches!(
        answer,
        Some(Event::Instances(Change::Complete(_)))
    ));
    channels
}

#[test]
fn each_join_reply_has_one_meaning() {
    let replies = &fixture()["join"];
    let answer = |name: &str| reply(&mut joining(), &replies[name]).unwrap();
    let Event::Instances(Change::Complete(list)) = answer("list") else {
        panic!("not a list")
    };
    assert_eq!(
        list.iter()
            .map(|i| (i.project.as_str(), i.name.as_str(), i.image.as_deref()))
            .collect::<Vec<_>>(),
        [
            ("default", "c1", Some("Alpine 3.22")),
            ("macus-containers", "docker-engine", None),
        ]
    );
    assert_eq!(answer("pending"), Event::Instances(Change::Pending));
    assert_eq!(
        answer("unavailable"),
        Event::Instances(Change::Outdated(Outdated::Closed))
    );
    assert_eq!(answer("unauthorized"), Event::Denied(Topic::Instances));
    assert_eq!(answer("failed"), Event::Instances(Change::Lost));
    // Only the server's own answer means that it does not trust this app.
    let refused = |reason: &str| {
        let payload = json!({"status": "error", "response": {"reason": reason}});
        reply(&mut joining(), &payload).unwrap()
    };
    assert_eq!(refused("join crashed"), Event::Instances(Change::Lost));
    assert_eq!(
        refused("unmatched topic"),
        Event::Incompatible(Topic::Instances)
    );
}

#[test]
fn pushes_change_replace_and_remove_rows() {
    let pushes = &fixture()["push"];
    let mut channels = joined();
    let mut sent = |name: &str| {
        let event = pushes[name][0].as_str().unwrap();
        let Some(Event::Instances(change)) = push(&mut channels, event, &pushes[name][1]) else {
            panic!("{name}")
        };
        change
    };
    assert!(matches!(sent("started"), Change::Upsert(l) if l[0].kind == "virtual-machine"));
    assert!(matches!(sent("complete"), Change::Complete(l) if l[0].status == "Stopped"));
    assert_eq!(
        sent("deleted"),
        Change::Remove(vec![("macus-containers".into(), "docker-engine".into())])
    );
    assert_eq!(sent("closed"), Change::Outdated(Outdated::Closed));
    // A reason this client does not name still means the list is not current.
    assert_eq!(sent("restarted"), Change::Outdated(Outdated::Unavailable));
}

#[test]
fn wrong_versions_and_missing_fields_are_incompatible() {
    let whole =
        json!({"project":"p","name":"n","type":"container","status":"Running","image":null});
    let mut bad = vec![
        ("upsert", json!({"v": 2, "instances": []})),
        ("upsert", json!({"instances": []})),
        ("upsert", json!({"v": 1})),
        ("upsert", json!({"v": 1, "instances": {}})),
        (
            "upsert",
            json!({"v": 1, "instances": [], "complete": "yes"}),
        ),
        ("remove", json!({"v": 1, "instances": [{"name": "n"}]})),
        (
            "remove",
            json!({"v": 1, "instances": [{"project": "", "name": "n"}]}),
        ),
        ("unavailable", json!({"v": 1})),
    ];
    for field in ["project", "name", "type", "status", "image"] {
        let mut instance = whole.clone();
        instance.as_object_mut().unwrap().remove(field);
        bad.push(("upsert", json!({"v": 1, "instances": [whole, instance]})));
        let mut instance = whole.clone();
        instance[field] = json!(7);
        bad.push(("upsert", json!({"v": 1, "instances": [instance]})));
    }
    for (event, payload) in bad {
        assert_eq!(
            push(&mut joined(), event, &payload),
            Some(Event::Incompatible(Topic::Instances)),
            "{event} {payload}"
        );
    }
    let mut unknown = whole;
    unknown["status"] = Value::Null;
    unknown["type"] = json!("micro-vm");
    assert!(matches!(
        push(&mut joined(), "upsert", &json!({"v": 1, "instances": [unknown]})),
        Some(Event::Instances(Change::Upsert(l))) if l[0].status.is_empty() && l[0].kind == "micro-vm"
    ));
}

#[test]
fn a_late_reply_after_leaving_delivers_nothing() {
    let mut channels = joining();
    assert_eq!(
        channels.leave(Topic::Instances).as_deref(),
        Some(r#"["1","2","instances","phx_leave",{}]"#)
    );
    assert_eq!(reply(&mut channels, &fixture()["join"]["list"]), None);
    let closed = fixture()["push"]["closed"][1].clone();
    assert_eq!(push(&mut channels, "unavailable", &closed), None);
}

#[test]
fn losing_the_list_is_not_losing_the_session() {
    let mut channels = joined();
    assert!(channels.subscribe(Topic::Runtime).is_some());
    assert_eq!(
        channels.receive(r#"["1","1","instances","phx_error",{}]"#),
        Some(Event::Instances(Change::Lost))
    );
    assert!(channels.joining(Topic::Runtime));
    assert!(channels.subscribe(Topic::Instances).is_some());
}

const READY: &str = r#"{"v":1,"status":{"state":"ready","ready":true,"incus_access":"open"},"incus":{"state":"reading"}}"#;

/// Accept a connection and answer its runtime join.
pub(crate) async fn admit(peer: &Peer) -> crate::tests::Served {
    admit_with_certificate(peer).await.0
}

pub(crate) async fn admit_with_certificate(peer: &Peer) -> (crate::tests::Served, Option<String>) {
    let (mut ws, certificate) = peer.accept_with_certificate().await;
    assert_eq!(
        ws.frame().await,
        json!(["1", "1", "runtime", "phx_join", {}])
    );
    let status: Value = serde_json::from_str(READY).unwrap();
    ws.push(json!(["1","1","runtime","phx_reply",{"status":"ok","response":status}]))
        .await;
    (ws, certificate)
}

pub(crate) async fn shown(
    updates: &async_channel::Receiver<Update>,
    wanted: impl Fn(&Instances) -> bool,
) -> Update {
    loop {
        let update = updates.recv().await.unwrap();
        if update.instances.as_ref().is_some_and(&wanted) {
            return update;
        }
    }
}

pub(crate) fn state(wanted: InstanceState) -> impl Fn(&Instances) -> bool {
    move |i| i.state == wanted
}

/// Like `shown`, once the runtime is live again. Both can arrive in one update.
pub(crate) async fn live(
    updates: &async_channel::Receiver<Update>,
    wanted: InstanceState,
) -> Update {
    loop {
        let update = shown(updates, state(wanted)).await;
        if update.observation.connection() == Connection::Live {
            return update;
        }
    }
}

pub(crate) async fn bounded(test: impl Future<Output = ()>) {
    timeout(Duration::from_secs(10), test)
        .await
        .expect("gateway event timed out");
}

pub(crate) struct Home {
    _temp: tempfile::TempDir,
    pub state: std::path::PathBuf,
    pub account: Account,
}

impl Home {
    fn launch(&self, workloads: bool) -> (crate::Client, async_channel::Receiver<Update>) {
        if workloads {
            assert!(self.account.store.load_or_create().is_ok());
        }
        self.launch_with(crate::enrollment::tests::unused())
    }
    pub fn launch_with(
        &self,
        tokens: crate::Tokens,
    ) -> (crate::Client, async_channel::Receiver<Update>) {
        crate::launch(Ok(self.state.clone()), self.account.store.clone(), tokens)
    }
}

pub(crate) async fn home() -> (Home, Peer) {
    let (endpoint, listener, tls) = transport::tests::server().await;
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().canonicalize().unwrap().join("selected");
    publish(&state, &endpoint);
    let home = Home {
        _temp: temp,
        state,
        account: Account::new(),
    };
    (home, Peer { listener, tls })
}

#[tokio::test]
async fn the_list_is_joined_once_while_the_window_is_visible() {
    bounded(async {
        let (home, peer) = home().await;
        let messages = fixture();
        let (client, updates) = home.launch(true);
        client.menu(true);
        let mut ws = admit(&peer).await;
        until(&updates, Connection::Live).await;
        // The menu does not ask for instances.
        ws.silent().await;

        client.window(true, Page::Overview);
        assert_eq!(
            ws.frame().await,
            json!(["2", "2", "instances", "phx_join", {}])
        );
        shown(&updates, state(InstanceState::Waiting)).await;
        ws.push(json!([
            "2",
            "2",
            "instances",
            "phx_reply",
            messages["join"]["list"]
        ]))
        .await;
        let update = shown(&updates, state(InstanceState::Current)).await;
        assert_eq!(update.instances.unwrap().rows.len(), 2);
        assert_eq!(update.observation.connection(), Connection::Live);

        // Every page has the same subscription. Only the access history is
        // read for its own page.
        for page in [Page::Instances, Page::Connection, Page::Overview] {
            client.window(true, page);
        }
        ws.silent().await;
        client.window(true, Page::History);
        assert_eq!(
            ws.frame().await,
            json!(["3", "3", "access", "phx_join", {}])
        );
        let update = until(&updates, Connection::Live).await;
        let list = update.instances.unwrap();
        assert_eq!((list.state, list.rows.len()), (InstanceState::Current, 2));
        client.window(true, Page::Instances);
        assert_eq!(
            ws.frame().await,
            json!(["3", "4", "access", "phx_leave", {}])
        );
        ws.silent().await;

        // A hidden window leaves while the menu keeps the connection, and the
        // list does not outlive it.
        client.window(false, Page::Instances);
        assert_eq!(
            ws.frame().await,
            json!(["2", "5", "instances", "phx_leave", {}])
        );
        ws.silent().await;
        client.window(true, Page::Overview);
        assert_eq!(
            ws.frame().await,
            json!(["6", "6", "instances", "phx_join", {}])
        );
        let update = shown(&updates, state(InstanceState::Waiting)).await;
        assert!(update.instances.unwrap().rows.is_empty());
    })
    .await;
}

#[tokio::test]
async fn an_app_without_a_certificate_never_asks() {
    bounded(async {
        let (home, peer) = home().await;
        let (client, updates) = home.launch(false);
        client.window(true, Page::Instances);
        let mut ws = admit(&peer).await;
        until(&updates, Connection::Live).await;
        client.menu(true);
        client.window(false, Page::Instances);
        client.window(true, Page::Overview);
        let update = shown(&updates, state(InstanceState::NotConnected)).await;
        assert!(update.instances.unwrap().rows.is_empty());
        ws.silent().await;
    })
    .await;
}

#[tokio::test]
async fn a_lost_list_rejoins_alone_with_backoff() {
    bounded(async {
        let (home, peer) = home().await;
        let messages = fixture();
        let (client, updates) = home.launch(true);
        client.window(true, Page::Instances);
        let mut ws = admit(&peer).await;
        assert_eq!(ws.frame().await[2], "instances");
        ws.push(json!([
            "2",
            "2",
            "instances",
            "phx_reply",
            messages["join"]["list"]
        ]))
        .await;
        shown(&updates, state(InstanceState::Current)).await;

        ws.push(json!(["2", "2", "instances", "phx_error", {}]))
            .await;
        let lost = Instant::now();
        let update = shown(
            &updates,
            state(InstanceState::NotCurrent(Outdated::Interrupted)),
        )
        .await;
        assert_eq!(update.instances.unwrap().rows.len(), 2);
        assert_eq!(update.observation.connection(), Connection::Live);

        // The same connection carries the next joins, after 1 and 2 seconds.
        assert_eq!(
            ws.frame().await,
            json!(["3", "3", "instances", "phx_join", {}])
        );
        assert!(lost.elapsed() >= Duration::from_millis(900));
        ws.push(json!([
            "3",
            "3",
            "instances",
            "phx_reply",
            messages["join"]["failed"]
        ]))
        .await;
        let failed = Instant::now();
        assert_eq!(
            ws.frame().await,
            json!(["4", "4", "instances", "phx_join", {}])
        );
        assert!(failed.elapsed() >= Duration::from_millis(1900));

        // Pending keeps the last known rows. Only a complete list is current.
        ws.push(json!([
            "4",
            "4",
            "instances",
            "phx_reply",
            messages["join"]["pending"]
        ]))
        .await;
        for name in ["started", "complete"] {
            let push = &messages["push"][name];
            ws.push(json!(["4", null, "instances", push[0], push[1]]))
                .await;
        }
        let update = shown(&updates, state(InstanceState::Current)).await;
        let rows = update.instances.unwrap().rows;
        assert_eq!((rows.len(), rows[0].name.as_str()), (1, "docker-engine"));
    })
    .await;
}

#[tokio::test]
async fn an_unsupported_message_stops_only_the_list() {
    bounded(async {
        let (home, peer) = home().await;
        let messages = fixture();
        let (client, updates) = home.launch(true);
        client.window(true, Page::Instances);
        let mut ws = admit(&peer).await;
        assert_eq!(ws.frame().await[2], "instances");
        ws.push(json!([
            "2",
            "2",
            "instances",
            "phx_reply",
            messages["join"]["list"]
        ]))
        .await;
        ws.push(json!(["2", null, "instances", "upsert", {"v": 2, "instances": []}]))
            .await;
        let update = shown(
            &updates,
            state(InstanceState::NotCurrent(Outdated::Incompatible)),
        )
        .await;
        assert_eq!(update.observation.connection(), Connection::Live);
        assert_eq!(update.instances.unwrap().rows.len(), 2);
        assert_eq!(
            ws.frame().await,
            json!(["2", "3", "instances", "phx_leave", {}])
        );
        ws.silent().await;
        // Another page does not ask again. A window that was hidden does.
        client.window(true, Page::Overview);
        ws.silent().await;
        client.menu(true);
        client.window(false, Page::Overview);
        ws.silent().await;
        client.window(true, Page::Overview);
        assert_eq!(
            ws.frame().await,
            json!(["4", "4", "instances", "phx_join", {}])
        );
    })
    .await;
}

#[tokio::test]
async fn a_reconnect_keeps_last_known_rows_until_a_refusal_clears_them() {
    bounded(async {
        let (home, peer) = home().await;
        let messages = fixture();
        let (client, updates) = home.launch(true);
        client.window(true, Page::Instances);
        let mut ws = admit(&peer).await;
        assert_eq!(ws.frame().await[2], "instances");
        ws.push(json!([
            "2",
            "2",
            "instances",
            "phx_reply",
            messages["join"]["list"]
        ]))
        .await;
        shown(&updates, state(InstanceState::Current)).await;
        drop(ws);
        let update = shown(
            &updates,
            state(InstanceState::NotCurrent(Outdated::Interrupted)),
        )
        .await;
        assert_eq!(update.instances.unwrap().rows.len(), 2);

        // The server trusted this app before, so a refusal means removal.
        let mut ws = admit(&peer).await;
        assert_eq!(
            ws.frame().await,
            json!(["2", "2", "instances", "phx_join", {}])
        );
        ws.push(json!([
            "2",
            "2",
            "instances",
            "phx_reply",
            messages["join"]["unauthorized"]
        ]))
        .await;
        let update = shown(&updates, state(InstanceState::Removed)).await;
        assert!(update.instances.unwrap().rows.is_empty());
        assert_eq!(update.observation.connection(), Connection::Live);
        ws.silent().await;
        // Neither a page nor the window asks again. The answer stays.
        client.menu(true);
        client.window(true, Page::Overview);
        client.window(false, Page::Overview);
        client.window(true, Page::Overview);
        ws.silent().await;
        shown(&updates, state(InstanceState::Removed)).await;
    })
    .await;
}

/// Answer the pending join of the list.
pub(crate) async fn answer(ws: &mut crate::tests::Served, name: &str) {
    let join = ws.frame().await;
    assert_eq!(
        (&join[2], &join[3]),
        (&json!("instances"), &json!("phx_join"))
    );
    let reply = &fixture()["join"][name];
    ws.push(json!([join[0], join[1], "instances", "phx_reply", reply]))
        .await;
}

#[tokio::test]
async fn a_refusal_stands_until_the_server_answers_otherwise() {
    bounded(async {
        let (home, peer) = home().await;
        let (client, updates) = home.launch(true);
        client.window(true, Page::Instances);
        let mut ws = admit(&peer).await;
        answer(&mut ws, "list").await;
        shown(&updates, state(InstanceState::Current)).await;
        // Access stays removed, whatever the number of connections.
        for _ in 0..2 {
            drop(ws);
            until(&updates, Connection::Stale).await;
            ws = admit(&peer).await;
            answer(&mut ws, "unauthorized").await;
            live(&updates, InstanceState::Removed).await;
        }
        // The server checks the certificate before it reads anything.
        drop(ws);
        let mut ws = admit(&peer).await;
        answer(&mut ws, "failed").await;
        let lost = InstanceState::NotCurrent(Outdated::Interrupted);
        shown(&updates, state(lost)).await;
        // A pending server without earlier rows is waited for.
        answer(&mut ws, "pending").await;
        shown(&updates, state(InstanceState::Waiting)).await;
    })
    .await;
}

#[tokio::test]
async fn an_unanswered_join_is_asked_again_only_while_the_window_is_visible() {
    bounded(async {
        let (home, peer) = home().await;
        let (client, updates) = home.launch(true);
        client.window(true, Page::Instances);
        let mut ws = admit(&peer).await;
        assert_eq!(ws.frame().await[3], "phx_join");
        assert_eq!(ws.frame().await[3], "phx_leave");
        let lost = InstanceState::NotCurrent(Outdated::Interrupted);
        let update = shown(&updates, state(lost)).await;
        assert_eq!(update.observation.connection(), Connection::Live);
        assert_eq!(ws.frame().await[3], "phx_join");
        assert_eq!(ws.frame().await[3], "phx_leave");
        // The next join would follow in 2 seconds.
        client.menu(true);
        client.window(false, Page::Instances);
        let next = timeout(Duration::from_millis(2300), ws.frame()).await;
        assert!(next.is_err(), "{next:?}");
    })
    .await;
}

#[tokio::test]
async fn another_installation_does_not_inherit_the_list() {
    bounded(async {
        let (home, peer) = home().await;
        let (client, updates) = home.launch(true);
        client.window(true, Page::Overview);
        let mut ws = admit(&peer).await;
        answer(&mut ws, "list").await;
        shown(&updates, state(InstanceState::Current)).await;
        let (other, listener, tls) = transport::tests::server().await;
        publish(&home.state, &other);
        let mut ws = admit(&Peer { listener, tls }).await;
        let update = live(&updates, InstanceState::Waiting).await;
        assert!(update.instances.unwrap().rows.is_empty());
        // Nor its trust: a refusal here is not a removal.
        answer(&mut ws, "unauthorized").await;
        shown(&updates, state(InstanceState::NotConnected)).await;
    })
    .await;
}

#[tokio::test]
async fn an_oversized_list_costs_the_runtime_one_reconnect() {
    bounded(async {
        let (home, peer) = home().await;
        let (client, updates) = home.launch(true);
        client.window(true, Page::Instances);
        let mut ws = admit(&peer).await;
        assert_eq!(ws.frame().await[3], "phx_join");
        let huge = "x".repeat(transport::MESSAGE_LIMIT + 1);
        ws.offer(huge).await;
        let mut ws = admit(&peer).await;
        let large = InstanceState::NotCurrent(Outdated::TooLarge);
        let update = live(&updates, large).await;
        assert!(update.instances.unwrap().rows.is_empty());
        ws.silent().await;
        // Another page does not ask again. A window that was hidden does.
        client.window(true, Page::Overview);
        ws.silent().await;
        client.menu(true);
        client.window(false, Page::Overview);
        ws.silent().await;
        client.window(true, Page::Overview);
        assert_eq!(ws.frame().await[3], "phx_join");
    })
    .await;
}
