//! Binds the first run to this Mac. The window gets the files' facts at once
//! and requests that run only when the owner presses a button.
use crate::installation;
use macus_helper::{Begun, Error, Failure, Installation, Operation, Outcome, Request, Setup};
use macus_observer::Client;
use observation::{
    Message,
    setup::{Plan, Standing},
};
use std::{cell::OnceCell, rc::Rc};
use workspace_ui::setup::{Answer, Host, Started};

/// `None` unless the app observes the default state, the only one that it
/// sets up. This reads files and starts nothing.
pub fn host(client: &Client) -> Option<Host> {
    let setup = Rc::new(Setup::of(client.selection())?);
    let changes = Rc::new(OnceCell::new());
    let (followed, checked, started, described) =
        (setup.clone(), setup.clone(), setup.clone(), setup.clone());
    let client = client.clone();
    Some(Host {
        location: installation::location(macus_helper::Location::current()),
        standing: setup.read(),
        follow: Rc::new(move || {
            let (setup, changes) = (followed.clone(), changes.clone());
            Box::pin(async move {
                let changes = changes.get_or_init(|| setup.follow()).clone();
                changes.recv().await.ok()
            })
        }),
        check: Rc::new(move || {
            let setup = checked.clone();
            Box::pin(async move { look_here(&setup).await })
        }),
        start: Rc::new(move |seen| {
            let setup = started.clone();
            Box::pin(async move {
                let start = async || setup.start()?.finish().await;
                begin(seen, look_here(&setup), start, || setup.read()).await
            })
        }),
        diagnostics: Rc::new(move || {
            let setup = described.clone();
            Box::pin(async move { setup.diagnostics().await })
        }),
        enrolled: Rc::new(move || client.enrolled()),
    })
}

async fn look_here(setup: &Setup) -> Answer {
    let state = setup.state();
    look(macus_helper::Location::current(), async |request| {
        Operation::start(request, &state)?.finish().await
    })
    .await
}

/// Find out whether setup can run here and what it would do. Each step is
/// asked for only if the one before allows setup.
async fn look(
    location: macus_helper::Location,
    ask: impl AsyncFn(Request) -> Result<Outcome, Error>,
) -> Answer {
    if !location.is_stable() {
        return Answer::Moved(installation::location(location));
    }
    match ask(Request::Inspect).await {
        Ok(Outcome::Installation(installation)) => match installation {
            Installation::None | Installation::Current => {}
            Installation::Homebrew(path) => return Answer::Homebrew(path.as_str().into()),
            Installation::Other(path) => return Answer::Other(path.as_str().into()),
            Installation::MissingBundle(path) => return Answer::Missing(path.as_str().into()),
        },
        Err(Error::Helper(Failure::InvalidRequest)) => return Answer::Incompatible,
        _ => return Answer::Unclear,
    }
    match ask(Request::Plan).await {
        Ok(Outcome::Plan(plan)) => Answer::Review(plan),
        Ok(Outcome::Impossible(why)) => Answer::Impossible(why),
        // An older helper does not know the request, and a newer one can
        // answer with another version.
        Err(Error::Helper(Failure::InvalidRequest | Failure::Protocol)) => Answer::Incompatible,
        _ => Answer::Unclear,
    }
}

/// Look again, and start setup only if that finds what the owner saw. A run
/// that failed changes the plan, so **Try Again** has seen none.
async fn begin(
    seen: Option<Plan>,
    look: impl Future<Output = Answer>,
    start: impl AsyncFnOnce() -> Result<Begun, Error>,
    read: impl FnOnce() -> Standing,
) -> Started {
    match look.await {
        Answer::Review(plan) if seen.is_none_or(|seen| seen == plan) => {}
        answer => return Started::Changed(answer),
    }
    match start().await {
        Ok(Begun::Going) => Started::Going(Box::new(read())),
        Ok(Begun::Refused(why)) => Started::Refused(why),
        // Setup runs, or did, without a word. Never start it again by itself.
        Err(Error::Deadline) => Started::Silent,
        Err(Error::Io) => Started::Refused(Message::new(
            "The app cannot write to the folder ~/.tama/incus-mac.",
        )),
        Err(Error::Busy) => Started::Refused(Message::new(
            "The app is still busy with an earlier request. Try again in a moment.",
        )),
        Err(_) => Started::Refused(None),
    }
}

#[cfg(test)]
#[path = "setup_tests.rs"]
mod tests;
