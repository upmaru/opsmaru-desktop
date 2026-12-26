//! Containers and virtual machines of the selected installation. An adapter
//! feeds the server's messages in. Views read immutable snapshots.

use std::{collections::BTreeMap, sync::Arc};

/// The most rows shown, whatever the server sends.
pub const INSTANCE_LIMIT: usize = 10_000;

/// Orders the list: project, then name. Two projects can hold the same name.
pub type InstanceKey = (String, String);

/// One instance as the server described it. Types and statuses this client
/// does not know stay as received.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    pub project: String,
    pub name: String,
    pub kind: String,
    /// Empty when the server has none.
    pub status: String,
    pub image: Option<String>,
}

impl Instance {
    pub fn key(&self) -> InstanceKey {
        (self.project.clone(), self.name.clone())
    }

    pub fn same(&self, other: &Self) -> bool {
        self.project == other.project && self.name == other.name
    }
}

/// Text for display. A name or description is other people's input, so drop
/// characters that are invisible or reorder their neighbors. Keys keep them.
pub fn visible(text: &str) -> String {
    text.chars().filter(|c| !hidden(*c)).collect()
}

pub(crate) fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}' | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFFB}'
            | '\u{1BCA0}'..='\u{1BCA3}' | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}')
}

/// Why the rows held are not current.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outdated {
    /// Incus is closed to clients, for example during an upgrade.
    Closed,
    /// The server cannot read the instances.
    Unavailable,
    /// The subscription or the connection was lost.
    Interrupted,
    /// The server's message is not one this client supports.
    Incompatible,
    /// The list does not fit in the largest message this client reads.
    TooLarge,
}

/// Why connecting to workloads did not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectFailure {
    /// This copy has no bundled helper to ask for access.
    NotPackaged,
    /// The bundled helper does not support connecting.
    HelperOutdated,
    /// The app's stored key or certificate cannot be used safely.
    Identity,
    /// The certificate is already trusted, but for Docker only.
    DockerOnly,
    /// The server refused, or did not answer.
    Refused,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InstanceState {
    /// The server does not trust this app with workloads.
    #[default]
    NotConnected,
    Connecting,
    Failed(ConnectFailure),
    /// The server trusted this app before and no longer does.
    Removed,
    /// No list has arrived yet.
    Waiting,
    Current,
    NotCurrent(Outdated),
}

pub type InstanceRows = Arc<[Arc<Instance>]>;

/// What a view shows. Rows are present only when current or last known.
#[derive(Clone, Debug, Default)]
pub struct Instances {
    pub state: InstanceState,
    pub rows: InstanceRows,
    /// There are more instances than the rows given here.
    pub more: bool,
    /// The instance that this app is having created.
    pub making: Option<InstanceKey>,
}

impl Instances {
    /// Whether this app is still having the instance created.
    pub fn is_making(&self, instance: &Instance) -> bool {
        self.making.as_ref() == Some(&instance.key())
    }
}

/// The list for one subscription. Only a complete list makes it current.
#[derive(Debug, Default)]
pub struct Roster {
    state: Option<InstanceState>,
    /// Every instance, including those past the limit. They move up when
    /// others are removed.
    known: BTreeMap<InstanceKey, Arc<Instance>>,
    rows: InstanceRows,
    making: Option<InstanceKey>,
}

impl Roster {
    /// Replace everything held, including rows deleted meanwhile.
    pub fn complete(&mut self, instances: Vec<Instance>) {
        self.known.clear();
        self.state = Some(InstanceState::Current);
        self.insert(instances);
    }

    /// Add or change single rows. Without a current list there is nothing to
    /// change, and the server sends a complete one next.
    pub fn upsert(&mut self, instances: Vec<Instance>) {
        if self.state == Some(InstanceState::Current) {
            self.insert(instances);
        }
    }

    pub fn remove(&mut self, keys: &[InstanceKey]) {
        if self.state == Some(InstanceState::Current) {
            for key in keys {
                self.known.remove(key);
            }
            self.share();
        }
    }

    /// Keep the rows, if there was ever a list, as last known.
    pub fn outdated(&mut self, why: Outdated) {
        self.state = Some(InstanceState::NotCurrent(why));
    }

    /// The server has no first list yet. Rows held stay as last known.
    pub fn pending(&mut self) {
        if self.known.is_empty() {
            self.state = None;
        }
    }

    /// The connection ended. Before the first list there is nothing to keep.
    pub fn disconnected(&mut self) {
        if self.state.is_some() {
            self.outdated(Outdated::Interrupted);
        }
    }

    /// Including those past the limit of what is shown.
    pub fn get(&self, key: &InstanceKey) -> Option<&Arc<Instance>> {
        self.known.get(key)
    }

    /// Nothing may be done to this instance until it has been created. The
    /// list has it earlier.
    pub fn making(&mut self, key: Option<InstanceKey>) {
        self.making = key;
    }

    pub(crate) fn is_making(&self, key: &InstanceKey) -> bool {
        self.making.as_ref() == Some(key)
    }

    pub fn is_current(&self) -> bool {
        self.state == Some(InstanceState::Current)
    }

    pub fn snapshot(&self) -> Instances {
        Instances {
            state: self.state.unwrap_or(InstanceState::Waiting),
            rows: self.rows.clone(),
            more: self.known.len() > self.rows.len(),
            making: self.making.clone(),
        }
    }

    fn insert(&mut self, instances: Vec<Instance>) {
        for instance in instances {
            self.known.insert(instance.key(), Arc::new(instance));
        }
        self.share();
    }

    fn share(&mut self) {
        let shown = self.known.values().take(INSTANCE_LIMIT);
        self.rows = shown.cloned().collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instance(project: &str, name: &str, status: &str) -> Instance {
        Instance {
            project: project.into(),
            name: name.into(),
            kind: "container".into(),
            status: status.into(),
            image: None,
        }
    }

    fn shown(roster: &Roster) -> Vec<(String, String, String)> {
        let row = |i: &Arc<Instance>| (i.project.clone(), i.name.clone(), i.status.clone());
        roster.snapshot().rows.iter().map(row).collect()
    }

    fn row(project: &str, name: &str, status: &str) -> (String, String, String) {
        (project.into(), name.into(), status.into())
    }

    #[test]
    fn equal_names_in_two_projects_are_separate_rows() {
        let mut roster = Roster::default();
        roster.disconnected();
        assert_eq!(roster.snapshot().state, InstanceState::Waiting);
        roster.complete(vec![
            instance("macus-containers", "web", "Running"),
            instance("default", "web", "Running"),
            instance("default", "db", "Stopped"),
        ]);
        roster.upsert(vec![instance("default", "web", "Frozen")]);
        assert_eq!(
            shown(&roster),
            [
                row("default", "db", "Stopped"),
                row("default", "web", "Frozen"),
                row("macus-containers", "web", "Running"),
            ]
        );
        roster.remove(&[("default".into(), "web".into())]);
        assert_eq!(
            shown(&roster),
            [
                row("default", "db", "Stopped"),
                row("macus-containers", "web", "Running"),
            ]
        );
    }

    #[test]
    fn unknown_types_and_statuses_stay_as_received() {
        let mut roster = Roster::default();
        let mut vm = instance("default", "vm", "Reticulating");
        vm.kind = "micro-vm".into();
        vm.image = Some("Debian 13".into());
        roster.complete(vec![vm.clone()]);
        assert_eq!(*roster.snapshot().rows[0], vm);
    }

    #[test]
    fn an_empty_list_is_current() {
        let mut roster = Roster::default();
        roster.complete(vec![]);
        let shown = roster.snapshot();
        assert_eq!(shown.state, InstanceState::Current);
        assert!(shown.rows.is_empty() && !shown.more);
    }

    #[test]
    fn only_a_complete_list_makes_last_known_rows_current() {
        let mut roster = Roster::default();
        roster.complete(vec![
            instance("default", "a", "Running"),
            instance("default", "b", "Running"),
        ]);
        roster.outdated(Outdated::Closed);
        roster.upsert(vec![instance("default", "c", "Running")]);
        roster.remove(&[("default".into(), "a".into())]);
        assert_eq!(
            roster.snapshot().state,
            InstanceState::NotCurrent(Outdated::Closed)
        );
        assert_eq!(shown(&roster).len(), 2);
        roster.complete(vec![instance("default", "b", "Stopped")]);
        assert!(roster.is_current());
        assert_eq!(shown(&roster), [row("default", "b", "Stopped")]);
    }

    #[test]
    fn rows_past_the_limit_move_up_when_others_go() {
        let many = |n: usize| {
            (0..n)
                .map(|i| instance("default", &format!("i{i:05}"), "Running"))
                .collect::<Vec<_>>()
        };
        let mut roster = Roster::default();
        roster.complete(many(INSTANCE_LIMIT));
        assert!(!roster.snapshot().more);
        roster.upsert(vec![instance("default", "a", "Running")]);
        let shown = roster.snapshot();
        assert!(shown.more);
        assert_eq!(shown.rows.len(), INSTANCE_LIMIT);
        assert_eq!(shown.rows[0].name, "a");
        roster.remove(&[("default".into(), "a".into())]);
        let shown = roster.snapshot();
        assert!(!shown.more);
        assert_eq!(shown.rows[INSTANCE_LIMIT - 1].name, "i09999");

        roster.complete(many(INSTANCE_LIMIT + 5));
        assert!(roster.snapshot().more);
        roster.remove(
            &(0..9000)
                .map(|i| ("default".into(), format!("i{i:05}")))
                .collect::<Vec<_>>(),
        );
        let shown = roster.snapshot();
        assert_eq!((shown.rows.len(), shown.more), (1005, false));
        assert_eq!(shown.rows[1004].name, "i10004");
    }

    #[test]
    fn a_pending_server_is_waiting_only_without_rows() {
        let mut roster = Roster::default();
        roster.outdated(Outdated::Interrupted);
        roster.pending();
        assert_eq!(roster.snapshot().state, InstanceState::Waiting);
        roster.complete(vec![instance("default", "a", "Running")]);
        roster.outdated(Outdated::Interrupted);
        roster.pending();
        assert_eq!(
            roster.snapshot().state,
            InstanceState::NotCurrent(Outdated::Interrupted)
        );
    }

    #[test]
    fn invisible_and_reordering_characters_are_dropped() {
        assert_eq!(
            visible("a\u{202E}b\u{200B}c\n\u{7}d\u{E0041}e\u{FEFF}"),
            "abcde"
        );
        assert_eq!(visible("Ünïcode 日本 ภาษา 🙂"), "Ünïcode 日本 ภาษา 🙂");
    }
}
