//! Binds the page that connects an agent to the bundled helper. A list runs
//! when the owner opens that page, and once in each launch after Macus is
//! ready. A change runs only when the owner presses something on the page.
use crate::installation;
use macus_helper::{AgentRequest, Error, Failure, Operation, Outcome};
use macus_observer::Client;
use observation::pairing::{Access, Agent, Grant, Grants};
use std::{path::Path, rc::Rc};
use workspace_ui::ready::{Host, Trouble};

/// `None` if the app observes no state, for example after a bad launch
/// argument. Agents get access to the state that the app observes, which need
/// not be the default.
pub fn host(client: &Client) -> Option<Host> {
    Some(of(client.selection()?))
}

fn of(state: &Path) -> Host {
    let state: Rc<Path> = state.into();
    let (named, listed, added, removed) =
        (state.clone(), state.clone(), state.clone(), state.clone());
    Host {
        location: Rc::new(|| installation::location(macus_helper::Location::current())),
        command: Rc::new(move |agent| macus_helper::agent_command(agent, &named).ok()),
        list: Rc::new(move || {
            let state = listed.clone();
            Box::pin(async move { list(ask(AgentRequest::List, &state).await) })
        }),
        add: Rc::new(move |agent, access| {
            let state = added.clone();
            Box::pin(async move {
                let request = AgentRequest::Add { agent, access };
                add(agent, access, ask(request, &state).await)
            })
        }),
        remove: Rc::new(move |agent| {
            let state = removed.clone();
            Box::pin(
                async move { remove(agent, ask(AgentRequest::Remove { agent }, &state).await) },
            )
        }),
    }
}

/// Dropping this stops a list. The helper finishes a change by itself.
async fn ask(request: AgentRequest, state: &Path) -> Result<Outcome, Error> {
    Operation::agent(request, state)?.finish().await
}

fn list(result: Result<Outcome, Error>) -> Result<Grants, Trouble> {
    match result {
        Ok(Outcome::Agents(grants)) => Ok(grants),
        other => Err(trouble(other)),
    }
}

fn add(agent: Agent, access: Access, result: Result<Outcome, Error>) -> Result<Grant, Trouble> {
    match result {
        Ok(Outcome::Added { agent: of, grant }) if of == agent && grant.access == access => {
            Ok(grant)
        }
        other => Err(trouble(other)),
    }
}

fn remove(agent: Agent, result: Result<Outcome, Error>) -> Result<(), Trouble> {
    match result {
        Ok(Outcome::Withdrawn { agent: of }) if of == agent => Ok(()),
        other => Err(trouble(other)),
    }
}

fn trouble(result: Result<Outcome, Error>) -> Trouble {
    match result {
        Err(Error::Refused) => Trouble::NotPackaged,
        Err(Error::Helper(Failure::InvalidRequest)) => Trouble::HelperOutdated,
        Err(Error::Helper(Failure::NotFound)) => Trouble::ServerOutdated,
        Err(Error::Helper(Failure::Unavailable | Failure::Timeout) | Error::Deadline) => {
            Trouble::NotRunning
        }
        _ => Trouble::Unclear,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macus_helper::Stream;
    use std::{
        pin::pin,
        task::{Context, Poll, Waker},
        time::SystemTime,
    };

    fn grant(access: Access) -> Grant {
        Grant {
            access,
            expires: SystemTime::UNIX_EPOCH,
            active: true,
            in_file: true,
        }
    }

    #[test]
    fn only_the_answer_to_the_same_request_counts() {
        use Access::*;
        use Agent::*;
        let added = |agent, access| {
            let grant = grant(access);
            Ok(Outcome::Added { agent, grant })
        };
        let look = Ok(grant(LookOnly));
        assert_eq!(add(Codex, LookOnly, added(Codex, LookOnly)), look);
        for other in [
            added(Codex, Changes),
            added(ClaudeCode, LookOnly),
            Ok(Outcome::Withdrawn { agent: Codex }),
        ] {
            assert_eq!(add(Codex, LookOnly, other), Err(Trouble::Unclear));
        }
        let withdrawn = |agent| Ok(Outcome::Withdrawn { agent });
        assert_eq!(remove(Codex, withdrawn(Codex)), Ok(()));
        assert_eq!(remove(Codex, withdrawn(Other)), Err(Trouble::Unclear));
        let grants = Grants::default();
        assert_eq!(list(Ok(Outcome::Agents(grants.clone()))), Ok(grants));
        assert_eq!(list(withdrawn(Codex)), Err(Trouble::Unclear));
    }

    #[test]
    fn every_failure_has_a_reason() {
        use Trouble::*;
        for (error, expected) in [
            (Error::Refused, NotPackaged),
            (Error::Helper(Failure::InvalidRequest), HelperOutdated),
            (Error::Helper(Failure::NotFound), ServerOutdated),
            (Error::Helper(Failure::Unavailable), NotRunning),
            (Error::Helper(Failure::Timeout), NotRunning),
            (Error::Deadline, NotRunning),
            (Error::Helper(Failure::Protocol), Unclear),
            (Error::Helper(Failure::Conflict), Unclear),
            (Error::Helper(Failure::Io), Unclear),
            (Error::Limit(Stream::Stdout), Unclear),
            (Error::Spawn, Unclear),
            (Error::Io, Unclear),
            (Error::Cancelled, Unclear),
        ] {
            assert_eq!(trouble(Err(error)), expected);
        }
    }

    /// This test binary is not inside an app bundle, so no helper starts.
    #[test]
    fn outside_a_bundle_there_is_no_command_and_no_request() {
        let host = of(&std::env::temp_dir().join("macus-state-that-does-not-exist"));
        assert_eq!((host.command)(Agent::Codex), None);
        // Dropping a request before it is polled runs nothing.
        drop((host.add)(Agent::Codex, Access::Changes));
        let mut reply = pin!((host.list)());
        let mut cx = Context::from_waker(Waker::noop());
        let answer = loop {
            match reply.as_mut().poll(&mut cx) {
                Poll::Ready(answer) => break answer,
                Poll::Pending => std::thread::yield_now(),
            }
        };
        assert_eq!(answer, Err(Trouble::NotPackaged));
    }
}
