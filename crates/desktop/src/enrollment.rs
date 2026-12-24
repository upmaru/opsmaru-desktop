//! Lets the observer get this app's enrollment token from the bundled helper.
//! Nothing here runs until the owner chooses to connect to workloads.
use macus_helper::{Error, Failure, Operation, Outcome, Token};
use macus_observer::{TokenRequest, Tokens};
use observation::ConnectFailure;
use std::{path::Path, sync::Arc};

pub fn tokens() -> Tokens {
    Tokens {
        issue: Arc::new(|request: TokenRequest| {
            let TokenRequest {
                state,
                fingerprint,
                output,
            } = request;
            Box::pin(async move {
                let token = Token::Issue {
                    fingerprint,
                    output,
                };
                issued(run(token, &state).await)
            })
        }),
        // The token expires by itself if the helper cannot revoke it.
        revoke: Arc::new(|state, id| {
            Box::pin(async move {
                let _ = run(Token::Revoke { id }, &state).await;
            })
        }),
    }
}

/// Dropping this drops the handle, which stops the helper.
async fn run(token: Token, state: &Path) -> Result<Outcome, Error> {
    Operation::token(token, state)?.finish().await
}

fn issued(result: Result<Outcome, Error>) -> Result<String, ConnectFailure> {
    Err(match result {
        Ok(Outcome::Issued { id }) => return Ok(id),
        Err(Error::Refused) => ConnectFailure::NotPackaged,
        // An older helper rejects the option, or answers in its own way.
        Ok(_) | Err(Error::Helper(Failure::InvalidRequest | Failure::Protocol)) => {
            ConnectFailure::HelperOutdated
        }
        Err(_) => ConnectFailure::Refused,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use macus_helper::Stream;
    use std::{
        pin::pin,
        task::{Context, Poll, Wake},
        thread::Thread,
    };

    #[test]
    fn every_helper_result_has_a_reason() {
        use ConnectFailure::*;
        let id = "0123456789abcdef".to_owned();
        assert_eq!(issued(Ok(Outcome::Issued { id: id.clone() })), Ok(id));
        for (result, expected) in [
            (Err(Error::Refused), NotPackaged),
            (Err(Error::Helper(Failure::InvalidRequest)), HelperOutdated),
            (Err(Error::Helper(Failure::Protocol)), HelperOutdated),
            (Ok(Outcome::Revoked), HelperOutdated),
            (Err(Error::Helper(Failure::Unavailable)), Refused),
            (Err(Error::Helper(Failure::Conflict)), Refused),
            (Err(Error::Helper(Failure::Timeout)), Refused),
            (Err(Error::Limit(Stream::Stdout)), Refused),
            (Err(Error::Deadline), Refused),
            (Err(Error::Spawn), Refused),
            (Err(Error::Io), Refused),
            (Err(Error::Cancelled), Refused),
        ] {
            assert_eq!(issued(result), Err(expected));
        }
    }

    fn block_on<T>(future: impl Future<Output = T>) -> T {
        struct Unpark(Thread);
        impl Wake for Unpark {
            fn wake(self: Arc<Self>) {
                self.0.unpark();
            }
        }
        let waker = Arc::new(Unpark(std::thread::current())).into();
        let mut future = pin!(future);
        loop {
            if let Poll::Ready(value) = future.as_mut().poll(&mut Context::from_waker(&waker)) {
                return value;
            }
            std::thread::park();
        }
    }

    /// The test binary is not inside an app bundle, so no helper starts.
    #[test]
    fn outside_a_bundle_the_owner_is_told_to_open_the_app() {
        let folder = std::env::temp_dir();
        let output = folder.join("macus-enrollment-that-is-never-written");
        let request = TokenRequest {
            state: folder.join("macus-state-that-does-not-exist"),
            fingerprint: "c".repeat(64),
            output: output.clone(),
        };
        let reply = (tokens().issue)(request);
        assert_eq!(block_on(reply), Err(ConnectFailure::NotPackaged));
        assert!(!output.exists());
        block_on((tokens().revoke)(folder, "0123456789abcdef".into()));
    }
}
