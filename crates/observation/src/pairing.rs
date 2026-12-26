//! What an agent outside the runtime may do with it, as the product reports
//! it. This is about the owner's own agent, such as Claude Code on this
//! computer, and not about [agents in an instance](crate::Agent).
use std::time::SystemTime;

/// The agents that the app can connect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Agent {
    ClaudeCode,
    Codex,
    /// Any other client. All of them share one access.
    Other,
}

impl Agent {
    pub const ALL: [Self; 3] = [Self::ClaudeCode, Self::Codex, Self::Other];
}

/// The only two that the app offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Access {
    #[default]
    LookOnly,
    Changes,
}

/// One token that was issued to an agent, without anything that identifies it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grant {
    pub access: Access,
    pub expires: SystemTime,
    /// The product still accepts it, if it has not expired. The product can
    /// say so for some time after that.
    pub active: bool,
    /// The agent's file holds this token, so this is the one it uses.
    pub in_file: bool,
}

impl Grant {
    fn works(&self, now: SystemTime) -> bool {
        self.active && now < self.expires
    }
}

/// How one agent stands at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// It has no token.
    NoAccess,
    HasAccess {
        access: Access,
        expires: SystemTime,
        /// Another token works too, and allows this. The one in the file
        /// should have replaced it.
        earlier: Option<Access>,
    },
    /// Its file holds no token that works, so it cannot connect. Another
    /// token still works, and allows this.
    Elsewhere(Access),
    /// It had a token, and none works any more.
    Ended,
}

/// Every token of the three agents that was not removed or replaced.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Grants(Vec<(Agent, Grant)>);

impl FromIterator<(Agent, Grant)> for Grants {
    fn from_iter<T: IntoIterator<Item = (Agent, Grant)>>(grants: T) -> Self {
        Self(grants.into_iter().collect())
    }
}

impl Grants {
    pub fn standing(&self, agent: Agent, now: SystemTime) -> Standing {
        let own = || self.0.iter().filter(|(of, _)| *of == agent).map(|(_, g)| g);
        let works = |in_file| own().filter(move |g| g.in_file == in_file && g.works(now));
        // The widest, so that nothing that still works stays unnoticed.
        let earlier = works(false).map(|grant| grant.access).max();
        match (works(true).next(), earlier) {
            (Some(held), earlier) => Standing::HasAccess {
                access: held.access,
                expires: held.expires,
                earlier,
            },
            (None, Some(access)) => Standing::Elsewhere(access),
            (None, None) if own().next().is_some() => Standing::Ended,
            (None, None) => Standing::NoAccess,
        }
    }

    /// The product issued this token in place of every other one.
    pub fn replace(&mut self, agent: Agent, grant: Grant) {
        self.remove(agent);
        self.0.push((agent, grant));
    }

    pub fn remove(&mut self, agent: Agent) {
        self.0.retain(|(of, _)| *of != agent);
    }
}

#[cfg(test)]
#[path = "pairing_tests.rs"]
mod tests;
