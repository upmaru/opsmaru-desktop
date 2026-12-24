use observation::{
    AccessSource, ConnectFailure, Event, Health, Instance, InstanceState, Instances, Observation,
    PROTOCOL, Product, Snapshot,
};
use std::sync::Arc;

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
