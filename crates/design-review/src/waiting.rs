//! Invented notices only. No previews, helpers or answers.
use crate::{
    agents,
    sample::{self, Scenario, clock},
};
use gpui_kit::{AnyView, App, Window, prelude::*};
use observation::pairing::Agent;
use std::{sync::Arc, time::Duration};
use workspace_ui::{Asking, WaitingRequest, Workspace};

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

fn notice(index: usize) -> WaitingRequest {
    let (agent, asking) = match index % 3 {
        0 => (Agent::ClaudeCode, Asking::Container("shop".into())),
        1 => (Agent::ClaudeCode, Asking::OpenProject),
        _ => (Agent::Codex, Asking::JoinProject("billing".into())),
    };
    WaitingRequest {
        id: format!("sample-{index}"),
        agent,
        asking,
        ends: clock() + Duration::from_secs(2160 + index as u64 * 60),
    }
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
        view.offer_agents(agents::host(agents::Scene::Both), window, cx);
        view.receive(update, cx);
        // The next task gives the frame a card to open for the chosen ID.
        view.show_waiting(rows, scene != Scene::LastKnown, |_, _, _| {}, cx);
        view
    })
    .into()
}
