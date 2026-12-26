//! A shell in one instance: who it is for, whether one can open and what
//! became of it. Nothing that is typed or shown passes here.

use crate::{InstanceKey, Roster};

/// The user whose login shell opens. The name is checked before it is sent
/// anywhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellUser(String);

impl ShellUser {
    /// `None` for a name that could be taken for something else.
    pub fn new(name: &str) -> Option<Self> {
        let fits = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-');
        let valid = (1..=32).contains(&name.len())
            && name.bytes().all(fits)
            && !name.starts_with(['-', '.']);
        valid.then(|| Self(name.into()))
    }

    pub fn name(&self) -> &str {
        &self.0
    }
}

/// In cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShellSize {
    pub columns: u16,
    pub rows: u16,
}

/// Why no shell can open now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoShell {
    NotRunning,
    Paused,
    /// The list does not have the instance.
    Gone,
    /// There is no current list.
    NotCurrent,
    /// This app is still having it created.
    Creating,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellState {
    Opening,
    /// What is typed while the instance is paused is not kept.
    Open {
        paused: bool,
    },
    Ended(ShellEnd),
}

/// Why a shell ended or did not open, as far as it is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellEnd {
    /// Nothing was sent.
    Unavailable(NoShell),
    /// Macus has no room for more connections.
    Busy,
    /// Macus gave no answer or one that is not an open shell. It may have
    /// started one all the same, which then ends by itself.
    NotOpened,
    /// The normal end, with its status unless Incus had forgotten it.
    Exited(Option<u8>),
    /// The image has no `sh`.
    NoSh,
    /// The image has no `su`, so only root can open a shell.
    NoSu,
    /// The agent of the virtual machine does not answer.
    AgentSilent,
    /// A current list says that the instance stopped.
    Stopped,
    /// A current list no longer has the instance.
    Gone,
    /// Macus reached its time limit for a connection.
    TimeLimit,
    /// Macus ended the connection.
    Closed,
    /// The connection was lost.
    Lost,
    /// The page of the instance closed by itself: access was removed, or
    /// another installation was selected. The text must be dropped.
    Withdrawn,
}

impl ShellEnd {
    /// Whether a stop of the instance could have caused it. Only a current
    /// list tells: the owner can end a shell with the same status.
    pub fn may_be_a_stop(self) -> bool {
        matches!(
            self,
            Self::Exited(None | Some(129)) | Self::Closed | Self::Lost
        )
    }
}

impl Roster {
    /// Whether a shell can open in this instance now.
    pub fn shell(&self, key: &InstanceKey) -> Result<(), NoShell> {
        if !self.is_current() {
            return Err(NoShell::NotCurrent);
        }
        let instance = self.get(key).ok_or(NoShell::Gone)?;
        if self.is_making(key) {
            return Err(NoShell::Creating);
        }
        NoShell::status(&instance.status)
    }
}

impl NoShell {
    /// Whether a shell can open in an instance with this current status.
    pub fn status(status: &str) -> Result<(), Self> {
        match status {
            "Running" | "Ready" => Ok(()),
            "Frozen" => Err(Self::Paused),
            _ => Err(Self::NotRunning),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Instance, Outdated};

    #[test]
    fn a_user_name_cannot_be_anything_else() {
        let longest = "u".repeat(32);
        for name in ["root", "a", "www-data", "_apt", "First.Last", "0", &longest] {
            assert_eq!(ShellUser::new(name).unwrap().name(), name);
        }
        let long = "u".repeat(33);
        for name in [
            "", "-l", "--help", ".", "..", ".a", "a b", " root", "root\n", "a/b", "a;b", "$(id)",
            "a\0", "b\u{e9}a", &long,
        ] {
            assert_eq!(ShellUser::new(name), None, "{name:?}");
        }
    }

    #[test]
    fn only_a_current_list_with_a_running_instance_allows_a_shell() {
        let key = ("default".to_owned(), "web".to_owned());
        let list = |status: &str| {
            let mut roster = Roster::default();
            roster.complete(vec![Instance {
                project: key.0.clone(),
                name: key.1.clone(),
                kind: "container".into(),
                status: status.into(),
                image: None,
            }]);
            roster
        };
        assert_eq!(Roster::default().shell(&key), Err(NoShell::NotCurrent));
        for (status, expected) in [
            ("Running", Ok(())),
            ("Ready", Ok(())),
            ("Frozen", Err(NoShell::Paused)),
            ("Stopped", Err(NoShell::NotRunning)),
            ("Starting", Err(NoShell::NotRunning)),
            ("Error", Err(NoShell::NotRunning)),
            ("", Err(NoShell::NotRunning)),
        ] {
            assert_eq!(list(status).shell(&key), expected, "{status}");
        }
        let mut roster = list("Running");
        roster.outdated(Outdated::Interrupted);
        assert_eq!(roster.shell(&key), Err(NoShell::NotCurrent));
        let mut roster = list("Running");
        roster.remove(std::slice::from_ref(&key));
        assert_eq!(roster.shell(&key), Err(NoShell::Gone));
        // The same name in another project is another instance.
        let other = ("other".into(), "web".into());
        assert_eq!(list("Running").shell(&other), Err(NoShell::Gone));
    }
}
