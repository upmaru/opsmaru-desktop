//! The map of agents, with invented agents and instances.
use crate::sample::{self, Scenario};
use gpui_kit::{
    Context, Entity, IntoElement, Pixels, Render, Window, component::live_region::LiveRegion, div,
    prelude::*,
};
use observation::{
    Instance, InstanceKey, InstanceState, Instances, Outdated,
    pairing::{Access, Agent, Standing},
};
use std::{sync::Arc, time::Duration};
use workspace_ui::map::{Facts, Found, Map, MapEvent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Live,
    /// The agents inside one instance too.
    Inside,
    /// The first with one more instance, which is being created.
    Making,
    /// The same after another one was deleted.
    Fewer,
    LastKnown,
    Empty,
    NoAccess,
    Missing,
    /// 500 instances and more in one project, some with long names.
    Many,
}

pub const SCENES: [(&str, Scene); 9] = [
    ("Agents", Scene::Live),
    ("AgentsInside", Scene::Inside),
    ("BeingCreated", Scene::Making),
    ("OneFewer", Scene::Fewer),
    ("LastKnown", Scene::LastKnown),
    ("NoInstances", Scene::Empty),
    ("NoAccess", Scene::NoAccess),
    ("NoService", Scene::Missing),
    ("Many", Scene::Many),
];

fn web() -> InstanceKey {
    ("default".into(), "sample-web".into())
}

fn new_instance() -> Instance {
    Instance {
        project: "default".into(),
        name: "sample-new".into(),
        kind: "container".into(),
        status: "Stopped".into(),
        image: Some("Sample Linux 13".into()),
    }
}

fn many() -> Vec<Instance> {
    let row = |n: usize| {
        let long = n % 40 == 7;
        let suffix = if long {
            "-with-a-name-longer-than-its-card"
        } else {
            ""
        };
        Instance {
            project: format!("sample-project-{}", (n / 100 + 1).min(5)),
            name: format!("sample-{n:03}{suffix}"),
            kind: "container".into(),
            status: match n % 7 {
                0 => "Stopped".into(),
                _ => "Running".into(),
            },
            image: Some("Sample Linux 13".into()),
        }
    };
    (0..740).map(row).collect()
}

pub fn facts(scene: Scene) -> Facts {
    let current = !matches!(scene, Scene::LastKnown);
    let access = |access| Standing::HasAccess {
        access,
        expires: sample::clock() + Duration::from_secs(30 * 86_400),
        earlier: None,
    };
    let mut rows = match scene {
        Scene::Empty | Scene::NoAccess | Scene::Missing => vec![],
        Scene::Many => many(),
        _ => sample::instance_rows(),
    };
    let mut making = None;
    if matches!(scene, Scene::Making | Scene::Fewer) {
        let new = new_instance();
        making = (scene == Scene::Making).then(|| new.key());
        rows.push(new);
        rows.sort_by_key(|row| (row.project.clone(), row.name.clone()));
    }
    if scene == Scene::Fewer {
        rows.retain(|row| row.name != "sample-vm");
    }
    let found = match scene {
        Scene::Inside => Found::of(&sample::opened(sample::Scene::Agents, &web())),
        _ => None,
    };
    Facts {
        observation: sample::sample(match scene {
            Scene::LastKnown => Scenario::Interrupted,
            Scene::Missing => Scenario::Missing,
            _ => Scenario::Healthy,
        })
        .observation,
        settings: true,
        agents: match scene {
            Scene::Missing => vec![],
            _ => vec![
                (Agent::ClaudeCode, access(Access::Changes)),
                (Agent::Codex, access(Access::LookOnly)),
                (Agent::Other, Standing::Elsewhere(Access::LookOnly)),
            ],
        },
        instances: Some(Instances {
            state: match scene {
                Scene::NoAccess => InstanceState::NotConnected,
                Scene::Missing => InstanceState::Waiting,
                _ if current => InstanceState::Current,
                _ => InstanceState::NotCurrent(Outdated::Interrupted),
            },
            rows: rows.into_iter().map(Arc::new).collect(),
            more: false,
            making,
        }),
        found: found.into_iter().collect(),
    }
}

pub struct Review {
    pub map: Entity<Map>,
    scene: usize,
}

impl Review {
    pub fn new(header: Pixels, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let map = cx.new(|cx| Map::new(window, cx).below(header));
        map.update(cx, |map, cx| map.receive(facts(SCENES[0].1), cx));
        // The app would open the item here.
        cx.subscribe(&map, |_, map, event, cx| match event {
            MapEvent::Open(_) => map.update(cx, |map, cx| map.select(None, cx)),
        })
        .detach();
        Self { map, scene: 0 }
    }

    pub fn scene(&self) -> &'static str {
        SCENES[self.scene].0
    }

    pub fn next(&mut self, cx: &mut Context<Self>) {
        self.scene = (self.scene + 1) % SCENES.len();
        let facts = facts(SCENES[self.scene].1);
        self.map.update(cx, |map, cx| map.receive(facts, cx));
        cx.notify();
    }
}

impl Render for Review {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let said = self.map.update(cx, |map, _| map.said());
        div().size_full().child(self.map.clone()).child(
            LiveRegion::new("map-news", said)
                .absolute()
                .size_0()
                .overflow_hidden(),
        )
    }
}
