//! Invented notices only. No previews, helpers or answers.
use crate::{
    agents,
    sample::{self, Scenario, clock},
};
use gpui_kit::{AnyView, App, Window, prelude::*};
use observation::pairing::Agent;
use std::{sync::Arc, time::Duration};
use workspace_ui::{Asking, WaitingRequest, Workspace};

const SCENES: [&str; 6] = [
    "WaitingProject",
    "WaitingContainer",
    "WaitingTwo",
    "WaitingNine",
    "WaitingLastKnown",
    "WaitingFull",
];

pub fn scene(index: usize) -> Option<(&'static str, &'static str)> {
    SCENES.get(index).map(|&name| (name, ""))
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
    let scene = SCENES[index];
    let rows = match scene {
        "WaitingProject" => vec![notice(1)],
        "WaitingTwo" | "WaitingLastKnown" => vec![notice(1), notice(0)],
        "WaitingNine" => (0..9).rev().map(notice).collect(),
        _ => vec![notice(0)],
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
        let count = if scene == "WaitingFull" { 6 } else { 4 };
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
        view.show_waiting(rows, scene != "WaitingLastKnown", |_, _, _| {}, cx);
        view
    })
    .into()
}
