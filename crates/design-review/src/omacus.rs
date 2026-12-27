//! Every situation that Now can show, with an invented host. Nothing here
//! comes from a service.
use observation::{Event, Health, Observation, PROTOCOL, Product, Reason, Snapshot, Update};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scenario {
    Ready,
    Starting,
    Failed,
    Connecting,
    Checking,
    Lost,
    LostEarlier,
    NotRunning,
    NoResponse,
    NotSetUp,
    NotOwner,
    NotVerified,
    Version,
    Unreadable,
    Unchecked,
    LongHost,
}

/// The name of each scenario in the review and in the rendered files.
pub const SCENARIOS: [(&str, Scenario); 16] = [
    ("Ready", Scenario::Ready),
    ("Starting", Scenario::Starting),
    ("Failed", Scenario::Failed),
    ("Connecting", Scenario::Connecting),
    ("CheckingAgain", Scenario::Checking),
    ("Lost", Scenario::Lost),
    ("LostEarlier", Scenario::LostEarlier),
    ("NotRunning", Scenario::NotRunning),
    ("NoResponse", Scenario::NoResponse),
    ("NotSetUp", Scenario::NotSetUp),
    ("NotOwner", Scenario::NotOwner),
    ("NotVerified", Scenario::NotVerified),
    ("OtherVersion", Scenario::Version),
    ("Unreadable", Scenario::Unreadable),
    ("NotChecked", Scenario::Unchecked),
    ("LongHost", Scenario::LongHost),
];

pub fn sample(scenario: Scenario) -> Update {
    use Scenario::*;
    let verified = |health| {
        let target = match scenario {
            // As long as the contract allows, without a space to wrap at.
            LongHost => format!("exos-sample-{}", "0123456789abcdef".repeat(8))[..128].into(),
            _ => "exos-sample-cedar-07".into(),
        };
        Event::Authenticated(Snapshot {
            principal: "sample-owner".into(),
            target,
            protocol: PROTOCOL,
            health,
            access_history: false,
        })
    };
    let ready = || verified(Health::Ready);
    let end = Event::Ended;
    let events = match scenario {
        Unchecked | Connecting => vec![],
        Ready | LongHost => vec![ready()],
        Starting => vec![verified(Health::Starting)],
        Failed => vec![verified(Health::Failed)],
        Checking => vec![ready(), Event::Rechecking],
        Lost | LostEarlier => vec![ready(), end(Reason::NoResponse)],
        NotRunning => vec![end(Reason::NotRunning)],
        NoResponse => vec![end(Reason::NoResponse)],
        NotSetUp => vec![Event::Missing],
        NotOwner => vec![end(Reason::NotOwner)],
        NotVerified => vec![end(Reason::NotVerified)],
        Version => vec![end(Reason::Version)],
        Unreadable => vec![end(Reason::Reply)],
    };
    let at = match scenario {
        // 23 November 2026, 14:02 in UTC.
        LostEarlier => UNIX_EPOCH + Duration::from_secs(1_795_442_520),
        _ => SystemTime::now(),
    };
    let mut observation = Observation::new(Product::Omacus, "Sample installation");
    if scenario != Unchecked {
        let generation = observation.begin();
        for event in events {
            observation.apply_at(&generation, event, at);
        }
    }
    Update {
        observation,
        detail: String::new(),
        restricted: false,
        access: None,
        instances: None,
        opened: None,
    }
}
