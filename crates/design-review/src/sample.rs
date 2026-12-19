use observation::{Event, Health, Observation, PROTOCOL, Product, Snapshot};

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
    Denied,
    Upgrading,
}

pub const SCENARIOS: [(&str, Scenario); 10] = [
    ("Healthy", Scenario::Healthy),
    ("Starting", Scenario::Starting),
    ("Interrupted", Scenario::Interrupted),
    ("Recovered", Scenario::Recovered),
    ("Missing", Scenario::Missing),
    ("Offline", Scenario::Offline),
    ("Unavailable", Scenario::Unavailable),
    ("Incompatible", Scenario::Incompatible),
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
