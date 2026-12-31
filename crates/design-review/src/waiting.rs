//! Invented notices only. No previews, helpers or answers.
use crate::{
    agents,
    sample::{self, Scenario},
};
use gpui_kit::{AnyView, App, Window, prelude::*};
use observation::pairing::Agent;
use std::{
    sync::Arc,
    time::{Duration, SystemTime},
};
use workspace_ui::{
    Asking, WaitingRequest, Workspace,
    ready::{ProjectAccess::Look, Projects, Projects::Known},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scene {
    Project,
    Container,
    Two,
    Nine,
    LastKnown,
    Full,
}

// Keep the scene name first so the binary isolation check sees every one.
const SCENES: [(&str, Scene); 6] = [
    ("WaitingProject", Scene::Project),
    ("WaitingContainer", Scene::Container),
    ("WaitingTwo", Scene::Two),
    ("WaitingNine", Scene::Nine),
    ("WaitingLastKnown", Scene::LastKnown),
    ("WaitingFull", Scene::Full),
];

pub fn scene(index: usize) -> Option<(&'static str, &'static str)> {
    SCENES.get(index).map(|&(name, _)| (name, ""))
}

/// 10:46 UTC on the sample day.
fn clock() -> SystemTime {
    sample::clock() + Duration::from_secs(31 * 60)
}

fn notice(index: usize) -> WaitingRequest {
    let (agent, asking, remaining) = match index % 3 {
        0 => (
            Agent::ClaudeCode,
            Asking::Container("shop".into()),
            5 - index / 3,
        ),
        1 => (Agent::ClaudeCode, Asking::OpenProject, 24 * 60 - index / 3),
        _ => (
            Agent::Other,
            Asking::JoinProject("billing".into()),
            23 * 60 - index / 3,
        ),
    };
    WaitingRequest {
        id: format!("sample-{index}"),
        agent,
        asking,
        ends: clock() + Duration::from_secs(remaining as u64 * 60),
    }
}

fn grants() -> [Projects; 3] {
    Agent::ALL.map(|agent| match agent {
        Agent::Codex => Known(vec![Look("shop".into())]),
        Agent::ClaudeCode | Agent::Other => Known(vec![]),
    })
}

pub fn show(index: usize, window: &mut Window, cx: &mut App) -> AnyView {
    let (_, scene) = SCENES[index];
    let rows = match scene {
        Scene::Project => vec![notice(1)],
        Scene::Two | Scene::LastKnown => vec![notice(1), notice(0)],
        Scene::Nine => (0..9).rev().map(notice).collect(),
        Scene::Container | Scene::Full => vec![notice(0)],
    };
    cx.new(|cx| {
        let mut update = sample::sample(Scenario::Healthy);
        let list = update.instances.as_mut().unwrap();
        let projects = [
            ("billing", "build"),
            ("billing", "db"),
            ("shop", "app"),
            ("shop", "web"),
            ("shop", "worker"),
            ("shop", "workstation"),
        ];
        let count = if scene == Scene::Full { 6 } else { 4 };
        list.rows = list
            .rows
            .iter()
            .zip(projects)
            .take(count)
            .map(|(row, (project, name))| {
                Arc::new(observation::Instance {
                    project: project.into(),
                    name: name.into(),
                    ..(**row).clone()
                })
            })
            .collect();
        let mut view = Workspace::new(update.observation.clone(), window, cx);
        view.embed();
        view.use_clock(clock);
        view.offer_instances(|| {}, |_| {}, cx);
        // Only Codex has an existing read-only grant. The requesters
        // appear at the gate without any claim of access.
        view.offer_agents(agents::host(agents::Scene::Codex), window, cx);
        view.rehearse_agent_projects(grants(), None, cx);
        view.receive(update, cx);
        // The next task gives the frame a card to open for the chosen ID.
        view.show_waiting(rows, scene != Scene::LastKnown, |_, _, _| {}, cx);
        view
    })
    .into()
}

#[cfg(test)]
#[test]
fn the_samples_only_ask_and_fit_the_lifetime_of_each_request() {
    let access = grants();
    assert_eq!(
        access[Agent::Codex as usize],
        Known(vec![Look("shop".into())])
    );
    for index in 0..9 {
        let row = notice(index);
        assert_ne!(row.agent, Agent::Codex);
        assert_eq!(access[row.agent as usize], Known(vec![]));
        let remaining = row.ends.duration_since(clock()).unwrap();
        let minutes = match row.asking {
            Asking::Container(_) => 5,
            _ => 24 * 60,
        };
        assert!(!remaining.is_zero() && remaining <= Duration::from_secs(minutes * 60));
    }
}
