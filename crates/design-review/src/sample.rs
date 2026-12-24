use observation::{
    AccessSource, Address, ConnectFailure, Details, Event, Health, Instance, InstanceKey,
    InstanceState, Instances, Observation, Opened, Outdated, PROTOCOL, Process, Product, Reading,
    Report, Resources, Roster, Snapshot, Visit,
};
use std::{
    sync::Arc,
    time::{Duration, UNIX_EPOCH},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scenario {
    Healthy,
    Starting,
    Interrupted,
    Recovered,
    Missing,
    Offline,
    Unavailable,
    Incompatible,
    Outdated,
    Denied,
    Upgrading,
    // Healthy, with another state of the list on the Instances page.
    Unenrolled,
    Enrolling,
    DockerOnly,
    Untrusted,
    Pending,
    Empty,
    Closed,
}

impl Scenario {
    /// Whether it differs from Healthy only on the Instances page.
    pub fn list_only(self) -> bool {
        use Scenario::*;
        matches!(
            self,
            Unenrolled | Enrolling | DockerOnly | Untrusted | Pending | Empty | Closed
        )
    }
}

pub const SCENARIOS: [(&str, Scenario); 18] = [
    ("Healthy", Scenario::Healthy),
    ("Starting", Scenario::Starting),
    ("Interrupted", Scenario::Interrupted),
    ("Recovered", Scenario::Recovered),
    ("Missing", Scenario::Missing),
    ("Offline", Scenario::Offline),
    ("Unavailable", Scenario::Unavailable),
    ("Incompatible", Scenario::Incompatible),
    ("Outdated", Scenario::Outdated),
    ("Denied", Scenario::Denied),
    ("Upgrading", Scenario::Upgrading),
    ("Unenrolled", Scenario::Unenrolled),
    ("Enrolling", Scenario::Enrolling),
    ("DockerOnly", Scenario::DockerOnly),
    ("Untrusted", Scenario::Untrusted),
    ("Pending", Scenario::Pending),
    ("Empty", Scenario::Empty),
    ("Closed", Scenario::Closed),
];

pub fn sample(scenario: Scenario) -> observation::Update {
    use Scenario::*;
    let mut observation = Observation::new(Product::Macus, "Sample installation");
    let verified = || {
        Event::Authenticated(Snapshot {
            principal: "sample-owner".into(),
            target: "Cedar Lab 07".into(),
            protocol: PROTOCOL,
            health: if scenario == Starting {
                Health::Starting
            } else {
                Health::Ready
            },
            access_history: scenario.list_only()
                || matches!(scenario, Healthy | Starting | Recovered | Upgrading),
        })
    };
    if scenario != Unavailable {
        let generation = observation.begin();
        let event = match scenario {
            Denied => Event::Denied,
            Missing => Event::Missing,
            Offline => Event::Offline,
            Incompatible => Event::Incompatible,
            Outdated => Event::Outdated,
            _ => verified(),
        };
        observation.apply(&generation, event);
        if matches!(scenario, Interrupted | Recovered) {
            observation.apply(&generation, Event::Offline);
            if scenario == Recovered {
                let retry = observation.begin();
                observation.apply(&retry, verified());
            }
        }
    }
    let detail = if scenario == Upgrading {
        "Upgrade · verifying · Instance access closed · Resources unavailable"
    } else {
        ""
    };
    observation::Update {
        observation,
        detail: detail.into(),
        access: None,
        instances: Some(instances(scenario)),
        opened: None,
    }
}

/// The list each scenario supplies. The workspace reads it only on its page.
fn instances(scenario: Scenario) -> Instances {
    use Scenario::*;
    let state = match scenario {
        Healthy | Recovered | Empty => InstanceState::Current,
        Starting => InstanceState::NotCurrent(observation::Outdated::Unavailable),
        Interrupted => InstanceState::NotCurrent(observation::Outdated::Interrupted),
        Upgrading | Closed => InstanceState::NotCurrent(observation::Outdated::Closed),
        Unenrolled => InstanceState::NotConnected,
        Enrolling => InstanceState::Connecting,
        DockerOnly => InstanceState::Failed(ConnectFailure::DockerOnly),
        Untrusted => InstanceState::Removed,
        Missing | Offline | Unavailable | Incompatible | Outdated | Denied | Pending => {
            InstanceState::Waiting
        }
    };
    let rows = match scenario {
        Healthy | Recovered | Interrupted | Upgrading | Closed => instance_rows(),
        _ => Vec::new(),
    };
    Instances {
        state,
        rows: rows.into_iter().map(Arc::new).collect(),
        more: false,
    }
}

/// Synthetic instances in the adapter's order: project, then name.
pub fn instance_rows() -> Vec<Instance> {
    const LONG: &str = "sample-instance-with-a-name-longer-than-its-column";
    [
        (
            "default",
            "sample-build",
            "container",
            "Stopped",
            Some("Sample Linux 12"),
        ),
        (
            "default",
            LONG,
            "container",
            "Running",
            Some("Sample Linux 12 with a description longer than its column"),
        ),
        (
            "default",
            "sample-vm",
            "virtual-machine",
            "Running",
            Some("Sample Linux 13"),
        ),
        (
            "default",
            "sample-web",
            "container",
            "Running",
            Some("Sample Linux 13"),
        ),
        (
            "macus-containers",
            "sample-engine",
            "container",
            "Running",
            None,
        ),
        (
            "sample-project",
            "sample-desktop",
            "virtual-machine",
            "Stopped",
            Some("Sample Desktop 7"),
        ),
        (
            "sample-project",
            "sample-web",
            "container",
            "Running",
            Some("Sample Linux 12"),
        ),
    ]
    .map(|(project, name, kind, status, image)| Instance {
        project: project.into(),
        name: name.into(),
        kind: kind.into(),
        status: status.into(),
        image: image.map(Into::into),
    })
    .into()
}

/// Synthetic access history. Its times have the gateway's form.
pub fn history(rows: usize) -> observation::Access {
    let rows = (0..rows)
        .map(|i| {
            let error = i % 10 == 1;
            observation::RequestFields {
                id: format!("sample-{i}"),
                // The gateway's form: UTC with milliseconds.
                time: Some(format!(
                    "2026-11-23T10:{:02}:{:02}.{:03}Z",
                    i / 6000,
                    i / 100 % 60,
                    i % 100 * 10
                )),
                protocol: Some(if i % 2 == 0 { "incus" } else { "docker" }.into()),
                method: Some(if error { "POST" } else { "GET" }.into()),
                path: Some(format!("/sample-instances/{i}")),
                status: Some(if error { 403 } else { 200 }),
                outcome: Some(if error { "denied" } else { "ok" }.into()),
                admitted_as: Some("sample owner".into()),
                // Dropped records, both together, then a sequence gap.
                dropped_before: (i == 2 || i == 3).then_some(3),
                sequence_gap: (i == 3 || i == 4).then_some(2),
            }
            .into_shared()
        })
        .collect();
    observation::Access {
        rows,
        ..Default::default()
    }
}

/// The history source each scenario declares.
pub fn source(scenario: Scenario) -> AccessSource {
    use Scenario::*;
    match scenario {
        Healthy | Recovered | Upgrading => AccessSource::Live,
        Unenrolled | Enrolling | DockerOnly | Untrusted | Pending | Empty | Closed => {
            AccessSource::Live
        }
        Starting => AccessSource::CatchingUp,
        Interrupted | Offline | Outdated => AccessSource::Saved,
        Missing => AccessSource::Unsafe,
        Unavailable => AccessSource::Checking,
        Incompatible | Denied => AccessSource::Denied,
    }
}

/// What the review shows of an open instance, apart from the scenario.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Live,
    /// More processes than the reading lists.
    Many,
    Waiting,
    NotRunning,
    Gone,
    NoShell,
    BadName,
    // An earlier reading stays as last known.
    AgentSilent,
    Closed,
    TooLarge,
    Busy,
    Interrupted,
    Incompatible,
}

pub const SCENES: [(&str, Scene); 13] = [
    ("Live", Scene::Live),
    ("ManyProcesses", Scene::Many),
    ("Waiting", Scene::Waiting),
    ("NotRunning", Scene::NotRunning),
    ("Gone", Scene::Gone),
    ("NoShell", Scene::NoShell),
    ("BadName", Scene::BadName),
    ("AgentSilent", Scene::AgentSilent),
    ("IncusClosed", Scene::Closed),
    ("TooLarge", Scene::TooLarge),
    ("Busy", Scene::Busy),
    ("ReadingLost", Scene::Interrupted),
    ("WrongVersion", Scene::Incompatible),
];

/// 2026-11-23 10:15 UTC.
const NOW: i64 = 1_795_428_900;

/// The instance as the adapter would describe it, by the same rules.
pub fn opened(scene: Scene, key: &InstanceKey) -> Opened {
    let now = UNIX_EPOCH + Duration::from_secs(NOW as u64);
    let mut rows = instance_rows();
    let vm = rows.iter().any(|row| {
        let same = row.key() == *key;
        same && row.kind == "virtual-machine"
    });
    if scene == Scene::NotRunning {
        for row in rows.iter_mut().filter(|row| row.key() == *key) {
            row.status = "Stopped".into();
        }
    }
    let mut roster = Roster::default();
    roster.complete(rows);
    let mut visit = Visit::new(key.clone());
    visit.follow(&roster, now);
    let read = match scene {
        Scene::Waiting | Scene::NotRunning | Scene::NoShell | Scene::BadName => None,
        Scene::Many => Some(many()),
        _ if vm => Some(virtual_machine()),
        _ => Some(container()),
    };
    if let Some(reading) = read {
        visit.report(Report::Reading(reading), now);
    }
    let report = match scene {
        Scene::Live | Scene::Many => return visit.snapshot(),
        Scene::Waiting => Report::Pending,
        Scene::NotRunning => Report::NotRunning,
        Scene::Gone => {
            roster.remove(std::slice::from_ref(key));
            visit.follow(&roster, now);
            return visit.snapshot();
        }
        Scene::NoShell => Report::NoShell,
        Scene::BadName => Report::BadName,
        Scene::AgentSilent => Report::AgentSilent,
        Scene::Closed => {
            roster.outdated(Outdated::Closed);
            visit.follow(&roster, now);
            Report::Closed
        }
        Scene::TooLarge => Report::TooLarge,
        Scene::Busy => Report::Busy,
        Scene::Interrupted => Report::Lost,
        Scene::Incompatible => Report::Incompatible,
    };
    visit.report(report, now);
    visit.snapshot()
}

/// PID, parent, name, state, processor seconds, memory in KiB, command line
/// and working directory. All invented. Nothing comes from an instance.
type Sample = (
    u64,
    u64,
    &'static str,
    &'static str,
    f64,
    u64,
    &'static [&'static str],
    Option<&'static str>,
);

fn process((pid, parent, name, state, cpu_seconds, memory, args, cwd): Sample) -> Process {
    Process {
        pid,
        parent,
        name: name.into(),
        state: state.into(),
        started_at: Some(NOW - 90_000 + pid as i64 * 7),
        cpu_seconds,
        memory: memory * 1024,
        details: Details::new(
            args.iter().map(|arg| (*arg).to_owned()).collect(),
            cwd.map(Into::into),
        ),
    }
}

fn address(address: &str, interface: Option<&str>) -> Address {
    Address {
        address: address.into(),
        interface: interface.map(Into::into),
    }
}

fn container() -> Reading {
    const PROCESSES: [Sample; 9] = [
        (
            1,
            0,
            "sample-init",
            "S",
            1.4,
            2_048,
            &["/sbin/sample-init"],
            Some("/"),
        ),
        (
            84,
            1,
            "sample-web",
            "S",
            312.6,
            84_480,
            &["sample-web", "--port", "8080", "--password", "example-one"],
            Some("/srv/sample"),
        ),
        (
            91,
            84,
            "sample-worker",
            "R",
            4_210.2,
            132_096,
            &["sample-worker", "1"],
            Some("/srv/sample"),
        ),
        (
            92,
            84,
            "sample-worker",
            "S",
            3_985.7,
            129_024,
            &["sample-worker", "2"],
            Some("/srv/sample"),
        ),
        (
            120,
            1,
            "sample-cron",
            "S",
            0.8,
            3_072,
            &["sample-cron", "-f"],
            Some("/"),
        ),
        (
            340,
            120,
            "sh",
            "S",
            0.0,
            1_536,
            &["sh", "-c", "sample-backup --token example-two"],
            Some("/"),
        ),
        (
            341,
            340,
            "sample-backup",
            "D",
            27.9,
            20_480,
            &[
                "sample-backup",
                "--token",
                "example-two",
                "--database",
                "postgres://sample:example-three@db.example/sample",
                "--exclude",
                "/srv/sample/cache and previews",
                "--compress",
                "--keep",
                "14",
                "--target",
                "/var/backups/sample/2026-11-23/a-directory-name-that-does-not-fit-on-one-line-of-this-box",
                "--exclude",
                "/srv/sample/uploads/temporary",
                "--exclude",
                "/srv/sample/uploads/previous",
                "--report",
                "https://reports.example/sample?access_token=example-four&format=text",
                "--verbose",
            ],
            Some("/var/backups/token=example-five"),
        ),
        (350, 120, "sample-old", "Z", 0.1, 0, &[], None),
        // Started from outside, so its parent is not in the instance.
        (512, 509, "sh", "S", 0.0, 1_600, &["sh"], Some("/root")),
    ];
    Reading::new(
        PROCESSES.map(process).into(),
        PROCESSES.len() as u64,
        vec![
            address("192.0.2.24", None),
            address("2001:db8:7::24", Some("eth0")),
        ],
        Resources {
            cpus: Some(4),
            cpu_percent: Some(12.4),
            memory_total: Some(2 << 30),
            memory_available: Some((2 << 30) - (438 << 20)),
        },
    )
}

fn virtual_machine() -> Reading {
    const PROCESSES: [Sample; 10] = [
        (
            1,
            0,
            "sample-init",
            "S",
            6.2,
            11_264,
            &["/usr/lib/sample-init", "--system"],
            Some("/"),
        ),
        // The kernel's own have no command line.
        (2, 0, "sample-kernel", "S", 0.0, 0, &[], Some("/")),
        (15, 2, "sample-kwork/0", "I", 2.3, 0, &[], Some("/")),
        (16, 2, "sample-kwork/1", "I", 1.9, 0, &[], Some("/")),
        (
            301,
            1,
            "sample-journal",
            "S",
            14.5,
            28_672,
            &["sample-journal"],
            Some("/"),
        ),
        (
            377,
            1,
            "incus-agent",
            "S",
            9.1,
            18_432,
            &["incus-agent"],
            Some("/"),
        ),
        (
            410,
            1,
            "sample-login",
            "S",
            0.4,
            6_144,
            &["sample-login"],
            Some("/"),
        ),
        (
            603,
            410,
            "sample-shell",
            "S",
            0.1,
            5_120,
            &["-sample-shell"],
            Some("/home/sample"),
        ),
        (
            644,
            603,
            "sample-build",
            "R",
            98_412.0,
            1_887_436,
            &["sample-build", "--jobs", "4"],
            Some("/home/sample/work"),
        ),
        (
            702,
            1,
            "sample-db",
            "S",
            731.0,
            524_288,
            &["sample-db", "-D", "/var/lib/sample"],
            Some("/var/lib/sample"),
        ),
    ];
    let addresses = (1..=11).map(|n| match n {
        1 => address("192.0.2.31", None),
        n => address(
            &format!("2001:db8:7:{n}:5054:ff:fe00:{n:x}"),
            Some(if n < 6 { "enp5s0" } else { "sample0" }),
        ),
    });
    Reading::new(
        PROCESSES.map(process).into(),
        PROCESSES.len() as u64,
        addresses.collect(),
        Resources {
            cpus: Some(2),
            // The first reading after a start has none.
            cpu_percent: None,
            memory_total: Some(16 << 30),
            memory_available: Some(11 << 30),
        },
    )
}

/// As many processes as a reading lists, of more, ten levels deep.
fn many() -> Reading {
    let processes = (1..=observation::PROCESS_LIMIT as u64).map(|pid| {
        let parent = if pid % 10 == 1 {
            pid.min(2) - 1
        } else {
            pid - 1
        };
        process((
            pid,
            parent,
            "sample-task",
            "S",
            pid as f64 / 8.,
            pid % 97 * 128,
            &["sample-task", "--queue", "sample"],
            Some("/srv/sample"),
        ))
    });
    Reading::new(
        processes.collect(),
        5_210,
        vec![address("192.0.2.77", None)],
        Resources {
            cpus: Some(10),
            cpu_percent: Some(63.),
            memory_total: Some(8 << 30),
            memory_available: Some(3 << 30),
        },
    )
}
