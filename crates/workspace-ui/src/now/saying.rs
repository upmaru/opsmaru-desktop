//! What Now says and offers in each state of Macus and of the list. It says
//! only what the app knows, and never what an instance or an agent does.
use super::*;
use crate::{
    access::{describe, reason},
    omacus::when,
    status::State,
};
use observation::{InstanceState, Instances, Stale};
use std::time::SystemTime;

pub(super) const CONNECT: &str = "Connect the app to see your instances.";
/// Nobody answers, but that stops no instance.
const INSIDE: &str = "Work may still be going on inside.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Main {
    /// To workloads. True while it is under way.
    Connect(bool),
    Create,
    Again,
    Review,
}

pub(super) struct Saying {
    pub(super) heading: &'static str,
    pub(super) sentence: String,
    /// What the live region says of the sentence. It leaves out numbers and
    /// times, because a change of those is not news.
    news: Option<String>,
    pub(super) main: Option<Main>,
    /// What access to workloads means, or why there is none.
    pub(super) access: Option<parts::Notice>,
    /// What access allows, if the notice says something else.
    pub(super) allows: Option<String>,
    /// The way back from the access.
    pub(super) undo: bool,
    pub(super) rows: InstanceRows,
    pub(super) more: bool,
    /// The rows are last known. The words say since when.
    pub(super) stale: Option<String>,
}

pub(super) fn running(instance: &Instance) -> bool {
    matches!(instance.status.as_str(), "Running" | "Ready")
}

pub(super) fn count(rows: &InstanceRows, more: bool) -> String {
    let all = rows.len();
    let some = rows.iter().filter(|row| running(row)).count();
    match (some, all) {
        (0, 1) => "Your one instance is not running.".into(),
        (1, 1) => "Your one instance is running.".into(),
        (0, _) if !more => format!("None of your {all} instances is running."),
        (some, _) => {
            let first = if more { "the first " } else { "" };
            let verb = if some == 1 { "is" } else { "are" };
            format!("{some} of {first}{all} instances {verb} running.")
        }
    }
}

impl Saying {
    pub(super) fn new(facts: &Facts, p: Palette) -> Self {
        let state = facts.state();
        let data = facts.instances.clone().filter(|_| facts.offers_instances);
        let new = Self {
            heading: state.heading(),
            sentence: String::new(),
            news: None,
            main: None,
            access: None,
            allows: None,
            undo: false,
            rows: Default::default(),
            more: data.as_ref().is_some_and(|data| data.more),
            stale: None,
        };
        match state {
            State::Ready if facts.offers_instances => new.ready(facts, data, p),
            State::Ready => new.told(facts, p),
            _ => new.not_ready(facts, state, data, p),
        }
    }

    /// Macus is ready, so the list decides.
    fn ready(mut self, facts: &Facts, data: Option<Instances>, p: Palette) -> Self {
        let Some(data) = data else {
            return self.waiting();
        };
        let connecting = data.state == InstanceState::Connecting;
        match data.state {
            InstanceState::Current if data.rows.is_empty() => {
                self.heading = "Nothing here yet";
                self.sentence = match (facts.can.create, facts.can.connect_agent) {
                    (true, true) => {
                        "Create an instance, or connect an agent and let it create one."
                    }
                    (true, false) => "Create an instance to begin.",
                    (false, true) => "Connect an agent and let it create one.",
                    (false, false) => "There are no instances yet.",
                }
                .into();
                self.main = facts.can.create.then_some(Main::Create);
            }
            InstanceState::Current => {
                self.sentence = count(&data.rows, data.more);
                self.news = Some(String::new());
                self.rows = data.rows;
            }
            InstanceState::NotCurrent(why) => {
                self.sentence = reason(why).into();
                self.rows = data.rows;
                self.stale = Some(String::new());
            }
            _ if connecting || facts.can.connect => {
                self.sentence = CONNECT.into();
                self.access = Some(describe(&data, p));
                // Nobody has read this since the app had access.
                self.allows = (data.state == InstanceState::Removed)
                    .then(|| describe(&Instances::default(), p).body);
                self.undo = matches!(
                    data.state,
                    InstanceState::NotConnected | InstanceState::Removed
                );
                self.main = Some(Main::Connect(connecting));
            }
            _ => return self.waiting(),
        }
        self
    }

    fn waiting(mut self) -> Self {
        self.sentence = "Waiting for your instances.".into();
        self
    }

    fn not_ready(
        mut self,
        facts: &Facts,
        state: State,
        data: Option<Instances>,
        p: Palette,
    ) -> Self {
        let helps = matches!(state, State::Lost | State::Offline);
        self.main = (helps && facts.can.try_again).then_some(Main::Again);
        let known = data.filter(|data| !data.rows.is_empty());
        let (Some(data), Some(stale)) = (known, facts.observation.stale()) else {
            return self.told(facts, p);
        };
        self.rows = data.rows;
        match stale {
            Stale::Lost(at) => {
                let at = lost_at(facts, at);
                let looked = |at: &str| format!("This is what it looked like{at}. {INSIDE}");
                self.sentence = looked(&at);
                self.news = Some(looked(""));
                self.stale = Some(at);
                self
            }
            // The app looks again after it ended the connection itself.
            Stale::Rechecking => {
                self.stale = Some(String::new());
                self.told(facts, p)
            }
        }
    }

    /// What the state means, with what the product says about it.
    fn told(mut self, facts: &Facts, p: Palette) -> Self {
        let explanation = match facts.observation.stale() {
            // Nothing was lost, so it is the same as the first attempt.
            Some(Stale::Rechecking) => diagnostic(Connection::Connecting).1,
            _ => facts.explanation(&panel::Status::new(&facts.observation, p)),
        };
        let detail = facts.detail.trim_end_matches('.');
        // While Macus is ready, a line of its own says what is not.
        self.sentence = match facts.is_ready() || detail.is_empty() {
            true => explanation.into(),
            false => format!("{explanation} {detail}."),
        };
        self
    }

    /// For the live region, with what the notices say.
    pub(super) fn said(&self, notices: Vec<String>) -> String {
        let sentence = self.news.as_ref().unwrap_or(&self.sentence).clone();
        let access = self.access.as_ref().map(parts::Notice::words);
        let all = [sentence].into_iter().chain(access).chain(notices);
        let more = all.filter(|words| !words.is_empty()).collect::<Vec<_>>();
        match more.is_empty() {
            true => self.heading.into(),
            false => format!("{}. {}", self.heading, more.join(" ")),
        }
    }
}

/// " at 10:48". Empty if that is not known.
fn lost_at(facts: &Facts, at: SystemTime) -> String {
    let now = jiff::Timestamp::try_from((facts.clock)()).ok();
    let now = now.map(|now| now.to_zoned_datetime(TimeZone::system()));
    now.map(|now| when(at, &now)).unwrap_or_default()
}

#[cfg(test)]
#[path = "saying_tests.rs"]
mod tests;
