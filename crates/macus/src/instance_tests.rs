use crate::{
    Client, Driver,
    channels::{Channels, Event, Topic},
    instance,
    instances_tests::{Home, admit, answer, bounded, fixture as lists, home, live},
    tests::{Peer, Served, publish},
    transport,
};
use observation::{
    Agent, Connection, InstanceKey, InstanceState, Missing, Opened, Outdated, Page, ReadingState,
    Report, Update,
};
use serde_json::{Value, json};
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};
use tokio::time::{Instant, advance};

fn fixture() -> Value {
    serde_json::from_str(include_str!("../tests/fixtures/instance-messages.json")).unwrap()
}

fn key(project: &str, name: &str) -> InstanceKey {
    (project.into(), name.into())
}

const C1: &str = "instance:default:c1";

// The messages of the topic.

fn joining() -> Channels {
    let mut channels = Channels::default();
    let join = channels.watch(&key("default", "c1"));
    assert_eq!(
        join.unwrap(),
        json!(["1", "1", C1, "phx_join", {}]).to_string()
    );
    channels
}

fn reply(channels: &mut Channels, payload: &Value) -> Option<Event> {
    channels.receive(&json!(["1", "1", C1, "phx_reply", payload]).to_string())
}

fn push(channels: &mut Channels, event: &str, payload: &Value) -> Option<Event> {
    channels.receive(&json!(["1", null, C1, event, payload]).to_string())
}

fn joined() -> Channels {
    let mut channels = joining();
    let answer = reply(&mut channels, &fixture()["join"]["pending"]);
    assert_eq!(answer, Some(Event::Instance(Report::Pending)));
    channels
}

#[test]
fn each_join_reply_has_one_meaning() {
    let replies = &fixture()["join"];
    let answer = |name: &str| reply(&mut joining(), &replies[name]).unwrap();
    assert_eq!(answer("pending"), Event::Instance(Report::Pending));
    assert_eq!(answer("not_running"), Event::Instance(Report::NotRunning));
    assert_eq!(answer("unauthorized"), Event::Instance(Report::Refused));
    assert_eq!(answer("invalid_topic"), Event::Instance(Report::BadName));
    assert_eq!(answer("watch_limit"), Event::Instance(Report::Busy));
    assert_eq!(answer("failed"), Event::Instance(Report::Lost));
    let refused = |reason: &str| {
        let payload = json!({"status": "error", "response": {"reason": reason}});
        reply(&mut joining(), &payload).unwrap()
    };
    assert_eq!(refused("join crashed"), Event::Instance(Report::Lost));
    assert_eq!(
        refused("unmatched topic"),
        Event::Incompatible(Topic::Instance)
    );
    // After any refusal the topic can be asked for again.
    let mut channels = joining();
    reply(&mut channels, &replies["watch_limit"]);
    assert!(channels.watch(&key("default", "c1")).is_some());
}

#[test]
fn a_snapshot_gives_every_field() {
    let mut channels = joining();
    let answer = reply(&mut channels, &fixture()["join"]["snapshot"]);
    let Some(Event::Instance(Report::Reading(reading))) = answer else {
        panic!("not a reading")
    };
    assert_eq!((reading.total(), reading.rows().len()), (3, 3));
    assert_eq!(reading.started_at(), Some(1_700_000_005));
    let resources = reading.resources();
    assert_eq!(
        (resources.cpus, resources.cpu_percent),
        (Some(4), Some(1.5))
    );
    assert_eq!(resources.memory_used(), Some(536_870_912));
    let addresses = reading.addresses();
    assert_eq!(
        (addresses[0].address.as_str(), &addresses[0].interface),
        ("192.0.2.10", &None)
    );
    assert_eq!(addresses[1].interface.as_deref(), Some("eth0"));
    let server = &reading.rows()[1];
    assert_eq!((server.level, server.parent), (1, Some(0)));
    let process = &server.process;
    assert_eq!((process.pid, process.parent), (210, 1));
    assert_eq!((&*process.name, &*process.state), ("python3", "S"));
    assert_eq!((process.cpu_seconds, process.memory), (12.5, 33_554_432));
    assert_eq!(
        process.details.command().text(),
        "python3 server.py --password •••••• --port 80"
    );
    assert_eq!(
        process.details.full_directory().unwrap(),
        "/srv/token=example-two"
    );
    let worker = &reading.rows()[2].process;
    assert_eq!((worker.started_at, worker.cpu_seconds), (None, 0.0));
    assert_eq!(worker.details.full_command(), "");
    assert_eq!(worker.details.full_directory(), None);
}

#[test]
fn pushes_replace_the_reading_or_say_why_there_is_none() {
    let mut channels = joined();
    let messages = fixture();
    let sent = &messages["push"]["snapshot"];
    let Some(Event::Instance(Report::Reading(reading))) =
        push(&mut channels, sent[0].as_str().unwrap(), &sent[1])
    else {
        panic!("not a reading")
    };
    assert_eq!(reading.started_at(), Some(1_700_009_005));
    assert_eq!(reading.resources(), Default::default());
    assert!(reading.addresses().is_empty());
    for (reason, report) in [
        ("not_running", Report::NotRunning),
        ("not_found", Report::NotListed),
        ("no_shell", Report::NoShell),
        ("agent_unavailable", Report::AgentSilent),
        ("incus_closed", Report::Closed),
        ("snapshot_too_large", Report::TooLarge),
        ("snapshot_malformed", Report::Unavailable),
        ("exec_ended", Report::Unavailable),
        ("observer_restarted", Report::Unavailable),
        ("instances_unavailable", Report::Unavailable),
        // One that a later server may add.
        ("on_holiday", Report::Unavailable),
    ] {
        let payload = json!({"v": 1, "reason": reason});
        let answer = push(&mut channels, "unavailable", &payload);
        assert_eq!(answer, Some(Event::Instance(report.clone())), "{reason}");
        let payload = json!({"status": "ok", "response": {"v": 1, "unavailable": reason}});
        let answer = reply(&mut joining(), &payload);
        assert_eq!(answer, Some(Event::Instance(report)), "{reason}");
    }
    // The topic has no other messages.
    assert_eq!(push(&mut channels, "upsert", &json!({"v": 1})), None);
}

#[test]
fn a_snapshot_gives_its_coding_agents() {
    let mut channels = joined();
    let sent = &fixture()["push"]["agents"];
    let Some(Event::Instance(Report::Reading(reading))) =
        push(&mut channels, sent[0].as_str().unwrap(), &sent[1])
    else {
        panic!("not a reading")
    };
    let found = reading.agents().iter().map(|agent| {
        let process = &reading.rows()[agent.row].process;
        let folder = agent.folder.as_ref().map(|folder| folder.text());
        (
            agent.agent,
            process.pid,
            folder,
            process.started_at,
            agent.below,
        )
    });
    // Not the launcher, an editor, a server or a process that has ended.
    assert_eq!(
        found.collect::<Vec<_>>(),
        [
            (Agent::Codex, 301, Some("/srv/one"), Some(1_700_009_101), 1),
            (
                Agent::Pi,
                310,
                Some("/srv/token=••••••"),
                Some(1_700_009_200),
                0
            ),
            (Agent::ClaudeCode, 320, None, None, 0),
        ]
    );
    // All of them stay in the tree.
    assert_eq!(reading.rows().len(), 9);
}

#[test]
fn wrong_versions_and_missing_fields_are_incompatible() {
    let whole = fixture()["join"]["snapshot"]["response"].clone();
    let check = |payload: &Value, change: &str| {
        assert_eq!(
            push(&mut joined(), "snapshot", payload),
            Some(Event::Incompatible(Topic::Instance)),
            "{change}"
        );
    };
    for version in [json!(0), json!(2), json!("1"), Value::Null] {
        let mut payload = whole.clone();
        payload["v"] = version;
        check(&payload, "version");
    }
    check(&json!({"v": 1}), "no snapshot");
    // Each field this client reads, missing and with another type.
    let fields = [
        (
            "/snapshot",
            vec!["processes", "process_count", "addresses", "resources"],
        ),
        (
            "/snapshot/resources",
            vec!["cpus", "cpu_percent", "memory_total", "memory_available"],
        ),
        (
            "/snapshot/processes/1",
            vec![
                "pid",
                "ppid",
                "name",
                "state",
                "args",
                "cwd",
                "started_at",
                "cpu_s",
                "rss",
            ],
        ),
        ("/snapshot/addresses/0", vec!["address"]),
    ];
    for (parent, names) in fields {
        for name in names {
            let mut payload = whole.clone();
            let object = payload.pointer_mut(parent).unwrap();
            object.as_object_mut().unwrap().remove(name);
            check(&payload, name);
            payload.pointer_mut(parent).unwrap()[name] = json!(true);
            check(&payload, name);
        }
    }
    let mut payload = whole.clone();
    payload["snapshot"]["processes"][1]["args"][2] = json!(7);
    check(&payload, "argument");
    payload = whole.clone();
    payload["snapshot"]["addresses"][1]["interface"] = Value::Null;
    check(&payload, "interface");
    let missing = push(&mut joined(), "unavailable", &json!({"v": 1}));
    assert_eq!(missing, Some(Event::Incompatible(Topic::Instance)));
}

#[test]
fn only_names_the_server_accepts_are_asked_for() {
    let long = "x".repeat(255);
    for (project, name, topic) in [
        ("default", "c1", Some(C1.to_owned())),
        ("a:b", "c-1.x_y", Some("instance:a:b:c-1.x_y".into())),
        (&long, &long, Some(format!("instance:{long}:{long}"))),
        ("default", "a:b", None),
        ("default", "a/b", None),
        ("a/b", "c", None),
        ("default", "a b", None),
        ("default", "\u{7f}", None),
        ("default", "é", None),
        ("", "c1", None),
        ("default", "", None),
        ("default", &format!("{long}x"), None),
    ] {
        assert_eq!(
            instance::topic(&key(project, name)),
            topic,
            "{project} {name}"
        );
        let join = Channels::default().watch(&key(project, name));
        assert_eq!(join.is_some(), topic.is_some());
    }
}

#[test]
fn late_messages_deliver_nothing() {
    let messages = fixture();
    let mut channels = joining();
    // One at a time.
    assert_eq!(channels.watch(&key("default", "c2")), None);
    assert_eq!(
        channels.leave(Topic::Instance).unwrap(),
        json!(["1", "2", C1, "phx_leave", {}]).to_string()
    );
    assert_eq!(reply(&mut channels, &messages["join"]["snapshot"]), None);

    // Neither from the instance before.
    assert!(channels.watch(&key("default", "c2")).is_some());
    let topic = "instance:default:c2";
    let ok = &messages["join"]["pending"];
    let answer = channels.receive(&json!(["3", "3", topic, "phx_reply", ok]).to_string());
    assert_eq!(answer, Some(Event::Instance(Report::Pending)));
    let snapshot = &messages["push"]["snapshot"][1];
    assert_eq!(push(&mut channels, "snapshot", snapshot), None);
    assert_eq!(reply(&mut channels, &messages["join"]["snapshot"]), None);

    // Nor from the same instance, opened before.
    assert!(channels.leave(Topic::Instance).is_some());
    assert!(channels.watch(&key("default", "c1")).is_some());
    let answer = channels.receive(&json!(["5", "5", C1, "phx_reply", ok]).to_string());
    assert_eq!(answer, Some(Event::Instance(Report::Pending)));
    for join in [json!("1"), json!("3"), Value::Null] {
        for event in ["snapshot", "phx_error", "phx_close"] {
            let late = json!([join, null, C1, event, snapshot]);
            assert_eq!(channels.receive(&late.to_string()), None);
        }
    }
    let current = json!(["5", null, C1, "snapshot", snapshot]).to_string();
    assert!(channels.receive(&current).is_some());
}

// Whole sessions with a local test server.

type Updates = async_channel::Receiver<Update>;

async fn until(updates: &Updates, wanted: impl Fn(&Update) -> bool) -> Update {
    loop {
        let update = updates.recv().await.unwrap();
        if wanted(&update) {
            return update;
        }
    }
}

async fn opened(updates: &Updates, wanted: ReadingState) -> Opened {
    let update = until(updates, |u| {
        u.opened.as_ref().is_some_and(|o| o.state == wanted)
    })
    .await;
    update.opened.unwrap()
}

/// The PIDs shown.
fn pids(opened: &Opened) -> Vec<u64> {
    let rows = opened.reading.as_ref().map(|reading| reading.rows());
    rows.unwrap_or_default()
        .iter()
        .map(|row| row.process.pid)
        .collect()
}

/// The next frame, which must be this event for `c1`. Gives its join ref.
async fn frame(ws: &mut Served, event: &str) -> Value {
    let frame = ws.frame().await;
    assert_eq!((&frame[2], &frame[3]), (&json!(C1), &json!(event)));
    frame[0].clone()
}

async fn respond(ws: &mut Served, name: &str) -> Value {
    let join = frame(ws, "phx_join").await;
    let payload = &fixture()["join"][name];
    ws.push(json!([join, join, C1, "phx_reply", payload])).await;
    join
}

async fn snapshot(ws: &mut Served, join: &Value) {
    let push = &fixture()["push"]["snapshot"];
    ws.push(json!([join, null, C1, push[0], push[1]])).await;
}

async fn unavailable(ws: &mut Served, join: &Value, reason: &str) {
    ws.push(json!([join, null, C1, "unavailable", {"v": 1, "reason": reason}]))
        .await;
}

/// Change the list, which was joined first on this connection.
async fn list(ws: &mut Served, event: &str, status: &str) {
    let instance = json!({
        "project": "default", "name": "c1", "type": "container", "status": status, "image": null
    });
    ws.push(json!(["2", null, "instances", event, {"v": 1, "instances": [instance]}]))
        .await;
}

struct Session {
    home: Home,
    peer: Peer,
    client: Client,
    updates: Updates,
    ws: Served,
}

/// The page is open with a current list and `c1` opened, but not answered.
async fn session() -> Session {
    let (home, peer) = home().await;
    assert!(home.account.store.load_or_create().is_ok());
    let (client, updates) = home.launch_with(crate::enrollment::tests::unused());
    client.window(true, Page::Instances);
    client.open(Some(key("default", "c1")));
    let mut ws = admit(&peer).await;
    answer(&mut ws, "list").await;
    Session {
        home,
        peer,
        client,
        updates,
        ws,
    }
}

const MOMENT: Duration = Duration::from_millis(1);
/// How long a selection has to rest before the client asks for it.
const REST: Duration = Duration::from_millis(300);

/// Like `session`, but nothing is opened, and the time of the test and the
/// client stands still. Only `advance` moves it, so a pause of the machine
/// takes no time for either of them.
async fn stopped_clock(test: impl AsyncFnOnce(Session)) {
    let (home, peer) = home().await;
    assert!(home.account.store.load_or_create().is_ok());
    let (tx, rx) = tokio::sync::watch::channel(Default::default());
    let (out, updates) = async_channel::bounded(1);
    let (acted, actions) = async_channel::bounded(1);
    let (made, creations) = async_channel::bounded(1);
    let mut driver = Driver::new(
        home.state.clone(),
        out,
        (acted, made),
        home.account.store.clone(),
        crate::enrollment::tests::unused(),
    );
    let selected = Some(home.state.clone());
    let client = Client(tx, selected, actions, Arc::default(), creations);

    // Tokio moves a stopped clock by itself when all tasks wait, unless a
    // blocking task runs. This one runs until the test ends, or hangs.
    let (_running, ended) = mpsc::channel::<()>();
    let hangs = tokio::task::spawn_blocking(move || ended.recv_timeout(Duration::from_secs(30)));
    tokio::time::pause();
    let run = async {
        client.window(true, Page::Instances);
        // It connects at once, but timers can be a millisecond late.
        updates.recv().await.unwrap();
        advance(2 * MOMENT).await;
        let mut ws = admit(&peer).await;
        answer(&mut ws, "list").await;
        live(&updates, InstanceState::Current).await;
        test(Session {
            home,
            peer,
            client,
            updates,
            ws,
        })
        .await;
    };
    tokio::select! {
        () = driver.run(rx) => panic!("the client ended"),
        _ = hangs => panic!("gateway event timed out"),
        () = run => {}
    }
}

/// The client has seen what the owner did and what time it is, and has sent
/// nothing since the last frame. The access history is only a marker: what
/// the client sent before it would arrive first.
async fn quiet(client: &Client, ws: &mut Served) {
    for (page, event) in [(Page::History, "phx_join"), (Page::Instances, "phx_leave")] {
        client.window(true, page);
        let frame = ws.frame().await;
        assert_eq!((&frame[2], &frame[3]), (&json!("access"), &json!(event)));
    }
}

/// The client sends nothing before this time has passed.
async fn quiet_for(time: Duration, client: &Client, ws: &mut Served) {
    quiet(client, ws).await;
    advance(time - MOMENT).await;
    quiet(client, ws).await;
    advance(2 * MOMENT).await;
}

const LIVE: ReadingState = ReadingState::Live;
const WAITING: ReadingState = ReadingState::Waiting;
const INTERRUPTED: ReadingState = ReadingState::NotCurrent(Missing::Interrupted);

#[tokio::test]
async fn an_instance_is_watched_only_while_it_shows() {
    bounded(async {
        let (home, peer) = home().await;
        assert!(home.account.store.load_or_create().is_ok());
        let (client, updates) = home.launch_with(crate::enrollment::tests::unused());
        client.window(true, Page::Instances);
        client.menu(true);
        client.open(Some(key("default", "c1")));
        let mut ws = admit(&peer).await;
        // Not before a current list has it.
        let join = ws.frame().await;
        assert_eq!(join[2], "instances");
        ws.silent().await;
        opened(&updates, WAITING).await;
        let reply = &lists()["join"]["list"];
        ws.push(json!([join[0], join[1], "instances", "phx_reply", reply]))
            .await;
        let join = respond(&mut ws, "pending").await;
        let shown = opened(&updates, WAITING).await;
        assert!(pids(&shown).is_empty());
        snapshot(&mut ws, &join).await;
        let update = until(&updates, |u| {
            u.opened.as_ref().is_some_and(|o| o.state == LIVE)
        })
        .await;
        // The list and Now stay current beside it.
        assert_eq!(update.instances.unwrap().state, InstanceState::Current);
        assert_eq!(update.observation.connection(), Connection::Live);
        let shown = update.opened.unwrap();
        assert_eq!(pids(&shown), [1]);
        assert_eq!(
            shown.instance.unwrap().image.as_deref(),
            Some("Alpine 3.22")
        );

        // Back to the list.
        client.open(None);
        frame(&mut ws, "phx_leave").await;
        until(&updates, |u| u.opened.is_none()).await;
        ws.silent().await;
        client.open(Some(key("default", "c1")));
        let join = respond(&mut ws, "pending").await;
        assert!(pids(&opened(&updates, WAITING).await).is_empty());
        snapshot(&mut ws, &join).await;
        assert_eq!(pids(&opened(&updates, LIVE).await), [1]);

        // The page of the window ends nothing. The host says when the owner
        // leaves the instance.
        client.window(true, Page::Now);
        client.window(true, Page::Instances);
        ws.silent().await;

        // A hidden window, while the menu keeps the connection.
        client.window(false, Page::Instances);
        let left = [ws.frame().await, ws.frame().await];
        assert!(left.iter().all(|frame| frame[3] == "phx_leave"));
        until(&updates, |u| u.opened.is_none()).await;
        ws.silent().await;
        client.window(true, Page::Instances);
        assert!(pids(&opened(&updates, WAITING).await).is_empty());
    })
    .await;
}

/// Hide the window and show it before the driver looks. It runs on its own
/// thread and could see two separate calls one by one.
fn blink(client: &Client) {
    client.0.send_modify(|interest| {
        assert!(interest.show(false, Page::Instances));
        assert!(interest.show(true, Page::Instances));
    });
}

#[tokio::test]
async fn a_view_left_for_a_moment_starts_over() {
    bounded(async {
        let mut s = session().await;
        respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        let ways: [fn(&Client); 2] = [blink, |client| client.open(Some(key("default", "c1")))];
        for leave in ways {
            leave(&s.client);
            frame(&mut s.ws, "phx_leave").await;
            let shown = opened(&s.updates, WAITING).await;
            assert!(shown.reading.is_none());
            let join = respond(&mut s.ws, "pending").await;
            snapshot(&mut s.ws, &join).await;
            assert_eq!(pids(&opened(&s.updates, LIVE).await), [1]);
        }
        // A removal stays final.
        list(&mut s.ws, "remove", "").await;
        frame(&mut s.ws, "phx_leave").await;
        opened(&s.updates, ReadingState::Gone).await;
        list(&mut s.ws, "upsert", "Running").await;
        blink(&s.client);
        s.ws.silent().await;
        opened(&s.updates, ReadingState::Gone).await;
    })
    .await;
}

#[tokio::test]
async fn a_connection_that_ends_out_of_sight_interrupts_nothing() {
    bounded(async {
        // Without the menu, a hidden window ends the connection. With it, the
        // connection can be lost.
        for menu in [false, true] {
            let mut s = session().await;
            s.client.menu(menu);
            respond(&mut s.ws, "snapshot").await;
            opened(&s.updates, LIVE).await;
            s.client.window(false, Page::Instances);
            let left = until(&s.updates, |u| u.opened.is_none()).await;
            drop(s.ws);
            // A hidden window can say both in one update.
            if left.observation.connection() != Connection::Stale {
                crate::tests::until(&s.updates, Connection::Stale).await;
            }
            s.client.window(true, Page::Instances);
            let mut ws = admit(&s.peer).await;
            // Nothing was read since the owner returned.
            let update = until(&s.updates, |u| {
                u.opened.is_some() && u.observation.connection() == Connection::Live
            })
            .await;
            assert_eq!(update.opened.unwrap().state, WAITING, "{menu}");
            answer(&mut ws, "list").await;
            respond(&mut ws, "snapshot").await;
            opened(&s.updates, LIVE).await;
        }
    })
    .await;
}

/// The owner holds an arrow key and moves through twenty tiles.
#[tokio::test]
async fn moving_through_a_list_asks_only_for_the_last() {
    stopped_clock(async |mut s| {
        let names: Vec<_> = (1..20).map(|n| format!("tile-{n}")).collect();
        let tile = |name: &String| {
            json!({"project": "default", "name": name, "type": "container",
                "status": "Running", "image": null})
        };
        let tiles: Vec<_> = names.iter().map(tile).collect();
        let more = json!({"v": 1, "instances": tiles});
        s.ws.push(json!(["2", null, "instances", "upsert", more]))
            .await;
        let listed = |u: &Update| u.instances.as_ref().is_some_and(|i| i.rows.len() == 21);
        until(&s.updates, listed).await;

        for name in &names {
            s.client.select(Some(key("default", name)));
            quiet(&s.client, &mut s.ws).await;
            advance(Duration::from_millis(10)).await;
        }
        s.client.select(Some(key("default", "c1")));
        quiet_for(REST, &s.client, &mut s.ws).await;
        let join = respond(&mut s.ws, "pending").await;
        snapshot(&mut s.ws, &join).await;
        // What shows meanwhile is empty, and never of another instance.
        loop {
            let shown = until(&s.updates, |u| u.opened.is_some()).await.opened;
            let shown = shown.unwrap();
            if shown.state == LIVE {
                assert_eq!((&shown.key, pids(&shown)), (&key("default", "c1"), vec![1]));
                break;
            }
            assert!(shown.state == WAITING && shown.reading.is_none());
        }
        quiet_for(REST, &s.client, &mut s.ws).await;
        // Closing the details leaves, and so does a hidden window.
        s.client.select(None);
        frame(&mut s.ws, "phx_leave").await;
        s.client.select(Some(key("default", "c1")));
        quiet_for(REST, &s.client, &mut s.ws).await;
        respond(&mut s.ws, "snapshot").await;
        s.client.menu(true);
        s.client.window(false, Page::Instances);
        let left = [s.ws.frame().await, s.ws.frame().await];
        assert!(left.iter().all(|frame| frame[3] == "phx_leave"));
        tokio::time::resume();
        s.ws.silent().await;
    })
    .await;
}

#[tokio::test]
async fn the_reading_goes_on_from_the_details_to_the_page() {
    stopped_clock(async |mut s| {
        let c1 = || Some(key("default", "c1"));
        s.client.select(c1());
        quiet_for(REST, &s.client, &mut s.ws).await;
        respond(&mut s.ws, "snapshot").await;
        assert_eq!(pids(&opened(&s.updates, LIVE).await), [1, 210, 211]);
        s.client.open(c1());
        quiet_for(REST, &s.client, &mut s.ws).await;
        s.client.window(true, Page::Now);
        s.client.window(true, Page::History);
        assert_eq!(s.ws.frame().await[2], "access");
        let update = until(&s.updates, |u| u.opened.is_some()).await;
        assert_eq!(pids(&update.opened.unwrap()), [1, 210, 211]);

        s.client.window(true, Page::Instances);
        assert_eq!(s.ws.frame().await[3], "phx_leave");

        // The page does not wait for the selection to rest. No time passes.
        s.client
            .select(Some(key("macus-containers", "docker-engine")));
        frame(&mut s.ws, "phx_leave").await;
        s.client.select(c1());
        quiet(&s.client, &mut s.ws).await;
        s.client.open(c1());
        frame(&mut s.ws, "phx_join").await;
    })
    .await;
}

#[tokio::test]
async fn a_live_reading_asks_for_nothing_more() {
    bounded(async {
        let mut s = session().await;
        respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        // The server sends nothing while nothing changes.
        for _ in 0..10 {
            s.ws.silent().await;
        }
        // An unrelated change of the list shows that it is still live.
        s.ws.push(lists_push("started")).await;
        let update = until(&s.updates, |u| {
            u.instances.as_ref().is_some_and(|i| i.rows.len() == 3)
        })
        .await;
        let shown = update.opened.unwrap();
        assert_eq!((shown.state, shown.since), (LIVE, None));
    })
    .await;
}

fn lists_push(name: &str) -> Value {
    let push = &lists()["push"][name];
    json!(["2", null, "instances", push[0], push[1]])
}

#[tokio::test]
async fn opening_another_instance_leaves_the_first() {
    bounded(async {
        let mut s = session().await;
        let old = respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        s.client
            .open(Some(key("macus-containers", "docker-engine")));
        frame(&mut s.ws, "phx_leave").await;
        let join = s.ws.frame().await;
        assert_eq!(join[2], "instance:macus-containers:docker-engine");
        assert_eq!(join[3], "phx_join");
        // What the first one still sends is not about this one.
        snapshot(&mut s.ws, &old).await;
        let pending = &fixture()["join"]["pending"];
        s.ws.push(json!([join[0], join[1], join[2], "phx_reply", pending]))
            .await;
        s.ws.push(lists_push("started")).await;
        let update = until(&s.updates, |u| {
            u.instances.as_ref().is_some_and(|i| i.rows.len() == 3)
        })
        .await;
        let shown = update.opened.unwrap();
        assert_eq!(
            (shown.key.1.as_str(), shown.state),
            ("docker-engine", WAITING)
        );
        assert!(pids(&shown).is_empty());

        // The same instance again starts over as well.
        s.client
            .open(Some(key("macus-containers", "docker-engine")));
        assert_eq!(s.ws.frame().await[3], "phx_leave");
        assert_eq!(s.ws.frame().await[3], "phx_join");
        s.ws.silent().await;
    })
    .await;
}

#[tokio::test]
async fn a_stopped_instance_is_joined_and_becomes_live_when_it_starts() {
    bounded(async {
        let mut s = session().await;
        let join = respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        list(&mut s.ws, "upsert", "Stopped").await;
        let shown = opened(&s.updates, ReadingState::NotRunning).await;
        assert!(shown.reading.is_none());
        unavailable(&mut s.ws, &join, "not_running").await;

        // Opened while it is stopped, it is joined just the same.
        s.client.open(None);
        frame(&mut s.ws, "phx_leave").await;
        s.client.open(Some(key("default", "c1")));
        let join = respond(&mut s.ws, "not_running").await;
        opened(&s.updates, ReadingState::NotRunning).await;
        list(&mut s.ws, "upsert", "Running").await;
        opened(&s.updates, WAITING).await;
        snapshot(&mut s.ws, &join).await;
        assert_eq!(pids(&opened(&s.updates, LIVE).await), [1]);
        s.ws.silent().await;
    })
    .await;
}

#[tokio::test]
async fn a_new_instance_with_a_removed_name_is_not_joined() {
    bounded(async {
        let mut s = session().await;
        respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        list(&mut s.ws, "remove", "").await;
        frame(&mut s.ws, "phx_leave").await;
        let gone = ReadingState::Gone;
        let shown = opened(&s.updates, gone).await;
        assert!(shown.reading.is_none());
        assert_eq!(shown.instance.unwrap().name, "c1");

        list(&mut s.ws, "upsert", "Running").await;
        s.ws.silent().await;
        // Nor after a hidden window.
        s.client.menu(true);
        s.client.window(false, Page::Instances);
        assert_eq!(s.ws.frame().await[3], "phx_leave");
        s.client.window(true, Page::Instances);
        answer(&mut s.ws, "list").await;
        s.ws.silent().await;
        opened(&s.updates, gone).await;
        // Nor after a reconnect.
        drop(s.ws);
        let mut ws = admit(&s.peer).await;
        answer(&mut ws, "list").await;
        ws.silent().await;
        opened(&s.updates, gone).await;
        // The owner opens the new one from the list.
        s.client.open(Some(key("default", "c1")));
        respond(&mut ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
    })
    .await;
}

#[tokio::test]
async fn a_complete_list_without_the_instance_removes_it_too() {
    bounded(async {
        let mut s = session().await;
        respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        // It holds the other instance only.
        s.ws.push(lists_push("complete")).await;
        frame(&mut s.ws, "phx_leave").await;
        assert!(
            opened(&s.updates, ReadingState::Gone)
                .await
                .reading
                .is_none()
        );
    })
    .await;
}

#[tokio::test]
async fn a_lost_topic_rejoins_alone_with_backoff() {
    stopped_clock(async |mut s| {
        s.client.open(Some(key("default", "c1")));
        let mut join = respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        // A current reading resets the wait, so both times it is a second.
        for _ in 0..2 {
            s.ws.push(json!([join, join, C1, "phx_error", {}])).await;
            let update = until(&s.updates, |u| {
                u.opened.as_ref().is_some_and(|o| o.state == INTERRUPTED)
            })
            .await;
            let shown = update.opened.unwrap();
            assert!(!pids(&shown).is_empty() && shown.since.is_some());
            assert_eq!(update.instances.unwrap().state, InstanceState::Current);
            assert_eq!(update.observation.connection(), Connection::Live);
            quiet_for(Duration::from_secs(1), &s.client, &mut s.ws).await;
            let again = respond(&mut s.ws, "watch_limit").await;
            let busy = ReadingState::NotCurrent(Missing::Busy);
            assert!(opened(&s.updates, busy).await.reading.is_some());
            quiet_for(Duration::from_secs(2), &s.client, &mut s.ws).await;
            join = respond(&mut s.ws, "pending").await;
            assert_ne!(join, again);
            // Pending keeps the last reading as the last known, and Macus is
            // no longer busy.
            assert!(opened(&s.updates, INTERRUPTED).await.reading.is_some());
            snapshot(&mut s.ws, &join).await;
            let shown = opened(&s.updates, LIVE).await;
            assert_eq!((pids(&shown), shown.since), (vec![1], None));
        }
    })
    .await;
}

#[tokio::test]
async fn an_unanswered_join_is_asked_again_only_while_the_instance_shows() {
    bounded(async {
        let mut s = session().await;
        frame(&mut s.ws, "phx_join").await;
        frame(&mut s.ws, "phx_leave").await;
        let update = until(&s.updates, |u| {
            u.opened.as_ref().is_some_and(|o| o.state == INTERRUPTED)
        })
        .await;
        assert_eq!(update.instances.unwrap().state, InstanceState::Current);
        frame(&mut s.ws, "phx_join").await;
        frame(&mut s.ws, "phx_leave").await;
        // The next join would follow in 2 seconds.
        s.client.open(None);
        for _ in 0..8 {
            s.ws.silent().await;
        }
    })
    .await;
}

#[tokio::test]
async fn a_reconnect_shows_the_last_known_reading_until_a_new_one() {
    bounded(async {
        let mut s = session().await;
        respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        drop(s.ws);
        let shown = opened(&s.updates, INTERRUPTED).await;
        assert_eq!(pids(&shown), [1, 210, 211]);
        let since = shown.since.unwrap();
        // Another client replaces the instance meanwhile. The list cannot
        // tell, so the app follows the name.
        let mut ws = admit(&s.peer).await;
        let join = ws.frame().await;
        assert_eq!(join[2], "instances");
        ws.silent().await;
        let reply = &lists()["join"]["list"];
        ws.push(json!([join[0], join[1], "instances", "phx_reply", reply]))
            .await;
        let update = live(&s.updates, InstanceState::Current).await;
        let shown = update.opened.unwrap();
        assert_eq!((shown.state, shown.since), (INTERRUPTED, Some(since)));
        let join = respond(&mut ws, "pending").await;
        ws.push(lists_push("started")).await;
        let update = until(&s.updates, |u| {
            u.instances.as_ref().is_some_and(|i| i.rows.len() == 3)
        })
        .await;
        assert_eq!(update.opened.unwrap().state, INTERRUPTED);
        snapshot(&mut ws, &join).await;
        let shown = opened(&s.updates, LIVE).await;
        let reading = shown.reading.as_ref().unwrap();
        assert_eq!(pids(&shown), [1]);
        assert_eq!(reading.started_at(), Some(1_700_009_005));
        assert!(reading.addresses().is_empty());
        assert_eq!(reading.resources(), Default::default());
    })
    .await;
}

#[tokio::test]
async fn an_instance_removed_while_disconnected_is_gone() {
    bounded(async {
        let mut s = session().await;
        respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        drop(s.ws);
        let mut ws = admit(&s.peer).await;
        let join = ws.frame().await;
        let complete = &lists()["push"]["complete"][1];
        let reply = json!({"status": "ok", "response": complete});
        ws.push(json!([join[0], join[1], "instances", "phx_reply", reply]))
            .await;
        assert!(
            opened(&s.updates, ReadingState::Gone)
                .await
                .reading
                .is_none()
        );
        ws.silent().await;
    })
    .await;
}

#[tokio::test]
async fn a_replacement_while_hidden_shows_nothing_from_before() {
    bounded(async {
        let mut s = session().await;
        respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        s.client.menu(true);
        s.client.window(false, Page::Instances);
        until(&s.updates, |u| u.opened.is_none()).await;
        assert_eq!(s.ws.frame().await[3], "phx_leave");
        assert_eq!(s.ws.frame().await[3], "phx_leave");
        s.client.window(true, Page::Instances);
        assert!(opened(&s.updates, WAITING).await.reading.is_none());
        answer(&mut s.ws, "list").await;
        let join = respond(&mut s.ws, "pending").await;
        assert!(opened(&s.updates, WAITING).await.reading.is_none());
        snapshot(&mut s.ws, &join).await;
        assert_eq!(pids(&opened(&s.updates, LIVE).await), [1]);
    })
    .await;
}

#[tokio::test]
async fn a_replacement_nobody_reports_replaces_the_whole_reading() {
    bounded(async {
        let mut s = session().await;
        let join = respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        // The server read the name again and found the new instance.
        snapshot(&mut s.ws, &join).await;
        let update = until(&s.updates, |u| {
            u.opened.as_ref().is_some_and(|o| pids(o) == [1])
        })
        .await;
        let shown = update.opened.unwrap();
        assert_eq!(shown.state, LIVE);
        assert!(shown.reading.unwrap().addresses().is_empty());
        s.ws.silent().await;
    })
    .await;
}

#[tokio::test]
async fn incus_closing_keeps_the_last_known_reading() {
    bounded(async {
        let mut s = session().await;
        let join = respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        unavailable(&mut s.ws, &join, "incus_closed").await;
        opened(&s.updates, INTERRUPTED).await;
        s.ws.push(lists_push("closed")).await;
        let closed = ReadingState::NotCurrent(Missing::Closed);
        let shown = opened(&s.updates, closed).await;
        assert!(shown.reading.is_some() && !shown.listed);
        // It is the same subscription that recovers.
        s.ws.silent().await;
        snapshot(&mut s.ws, &join).await;
        opened(&s.updates, LIVE).await;
    })
    .await;
}

#[tokio::test]
async fn removed_access_ends_the_visit() {
    bounded(async {
        let mut s = session().await;
        respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        // The server closes the connection and then refuses the list.
        s.ws.close().await;
        let mut ws = admit(&s.peer).await;
        answer(&mut ws, "unauthorized").await;
        let update = live(&s.updates, InstanceState::Removed).await;
        assert!(update.opened.is_none());
        ws.silent().await;
        // With access again, the owner is back at the list.
        drop(ws);
        let mut ws = admit(&s.peer).await;
        answer(&mut ws, "list").await;
        let update = live(&s.updates, InstanceState::Current).await;
        assert!(update.opened.is_none());
        ws.silent().await;
    })
    .await;
}

#[tokio::test]
async fn a_refused_instance_drops_the_reading() {
    bounded(async {
        let mut s = session().await;
        let join = respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        s.ws.push(json!([join, join, C1, "phx_close", {}])).await;
        assert!(opened(&s.updates, INTERRUPTED).await.reading.is_some());
        respond(&mut s.ws, "unauthorized").await;
        let update = until(&s.updates, |u| {
            u.opened.as_ref().is_some_and(|o| o.reading.is_none())
        })
        .await;
        assert_eq!(update.opened.unwrap().state, INTERRUPTED);
        assert_eq!(update.instances.unwrap().state, InstanceState::Current);
    })
    .await;
}

#[tokio::test]
async fn an_unsupported_message_stops_only_the_instance() {
    bounded(async {
        let mut s = session().await;
        let join = respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        s.ws.push(json!([join, null, C1, "snapshot", {"v": 2}]))
            .await;
        frame(&mut s.ws, "phx_leave").await;
        let incompatible = ReadingState::NotCurrent(Missing::Incompatible);
        let update = until(&s.updates, |u| {
            u.opened.as_ref().is_some_and(|o| o.state == incompatible)
        })
        .await;
        assert!(update.opened.unwrap().reading.is_some());
        assert_eq!(update.instances.unwrap().state, InstanceState::Current);
        assert_eq!(update.observation.connection(), Connection::Live);
        for _ in 0..5 {
            s.ws.silent().await;
        }
        // Opening it again asks once more. So does a server without the topic.
        s.client.open(Some(key("default", "c1")));
        let join = frame(&mut s.ws, "phx_join").await;
        let payload = json!({"status": "error", "response": {"reason": "unmatched topic"}});
        s.ws.push(json!([join, join, C1, "phx_reply", payload]))
            .await;
        assert!(opened(&s.updates, incompatible).await.reading.is_none());
        s.ws.silent().await;
    })
    .await;
}

#[tokio::test]
async fn a_name_the_server_refuses_is_not_asked_for() {
    bounded(async {
        let mut s = session().await;
        respond(&mut s.ws, "invalid_topic").await;
        opened(&s.updates, ReadingState::BadName).await;
        for _ in 0..5 {
            s.ws.silent().await;
        }
        let odd = json!({
            "project": "default", "name": "odd name", "type": "container",
            "status": "Running", "image": null
        });
        s.ws.push(json!(["2", null, "instances", "upsert", {"v": 1, "instances": [odd]}]))
            .await;
        until(&s.updates, |u| {
            u.instances.as_ref().is_some_and(|i| i.rows.len() == 3)
        })
        .await;
        s.client.open(Some(key("default", "odd name")));
        let shown = opened(&s.updates, ReadingState::BadName).await;
        assert_eq!(shown.key.1, "odd name");
        s.ws.silent().await;
    })
    .await;
}

#[tokio::test]
async fn a_lost_list_leaves_the_reading_alone() {
    bounded(async {
        let mut s = session().await;
        let join = respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        s.ws.push(json!(["2", "2", "instances", "phx_error", {}]))
            .await;
        let lost = InstanceState::NotCurrent(Outdated::Interrupted);
        let update = until(&s.updates, |u| {
            u.instances.as_ref().is_some_and(|i| i.state == lost)
        })
        .await;
        let shown = update.opened.unwrap();
        assert_eq!((shown.state, shown.listed), (LIVE, false));
        snapshot(&mut s.ws, &join).await;
        until(&s.updates, |u| {
            u.opened
                .as_ref()
                .is_some_and(|o| o.state == LIVE && pids(o) == [1])
        })
        .await;
        // Only the list is joined again.
        answer(&mut s.ws, "list").await;
        s.ws.silent().await;
    })
    .await;
}

#[tokio::test]
async fn a_restart_keeps_the_instance_open_and_another_installation_does_not() {
    bounded(async {
        let mut s = session().await;
        respond(&mut s.ws, "snapshot").await;
        opened(&s.updates, LIVE).await;
        // The server stops and removes its publication, then starts again.
        let path = s.home.state.join("server/endpoint.json");
        let published = std::fs::read(&path).unwrap();
        std::fs::rename(&path, path.with_extension("old")).unwrap();
        let update = until(&s.updates, |u| {
            u.observation.connection() == Connection::Missing
        })
        .await;
        assert!(update.opened.unwrap().reading.is_none());
        drop(s.ws);
        std::fs::rename(path.with_extension("old"), &path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), published);
        let mut ws = admit(&s.peer).await;
        answer(&mut ws, "list").await;
        respond(&mut ws, "snapshot").await;
        opened(&s.updates, LIVE).await;

        let (other, listener, tls) = transport::tests::server().await;
        publish(&s.home.state, &other);
        let mut ws = admit(&Peer { listener, tls }).await;
        answer(&mut ws, "list").await;
        let update = live(&s.updates, InstanceState::Current).await;
        assert!(update.opened.is_none());
        ws.silent().await;
    })
    .await;
}

// Process details stay out of everything else.

const MARKER: &str = "MARKER-7f3a";

fn marked() -> Value {
    json!({
        "processes": [{
            "pid": 1, "ppid": 0, "name": MARKER, "state": MARKER,
            "args": [MARKER, format!("--password={MARKER}")], "cwd": format!("/{MARKER}"),
            "started_at": 1, "cpu_s": 0.0, "rss": 0
        }, {
            // A coding agent, with the marker in its script, prompt and folder.
            "pid": 2, "ppid": 1, "name": MARKER, "state": "S",
            "args": [
                "node", "--require", format!("/{MARKER}.js"),
                format!("/{MARKER}/node_modules/@openai/codex/bin/codex.js"),
                MARKER, format!("explain {MARKER}")
            ],
            "cwd": format!("/srv/{MARKER}"), "started_at": 2, "cpu_s": 0.0, "rss": 0
        }],
        "process_count": 2,
        "addresses": [],
        "resources": {
            "cpus": null, "cpu_percent": null, "memory_total": null, "memory_available": null
        }
    })
}

/// Everything an update says in words, and everything it would print.
fn check(update: &Update) {
    let Update {
        observation,
        detail,
        instances,
        opened,
        ..
    } = update;
    let mut said = format!("{observation:?} {detail} {instances:?} {opened:?}");
    if let Some(reading) = opened.as_ref().and_then(|opened| opened.reading.as_ref()) {
        let agents = reading.agents();
        assert_eq!((agents.len(), agents[0].agent), (1, Agent::Codex));
        said += &format!(" {agents:?} {:?}", reading.rows());
    }
    assert!(!said.contains(MARKER), "an update names process data");
}

async fn checked(updates: &Updates, wanted: ReadingState) {
    loop {
        let update = updates.recv().await.unwrap();
        check(&update);
        if update.opened.is_some_and(|o| o.state == wanted) {
            return;
        }
    }
}

/// Every kind of message and failure, with marked process data.
async fn marked_session() {
    let mut s = session().await;
    let mut join = respond(&mut s.ws, "pending").await;
    let good = json!({"v": 1, "snapshot": marked()});
    s.ws.push(json!([join, null, C1, "snapshot", good])).await;
    checked(&s.updates, LIVE).await;
    for (reason, state) in [
        (
            "agent_unavailable",
            ReadingState::NotCurrent(Missing::AgentSilent),
        ),
        (
            "snapshot_too_large",
            ReadingState::NotCurrent(Missing::TooLarge),
        ),
        ("incus_closed", INTERRUPTED),
        ("not_running", WAITING),
        ("no_shell", ReadingState::NoShell),
        // Even a reason is not repeated.
        (MARKER, INTERRUPTED),
    ] {
        unavailable(&mut s.ws, &join, reason).await;
        checked(&s.updates, state).await;
        s.ws.push(json!([join, null, C1, "snapshot", good])).await;
        checked(&s.updates, LIVE).await;
    }
    s.ws.push(json!([join, join, C1, "phx_error", {"reason": MARKER}]))
        .await;
    checked(&s.updates, INTERRUPTED).await;
    let mut bad = vec![json!({"v": 2, "snapshot": marked()})];
    for (process, field) in [
        (0, "pid"),
        (0, "args"),
        (0, "cwd"),
        (0, "name"),
        (1, "args"),
        (1, "cwd"),
    ] {
        let mut payload = good.clone();
        payload["snapshot"]["processes"][process][field] = json!([{ MARKER: MARKER }]);
        bad.push(payload);
    }
    for payload in bad {
        join = respond(&mut s.ws, "pending").await;
        s.ws.push(json!([join, null, C1, "snapshot", payload]))
            .await;
        frame(&mut s.ws, "phx_leave").await;
        checked(&s.updates, ReadingState::NotCurrent(Missing::Incompatible)).await;
        s.client.open(Some(key("default", "c1")));
    }
    // A refusal with a reason of its own, a broken frame and a lost connection.
    join = frame(&mut s.ws, "phx_join").await;
    let refused = json!({"status": "error", "response": {"reason": MARKER}});
    s.ws.push(json!([join, join, C1, "phx_reply", refused]))
        .await;
    checked(&s.updates, INTERRUPTED).await;
    join = respond(&mut s.ws, "pending").await;
    s.ws.push(json!([join, null, C1, "snapshot", good])).await;
    checked(&s.updates, LIVE).await;
    drop(s.ws);
    checked(&s.updates, INTERRUPTED).await;
    let mut ws = admit(&s.peer).await;
    answer(&mut ws, "list").await;
    join = respond(&mut ws, "pending").await;
    ws.push(json!([join, null, C1, "snapshot", good])).await;
    checked(&s.updates, LIVE).await;
    let whole = json!([join, null, C1, "snapshot", good]).to_string();
    ws.offer(whole[..whole.len() - 3].into()).await;
    loop {
        let update = s.updates.recv().await.unwrap();
        check(&update);
        if update.observation.connection() == Connection::Incompatible {
            assert_eq!(update.detail, "Unsupported gateway protocol");
            assert!(update.opened.unwrap().reading.is_none());
            break;
        }
    }
    // The app writes none of it.
    let mut open = vec![
        s.home.state.clone(),
        s.home.account.folder().ancestors().nth(4).unwrap().into(),
    ];
    let mut files = 0;
    while let Some(path) = open.pop() {
        for entry in std::fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                open.push(path);
            } else {
                files += 1;
                let bytes = std::fs::read(&path).unwrap();
                let found = bytes.windows(MARKER.len()).any(|w| w == MARKER.as_bytes());
                assert!(!found, "{}", path.display());
            }
        }
    }
    assert!(files >= 4, "the publication and the identity");
}

#[test]
fn process_details_appear_in_no_message_output_or_file() {
    const CHILD: &str = "OPSMARU_MARKED_SESSION";
    let name = "instance_tests::process_details_appear_in_no_message_output_or_file";
    if std::env::var_os(CHILD).is_some() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(30), marked_session())
                .await
                .expect("gateway event timed out");
        });
        println!("session finished");
        return;
    }
    // In a process of its own, to read all that it prints.
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env(CHILD, "1")
        .env("RUST_LOG", "trace")
        .output()
        .unwrap();
    let printed = [output.stdout, output.stderr].concat();
    let printed = String::from_utf8_lossy(&printed);
    assert!(!printed.contains(MARKER), "the output names process data");
    assert!(output.status.success(), "{printed}");
    assert!(printed.contains("session finished"));
}

/// The largest message with as many processes as Macus lists, as a frame.
fn largest(join: &Value, cpu: f64, agents: usize) -> String {
    let every = 4_096_usize.checked_div(agents).unwrap_or(usize::MAX);
    let program = |pid: usize| match pid.is_multiple_of(every) && pid / every <= agents {
        true => "claude",
        false => "sample-task",
    };
    let frame = |padding: usize| {
        let processes: Vec<_> = (1..=4_096)
            .map(|pid| {
                json!({
                    "pid": pid, "ppid": pid / 2, "name": "sample-task", "state": "S",
                    "args": [program(pid), "--token", "example-one", "x".repeat(padding)],
                    "cwd": "/srv/sample", "started_at": 1_700_000_000 + pid,
                    "cpu_s": cpu, "rss": 1_048_576
                })
            })
            .collect();
        let resources =
            json!({"cpus": 4, "cpu_percent": 1.5, "memory_total": null, "memory_available": null});
        let snapshot = json!({
            "processes": processes, "process_count": 4_096, "addresses": [], "resources": resources
        });
        json!([join, null, C1, "snapshot", {"v": 1, "snapshot": snapshot}]).to_string()
    };
    let room = transport::MESSAGE_LIMIT - frame(0).len();
    let text = frame(room / 4_096);
    assert!((transport::MESSAGE_LIMIT - 8_192..=transport::MESSAGE_LIMIT).contains(&text.len()));
    text
}

/// Half of task 4.2, with the example `processes` of `workspace-ui`. Run it in
/// a release build. The client reads on its own thread. `OPSMARU_AGENTS` is how
/// many of the processes are coding agents.
#[tokio::test]
#[ignore = "takes ten minutes"]
async fn the_largest_readings_for_ten_minutes() {
    let mut s = session().await;
    let join = respond(&mut s.ws, "pending").await;
    let agents = std::env::var("OPSMARU_AGENTS").map_or(0, |n| n.parse().unwrap());
    let frames = [1., 2.].map(|cpu| largest(&join, cpu, agents));
    let start = Instant::now();
    let mut times = vec![];
    for i in 0..300 {
        let due = start + Duration::from_secs(2 * i as u64);
        while let Ok(beat) = tokio::time::timeout_at(due, s.ws.frame()).await {
            assert_eq!(beat[3], "heartbeat");
            let ok = json!({"status": "ok", "response": {}});
            s.ws.push(json!([null, beat[1], "phoenix", "phx_reply", ok]))
                .await;
        }
        let frame = frames[i % 2].clone();
        let cpu = [1., 2.][i % 2];
        let sent = Instant::now();
        // From before the first byte is sent until the reading arrives.
        let receive = until(&s.updates, |u| {
            let reading = u.opened.as_ref().and_then(|o| o.reading.as_ref());
            reading.is_some_and(|r| r.rows()[0].process.cpu_seconds == cpu)
        });
        let (_, update) = tokio::join!(s.ws.offer(frame), receive);
        times.push(sent.elapsed());
        let reading = update.opened.unwrap().reading.unwrap();
        assert_eq!(reading.rows().len(), 4_096);
        assert_eq!(reading.agents().len(), agents);
        if i % 30 == 29 {
            println!("{} s: {} MiB", start.elapsed().as_secs(), resident());
        }
    }
    times.sort();
    println!("median {:?}, longest {:?}", times[150], times[299]);
    assert!(times[299] < Duration::from_millis(500));
}

/// The memory of this process in MiB.
fn resident() -> u64 {
    let output = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    let kib = String::from_utf8(output.stdout).unwrap();
    kib.trim().parse::<u64>().unwrap() / 1_024
}
