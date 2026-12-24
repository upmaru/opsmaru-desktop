use super::*;
use observation::Connection;
use serde_json::{Value, json};
use std::{fs, os::unix::fs::PermissionsExt, path::Path};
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
        let path=server.join(name);
        fs::write(&path,text).unwrap();
        fs::set_permissions(&path,fs::Permissions::from_mode(0o600)).unwrap();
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

impl Peer {
    pub async fn accept(&self) -> Served {
        let (tcp, _) = self.listener.accept().await.unwrap();
        let stream = self.tls.accept(tcp).await.unwrap();
        let accept = |_: &Request, mut reply: Response| {
            reply
                .headers_mut()
                .insert("Sec-WebSocket-Protocol", "phoenix".parse().unwrap());
            Ok(reply)
        };
        Served(
            tokio_tungstenite::accept_hdr_async(stream, accept)
                .await
                .unwrap(),
        )
    }
}

pub(crate) struct Served(
    tokio_tungstenite::WebSocketStream<tokio_rustls::server::TlsStream<tokio::net::TcpStream>>,
);

impl Served {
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
    let (client, updates) = launch(Ok(state.clone()), false);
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
    let (client, updates) = launch(Ok(state.clone()), false);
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
