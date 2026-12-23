use observation::{AccessSource, Event, Health, Observation, PROTOCOL, Product, Snapshot};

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
}

pub const SCENARIOS: [(&str, Scenario); 11] = [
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
            access_history: matches!(scenario, Healthy | Starting | Recovered | Upgrading),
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
    }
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
        Starting => AccessSource::CatchingUp,
        Interrupted | Offline | Outdated => AccessSource::Saved,
        Missing => AccessSource::Unsafe,
        Unavailable => AccessSource::Checking,
        Incompatible | Denied => AccessSource::Denied,
    }
}
