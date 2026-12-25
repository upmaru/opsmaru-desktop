//! What runs inside one instance. An adapter feeds in what the server says
//! about it. Command lines and working directories can hold passwords, so no
//! type here prints them.

use crate::agents::{self, AgentRow};
use crate::instances::{Instance, InstanceKey, InstanceState, Outdated, Roster, visible};
use crate::redaction::{self, Masked};
use std::{collections::HashMap, fmt, sync::Arc, time::SystemTime};

/// The most processes kept, whatever the server sends.
pub const PROCESS_LIMIT: usize = 4_096;
/// The most addresses kept.
pub const ADDRESS_LIMIT: usize = 8;
/// The most bytes of a command line that the server reads.
const COMMAND_LIMIT: usize = 4_096;

/// A process while it lives. Its PID alone can be used again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ProcessKey {
    pub pid: u64,
    pub started_at: Option<i64>,
}

/// One process as the server described it.
#[derive(Clone, PartialEq)]
pub struct Process {
    pub pid: u64,
    pub parent: u64,
    /// At most 15 bytes on Linux, but the program can choose it. A reading
    /// keeps it without control and invisible characters.
    pub name: String,
    pub state: String,
    /// Seconds since 1970.
    pub started_at: Option<i64>,
    /// Processor time used, in seconds.
    pub cpu_seconds: f64,
    /// Resident memory in bytes.
    pub memory: u64,
    pub details: Details,
}

impl Process {
    pub fn key(&self) -> ProcessKey {
        ProcessKey {
            pid: self.pid,
            started_at: self.started_at,
        }
    }
}

impl fmt::Debug for Process {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Process({}, ..)", self.pid)
    }
}

/// The command line and working directory of one process. Show them only for
/// the process the owner selected. An [`AgentRow`] has the folder of an agent.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Details {
    arguments: Vec<String>,
    directory: Option<String>,
}

impl Details {
    pub fn new(arguments: Vec<String>, directory: Option<String>) -> Self {
        Self {
            arguments,
            directory,
        }
    }

    pub(crate) fn arguments(&self) -> &[String] {
        &self.arguments
    }

    /// Whether the command line reaches the most the server sends, which
    /// does not say that it cut one.
    pub fn may_be_cut(&self) -> bool {
        // One byte ends each argument.
        let sent: usize = self.arguments.iter().map(|a| a.len() + 1).sum();
        sent >= COMMAND_LIMIT
    }

    /// The command line with recognized secrets hidden.
    pub fn command(&self) -> Masked {
        redaction::command(&self.arguments, self.may_be_cut())
    }

    /// The working directory with recognized secrets hidden.
    pub fn directory(&self) -> Option<Masked> {
        self.directory.as_deref().map(redaction::directory)
    }

    /// The whole command line. Only while the owner asks to see it.
    pub fn full_command(&self) -> String {
        redaction::full_command(&self.arguments)
    }

    /// The whole working directory. Only while the owner asks to see it.
    pub fn full_directory(&self) -> Option<String> {
        self.directory.as_deref().map(redaction::clean)
    }
}

impl fmt::Debug for Details {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Details(..)")
    }
}

/// A process and its place in the tree.
#[derive(Clone, Debug, PartialEq)]
pub struct ProcessRow {
    pub process: Process,
    /// 0 for a root.
    pub level: usize,
    /// The row of the parent, which is always earlier.
    pub parent: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    pub address: String,
    /// The server gives none for IPv4.
    pub interface: Option<String>,
}

/// The figures of the instance. The server leaves out what it does not know.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Resources {
    pub cpus: Option<u64>,
    /// Of all the instance's processors together.
    pub cpu_percent: Option<f64>,
    pub memory_total: Option<u64>,
    pub memory_available: Option<u64>,
}

impl Resources {
    pub fn memory_used(&self) -> Option<u64> {
        self.memory_total?.checked_sub(self.memory_available?)
    }
}

/// One reading of an instance. It replaces the one before.
#[derive(Clone, PartialEq)]
pub struct Reading {
    rows: Vec<ProcessRow>,
    agents: Vec<AgentRow>,
    total: u64,
    addresses: Vec<Address>,
    more_addresses: usize,
    resources: Resources,
}

impl Reading {
    /// `total` counts all processes, listed or not.
    pub fn new(
        mut processes: Vec<Process>,
        total: u64,
        mut addresses: Vec<Address>,
        resources: Resources,
    ) -> Self {
        processes.sort_by_key(|process| process.pid);
        let total = total.max(processes.len() as u64);
        processes.truncate(PROCESS_LIMIT);
        for process in &mut processes {
            process.name = visible(&process.name);
            process.state = visible(&process.state);
        }
        let more_addresses = addresses.len().saturating_sub(ADDRESS_LIMIT);
        addresses.truncate(ADDRESS_LIMIT);
        let rows = tree(processes);
        Self {
            agents: agents::find(&rows),
            rows,
            total,
            addresses,
            more_addresses,
            resources,
        }
    }

    /// Every listed process once, each below its parent and in PID order.
    pub fn rows(&self) -> &[ProcessRow] {
        &self.rows
    }

    /// The coding agents among the listed processes, in the order of the rows.
    pub fn agents(&self) -> &[AgentRow] {
        &self.agents
    }

    pub fn find(&self, key: ProcessKey) -> Option<&ProcessRow> {
        self.rows.iter().find(|row| row.process.key() == key)
    }

    /// All processes, including those that are not listed.
    pub fn total(&self) -> u64 {
        self.total
    }

    pub fn addresses(&self) -> &[Address] {
        &self.addresses
    }

    /// How many addresses are left out.
    pub fn more_addresses(&self) -> usize {
        self.more_addresses
    }

    pub fn resources(&self) -> Resources {
        self.resources
    }

    /// When the instance started: the start of its first process. The boot
    /// time in a container would be that of the machine around it.
    pub fn started_at(&self) -> Option<i64> {
        let first = self.rows.iter().find(|row| row.process.pid == 1)?;
        first.process.started_at
    }
}

impl fmt::Debug for Reading {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Reading({} processes, ..)", self.total)
    }
}

/// Order processes, sorted by PID, as a tree. The server reads them one after
/// the other, so a parent can be missing and parents can form a loop.
fn tree(processes: Vec<Process>) -> Vec<ProcessRow> {
    // Of two with one PID, the first is the parent.
    let mut listed = HashMap::with_capacity(processes.len());
    for (index, process) in processes.iter().enumerate() {
        listed.entry(process.pid).or_insert(index);
    }
    let parents: Vec<Option<usize>> = processes
        .iter()
        .enumerate()
        .map(|(index, process)| listed.get(&process.parent).copied().filter(|p| *p != index))
        .collect();
    let mut children = vec![Vec::new(); processes.len()];
    for (index, parent) in parents.iter().enumerate() {
        if let Some(parent) = parent {
            children[*parent].push(index);
        }
    }
    let mut order = Vec::with_capacity(processes.len());
    let mut placed = vec![None; processes.len()];
    let mut place = |root: usize, placed: &mut Vec<Option<usize>>| {
        let mut open = vec![(root, 0, None)];
        while let Some((index, level, parent)) = open.pop() {
            if placed[index].is_some() {
                continue;
            }
            let row = order.len();
            placed[index] = Some(row);
            order.push((index, level, parent));
            let below = children[index].iter().rev();
            open.extend(below.map(|child| (*child, level + 1, Some(row))));
        }
    };
    for (index, parent) in parents.iter().enumerate() {
        if parent.is_none() {
            place(index, &mut placed);
        }
    }
    // What is left hangs from a loop. Start with its lowest PID.
    for index in 0..processes.len() {
        if placed[index].is_some() {
            continue;
        }
        let mut seen = std::collections::HashSet::new();
        let mut member = index;
        while seen.insert(member) {
            member = parents[member].expect("a process without a parent is placed");
        }
        let mut root = member;
        let mut next = parents[member].expect("a loop has parents");
        while next != member {
            root = root.min(next);
            next = parents[next].expect("a loop has parents");
        }
        place(root, &mut placed);
    }
    let mut processes: Vec<_> = processes.into_iter().map(Some).collect();
    order
        .into_iter()
        .map(|(index, level, parent)| ProcessRow {
            process: processes[index].take().expect("placed once"),
            level,
            parent,
        })
        .collect()
}

/// What the server says about the instance, or what became of asking it.
#[derive(Clone, Debug, PartialEq)]
pub enum Report {
    Reading(Reading),
    /// No reading has arrived yet.
    Pending,
    NotRunning,
    /// The server does not list the instance.
    NotListed,
    /// The image has no shell to read with.
    NoShell,
    /// The virtual machine's agent does not answer.
    AgentSilent,
    /// Incus is closed to clients. The server also says this for a moment
    /// whenever its reading ends.
    Closed,
    TooLarge,
    /// The server watches as many instances as it can.
    Busy,
    /// The server does not accept this name.
    BadName,
    Incompatible,
    /// The server does not read the instance, for a reason of its own.
    Unavailable,
    /// The subscription, or the connection, was lost.
    Lost,
    /// The server does not trust this connection with the instance.
    Refused,
}

/// Why there is no current reading, although one is wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    AgentSilent,
    Closed,
    TooLarge,
    Busy,
    Interrupted,
    Incompatible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadingState {
    /// The first reading has not arrived.
    Waiting,
    Live,
    NotRunning,
    /// The list reported the instance removed. A new one with the same name
    /// is another instance.
    Gone,
    NoShell,
    /// The server cannot watch an instance with this name.
    BadName,
    /// An earlier reading, if there is one, is the last known.
    NotCurrent(Missing),
}

/// What a view shows of the open instance.
#[derive(Clone, Debug)]
pub struct Opened {
    pub key: InstanceKey,
    pub state: ReadingState,
    /// As the list last described it.
    pub instance: Option<Arc<Instance>>,
    /// Whether the list, and so the status, is current.
    pub listed: bool,
    pub reading: Option<Arc<Reading>>,
    /// When the reading stopped being current.
    pub since: Option<SystemTime>,
}

/// One instance from when the owner opens it until they leave it. It says
/// what is known from the list and from the server's answers together.
#[derive(Debug)]
pub struct Visit {
    key: InstanceKey,
    instance: Option<Arc<Instance>>,
    list: InstanceState,
    gone: bool,
    /// The last answer that still holds. A reading is kept apart.
    answer: Option<Report>,
    reading: Option<Arc<Reading>>,
    since: Option<SystemTime>,
}

impl Visit {
    pub fn new(key: InstanceKey) -> Self {
        Self {
            key,
            instance: None,
            list: InstanceState::Waiting,
            gone: false,
            answer: None,
            reading: None,
            since: None,
        }
    }

    pub fn key(&self) -> &InstanceKey {
        &self.key
    }

    /// Whether the list reported this instance removed. That stays true.
    pub fn is_gone(&self) -> bool {
        self.gone
    }

    /// Whether the current list has the instance, so that it can be watched.
    pub fn is_listed(&self) -> bool {
        self.list == InstanceState::Current && !self.gone
    }

    pub fn is_live(&self) -> bool {
        self.state() == ReadingState::Live
    }

    /// Follow the list. It alone decides whether the instance exists, and
    /// while it is current whether it runs.
    pub fn follow(&mut self, roster: &Roster, now: SystemTime) {
        self.list = roster.snapshot().state;
        if self.list == InstanceState::Current && !self.gone {
            match roster.get(&self.key) {
                Some(instance) => self.instance = Some(instance.clone()),
                None => self.gone = true,
            }
        }
        self.settle(now);
    }

    /// Take an answer about this instance.
    pub fn report(&mut self, report: Report, now: SystemTime) {
        match report {
            Report::Reading(reading) => {
                self.reading = Some(Arc::new(reading));
                self.since = None;
                self.answer = None;
            }
            // A server that starts to read again does not make the last
            // reading wrong, or current.
            Report::Pending if self.reading.is_some() => {
                // It has admitted this app by now, so it is no longer busy.
                if matches!(self.answer, None | Some(Report::Busy)) {
                    self.answer = Some(Report::Lost);
                }
            }
            Report::Pending => self.answer = None,
            Report::Refused => {
                self.reading = None;
                self.answer = Some(Report::Lost);
            }
            report => self.answer = Some(report),
        }
        self.settle(now);
    }

    /// Nobody sees the instance. Drop what was read, so that it cannot
    /// return as if it were current.
    pub fn hide(&mut self) {
        self.list = InstanceState::Waiting;
        self.answer = None;
        self.reading = None;
        self.since = None;
    }

    pub fn snapshot(&self) -> Opened {
        Opened {
            key: self.key.clone(),
            state: self.state(),
            instance: self.instance.clone(),
            listed: self.is_listed(),
            reading: self.reading.clone(),
            since: self.since,
        }
    }

    fn state(&self) -> ReadingState {
        use ReadingState::{BadName, Gone, Live, NoShell, NotCurrent, NotRunning, Waiting};
        if self.gone {
            return Gone;
        }
        if self.answer == Some(Report::BadName) {
            return BadName;
        }
        let current = self.list == InstanceState::Current;
        if current && self.instance.as_ref().is_none_or(|i| i.status != "Running") {
            return NotRunning;
        }
        let Some(answer) = &self.answer else {
            return match (&self.reading, self.list) {
                (Some(_), _) => Live,
                // Without the list there is nothing to ask for.
                (None, InstanceState::NotCurrent(why)) => NotCurrent(match why {
                    Outdated::Closed => Missing::Closed,
                    Outdated::Incompatible => Missing::Incompatible,
                    _ => Missing::Interrupted,
                }),
                _ => Waiting,
            };
        };
        NotCurrent(match answer {
            // The server keeps saying so after a start, until it reads.
            Report::NotRunning if !current => return NotRunning,
            Report::NotRunning | Report::NotListed => return Waiting,
            Report::NoShell => return NoShell,
            Report::AgentSilent => Missing::AgentSilent,
            Report::Closed if self.list == InstanceState::NotCurrent(Outdated::Closed) => {
                Missing::Closed
            }
            Report::TooLarge => Missing::TooLarge,
            Report::Busy => Missing::Busy,
            Report::Incompatible => Missing::Incompatible,
            _ => Missing::Interrupted,
        })
    }

    /// Keep a reading only while it is current or the last known one.
    fn settle(&mut self, now: SystemTime) {
        match self.state() {
            ReadingState::Live => self.since = None,
            ReadingState::NotCurrent(_) if self.reading.is_some() => {
                self.since.get_or_insert(now);
            }
            state => {
                self.reading = None;
                self.since = None;
                // What was said about one run does not hold for the next.
                // An unsupported message does.
                if state == ReadingState::NotRunning
                    && self.list == InstanceState::Current
                    && self.answer != Some(Report::Incompatible)
                {
                    self.answer = None;
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "reading_tests.rs"]
mod tests;
