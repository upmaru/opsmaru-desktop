//! Translates the macOS adapter's typed facts into presentation data. The
//! window receives a request bound to the observer's selection and starts it
//! only when the owner asks.
use macus_helper::{Error, Failure, Installation, Operation, Outcome, Request};
use std::{path::Path, rc::Rc};
use workspace_ui::{Location, Registration, Unavailable};

/// Classify the running copy and bind inspection to `selected`. Reads the
/// location locally and starts no helper.
pub fn present(selected: Option<&Path>) -> workspace_ui::Installation {
    workspace_ui::Installation {
        location: location(macus_helper::Location::current()),
        inspect: request(selected, macus_helper::default_state().ok().as_deref()),
    }
}

/// Only the default state can be inspected. Any other selection, or an
/// account home that cannot be read, offers no request at all.
fn request(selected: Option<&Path>, default: Option<&Path>) -> Option<workspace_ui::Inspect> {
    let selected = selected.filter(|s| Some(*s) == default)?.to_owned();
    Some(Rc::new(move || {
        let selected = selected.clone();
        // Nothing runs until the window polls the reply. Dropping it drops
        // the handle, which cancels the helper.
        Box::pin(async move {
            registration(match Operation::start(Request::Inspect, &selected) {
                Ok(operation) => operation.finish().await,
                Err(error) => Err(error),
            })
        })
    }))
}

pub(crate) fn location(location: macus_helper::Location) -> Location {
    use macus_helper::{Folder, Location as L, Refusal::*};
    match location {
        L::Stable(Folder::System) => Location::System,
        L::Stable(Folder::Account) => Location::Account,
        L::Refused(NotBundled) => Location::NotBundled,
        L::Refused(Translocated) => Location::Translocated,
        L::Refused(ReadOnlyVolume) => Location::ReadOnlyVolume,
        L::Refused(MountedVolume) => Location::MountedVolume,
        L::Refused(OutsideApplications) => Location::OutsideApplications,
        L::Refused(Uncertain) => Location::Uncertain,
    }
}

fn registration(result: Result<Outcome, Error>) -> Registration {
    let unavailable = Registration::Unavailable;
    match result {
        Ok(Outcome::Installation(installation)) => match installation {
            Installation::None => Registration::None,
            Installation::Current => Registration::Current,
            Installation::Homebrew(path) => Registration::Homebrew(path.as_str().into()),
            Installation::Other(path) => Registration::Other(path.as_str().into()),
            Installation::MissingBundle(path) => Registration::MissingBundle(path.as_str().into()),
        },
        // An older helper rejects the unknown command.
        Err(Error::Helper(Failure::InvalidRequest)) => unavailable(Unavailable::Incompatible),
        Ok(_) | Err(Error::Helper(Failure::Protocol)) => unavailable(Unavailable::Inconsistent),
        Err(_) => unavailable(Unavailable::Failed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macus_helper::{Folder, Refusal, Stream, decode};

    const HELPER: &str = "/Applications/Macus.app/Contents/Helpers/macus";
    const STATE: &str = "/Users/example/.tama/incus-mac";

    /// Through the adapter's own decoder, as a reply from the bundled helper.
    fn decoded(exit: i32, stdout: &[u8], stderr: &[u8]) -> Registration {
        let state = Path::new(STATE);
        let helper = Path::new(HELPER);
        let result = decode(Request::Inspect, state, helper, Some(exit), stdout, stderr);
        registration(result.map_err(Error::Helper))
    }

    fn fixture(name: &str) -> Registration {
        let path = format!(
            "{}/../macus-helper/tests/fixtures/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        decoded(0, &std::fs::read(path).unwrap(), b"")
    }

    #[test]
    fn identifies_each_registered_installation() {
        assert_eq!(fixture("inspect-none"), Registration::None);
        assert_eq!(fixture("inspect-current"), Registration::Current);
        assert_eq!(
            fixture("inspect-homebrew"),
            Registration::Homebrew("/opt/homebrew/opt/macus/bin/macus".into())
        );
        assert_eq!(
            fixture("inspect-missing"),
            Registration::MissingBundle(
                "/Users/example/Downloads/Macus.app/Contents/Helpers/macus".into()
            )
        );
        let other = r#"{"executable":"/usr/local/src/macus/.build/release/macus","installation":"other","state_directory":"/Users/example/.tama/incus-mac"}"#;
        assert_eq!(
            decoded(0, other.as_bytes(), b""),
            Registration::Other("/usr/local/src/macus/.build/release/macus".into())
        );
    }

    #[test]
    fn failures_never_establish_ownership() {
        use Unavailable::*;
        let old = br#"{"error":{"code":"invalid_request","message":"unknown command"}}"#;
        assert_eq!(
            decoded(2, b"", old),
            Registration::Unavailable(Incompatible)
        );
        // A reply naming another copy as this one is a contradiction.
        let current = br#"{"executable":"/Applications/Other.app/Contents/Helpers/macus","installation":"current","state_directory":"/Users/example/.tama/incus-mac"}"#;
        assert_eq!(
            decoded(0, current, b""),
            Registration::Unavailable(Inconsistent)
        );
        for (result, expected) in [
            (Err(Error::Helper(Failure::Protocol)), Inconsistent),
            (Ok(Outcome::Removed { removed: false }), Inconsistent),
            (Err(Error::Helper(Failure::Timeout)), Failed),
            (Err(Error::Helper(Failure::Unavailable)), Failed),
            (Err(Error::Helper(Failure::Interrupted)), Failed),
            (Err(Error::Refused), Failed),
            (Err(Error::Busy), Failed),
            (Err(Error::Spawn), Failed),
            (Err(Error::Io), Failed),
            (Err(Error::Deadline), Failed),
            (Err(Error::Limit(Stream::Stdout)), Failed),
            (Err(Error::Cancelled), Failed),
        ] {
            assert_eq!(registration(result), Registration::Unavailable(expected));
        }
    }

    #[test]
    fn every_location_reason_is_presented() {
        use Refusal::*;
        let cases = [
            (
                macus_helper::Location::Stable(Folder::System),
                Location::System,
            ),
            (
                macus_helper::Location::Stable(Folder::Account),
                Location::Account,
            ),
            (
                macus_helper::Location::Refused(NotBundled),
                Location::NotBundled,
            ),
            (
                macus_helper::Location::Refused(Translocated),
                Location::Translocated,
            ),
            (
                macus_helper::Location::Refused(ReadOnlyVolume),
                Location::ReadOnlyVolume,
            ),
            (
                macus_helper::Location::Refused(MountedVolume),
                Location::MountedVolume,
            ),
            (
                macus_helper::Location::Refused(OutsideApplications),
                Location::OutsideApplications,
            ),
            (
                macus_helper::Location::Refused(Uncertain),
                Location::Uncertain,
            ),
        ];
        for (native, presented) in cases {
            assert_eq!(location(native), presented);
        }
    }

    #[test]
    fn only_the_default_selection_gets_a_request() {
        let default = Path::new(STATE);
        assert!(request(Some(default), Some(default)).is_some());
        for (selected, default) in [
            (None, Some(default)),
            (Some(Path::new("/private/tmp/other")), Some(default)),
            (
                Some(Path::new("/Users/example/.tama/incus-mac2")),
                Some(default),
            ),
            (Some(default), None),
        ] {
            assert!(request(selected, default).is_none());
        }
    }

    fn block_on(mut reply: workspace_ui::Reply) -> Registration {
        use std::{
            sync::Arc,
            task::{Context, Poll, Wake},
            thread::Thread,
        };
        struct Unpark(Thread);
        impl Wake for Unpark {
            fn wake(self: Arc<Self>) {
                self.0.unpark();
            }
        }
        let waker = Arc::new(Unpark(std::thread::current())).into();
        loop {
            if let Poll::Ready(value) = reply.as_mut().poll(&mut Context::from_waker(&waker)) {
                return value;
            }
            std::thread::park();
        }
    }

    /// The test binary is not inside an app bundle. Even the default state's
    /// request is refused before any child process starts.
    #[test]
    fn outside_a_bundle_the_request_is_refused() {
        let default = macus_helper::default_state().unwrap();
        let inspect = request(Some(&default), Some(&default)).unwrap();
        assert_eq!(
            block_on(inspect()),
            Registration::Unavailable(Unavailable::Failed)
        );
        assert!(
            present(Some(Path::new("/private/tmp/other")))
                .inspect
                .is_none()
        );
    }
}
