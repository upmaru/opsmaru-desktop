//! One attempt to have Macus trust this app's certificate, for one click.
//! The request is sent at most once. Only a new live connection can tell
//! whether Macus trusts the certificate afterwards.
use crate::{
    discovery::Endpoint,
    identity::{Identity, Store},
    transport,
};
use observation::ConnectFailure;
use std::{path::PathBuf, pin::Pin, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::oneshot,
    time::timeout,
};

pub type Reply<T> = Pin<Box<dyn Future<Output = T> + Send>>;
type Issue = dyn Fn(TokenRequest) -> Reply<Result<String, ConnectFailure>> + Send + Sync;
type Revoke = dyn Fn(PathBuf, String) -> Reply<()> + Send + Sync;

/// Who may redeem the token, and where it goes.
pub struct TokenRequest {
    pub state: PathBuf,
    /// SHA-256 of the only certificate that can redeem the token.
    pub fingerprint: String,
    /// A new file for the token, readable by the owner only.
    pub output: PathBuf,
}

/// How the host application gets a token from the selected Macus. This crate
/// cannot issue one itself. Dropping a reply stops the request.
#[derive(Clone)]
pub struct Tokens {
    /// Write a token to the requested file and answer with its ID.
    pub issue: Arc<Issue>,
    /// Withdraw the token with this ID in this state directory.
    pub revoke: Arc<Revoke>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Failed(ConnectFailure),
    /// Connect again and ask for the list. If Macus refuses, this is why.
    Verify(ConnectFailure),
}

/// What became of the single request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sent {
    /// It never left this app.
    No,
    Status(u16),
    /// Macus may have accepted it.
    Unknown,
}

/// An attempt under way. Dropping it cancels the attempt and its answer.
pub struct Attempt {
    _cancel: oneshot::Sender<()>,
    answer: oneshot::Receiver<Answer>,
}

impl Attempt {
    pub fn start(store: Store, tokens: Tokens, state: PathBuf, endpoint: Endpoint) -> Self {
        let (cancel, cancelled) = oneshot::channel();
        let (send, answer) = oneshot::channel();
        // Apart from the connection, so that losing one cannot leave a token
        // behind unrevoked.
        tokio::spawn(async move {
            let _ = send.send(attempt(store, tokens, state, endpoint, cancelled).await);
        });
        Self {
            _cancel: cancel,
            answer,
        }
    }
}

/// Wait for the attempt, or forever without one.
pub async fn answer(attempt: &mut Option<Attempt>) -> Answer {
    match attempt {
        Some(attempt) => (&mut attempt.answer)
            .await
            .unwrap_or(Answer::Failed(ConnectFailure::Refused)),
        None => std::future::pending().await,
    }
}

async fn attempt(
    store: Store,
    tokens: Tokens,
    state: PathBuf,
    endpoint: Endpoint,
    mut cancelled: oneshot::Receiver<()>,
) -> Answer {
    let (Ok(identity), Ok(file)) = (store.load_or_create(), store.token_file()) else {
        return Answer::Failed(ConnectFailure::Identity);
    };
    let request = TokenRequest {
        state: state.clone(),
        fingerprint: identity.fingerprint(),
        output: file.path.clone(),
    };
    let issued = tokio::select! {
        _ = &mut cancelled => return Answer::Failed(ConnectFailure::Refused),
        issued = (tokens.issue)(request) => issued,
    };
    let id = match issued {
        Ok(id) => id,
        Err(why) => return Answer::Failed(why),
    };
    let sent = match file.take() {
        Some(token) => tokio::select! {
            biased;
            _ = &mut cancelled => Sent::Unknown,
            sent = redeem(&endpoint, &identity, &token) => sent,
        },
        None => Sent::No,
    };
    if !matches!(sent, Sent::Status(200..300)) {
        // Macus refuses this for a redeemed token, which changes nothing.
        (tokens.revoke)(state, id).await;
    }
    match sent {
        Sent::Status(200..300) | Sent::Unknown => Answer::Verify(ConnectFailure::Refused),
        // Macus holds this certificate already. It answers the same for one
        // it trusts with workloads and one it trusts for Docker only.
        Sent::Status(409) => Answer::Verify(ConnectFailure::DockerOnly),
        Sent::Status(_) | Sent::No => Answer::Failed(ConnectFailure::Refused),
    }
}

const REQUEST_TIMEOUT: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 15 });
const MAX_STATUS_LINE: usize = 1024;

/// Ask over a new connection to the published certificate. The certificate
/// and its key identify this app. The owner's credential is not sent.
async fn redeem(endpoint: &Endpoint, identity: &Identity, token: &str) -> Sent {
    let connect = transport::connect_tls(endpoint, Some(identity));
    let Ok(Ok(mut stream)) = timeout(transport::CONNECT_TIMEOUT, connect).await else {
        return Sent::No;
    };
    let body = serde_json::json!({"type": "client", "trust_token": token}).to_string();
    let request = format!(
        "POST /1.0/certificates HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        endpoint.authority(),
        body.len()
    );
    let exchange = async {
        stream.write_all(request.as_bytes()).await.ok()?;
        stream.flush().await.ok()?;
        let mut line = Vec::new();
        while !line.ends_with(b"\r\n") {
            if line.len() == MAX_STATUS_LINE {
                return None;
            }
            line.push(stream.read_u8().await.ok()?);
        }
        status(&line)
    };
    match timeout(REQUEST_TIMEOUT, exchange).await {
        Ok(Some(status)) => Sent::Status(status),
        _ => Sent::Unknown,
    }
}

/// A final status. Anything else does not say what Macus did.
fn status(line: &[u8]) -> Option<u16> {
    let mut parts = std::str::from_utf8(line).ok()?.trim_end().splitn(3, ' ');
    parts.next().filter(|version| *version == "HTTP/1.1")?;
    let status = parts.next().filter(|status| status.len() == 3)?;
    status
        .parse()
        .ok()
        .filter(|status| (200..600).contains(status))
}

#[cfg(test)]
#[path = "enrollment_tests.rs"]
pub(crate) mod tests;
