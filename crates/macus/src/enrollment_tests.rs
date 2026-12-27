use super::*;
use crate::{
    Client,
    instances_tests::{
        Home, admit, admit_with_certificate, answer, bounded, home, live, shown, state,
    },
    tests::{Peer, Stream, presented, publish, until},
};
use observation::{Connection, InstanceState, Page, Update};
use serde_json::json;
use std::{os::unix::fs::OpenOptionsExt, sync::Mutex};

const ID: &str = "0123456789abcdef";
const SECRET: &str = "a synthetic secret";

/// For tests that never ask to connect.
pub(crate) fn unused() -> Tokens {
    Tokens {
        issue: Arc::new(|_| unreachable!("no token was asked for")),
        revoke: Arc::new(|_, _| unreachable!("no token was issued")),
    }
}

fn token(fingerprint: &str) -> String {
    STANDARD.encode(format!(
        r#"{{"client_name":"Macus.app","fingerprint":"{fingerprint}","secret":"{SECRET}"}}"#
    ))
}

/// Stands in for the bundled helper. Like it, reads the publication itself.
#[derive(Clone, Default)]
struct Helper {
    calls: Arc<Mutex<Vec<String>>>,
    /// Fail instead of issuing a token.
    refuse: Option<ConnectFailure>,
    /// Do not answer until this is set.
    held: Option<Arc<tokio::sync::Notify>>,
    output: Arc<Mutex<Option<PathBuf>>>,
}

impl Helper {
    fn tokens(&self) -> Tokens {
        let issuer = self.clone();
        let revoker = self.clone();
        Tokens {
            issue: Arc::new(move |request| {
                let helper = issuer.clone();
                Box::pin(async move {
                    helper.record("issue", &request.state, &request.fingerprint);
                    *helper.output.lock().unwrap() = Some(request.output.clone());
                    if let Some(held) = &helper.held {
                        held.notified().await;
                    }
                    if let Some(why) = helper.refuse {
                        return Err(why);
                    }
                    let endpoint = crate::discovery::discover(&request.state).ok().unwrap();
                    let text = format!("{}\n", token(&endpoint.fingerprint));
                    let mut options = std::fs::File::options();
                    let file = options.write(true).create_new(true).mode(0o600);
                    let mut file = file.open(&request.output).unwrap();
                    std::io::Write::write_all(&mut file, text.as_bytes()).unwrap();
                    Ok(ID.into())
                })
            }),
            revoke: Arc::new(move |state, id| {
                let helper = revoker.clone();
                Box::pin(async move { helper.record("revoke", &state, &id) })
            }),
        }
    }
    fn record(&self, what: &str, state: &std::path::Path, value: &str) {
        let call = format!("{what} {} {value}", state.display());
        self.calls.lock().unwrap().push(call);
    }
    async fn revoked(&self) {
        while self.calls.lock().unwrap().len() < 2 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
    /// The names of the calls so far, and that no token file remains.
    fn calls(&self) -> Vec<String> {
        if let Some(output) = &*self.output.lock().unwrap() {
            assert!(!output.exists());
        }
        let calls = self.calls.lock().unwrap();
        let name = |call: &String| call.split(' ').next().unwrap().to_owned();
        calls.iter().map(name).collect()
    }
}

/// Read the whole enrollment request.
async fn request(stream: &mut Stream) -> (String, String) {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(stream.read_u8().await.unwrap());
    }
    let head = String::from_utf8(head).unwrap();
    let length = head
        .lines()
        .find_map(|line| line.strip_prefix("Content-Length: "))
        .unwrap();
    let mut body = vec![0; length.parse().unwrap()];
    stream.read_exact(&mut body).await.unwrap();
    (head, String::from_utf8(body).unwrap())
}

async fn respond(mut stream: Stream, status: u16) {
    let text = format!(
        "HTTP/1.1 {status} Answer\r\nLocation: /elsewhere\r\nContent-Length: 2\r\n\r\n{{}}"
    );
    stream.write_all(text.as_bytes()).await.unwrap();
    let _ = stream.shutdown().await;
}

/// Answer a request for the live channel without one.
pub(crate) async fn refuse_upgrade(peer: &Peer, status: u16) {
    let mut stream = peer.stream().await;
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(stream.read_u8().await.unwrap());
    }
    respond(stream, status).await;
}

/// Open the page in an app that was never connected.
async fn unconnected(
    home: &Home,
    peer: &Peer,
    helper: &Helper,
) -> (
    Client,
    async_channel::Receiver<Update>,
    crate::tests::Served,
) {
    let (client, updates) = home.launch_with(helper.tokens());
    client.window(true, Page::Instances);
    let (ws, certificate) = admit_with_certificate(peer).await;
    assert_eq!(certificate, None);
    live(&updates, InstanceState::NotConnected).await;
    (client, updates, ws)
}

/// No connection is made for a while.
async fn no_connection(peer: &Peer) {
    let next = timeout(Duration::from_millis(400), peer.listener.accept()).await;
    assert!(next.is_err());
}

#[tokio::test]
async fn one_click_enrolls_once_and_lists_instances() {
    bounded(async {
        let (home, peer) = home().await;
        let helper = Helper::default();
        let (client, updates, mut ws) = unconnected(&home, &peer, &helper).await;
        // Opening the app and its pages creates and sends nothing.
        for page in [Page::Overview, Page::Instances] {
            client.window(true, page);
        }
        ws.silent().await;
        assert!(helper.calls().is_empty());
        assert!(!home.account.folder().exists());
        assert!(!client.enrolled());

        client.connect();
        client.connect();
        let mut stream = peer.stream().await;
        client.connect();
        let identity = home.account.store.load().ok().unwrap();
        assert_eq!(presented(&stream), Some(identity.fingerprint()));
        let (head, body) = request(&mut stream).await;
        let endpoint = crate::discovery::discover(&home.state).ok().unwrap();
        assert_eq!(
            head,
            format!(
                "POST /1.0/certificates HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                endpoint.authority(),
                body.len()
            )
        );
        let body: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            body,
            serde_json::json!({"type": "client", "trust_token": token(&endpoint.fingerprint)})
        );
        // The token's file is gone before Macus has even answered.
        assert_eq!(helper.calls(), ["issue"]);
        ws.silent().await;
        respond(stream, 200).await;

        let (mut ws, certificate) = admit_with_certificate(&peer).await;
        assert_eq!(certificate, Some(identity.fingerprint()));
        assert!(client.enrolled());
        answer(&mut ws, "list").await;
        // The planned reconnect never looks like a lost connection, and the
        // owner sees only progress until the list arrives.
        let secrets = [token(&endpoint.fingerprint), SECRET.into(), endpoint.token.clone()];
        loop {
            let update = updates.recv().await.unwrap();
            let Update { observation, detail, instances, .. } = &update;
            let text = format!("{observation:?} {detail} {instances:?}");
            assert!(secrets.iter().all(|secret| !text.contains(secret)));
            assert_eq!(update.observation.connection(), Connection::Live);
            match update.instances.unwrap().state {
                InstanceState::Current => break,
                state => assert_eq!(state, InstanceState::Connecting),
            }
        }
        assert_eq!(helper.calls(), ["issue"], "a used token is not revoked");
        let state = home.state.display();
        assert_eq!(
            *helper.calls.lock().unwrap(),
            [format!("issue {state} {}", identity.fingerprint())]
        );
        // A late click finds nothing to do.
        client.connect();
        ws.silent().await;
        assert_eq!(helper.calls(), ["issue"]);
    })
    .await;
}

#[tokio::test]
async fn a_stored_identity_is_used_without_asking() {
    bounded(async {
        let (home, peer) = home().await;
        let identity = home.account.store.load_or_create().ok().unwrap();
        let (client, updates) = home.launch_with(unused());
        client.window(true, Page::Instances);
        for _ in 0..2 {
            let (mut ws, certificate) = admit_with_certificate(&peer).await;
            assert_eq!(certificate, Some(identity.fingerprint()));
            answer(&mut ws, "list").await;
            live(&updates, InstanceState::Current).await;
        }
    })
    .await;
}

#[tokio::test]
async fn a_refusal_is_reported_and_not_repeated() {
    bounded(async {
        let (home, peer) = home().await;
        let helper = Helper::default();
        let (client, updates, mut ws) = unconnected(&home, &peer, &helper).await;
        for (i, status) in [403, 400, 302, 500, 503].into_iter().enumerate() {
            client.connect();
            let mut stream = peer.stream().await;
            request(&mut stream).await;
            respond(stream, status).await;
            let failed = InstanceState::Failed(ConnectFailure::Refused);
            let update = shown(&updates, state(failed)).await;
            assert_eq!(update.observation.connection(), Connection::Live);
            assert_eq!(helper.calls(), ["issue", "revoke"].repeat(i + 1));
        }
        assert!(helper.calls.lock().unwrap()[1].ends_with(ID));
        // The first connection still serves Overview. Nothing else is asked.
        no_connection(&peer).await;
        ws.silent().await;
    })
    .await;
}

/// Macus answers 409 for a certificate it trusts with workloads and for one
/// it trusts for Docker only. The next join tells them apart.
#[tokio::test]
async fn a_known_certificate_is_checked_by_joining() {
    for (reply, expected) in [
        ("list", InstanceState::Current),
        (
            "unauthorized",
            InstanceState::Failed(ConnectFailure::DockerOnly),
        ),
    ] {
        bounded(async {
            let (home, peer) = home().await;
            let helper = Helper::default();
            let (client, updates, _ws) = unconnected(&home, &peer, &helper).await;
            client.connect();
            let mut stream = peer.stream().await;
            request(&mut stream).await;
            respond(stream, 409).await;
            let mut ws = admit(&peer).await;
            answer(&mut ws, reply).await;
            shown(&updates, state(expected)).await;
            assert_eq!(helper.calls(), ["issue", "revoke"]);
            no_connection(&peer).await;
        })
        .await;
    }
}

#[tokio::test]
async fn a_lost_reply_is_settled_by_the_next_join() {
    for (silent, reply, expected) in [
        (false, "list", InstanceState::Current),
        (
            false,
            "unauthorized",
            InstanceState::Failed(ConnectFailure::Refused),
        ),
        (true, "list", InstanceState::Current),
    ] {
        bounded(async {
            let (home, peer) = home().await;
            let helper = Helper::default();
            let (client, updates, _ws) = unconnected(&home, &peer, &helper).await;
            client.connect();
            let mut stream = peer.stream().await;
            request(&mut stream).await;
            // Either the connection ends or no answer ever comes.
            let _open = silent.then_some(stream);
            let mut ws = admit(&peer).await;
            assert_eq!(helper.calls(), ["issue", "revoke"]);
            answer(&mut ws, reply).await;
            shown(&updates, state(expected)).await;
            assert_eq!(helper.calls(), ["issue", "revoke"]);
            no_connection(&peer).await;
        })
        .await;
    }
}

#[tokio::test]
async fn the_owner_reads_why_no_token_was_issued() {
    use ConnectFailure::*;
    for why in [NotPackaged, HelperOutdated, Refused] {
        bounded(async {
            let (home, peer) = home().await;
            let helper = Helper {
                refuse: Some(why),
                ..Default::default()
            };
            let (client, updates, mut ws) = unconnected(&home, &peer, &helper).await;
            client.connect();
            let update = shown(&updates, state(InstanceState::Failed(why))).await;
            assert_eq!(update.observation.connection(), Connection::Live);
            assert_eq!(helper.calls(), ["issue"]);
            no_connection(&peer).await;
            ws.silent().await;
        })
        .await;
    }
}

#[tokio::test]
async fn an_unsafe_identity_is_explained_and_never_presented() {
    bounded(async {
        let (home, peer) = home().await;
        let helper = Helper::default();
        let (client, updates, mut ws) = unconnected(&home, &peer, &helper).await;
        // It turns unsafe after the page opened, so only the click can
        // explain it. The attempt ends too soon to wait for its progress.
        assert!(home.account.store.load_or_create().is_ok());
        let key = home.account.folder().join("client.key");
        std::fs::remove_file(&key).unwrap();
        client.connect();
        let failed = InstanceState::Failed(ConnectFailure::Identity);
        live(&updates, failed).await;
        ws.silent().await;
        no_connection(&peer).await;

        // An app that starts with it explains it without a click.
        drop((client, updates, ws));
        let (client, updates) = home.launch_with(helper.tokens());
        client.window(true, Page::Instances);
        let (mut ws, certificate) = admit_with_certificate(&peer).await;
        assert_eq!(certificate, None);
        live(&updates, failed).await;
        ws.silent().await;
        assert!(helper.calls().is_empty());
        assert!(!key.exists());
    })
    .await;
}

#[tokio::test]
async fn the_token_never_reaches_another_server() {
    bounded(async {
        let (home, peer) = home().await;
        let helper = Helper::default();
        let mut endpoint = crate::discovery::discover(&home.state).ok().unwrap();
        endpoint.fingerprint = "00".repeat(32);
        publish(&home.state, &endpoint);
        let (_cancel, cancelled) = oneshot::channel();
        let store = home.account.store.clone();
        let attempt = attempt(
            store,
            helper.tokens(),
            home.state.clone(),
            endpoint,
            cancelled,
        );
        let refused = async {
            let (tcp, _) = peer.listener.accept().await.unwrap();
            assert!(peer.tls.accept(tcp).await.is_err());
        };
        let (answer, ()) = tokio::join!(attempt, refused);
        assert_eq!(answer, Answer::Failed(ConnectFailure::Refused));
        assert_eq!(helper.calls(), ["issue", "revoke"]);
    })
    .await;
}

/// The helper read a newer publication than the one the owner clicked for.
#[tokio::test]
async fn a_token_for_another_server_is_not_sent() {
    bounded(async {
        let (home, peer) = home().await;
        let helper = Helper::default();
        let endpoint = crate::discovery::discover(&home.state).ok().unwrap();
        let mut newer = endpoint.clone();
        newer.fingerprint = "00".repeat(32);
        publish(&home.state, &newer);
        let (_cancel, cancelled) = oneshot::channel();
        let store = home.account.store.clone();
        let state = home.state.clone();
        let answer = attempt(store, helper.tokens(), state, endpoint, cancelled).await;
        assert_eq!(answer, Answer::Failed(ConnectFailure::Refused));
        assert_eq!(helper.calls(), ["issue", "revoke"]);
        no_connection(&peer).await;
    })
    .await;
}

#[tokio::test]
async fn another_installation_cancels_the_attempt() {
    // While the helper works, and after the request was sent.
    for sent in [false, true] {
        bounded(async {
            let (home, peer) = home().await;
            let held = Arc::new(tokio::sync::Notify::new());
            let helper = Helper {
                held: (!sent).then(|| held.clone()),
                ..Default::default()
            };
            let (client, updates, _ws) = unconnected(&home, &peer, &helper).await;
            client.connect();
            shown(&updates, state(InstanceState::Connecting)).await;
            let mut stream = None;
            if sent {
                let mut open = peer.stream().await;
                request(&mut open).await;
                stream = Some(open);
            } else {
                while helper.calls().is_empty() {
                    tokio::task::yield_now().await;
                }
            }

            let (endpoint, listener, tls) = crate::transport::tests::server().await;
            publish(&home.state, &endpoint);
            let other = Peer { listener, tls };
            let mut ws = admit(&other).await;
            if let Some(stream) = stream {
                // A late success for the old installation changes nothing.
                let _ = timeout(Duration::from_millis(200), respond(stream, 200)).await;
            }
            answer(&mut ws, "unauthorized").await;
            live(&updates, InstanceState::NotConnected).await;
            // A helper still at work finishes, and its token is withdrawn.
            held.notify_one();
            helper.revoked().await;
            assert_eq!(helper.calls(), ["issue", "revoke"]);
            no_connection(&other).await;
            no_connection(&peer).await;
        })
        .await;
    }
}

#[tokio::test]
async fn a_removed_certificate_clears_the_list_and_waits_for_the_owner() {
    bounded(async {
        let (home, peer) = home().await;
        assert!(home.account.store.load_or_create().is_ok());
        let helper = Helper::default();
        let (client, updates) = home.launch_with(helper.tokens());
        client.window(true, Page::Instances);
        let mut ws = admit(&peer).await;
        answer(&mut ws, "list").await;
        live(&updates, InstanceState::Current).await;

        ws.close().await;
        let mut ws = admit(&peer).await;
        answer(&mut ws, "unauthorized").await;
        let update = live(&updates, InstanceState::Removed).await;
        assert!(update.instances.unwrap().rows.is_empty());
        ws.silent().await;
        no_connection(&peer).await;
        assert!(helper.calls().is_empty(), "nothing enrolls again by itself");

        // Only the owner does.
        client.connect();
        let mut stream = peer.stream().await;
        request(&mut stream).await;
        respond(stream, 200).await;
        let mut ws = admit(&peer).await;
        answer(&mut ws, "list").await;
        live(&updates, InstanceState::Current).await;
        assert_eq!(helper.calls(), ["issue"]);
    })
    .await;
}

#[tokio::test]
async fn a_removal_is_noticed_on_another_page_and_after_a_hidden_window() {
    // Every page has the list.
    bounded(async {
        let (home, peer) = home().await;
        assert!(home.account.store.load_or_create().is_ok());
        let (client, updates) = home.launch_with(unused());
        client.window(true, Page::Overview);
        let mut ws = admit(&peer).await;
        answer(&mut ws, "list").await;
        live(&updates, InstanceState::Current).await;
        ws.close().await;
        let mut ws = admit(&peer).await;
        answer(&mut ws, "unauthorized").await;
        let update = live(&updates, InstanceState::Removed).await;
        assert!(update.instances.unwrap().rows.is_empty());
    })
    .await;
    bounded(async {
        let (home, peer) = home().await;
        assert!(home.account.store.load_or_create().is_ok());
        let (client, updates) = home.launch_with(unused());
        client.window(true, Page::Instances);
        let mut ws = admit(&peer).await;
        answer(&mut ws, "list").await;
        live(&updates, InstanceState::Current).await;
        client.menu(true);
        client.window(false, Page::Instances);
        assert_eq!(ws.frame().await[3], "phx_leave");

        ws.close().await;
        until(&updates, Connection::Stale).await;
        let mut ws = admit(&peer).await;
        until(&updates, Connection::Live).await;
        ws.silent().await;
        client.window(true, Page::Instances);
        answer(&mut ws, "unauthorized").await;
        live(&updates, InstanceState::Removed).await;
    })
    .await;
}

#[tokio::test]
async fn settings_keeps_the_status_and_reads_no_list() {
    bounded(async {
        let (home, peer) = home().await;
        assert!(home.account.store.load_or_create().is_ok());
        let (client, updates) = home.launch_with(unused());
        // Nobody looks, so nothing connects.
        no_connection(&peer).await;
        client.settings(true);
        let mut ws = admit(&peer).await;
        until(&updates, Connection::Live).await;
        ws.silent().await;
        // The main window has the list, and only as long as it shows.
        client.window(true, Page::Overview);
        answer(&mut ws, "list").await;
        live(&updates, InstanceState::Current).await;
        client.window(false, Page::Overview);
        assert_eq!(ws.frame().await[3], "phx_leave");
        ws.silent().await;
        // Without any window the connection ends.
        client.settings(false);
        assert_eq!(ws.frame().await[3], "phx_leave");
        assert_eq!(ws.next().await, None);
        no_connection(&peer).await;
    })
    .await;
}

#[tokio::test]
async fn an_observer_that_ends_still_revokes_the_token() {
    for sent in [false, true] {
        bounded(async {
            let (home, peer) = home().await;
            let held = Arc::new(tokio::sync::Notify::new());
            let helper = Helper {
                held: (!sent).then(|| held.clone()),
                ..Default::default()
            };
            let (client, updates, _ws) = unconnected(&home, &peer, &helper).await;
            client.connect();
            shown(&updates, state(InstanceState::Connecting)).await;
            let mut stream = None;
            if sent {
                let mut open = peer.stream().await;
                request(&mut open).await;
                stream = Some(open);
            } else {
                while helper.calls().is_empty() {
                    tokio::task::yield_now().await;
                }
            }
            drop(client);
            held.notify_one();
            helper.revoked().await;
            assert_eq!(helper.calls(), ["issue", "revoke"]);
            drop(stream);
        })
        .await;
    }
}

/// The page was closed before the answer, so no join used it. A removal much
/// later is a removal, whatever the answer was.
#[tokio::test]
async fn an_old_answer_does_not_explain_a_later_removal() {
    for (status, expected) in [
        (200, InstanceState::Removed),
        (409, InstanceState::NotConnected),
    ] {
        bounded(async {
            let (home, peer) = home().await;
            let helper = Helper::default();
            let (client, updates, _ws) = unconnected(&home, &peer, &helper).await;
            client.connect();
            let mut stream = peer.stream().await;
            request(&mut stream).await;
            client.window(true, Page::Overview);
            respond(stream, status).await;
            let ws = admit(&peer).await;
            until(&updates, Connection::Live).await;
            ws.close().await;
            let mut ws = admit(&peer).await;
            client.window(true, Page::Instances);
            answer(&mut ws, "unauthorized").await;
            live(&updates, expected).await;
        })
        .await;
    }
}

#[tokio::test]
async fn a_failure_stays_explained_after_a_reconnect() {
    bounded(async {
        let (home, peer) = home().await;
        let helper = Helper::default();
        let (client, updates, _ws) = unconnected(&home, &peer, &helper).await;
        client.connect();
        let mut stream = peer.stream().await;
        request(&mut stream).await;
        respond(stream, 409).await;
        let docker = InstanceState::Failed(ConnectFailure::DockerOnly);
        let mut ws = admit(&peer).await;
        answer(&mut ws, "unauthorized").await;
        live(&updates, docker).await;
        // Lost without a close, as when the server restarts.
        drop(ws);
        until(&updates, Connection::Stale).await;
        let mut ws = admit(&peer).await;
        until(&updates, Connection::Live).await;
        answer(&mut ws, "unauthorized").await;
        // The reason does not change, so only a later frame shows that the
        // client has read the refusal.
        let reason = json!({"v": 1, "reason": "runtime_unavailable"});
        ws.push(json!(["1", null, "runtime", "unavailable", reason]))
            .await;
        until(&updates, Connection::Stale).await;
        while updates.try_recv().is_ok() {}
        client.menu(true);
        client.window(false, Page::Instances);
        client.window(true, Page::Instances);
        ws.silent().await;
        shown(&updates, state(docker)).await;
        // The owner removed the Docker entry. The reason is gone with it.
        ws.close().await;
        let mut ws = admit(&peer).await;
        answer(&mut ws, "unauthorized").await;
        live(&updates, InstanceState::NotConnected).await;
    })
    .await;
}

/// Without an identity, only the version stands in the way.
#[tokio::test]
async fn an_outdated_macus_cannot_be_connected_to() {
    bounded(async {
        let (home, peer) = home().await;
        let (client, updates) = home.launch_with(unused());
        client.window(true, Page::Instances);
        refuse_upgrade(&peer, 404).await;
        until(&updates, Connection::Outdated).await;
        client.connect();
        no_connection(&peer).await;
        assert!(!home.account.folder().exists());
    })
    .await;
}

/// Macus was replaced by a version without the live channel meanwhile.
#[tokio::test]
async fn an_outdated_macus_is_not_enrolled_with() {
    bounded(async {
        let (home, peer) = home().await;
        let held = Arc::new(tokio::sync::Notify::new());
        let helper = Helper {
            held: Some(held.clone()),
            ..Default::default()
        };
        let (client, updates, ws) = unconnected(&home, &peer, &helper).await;
        client.connect();
        while helper.calls().is_empty() {
            tokio::task::yield_now().await;
        }
        drop(ws);
        refuse_upgrade(&peer, 404).await;
        until(&updates, Connection::Outdated).await;
        held.notify_one();
        helper.revoked().await;
        assert_eq!(helper.calls(), ["issue", "revoke"]);
        client.connect();
        no_connection(&peer).await;
        assert_eq!(helper.calls(), ["issue", "revoke"]);
    })
    .await;
}

#[tokio::test]
async fn a_click_counts_even_if_the_page_closes_at_once() {
    bounded(async {
        let (home, peer) = home().await;
        let helper = Helper::default();
        let (client, _updates, _ws) = unconnected(&home, &peer, &helper).await;
        client.connect();
        client.window(true, Page::Overview);
        let mut stream = peer.stream().await;
        request(&mut stream).await;
        assert_eq!(helper.calls(), ["issue"]);
    })
    .await;
}

#[tokio::test]
async fn losing_both_credentials_denies_access() {
    bounded(async {
        let (home, peer) = home().await;
        assert!(home.account.store.load_or_create().is_ok());
        let (client, updates) = home.launch_with(unused());
        client.window(true, Page::Instances);
        let mut ws = admit(&peer).await;
        answer(&mut ws, "list").await;
        live(&updates, InstanceState::Current).await;
        ws.close().await;
        refuse_upgrade(&peer, 403).await;
        let update = until(&updates, Connection::Denied).await;
        assert!(update.observation.snapshot().is_none());
        no_connection(&peer).await;
    })
    .await;
}

/// A server that keeps closing is asked again ever more slowly, even if it
/// answers each time.
#[tokio::test]
async fn repeated_closes_do_not_become_a_loop() {
    bounded(async {
        let (home, peer) = home().await;
        assert!(home.account.store.load_or_create().is_ok());
        let (client, _updates) = home.launch_with(unused());
        client.window(true, Page::Overview);
        for wait in [0, 0, 1, 2] {
            let started = tokio::time::Instant::now();
            let ws = admit(&peer).await;
            assert!(started.elapsed() >= Duration::from_millis(wait * 900));
            ws.close().await;
        }
    })
    .await;
}

#[test]
fn close_delays_double_until_thirty_seconds() {
    let delays = [0, 1, 2, 3, 4, 5, 6, 7, 100].map(|n| crate::closed_delay(n).as_secs());
    assert_eq!(delays, [0, 1, 2, 4, 8, 16, 30, 30, 30]);
}

#[test]
fn only_a_final_status_says_what_happened() {
    assert_eq!(status(b"HTTP/1.1 200 OK\r\n"), Some(200));
    assert_eq!(status(b"HTTP/1.1 409\r\n"), Some(409));
    for line in [
        &b"HTTP/1.1 100 Continue\r\n"[..],
        b"HTTP/1.1 0200 OK\r\n",
        b"HTTP/1.1 999 Odd\r\n",
        b"HTTP/2 200\r\n",
        b"HTTP/1.1\r\n",
        b"\xff\r\n",
        b"\r\n",
    ] {
        assert_eq!(status(line), None);
    }
}
