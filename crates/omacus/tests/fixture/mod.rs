//! FIXTURE. An in-memory stand-in for the Omacus owner service. It is not the
//! Omacus contract: the peers, versions and messages here are invented, and
//! passing against it says nothing about an installed service.
use omacus_observer::{Connection, Failure, Service, Status};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};
use tokio::sync::{Notify, mpsc};

pub const OWNER: &str = "fixture-omacus-service";
pub const VERSION: u16 = 7;

/// What the next connection finds. Without one, nothing is published.
pub enum Answer {
    Fail(Failure),
    Accept {
        peer: Option<&'static str>,
        version: Result<u16, Failure>,
        statuses: mpsc::UnboundedReceiver<Result<Status, Failure>>,
    },
    /// Accepts, then never answers.
    Silent,
}

#[derive(Default)]
struct State {
    answers: VecDeque<Answer>,
    calls: Vec<&'static str>,
    replace_next: bool,
}

/// Held by the test to script the service and to see what was asked of it.
#[derive(Clone, Default)]
pub struct Fixture {
    state: Arc<Mutex<State>>,
    replaced: Arc<Notify>,
}

pub type Statuses = mpsc::UnboundedSender<Result<Status, Failure>>;

impl Fixture {
    pub fn answer(&self, answer: Answer) {
        self.state.lock().unwrap().answers.push_back(answer);
    }

    /// A connection from `peer` speaking `version`, and the sender of its statuses.
    pub fn accept(&self, peer: Option<&'static str>, version: Result<u16, Failure>) -> Statuses {
        let (send, statuses) = mpsc::unbounded_channel();
        self.answer(Answer::Accept {
            peer,
            version,
            statuses,
        });
        send
    }

    pub fn trusted(&self) -> Statuses {
        self.accept(Some(OWNER), Ok(VERSION))
    }

    /// Report that the endpoint was replaced.
    pub fn replace(&self) {
        self.replaced.notify_one();
    }

    /// Report the same, but during the next call to connect.
    pub fn replace_while_connecting(&self) {
        self.state.lock().unwrap().replace_next = true;
    }

    /// The calls since this was last asked.
    pub fn calls(&self) -> Vec<&'static str> {
        std::mem::take(&mut self.state.lock().unwrap().calls)
    }

    fn call(&self, name: &'static str) {
        self.state.lock().unwrap().calls.push(name);
    }
}

impl Service for Fixture {
    type Peer = &'static str;
    type Connection = Open;

    async fn connect(&mut self) -> Result<Open, Failure> {
        self.call("connect");
        if std::mem::take(&mut self.state.lock().unwrap().replace_next) {
            self.replace();
        }
        let answer = self.state.lock().unwrap().answers.pop_front();
        match answer {
            None => Err(Failure::Missing),
            Some(Answer::Fail(failure)) => Err(failure),
            Some(Answer::Silent) => std::future::pending().await,
            Some(Answer::Accept {
                peer,
                version,
                statuses,
            }) => Ok(Open {
                fixture: self.clone(),
                peer,
                version,
                statuses,
            }),
        }
    }

    async fn changed(&mut self) {
        self.replaced.notified().await;
    }
}

pub struct Open {
    fixture: Fixture,
    peer: Option<&'static str>,
    version: Result<u16, Failure>,
    statuses: mpsc::UnboundedReceiver<Result<Status, Failure>>,
}

impl Connection for Open {
    type Peer = &'static str;

    fn peer(&self) -> Option<&'static str> {
        self.peer
    }

    async fn protocol(&mut self) -> Result<u16, Failure> {
        self.fixture.call("protocol");
        self.version
    }

    async fn status(&mut self) -> Result<Status, Failure> {
        self.fixture.call("status");
        self.statuses.recv().await.unwrap_or(Err(Failure::Closed))
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        self.fixture.call("close");
    }
}
