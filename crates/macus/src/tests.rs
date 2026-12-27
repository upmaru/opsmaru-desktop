use super::*;
use observation::{Connection, InstanceState, Stale};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, time::SystemTime};
use tokio_tungstenite::tungstenite::{
    handshake::server::{Request, Response},
    protocol::CloseFrame,
};

pub(crate) fn publish(root: &Path, endpoint: &Endpoint) {
    let server = root.join("server");
    fs::create_dir_all(&server).unwrap();
    fs::set_permissions(&server, fs::Permissions::from_mode(0o700)).unwrap();
    for (name,text) in [
        ("local-cli.token",format!("{}\n",endpoint.token)),
        ("endpoint.json",json!({"url":endpoint.url.as_str(),"schema_version":1,"certificate_fingerprint":endpoint.fingerprint}).to_string())
    ]{
        // At once, so that no reader finds half a file.
        let part=server.join("part");
        fs::write(&part,text).unwrap();
        fs::set_permissions(&part,fs::Permissions::from_mode(0o600)).unwrap();
        fs::rename(&part,server.join(name)).unwrap();
    }
}

pub(crate) async fn until(
    updates: &async_channel::Receiver<Update>,
    connection: Connection,
) -> Update {
    loop {
        let update = updates.recv().await.unwrap();
        if update.observation.connection() == connection {
            return update;
        }
    }
}

/// The server's side of the loopback listener.
pub(crate) struct Peer {
    pub listener: tokio::net::TcpListener,
    pub tls: tokio_rustls::TlsAcceptor,
}

pub(crate) type Stream = tokio_rustls::server::TlsStream<tokio::net::TcpStream>;

/// The SHA-256 of the certificate the client presented.
pub(crate) fn presented(stream: &Stream) -> Option<String> {
    use sha2::Digest;
    let certificates = stream.get_ref().1.peer_certificates()?;
    Some(hex::encode(sha2::Sha256::digest(&certificates[0])))
}

impl Peer {
    pub async fn stream(&self) -> Stream {
        let (tcp, _) = self.listener.accept().await.unwrap();
        self.tls.accept(tcp).await.unwrap()
    }
    pub async fn accept_with_certificate(&self) -> (Served, Option<String>) {
        let stream = self.stream().await;
        let certificate = presented(&stream);
        let accept = |_: &Request, mut reply: Response| {
            reply
                .headers_mut()
                .insert("Sec-WebSocket-Protocol", "phoenix".parse().unwrap());
            Ok(reply)
        };
        let served = tokio_tungstenite::accept_hdr_async(stream, accept).await;
        (Served(served.unwrap()), certificate)
    }
}

pub(crate) struct Served(tokio_tungstenite::WebSocketStream<Stream>);

impl Served {
    pub fn new(socket: tokio_tungstenite::WebSocketStream<Stream>) -> Self {
        Self(socket)
    }
    /// The next frame, or `None` at the end of the session.
    pub async fn next(&mut self) -> Option<Value> {
        let text = self.0.next().await?.ok()?.into_text().ok()?;
        serde_json::from_str(&text).ok()
    }
    pub async fn frame(&mut self) -> Value {
        let frame = self.0.next().await.unwrap().unwrap();
        serde_json::from_str(frame.to_text().unwrap()).unwrap()
    }
    pub async fn push(&mut self, frame: Value) {
        self.0.send(Message::text(frame.to_string())).await.unwrap();
    }
    /// Send a message that the client may refuse before its end.
    pub async fn offer(&mut self, text: String) {
        let _ = self.0.send(Message::text(text)).await;
    }
    /// End the session as the server does when a credential is removed.
    pub async fn close(mut self) {
        let frame = CloseFrame {
            code: CloseCode::Normal,
            reason: "".into(),
        };
        self.0.close(Some(frame)).await.unwrap();
        while let Some(Ok(_)) = self.0.next().await {}
    }
    /// The client sends nothing for a while.
    pub async fn silent(&mut self) {
        let sent = timeout(Duration::from_millis(300), self.0.next()).await;
        assert!(sent.is_err(), "{sent:?}");
    }
}

#[test]
fn transient_delays_double_until_thirty_seconds() {
    let mut delay = 1;
    assert_eq!(
        std::array::from_fn::<_, 8, _>(|_| backoff(&mut delay).as_secs()),
        [1, 2, 4, 8, 16, 30, 30, 30]
    );
}

#[tokio::test]
async fn delayed_publication_shared_visibility_and_revocation() {
    timeout(Duration::from_secs(15), exercise_session())
        .await
        .expect("gateway event timed out");
}

async fn exercise_session() {
    let (endpoint, listener, tls) = transport::tests::server().await;
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().canonicalize().unwrap().join("selected");
    let account = identity::tests::Account::new();
    let tokens = enrollment::tests::unused();
    let (client, updates) = launch(Ok(state.clone()), account.store.clone(), tokens);
    assert_eq!(client.selection(), Some(state.as_path()));
    client.window(true, Page::Overview);
    until(&updates, Connection::Missing).await;
    assert!(!state.exists());
    publish(&state, &endpoint);
    for attempt in 0..3 {
        let (tcp, _) = listener.accept().await.unwrap();
        let stream = tls.accept(tcp).await.unwrap();
        let mut ws =
            tokio_tungstenite::accept_hdr_async(stream, |_: &Request, mut reply: Response| {
                reply
                    .headers_mut()
                    .insert("Sec-WebSocket-Protocol", "phoenix".parse().unwrap());
                Ok(reply)
            })
            .await
            .unwrap();
        let frame = ws.next().await.unwrap().unwrap();
        let join: Value = serde_json::from_str(frame.to_text().unwrap()).unwrap();
        assert_eq!(join, json!(["1", "1", "runtime", "phx_join", {}]));
        let snapshot = json!({"v":1,"status":{"state":"ready","ready":true,"incus_access":"closed","operation":"upgrade","phase":"verifying"},"incus":{"state":"closed"}});
        ws.send(Message::text(
            json!(["1","1","runtime","phx_reply",{"status":"ok","response":snapshot}]).to_string(),
        ))
        .await
        .unwrap();
        let update = until(&updates, Connection::Live).await;
        assert!(update.detail.contains("Upgrade · verifying"));
        assert!(update.detail.contains("Resources unavailable"));
        if attempt == 0 {
            // Lose the transport without an authenticated close. A fresh
            // socket and join must follow the bounded retry delay.
            drop(ws);
            until(&updates, Connection::Stale).await;
            continue;
        }
        if attempt == 1 {
            client.menu(true);
            client.window(false, Page::Overview);
            // An update still reaches the menu. No second runtime join.
            ws.send(Message::text(
                json!(["1",null,"runtime","unavailable",{"v":1,"reason":"runtime_unavailable"}])
                    .to_string(),
            ))
            .await
            .unwrap();
            until(&updates, Connection::Stale).await;
            client.menu(false);
            let frame = ws.next().await.unwrap().unwrap();
            let leave: Value = serde_json::from_str(frame.to_text().unwrap()).unwrap();
            assert_eq!(leave, json!(["1", "2", "runtime", "phx_leave", {}]));
            client.window(true, Page::History);
        } else {
            let frame = ws.next().await.unwrap().unwrap();
            let join: Value = serde_json::from_str(frame.to_text().unwrap()).unwrap();
            assert_eq!(join, json!(["2", "2", "access", "phx_join", {}]));
            ws.send(Message::text(json!(["2","2","access","phx_reply",{"status":"error","response":{"reason":"unauthorized"}}]).to_string())).await.unwrap();
            loop {
                let update = updates.recv().await.unwrap();
                if update.access.is_some_and(|a| {
                    a.source == observation::AccessSource::Denied && a.rows.is_empty()
                }) {
                    break;
                }
            }
            ws.close(Some(CloseFrame {
                code: CloseCode::Normal,
                reason: "".into(),
            }))
            .await
            .unwrap();
            let update = until(&updates, Connection::Denied).await;
            assert!(update.observation.snapshot().is_none() && update.access.is_none());
            fs::remove_file(state.join("server/endpoint.json")).unwrap();
            let removed = until(&updates, Connection::Missing).await;
            assert!(removed.access.is_none());
            publish(&state, &endpoint);
            until(&updates, Connection::Denied).await;
            client.window(false, Page::Overview);
            client.window(true, Page::History);
            assert!(
                timeout(Duration::from_millis(1200), listener.accept())
                    .await
                    .is_err()
            );
        }
    }
}

/// Nothing connects for a while.
async fn no_attempt(peer: &Peer) {
    let next = timeout(Duration::from_millis(400), peer.listener.accept()).await;
    assert!(next.is_err(), "another attempt");
}

#[tokio::test]
async fn ten_presses_of_try_again_make_one_attempt_at_a_time() {
    use crate::instances_tests::{admit, answer, bounded, home};
    bounded(async {
        let (home, peer) = home().await;
        assert!(home.account.store.load_or_create().is_ok());
        let (client, updates) = home.launch_with(enrollment::tests::unused());
        client.window(true, Page::Overview);
        // Three failures, so that the next wait is 4 seconds.
        for _ in 0..3 {
            drop(peer.listener.accept().await.unwrap());
        }
        no_attempt(&peer).await;
        let pressed = Instant::now();
        let press = || (0..10).for_each(|_| client.try_again());
        press();
        let held = peer.listener.accept().await.unwrap();
        assert!(pressed.elapsed() < Duration::from_secs(1));
        // It is under way, so more presses start no other one.
        press();
        no_attempt(&peer).await;
        // Its failure is waited for as after the first one.
        drop(held);
        let failed = Instant::now();
        let mut ws = admit(&peer).await;
        assert!(failed.elapsed() >= Duration::from_millis(900));
        until(&updates, Connection::Live).await;
        answer(&mut ws, "list").await;
        // With a connection there is nothing to try, and none out of sight.
        press();
        ws.silent().await;
        no_attempt(&peer).await;
        client.window(false, Page::Overview);
        press();
        no_attempt(&peer).await;
    })
    .await;
}

#[tokio::test]
async fn try_again_does_not_repeat_what_was_refused() {
    use crate::{
        enrollment::tests::refuse_upgrade,
        instances_tests::{bounded, home},
    };
    for (status, state) in [(403, Connection::Denied), (404, Connection::Outdated)] {
        bounded(async {
            let (home, peer) = home().await;
            let (client, updates) = home.launch_with(enrollment::tests::unused());
            client.window(true, Page::Overview);
            refuse_upgrade(&peer, status).await;
            until(&updates, state).await;
            client.try_again();
            no_attempt(&peer).await;
        })
        .await;
    }
}

/// A window that was hidden with a connection shows again. No attempt has
/// ended yet, and nothing so far said that the connection was lost.
async fn shown_again(
    peer: &Peer,
    client: &Client,
    updates: &async_channel::Receiver<Update>,
    page: Page,
) -> tokio::net::TcpStream {
    client.window(false, page);
    let hidden = until(updates, Connection::Stale).await;
    assert_eq!(hidden.observation.stale(), Some(Stale::Rechecking));
    client.window(true, page);
    let (tcp, _) = peer.listener.accept().await.unwrap();
    while let Ok(update) = updates.try_recv() {
        assert_eq!(update.observation.stale(), Some(Stale::Rechecking));
    }
    tcp
}

#[tokio::test]
async fn a_window_shown_again_checks_until_macus_answers() {
    use crate::instances_tests::{admit, answer, bounded, home, live};
    bounded(async {
        let (home, peer) = home().await;
        assert!(home.account.store.load_or_create().is_ok());
        let (client, updates) = home.launch_with(enrollment::tests::unused());
        client.window(true, Page::Overview);
        let mut ws = admit(&peer).await;
        answer(&mut ws, "list").await;
        live(&updates, InstanceState::Current).await;
        client.window(false, Page::Overview);
        until(&updates, Connection::Stale).await;
        client.window(true, Page::Overview);
        let mut ws = admit(&peer).await;
        loop {
            let update = updates.recv().await.unwrap();
            if update.observation.connection() == Connection::Live {
                break;
            }
            assert_eq!(update.observation.stale(), Some(Stale::Rechecking));
        }
        answer(&mut ws, "list").await;
        live(&updates, InstanceState::Current).await;
    })
    .await;
}

#[tokio::test]
async fn a_failed_attempt_after_a_hidden_window_is_a_loss() {
    use crate::instances_tests::{admit, bounded, home};
    bounded(async {
        let (home, peer) = home().await;
        let (client, updates) = home.launch_with(enrollment::tests::unused());
        client.window(true, Page::Overview);
        let _ws = admit(&peer).await;
        until(&updates, Connection::Live).await;
        let attempt = shown_again(&peer, &client, &updates, Page::Overview).await;
        let before = SystemTime::now();
        drop(attempt);
        let lost = loop {
            let update = updates.recv().await.unwrap();
            if let Some(Stale::Lost(at)) = update.observation.stale() {
                break at;
            }
        };
        assert!(lost >= before);
        // The next attempts, and hiding the window again, keep that time.
        drop(peer.listener.accept().await.unwrap());
        client.window(false, Page::Overview);
        client.window(true, Page::Overview);
        let _held = peer.listener.accept().await.unwrap();
        client.menu(true);
        let mut last = None;
        while let Ok(Ok(update)) = timeout(Duration::from_millis(200), updates.recv()).await {
            last = update.observation.stale();
            assert_eq!(last, Some(Stale::Lost(lost)));
        }
        assert!(last.is_some());
    })
    .await;
}

#[tokio::test]
async fn a_server_that_closes_is_a_loss() {
    use crate::instances_tests::{admit, bounded, home};
    bounded(async {
        for closes in [true, false] {
            let (home, peer) = home().await;
            assert!(home.account.store.load_or_create().is_ok());
            let (client, updates) = home.launch_with(enrollment::tests::unused());
            client.window(true, Page::Overview);
            let ws = admit(&peer).await;
            until(&updates, Connection::Live).await;
            if closes {
                ws.close().await;
            } else {
                drop(ws);
            }
            let lost = until(&updates, Connection::Stale).await;
            assert!(matches!(lost.observation.stale(), Some(Stale::Lost(_))));
        }
    })
    .await;
}

#[tokio::test]
async fn access_removed_while_the_window_was_hidden_is_denied() {
    use crate::{
        enrollment::tests::refuse_upgrade,
        instances_tests::{admit, bounded, home},
    };
    bounded(async {
        let (home, peer) = home().await;
        let (client, updates) = home.launch_with(enrollment::tests::unused());
        client.window(true, Page::Overview);
        let _ws = admit(&peer).await;
        until(&updates, Connection::Live).await;
        client.window(false, Page::Overview);
        until(&updates, Connection::Stale).await;
        client.window(true, Page::Overview);
        refuse_upgrade(&peer, 403).await;
        let denied = until(&updates, Connection::Denied).await;
        assert!(denied.observation.snapshot().is_none());
    })
    .await;
}

#[tokio::test]
async fn a_first_attempt_that_a_hidden_window_ends_has_not_failed() {
    use crate::instances_tests::{admit, bounded, home};
    bounded(async {
        let (home, peer) = home().await;
        let (client, updates) = home.launch_with(enrollment::tests::unused());
        client.window(true, Page::Overview);
        let _held = peer.listener.accept().await.unwrap();
        client.window(false, Page::Overview);
        // The driver sees it before the window shows again.
        no_attempt(&peer).await;
        client.window(true, Page::Overview);
        let _ws = admit(&peer).await;
        loop {
            match updates.recv().await.unwrap().observation.connection() {
                Connection::Connecting => {}
                Connection::Live => break,
                other => panic!("{other:?}"),
            }
        }
    })
    .await;
}

#[tokio::test]
async fn history_keeps_its_saved_rows_while_the_app_checks_again() {
    use crate::instances_tests::{admit, bounded, home};
    bounded(async {
        let (home, peer) = home().await;
        let logs = home.state.join("logs");
        fs::create_dir(&logs).unwrap();
        fs::set_permissions(&logs, fs::Permissions::from_mode(0o700)).unwrap();
        let record = json!({"v":1,"id":"0123456789abcdef-1","time":"2026-01-01T00:00:00Z","protocol":"incus","method":"GET","path":"/1.0","status":200});
        fs::write(logs.join("gateway-access.log"), format!("{record}\n")).unwrap();
        let (client, updates) = home.launch_with(enrollment::tests::unused());
        client.window(true, Page::History);
        let _ws = admit(&peer).await;
        until(&updates, Connection::Live).await;
        client.window(false, Page::History);
        until(&updates, Connection::Stale).await;
        client.window(true, Page::History);
        let _held = peer.listener.accept().await.unwrap();
        loop {
            let update = updates.recv().await.unwrap();
            assert_eq!(update.observation.stale(), Some(Stale::Rechecking));
            if let Some(access) = update.access {
                assert_eq!(access.source, observation::AccessSource::Saved);
                assert_eq!(access.rows.len(), 1);
                break;
            }
        }
    })
    .await;
}

#[tokio::test]
async fn a_macus_without_the_live_channel_is_asked_again_only_after_it_restarts() {
    timeout(Duration::from_secs(15), exercise_outdated())
        .await
        .expect("gateway event timed out");
}

async fn exercise_outdated() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (endpoint, listener, tls) = transport::tests::server().await;
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().canonicalize().unwrap();
    publish(&state, &endpoint);
    let logs = state.join("logs");
    fs::create_dir(&logs).unwrap();
    fs::set_permissions(&logs, fs::Permissions::from_mode(0o700)).unwrap();
    let log = logs.join("gateway-access.log");
    fs::write(
        &log,
        "{\"v\":1,\"id\":\"0123456789abcdef-1\",\"path\":\"/1.0\"}\n",
    )
    .unwrap();
    fs::set_permissions(&log, fs::Permissions::from_mode(0o600)).unwrap();
    let account = identity::tests::Account::new();
    let tokens = enrollment::tests::unused();
    let (client, updates) = launch(Ok(state.clone()), account.store.clone(), tokens);
    // Before anything is known, the window waits rather than blaming the build.
    let initial = client.observation();
    assert_eq!(initial.connection(), Connection::Connecting);
    assert_eq!(initial.installation(), state.display().to_string());
    client.window(true, Page::History);

    for _ in 0..2 {
        let (tcp, _) = listener.accept().await.unwrap();
        let mut stream = tls.accept(tcp).await.unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            request.push(stream.read_u8().await.unwrap());
        }
        stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
            .await
            .unwrap();
        let update = until(&updates, Connection::Outdated).await;
        assert_eq!(update.detail, "Update Macus to see its status here");
        let access = update.access.unwrap();
        assert_eq!(access.source, AccessSource::Saved);
        assert_eq!(access.rows.len(), 1);
        // Neither time, a visible menu nor the same publication asks again.
        client.menu(true);
        client.menu(false);
        assert!(
            timeout(Duration::from_millis(1500), listener.accept())
                .await
                .is_err()
        );
        // A server that starts again publishes the same endpoint anew.
        let path = state.join("server/endpoint.json");
        let mut document: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let starts = document["starts"].as_u64().unwrap_or(0) + 1;
        document["starts"] = starts.into();
        fs::write(&path, document.to_string()).unwrap();
        until(&updates, Connection::Connecting).await;
    }
    listener.accept().await.unwrap();
}
