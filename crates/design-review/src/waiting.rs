//! Invented notices. Only a press builds a preview. Answers stay in this scene.
use crate::{
    agents,
    sample::{self, Scenario},
};
use gpui_kit::{AnyView, App, Context, Window, prelude::*};
use observation::pairing::Agent;
use std::{
    future::ready,
    rc::Rc,
    sync::Arc,
    time::{Duration, SystemTime},
};
use workspace_ui::{
    Asking, WaitingRequest, Workspace, project_card,
    ready::{ProjectAccess::Look, Projects, Projects::Known},
    request::{
        Claim, Container, Exact, Host, Image, Limits, Outcome, Request, Source, Totals, Wants, Why,
    },
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scene {
    Project,
    Container,
    Two,
    Nine,
    LastKnown,
    Full,
    Sidebar,
}

// Keep the scene name first so the binary isolation check sees every one.
const SCENES: [(&str, Scene); 7] = [
    ("WaitingProject", Scene::Project),
    ("WaitingContainer", Scene::Container),
    ("WaitingTwo", Scene::Two),
    ("WaitingNine", Scene::Nine),
    ("WaitingLastKnown", Scene::LastKnown),
    ("WaitingFull", Scene::Full),
    ("WaitingSidebar", Scene::Sidebar),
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

fn preview(row: &WaitingRequest, containers: u64) -> Request {
    let gib = 1 << 30;
    let wants = match &row.asking {
        Asking::OpenProject => Wants::OpenProject {
            claim: Claim {
                project: "orders".into(),
                source: Source::Repository("acme/orders".into()),
            },
        },
        Asking::JoinProject(project) => Wants::JoinProject {
            project: project.clone(),
            repository: "acme/billing".into(),
            owner: "Codex".into(),
            containers: vec!["build".into(), "db".into()],
        },
        Asking::Container(project) => Wants::CreateContainer(Box::new(Container {
            project: project.clone(),
            name: "web-preview".into(),
            purpose: "To preview the checkout page".into(),
            image: Image {
                system: "Debian".into(),
                release: "Debian 12".into(),
                made: clock() - Duration::from_secs(86_400),
                digest: "3f1c9a07".repeat(8),
            },
            size: Limits {
                cpus: 2,
                memory: gib,
                disk: 10 * gib,
            }
            .into(),
            contained: true,
            now: Totals {
                containers,
                cpus: containers,
                memory: containers * gib,
                disk: containers * 10 * gib,
            },
            opened: None,
            why: vec![Why::NoNormal],
            suggested: None,
        })),
    };
    let exact = match &wants {
        Wants::CreateContainer(container) => Exact {
            tool: "incus_instance_create".into(),
            values: vec![
                ("project".into(), Some(container.project.clone())),
                ("name".into(), Some(container.name.clone())),
                ("type".into(), Some("container".into())),
                (
                    "image".into(),
                    Some("debian/12@sha256:3f1c9a07…3f1c9a07".into()),
                ),
                (
                    "limits".into(),
                    Some("2 CPUs, 1 GiB memory, 10 GiB disk".into()),
                ),
            ],
        },
        Wants::OpenProject {
            claim:
                Claim {
                    source: Source::Repository(repository),
                    ..
                },
        }
        | Wants::JoinProject { repository, .. } => Exact {
            tool: "macus_project_request".into(),
            values: vec![("repository".into(), Some(repository.clone()))],
        },
        _ => unreachable!("only repository and container notices in these samples"),
    };
    let life = if matches!(row.asking, Asking::Container(_)) {
        300
    } else {
        86_400
    };
    Request {
        id: row.id.clone(),
        agent: match row.agent {
            Agent::ClaudeCode => "Claude Code",
            Agent::Codex => "Codex",
            Agent::Other => "Other MCP client",
        }
        .into(),
        asked: row.ends - Duration::from_secs(life),
        ends: row.ends,
        wants,
        exact: Some(exact),
    }
}

fn waiting(
    view: &mut Workspace,
    rows: Vec<WaitingRequest>,
    current: bool,
    containers: u64,
    cx: &mut Context<Workspace>,
) {
    let frame = cx.weak_entity();
    view.show_waiting(
        rows.clone(),
        current,
        move |id, window, cx| {
            let Some(row) = rows.iter().find(|row| row.id == id) else {
                return;
            };
            let remaining: Vec<_> = rows
                .iter()
                .filter(|other| other.id != id)
                .cloned()
                .collect();
            let answer = frame.clone();
            let app = cx.to_async();
            let host = Host {
                clock,
                confirms: false,
                answer: Rc::new(move |_, _| {
                    let app = app.clone();
                    let answer = answer.clone();
                    let remaining = remaining.clone();
                    Box::pin(async move {
                        app.update(|cx| {
                            let _ = answer.update(cx, |view, cx| {
                                waiting(view, remaining, true, containers, cx)
                            });
                        });
                        Outcome::Done
                    })
                }),
                check: Rc::new(|_| Box::pin(ready(Outcome::Done))),
                again: Rc::new(|_| {}),
                cancel: Rc::new(|_| {}),
            };
            let _ = frame.update(cx, |view, cx| {
                view.review_request(preview(row, containers), host, window, cx)
            });
        },
        cx,
    );
}

fn grants(scene: Scene) -> [Projects; 3] {
    Agent::ALL.map(|agent| match agent {
        Agent::Codex if scene == Scene::Nine => {
            Known(vec![Look("shop".into()), Look("billing".into())])
        }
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
        Scene::Container | Scene::Full | Scene::Sidebar => vec![notice(0)],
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
        view.bind(window, cx, |_, _| {});
        view.offer_instances(|| {}, |_| {}, cx);
        // Only Codex has an existing read-only grant. The requesters
        // appear at the gate without any claim of access.
        view.offer_agents(agents::host(agents::Scene::Codex), window, cx);
        view.rehearse_agent_projects(grants(scene), None, cx);
        view.receive(update, cx);
        if scene == Scene::Sidebar {
            // Only this sample offers the +. Nothing takes the wish.
            let nothing = || Box::pin(ready(project_card::Outcome::NotSent));
            let host = project_card::Host {
                send: Rc::new(move |_| nothing()),
                check: Rc::new(move |_| nothing()),
                confirms: false,
            };
            view.offer_project_cards(host, |_, _, _| {}, cx);
        }
        waiting(
            &mut view,
            rows,
            scene != Scene::LastKnown,
            (count - 2) as u64,
            cx,
        );
        view
    })
    .into()
}

#[cfg(test)]
#[test]
fn the_samples_only_ask_and_fit_the_lifetime_of_each_request() {
    let access = grants(Scene::Container);
    assert_eq!(
        access[Agent::Codex as usize],
        Known(vec![Look("shop".into())])
    );
    for index in 0..9 {
        let row = notice(index);
        assert_ne!(row.agent, Agent::Codex);
        assert_eq!(access[row.agent as usize], Known(vec![]));
        let request = preview(&row, 2);
        assert!(request.exact.is_some());
        assert_eq!(request.id, row.id);
        assert_eq!(request.ends, row.ends);
        assert!(request.asked <= clock());
        let remaining = row.ends.duration_since(clock()).unwrap();
        let minutes = match row.asking {
            Asking::Container(_) => 5,
            _ => 24 * 60,
        };
        assert!(!remaining.is_zero() && remaining <= Duration::from_secs(minutes * 60));
    }
}

#[cfg(test)]
#[gpui_kit::test]
fn answering_in_the_sample_only_removes_the_selected_notice(cx: &mut gpui_kit::TestAppContext) {
    cx.update(workspace_ui::initialize);
    let two = SCENES
        .iter()
        .position(|(_, scene)| *scene == Scene::Two)
        .unwrap();
    let (_, window) = cx.add_window_view(|w, cx| {
        let view = show(two, w, cx);
        gpui_kit::base::Root::new(view, w, cx)
    });
    window.simulate_accessibility_activation();
    let draw = |w: &mut gpui_kit::VisualTestContext| {
        w.run_until_parked();
        w.update(|w, cx| {
            w.draw(cx).clear(cx);
            w.debug_a11y_tree_json().unwrap()
        })
    };
    let mut shown = draw(window);
    for (preview, button) in [
        ("web-preview", "request-deny"),
        ("acme/orders", "request-approve"),
    ] {
        assert!(!shown.contains(preview));
        let center = window.debug_bounds("review-request").unwrap().center();
        window.simulate_click(center, Default::default());
        assert!(draw(window).contains(preview));
        let answer = window.debug_bounds(button).unwrap().center();
        window.simulate_click(answer, Default::default());
        shown = draw(window);
        assert!(!shown.contains(preview));
        assert!(window.debug_bounds("request-card").is_none());
        window.simulate_visibility_change(gpui_kit::WindowVisibility::Hidden);
        window.simulate_visibility_change(gpui_kit::WindowVisibility::Visible);
        shown = draw(window);
        assert!(!shown.contains(preview));
    }
    assert!(window.debug_bounds("review-request").is_none());
    assert!(window.debug_bounds("waiting-count").is_none());
}
