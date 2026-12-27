//! Settings with sample data. In the app it has a window of its own. Here it
//! shows on a page, so it opens nothing and changes nothing.
use crate::sample::{Scenario, clock, sample};
use gpui_kit::{Context, Entity, Focusable, Window, prelude::*};
use observation::{
    Event, Health, Observation, PROTOCOL, Product, Snapshot, Update,
    pairing::{Access, Agent, Grant},
};
use std::{
    future::{pending, ready},
    rc::Rc,
    time::Duration,
};
use workspace_ui::{
    Installation, Location, Registration, Workspace,
    ready::{Host, Trouble},
    settings::{Settings, Tab},
};

/// What the agents tab shows.
#[derive(Clone, Copy)]
enum Agents {
    Two,
    /// An earlier token still works, and another agent has none that does.
    Loose,
    Unknown,
}

struct Shown {
    tab: Tab,
    scenario: Scenario,
    agents: Agents,
    location: Location,
    /// The longest names, without a space to wrap at.
    long: bool,
}

const fn shown(tab: Tab, scenario: Scenario) -> Shown {
    Shown {
        tab,
        scenario,
        agents: Agents::Two,
        location: Location::System,
        long: false,
    }
}

/// Each scene, and the keys that reach it. Tab goes to the buttons.
const SCENES: [(&str, Shown, &str); 14] = [
    ("General", shown(Tab::General, Scenario::Healthy), ""),
    (
        "Choosing",
        shown(Tab::General, Scenario::Healthy),
        "tab enter",
    ),
    ("Agents", shown(Tab::Agents, Scenario::Healthy), ""),
    (
        "AgentsLoose",
        Shown {
            agents: Agents::Loose,
            ..shown(Tab::Agents, Scenario::Healthy)
        },
        "",
    ),
    (
        "AgentsUnknown",
        Shown {
            agents: Agents::Unknown,
            ..shown(Tab::Agents, Scenario::Healthy)
        },
        "",
    ),
    ("ThisMac", shown(Tab::ThisMac, Scenario::Healthy), ""),
    (
        "Checked",
        shown(Tab::ThisMac, Scenario::Healthy),
        "tab enter",
    ),
    ("Unenrolled", shown(Tab::ThisMac, Scenario::Unenrolled), ""),
    ("Enrolling", shown(Tab::ThisMac, Scenario::Enrolling), ""),
    ("DockerOnly", shown(Tab::ThisMac, Scenario::DockerOnly), ""),
    (
        "Interrupted",
        shown(Tab::ThisMac, Scenario::Interrupted),
        "",
    ),
    ("Upgrading", shown(Tab::ThisMac, Scenario::Upgrading), ""),
    (
        "Moved",
        Shown {
            location: Location::OutsideApplications,
            ..shown(Tab::ThisMac, Scenario::Offline)
        },
        "",
    ),
    (
        "LongNames",
        Shown {
            long: true,
            ..shown(Tab::ThisMac, Scenario::Healthy)
        },
        "",
    ),
];

/// The name of a scene and the keys that reach it.
pub fn scene(index: usize) -> Option<(&'static str, &'static str)> {
    SCENES.get(index).map(|(name, _, keys)| (*name, *keys))
}

/// The view keeps the workspace only as long as someone else does.
pub struct Scene {
    pub view: Entity<Settings>,
    _workspace: Entity<Workspace>,
}

impl Scene {
    pub fn new<T: 'static>(index: usize, window: &mut Window, cx: &mut Context<T>) -> Self {
        let shown = &SCENES[index].1;
        let workspace = cx.new(|cx| {
            let update = match shown.long {
                true => long_names(),
                false => sample(shown.scenario),
            };
            let mut view = Workspace::new(update.observation.clone(), window, cx);
            view.embed();
            view.use_clock(clock);
            view.present(installation(shown.location), cx);
            view.offer_instances(|| {}, |_| {}, cx);
            view.offer_agents(host(shown.agents), window, cx);
            view.receive(update, cx);
            view
        });
        let view = cx.new(|cx| Settings::new(&workspace, shown.tab, cx));
        window.focus(&view.focus_handle(cx), cx);
        Self {
            view,
            _workspace: workspace,
        }
    }
}

fn long_names() -> Update {
    let long = |name: &str| format!("{name}{}", "0123456789abcdef".repeat(8))[..128].to_owned();
    let mut observation = Observation::new(Product::Macus, long("installation-"));
    let generation = observation.begin();
    let snapshot = Snapshot {
        principal: "sample-owner".into(),
        target: long("sample-host-"),
        protocol: PROTOCOL,
        health: Health::Ready,
        access_history: true,
    };
    observation.apply(&generation, Event::Authenticated(snapshot));
    Update {
        observation,
        ..sample(Scenario::Healthy)
    }
}

fn installation(location: Location) -> Installation {
    Installation {
        location,
        inspect: Some(Rc::new(|| {
            let other = "/Users/sample/Downloads/Macus.app/Contents/Helpers/macus";
            Box::pin(ready(Registration::Other(other.into())))
        })),
    }
}

fn host(agents: Agents) -> Host {
    let token = |access, days: u64, in_file| Grant {
        access,
        expires: clock() + Duration::from_secs(days * 86_400),
        active: true,
        in_file,
    };
    let grants = match agents {
        Agents::Unknown => Err(Trouble::NotRunning),
        Agents::Two => Ok(vec![
            (Agent::ClaudeCode, token(Access::Changes, 80, true)),
            (Agent::Codex, token(Access::LookOnly, 73, true)),
        ]),
        Agents::Loose => Ok(vec![
            (Agent::ClaudeCode, token(Access::LookOnly, 80, true)),
            (Agent::ClaudeCode, token(Access::Changes, 80, false)),
            (Agent::Codex, token(Access::Changes, 73, false)),
        ]),
    };
    let grants = grants.map(|grants| grants.into_iter().collect());
    Host {
        location: Rc::new(|| Location::System),
        command: Rc::new(|_| None),
        list: Rc::new(move || Box::pin(ready(grants.clone()))),
        add: Rc::new(|_, _| Box::pin(pending())),
        remove: Rc::new(|_| Box::pin(pending())),
    }
}
