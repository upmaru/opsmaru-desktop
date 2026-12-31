//! Every state of Connect and Ready, which follow the pages of `setup`, with
//! invented facts. No agent gets access here, and nothing looks at this
//! computer.
use crate::sample::clock;
use gpui_kit::{Context, Window};
use observation::{
    ConnectFailure, Connection, Event, Health, InstanceState, Instances, Observation, PROTOCOL,
    Product, Snapshot, Update,
    pairing::{Access, Agent, Grant, Grants},
};
use std::{
    cell::Cell,
    future::{pending, ready},
    rc::Rc,
    time::Duration,
};
use workspace_ui::{
    Location, Workspace,
    ready::{Host, ProjectAccess, Projects, Trouble},
};

/// Connect, and what the gateway says about this app in each scene.
pub const CONNECT: [(&str, Option<InstanceState>); 8] = [
    ("ConnectNotConnected", Some(InstanceState::NotConnected)),
    ("ConnectConnecting", Some(InstanceState::Connecting)),
    (
        "ConnectFailed",
        Some(InstanceState::Failed(ConnectFailure::Refused)),
    ),
    (
        "ConnectHelperOutdated",
        Some(InstanceState::Failed(ConnectFailure::HelperOutdated)),
    ),
    ("ConnectRemoved", Some(InstanceState::Removed)),
    ("ConnectWaiting", Some(InstanceState::Waiting)),
    ("ConnectConnected", Some(InstanceState::Current)),
    // No gateway answers.
    ("ConnectOffline", None),
];

pub fn update(state: Option<InstanceState>) -> Update {
    let mut observation = Observation::new(Product::Macus, "Sample installation");
    let generation = observation.begin();
    let event = match state {
        Some(_) => Event::Authenticated(Snapshot {
            principal: "sample-owner".into(),
            target: "sample-host".into(),
            protocol: PROTOCOL,
            health: Health::Ready,
            access_history: true,
        }),
        None => Event::Offline,
    };
    observation.apply(&generation, event);
    debug_assert_eq!(
        observation.connection() == Connection::Live,
        state.is_some()
    );
    Update {
        observation,
        detail: String::new(),
        restricted: false,
        access: None,
        instances: state.map(|state| Instances {
            state,
            rows: Default::default(),
            more: false,
            making: None,
        }),
        opened: None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    /// The end of the first run.
    First,
    Reading,
    NoAccess,
    Chosen,
    Issuing,
    Copied,
    LookOnly,
    Changes,
    Changing,
    Changed,
    ChangeFailed,
    Earlier,
    Elsewhere,
    Ended,
    Removed,
    Codex,
    Other,
    NotRunning,
    ServerOutdated,
    Moved,
    LongPath,
    FirstRequest,
    ProjectLookOnly,
    ProjectAccess,
    ProjectWaiting,
    Agreement,
    Withdrawal,
    Unavailable,
    Terminal,
    /// Two agents have access. Codex can only look.
    Both,
    /// Both can ask for changes. An example has this file without the scenes
    /// of projects, which use it.
    #[allow(dead_code)]
    BothChange,
    /// All three have access. The other client can only look.
    #[allow(dead_code)]
    Three,
}

/// The name of a scene and the keys that reach it, Connect first.
pub fn scene(index: usize) -> Option<(&'static str, &'static str)> {
    match index.checked_sub(CONNECT.len()) {
        None => Some((CONNECT[index].0, "")),
        Some(index) => SCENES.get(index).map(|&(name, _, keys)| (name, keys)),
    }
}

/// Show a scene in a new workspace that has its pages.
pub fn show(index: usize, view: &mut Workspace, w: &mut Window, cx: &mut Context<Workspace>) {
    let after = index.checked_sub(CONNECT.len());
    let scene = after.map_or(Scene::First, |index| SCENES[index].1);
    view.use_clock(clock);
    use ProjectAccess::*;
    let projects = match scene {
        Scene::FirstRequest | Scene::ProjectLookOnly | Scene::Terminal => {
            Some(Projects::Known(vec![]))
        }
        Scene::ProjectAccess => Some(Projects::Known(vec![
            Look("shop".into()),
            Look("garden".into()),
        ])),
        Scene::ProjectWaiting => Some(Projects::Known(vec![Waiting("garden".into())])),
        Scene::Agreement => Some(Projects::AgreementNeeded),
        Scene::Withdrawal => Some(Projects::Withdrawing),
        Scene::Unavailable => Some(Projects::Unavailable),
        _ => None,
    };
    let adapter = if projects.is_some() {
        project_host(scene)
    } else {
        host(scene)
    };
    view.offer_agents(adapter, w, cx);
    if let Some(claude) = projects {
        let others = [claude, Projects::Known(vec![]), Projects::Known(vec![])];
        let open = (scene != Scene::Terminal).then_some(open_project as fn(Agent) -> Projects);
        view.rehearse_agent_projects(others, open, cx);
    }
    let state = match after {
        None => CONNECT[index].1,
        Some(_) => Some(InstanceState::Current),
    };
    if scene == Scene::First {
        view.rehearse_connect(w, cx);
        view.receive(update(state), cx);
    } else {
        view.receive(update(state), cx);
        view.connect_agent(w, cx);
    }
}

/// Each scene, its name and the keys that reach it. Tab goes to the tabs, Copy,
/// the buttons for the access and then the switch.
pub const SCENES: [(&str, Scene, &str); 29] = [
    ("ReadyFirst", Scene::First, "tab enter"),
    ("ReadyReading", Scene::Reading, ""),
    ("ReadyNoAccess", Scene::NoAccess, ""),
    ("ReadyChosen", Scene::Chosen, "tab tab tab space"),
    ("ReadyIssuing", Scene::Issuing, "tab tab enter"),
    ("ReadyCopied", Scene::Copied, "tab tab enter"),
    ("ReadyLookOnly", Scene::LookOnly, ""),
    ("ReadyChanges", Scene::Changes, ""),
    ("ReadyChanging", Scene::Changing, "tab tab tab tab space"),
    ("ReadyChanged", Scene::Changed, "tab tab tab tab space"),
    (
        "ReadyChangeFailed",
        Scene::ChangeFailed,
        "tab tab tab tab space",
    ),
    ("ReadyEarlierToken", Scene::Earlier, ""),
    ("ReadyElsewhere", Scene::Elsewhere, ""),
    ("ReadyEnded", Scene::Ended, ""),
    ("ReadyRemoved", Scene::Removed, "tab tab tab enter"),
    ("ReadyCodex", Scene::Codex, "tab right enter"),
    ("ReadyOther", Scene::Other, "tab right right enter"),
    ("ReadyNotRunning", Scene::NotRunning, ""),
    ("ReadyServerOutdated", Scene::ServerOutdated, ""),
    ("ReadyMoved", Scene::Moved, ""),
    ("ReadyLongPath", Scene::LongPath, ""),
    ("ReadyFirstRequest", Scene::FirstRequest, ""),
    ("ReadyProjectLookOnly", Scene::ProjectLookOnly, ""),
    ("ReadyWithProjects", Scene::ProjectAccess, ""),
    ("ReadyNotConfirmed", Scene::ProjectWaiting, ""),
    ("ReadyAgreeAgain", Scene::Agreement, ""),
    ("ReadyWithdrawing", Scene::Withdrawal, ""),
    ("ReadyNoAnswer", Scene::Unavailable, ""),
    ("ReadyTerminal", Scene::Terminal, ""),
];

/// The project card is a separate scene. Here the owner has chosen a
/// sample project for just the agent on the selected tab.
fn open_project(_: Agent) -> Projects {
    Projects::Known(vec![ProjectAccess::Look("shop".into())])
}

fn token(access: Access) -> Grant {
    Grant {
        access,
        expires: clock() + Duration::from_secs(80 * 86_400),
        active: true,
        in_file: true,
    }
}

pub fn grants(scene: Scene) -> Result<Grants, Trouble> {
    use Access::*;
    let loose = |access| Grant {
        in_file: false,
        ..token(access)
    };
    let claude = |grant| vec![(Agent::ClaudeCode, grant)];
    Ok(match scene {
        Scene::NotRunning => return Err(Trouble::NotRunning),
        Scene::ServerOutdated => return Err(Trouble::ServerOutdated),
        Scene::LookOnly
        | Scene::ProjectLookOnly
        | Scene::ProjectAccess
        | Scene::ProjectWaiting
        | Scene::Agreement
        | Scene::Withdrawal
        | Scene::Unavailable
        | Scene::Terminal
        | Scene::Changing
        | Scene::Changed
        | Scene::ChangeFailed
        | Scene::Removed
        | Scene::LongPath => claude(token(LookOnly)),
        Scene::Changes | Scene::FirstRequest => claude(token(Changes)),
        Scene::Earlier => vec![
            (Agent::ClaudeCode, token(LookOnly)),
            (Agent::ClaudeCode, loose(Changes)),
        ],
        Scene::Elsewhere => claude(loose(Changes)),
        Scene::Ended => claude(Grant {
            active: false,
            ..token(Changes)
        }),
        Scene::Both => vec![
            (Agent::ClaudeCode, token(Changes)),
            (Agent::Codex, token(LookOnly)),
        ],
        Scene::BothChange => vec![
            (Agent::ClaudeCode, token(Changes)),
            (Agent::Codex, token(Changes)),
        ],
        Scene::Three => vec![
            (Agent::ClaudeCode, token(Changes)),
            (Agent::Codex, token(Changes)),
            (Agent::Other, token(LookOnly)),
        ],
        Scene::Codex => vec![(Agent::Codex, token(LookOnly))],
        _ => Vec::new(),
    }
    .into_iter()
    .collect())
}

/// The commands that Macus documents, with sample paths.
fn command(scene: Scene, agent: Agent) -> String {
    let (helper, state) = match scene {
        Scene::LongPath => (
            "'/Users/sample/Applications/Macus.app/Contents/Helpers/macus'",
            "'/Volumes/Sample drive with a long name/workshops/second floor/a state directory that is not the default'",
        ),
        _ => (
            "/Applications/Macus.app/Contents/Helpers/macus",
            "/Users/sample/.tama/incus-mac",
        ),
    };
    let (start, name) = match agent {
        Agent::ClaudeCode => ("claude mcp add --scope user macus -- ", "claude"),
        Agent::Codex => ("codex mcp add macus -- ", "codex"),
        Agent::Other => ("", "other"),
    };
    let own = match scene {
        Scene::LongPath => format!(" --state-dir {state}"),
        _ => String::new(),
    };
    let file = match state.strip_suffix('\'') {
        Some(open) => format!("{open}/clients/{name}.token'"),
        None => format!("{state}/clients/{name}.token"),
    };
    format!("{start}{helper} mcp{own} --token-file {file}")
}

/// What the adapter would supply.
pub fn host(scene: Scene) -> Host {
    let failed = Rc::new(Cell::new(false));
    let fails = failed.clone();
    Host {
        location: Rc::new(move || match scene {
            Scene::Moved => Location::OutsideApplications,
            _ => Location::System,
        }),
        command: Rc::new(move |agent| Some(command(scene, agent))),
        list: Rc::new(move || match scene {
            Scene::Reading => Box::pin(pending()),
            _ => Box::pin(ready(grants(scene))),
        }),
        add: Rc::new(move |_, access| match scene {
            Scene::Issuing | Scene::Changing => Box::pin(pending()),
            Scene::ChangeFailed if !fails.replace(true) => {
                Box::pin(ready(Err(Trouble::NotRunning)))
            }
            _ => Box::pin(ready(Ok(token(access)))),
        }),
        remove: Rc::new(|_| Box::pin(ready(Ok(())))),
    }
}

/// Only this rehearsal remembers changes. Copy reads the list again, and
/// must not bring back a token just removed from the same scene.
pub(crate) fn project_host(scene: Scene) -> Host {
    let current = Rc::new(std::cell::RefCell::new(
        grants(scene).expect("sample grants"),
    ));
    let list = current.clone();
    let add = current.clone();
    Host {
        list: Rc::new(move || {
            let list = list.clone();
            Box::pin(async move { Ok(list.borrow().clone()) })
        }),
        add: Rc::new(move |agent, access| {
            let add = add.clone();
            Box::pin(async move {
                let grant = token(access);
                add.borrow_mut().replace(agent, grant);
                Ok(grant)
            })
        }),
        remove: Rc::new(move |agent| {
            let current = current.clone();
            Box::pin(async move {
                current.borrow_mut().remove(agent);
                Ok(())
            })
        }),
        ..host(scene)
    }
}

#[cfg(test)]
#[gpui_kit::test]
async fn removing_and_reissuing_in_a_project_scene_updates_the_next_list(
    _cx: &mut gpui_kit::TestAppContext,
) {
    use observation::pairing::Standing;
    let host = project_host(Scene::Agreement);
    let current = || (host.list)();
    let agent = Agent::ClaudeCode;
    let initial = current().await.unwrap();
    let remove = (host.remove)(agent);
    assert_eq!(current().await.unwrap(), initial);
    remove.await.unwrap();
    assert_eq!(
        current().await.unwrap().standing(agent, clock()),
        Standing::NoAccess
    );
    let add = (host.add)(agent, Access::Changes);
    assert_eq!(
        current().await.unwrap().standing(agent, clock()),
        Standing::NoAccess
    );
    add.await.unwrap();
    assert!(matches!(
        current().await.unwrap().standing(agent, clock()),
        Standing::HasAccess {
            access: Access::Changes,
            ..
        }
    ));
    let fresh = project_host(Scene::Agreement);
    assert_eq!((fresh.list)().await.unwrap(), initial);
}
