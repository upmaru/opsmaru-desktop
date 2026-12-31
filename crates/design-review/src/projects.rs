//! A project's page with its agents, limits and buttons, with invented facts.
//! No agent has any of these projects, and a button here changes nothing.
use crate::{
    agents,
    sample::{Scenario, clock, sample},
};
use gpui_kit::{AnyView, App, AsyncApp, Context, Window, prelude::*};
use observation::{
    Instance, InstanceState, Instances, Outdated, Update,
    pairing::{Access, Agent},
};
use std::{
    sync::Arc,
    time::{Duration, UNIX_EPOCH},
};
use workspace_ui::{
    Workspace,
    request::{Image, Limits, Normal, Source, Totals},
};

const GIB: u64 = 1 << 30;

/// Each scene and the keys that reach it. The focus starts in the sidebar. Tab
/// goes through the bar to the instances.
const SCENES: [(&str, &str); 26] = [
    ("ProjectOneAgent", ""),
    ("ProjectTwoAgents", ""),
    ("ProjectLookOnly", ""),
    ("ProjectNotConfirmed", ""),
    ("ProjectNoAgents", ""),
    ("ProjectNoNormal", ""),
    ("ProjectExceeded", ""),
    ("ProjectNoLimit", ""),
    // These two open from the sidebar, as an owner opens them.
    ("ProjectEmpty", "down down down enter"),
    ("ProjectEmptyWaiting", "down down down enter"),
    // However many wait, there is one outline.
    ("ProjectManyWaiting", ""),
    ("ProjectManyWaitingList", "tab tab enter"),
    ("ProjectFolder", ""),
    ("ProjectOwn", ""),
    ("ProjectGone", ""),
    // The list still has its instances.
    ("ProjectGoneRows", ""),
    ("ProjectMayBeOld", ""),
    ("ProjectLastKnown", ""),
    // Macus answers again, but nobody has read the project since.
    ("ProjectReturned", ""),
    ("ProjectNotRead", ""),
    ("ProjectLongNames", ""),
    // The last agent comes into view, also in a small window.
    ("ProjectAdd", "tab tab tab tab tab tab"),
    ("ProjectList", "tab tab enter"),
    ("ProjectInstance", "tab tab tab tab home"),
    ("ProjectInstanceBack", "tab tab tab tab home escape"),
    // Agents have nothing to do with it, so its page stays as it was.
    ("ProjectOther", ""),
];

pub fn scene(index: usize) -> Option<(&'static str, &'static str)> {
    SCENES.get(index).copied()
}

/// With this many GiB of memory for each container.
fn normal(memory: u64) -> Normal {
    Normal {
        each: Limits {
            cpus: 2,
            memory: memory * GIB,
            disk: 10 * GIB,
        },
        images: vec![Image {
            system: "Debian".into(),
            release: "Debian 12".into(),
            made: UNIX_EPOCH + Duration::from_secs(1_795_000_000),
            digest: "sample".into(),
        }],
        totals: Totals {
            containers: 3,
            cpus: 6,
            memory: 3 * memory * GIB,
            disk: 30 * GIB,
        },
    }
}

fn long(name: &str) -> String {
    format!("{name}-").repeat(12)[..63].to_owned()
}

/// The name of the project that the scene opens.
fn project(scene: &str) -> String {
    match scene {
        "ProjectEmpty" | "ProjectEmptyWaiting" | "ProjectNoNormal" => "billing".into(),
        "ProjectFolder" => "notes".into(),
        "ProjectOwn" => "lab".into(),
        "ProjectLongNames" => long("sample-project"),
        "ProjectOther" => "default".into(),
        _ => "shop".into(),
    }
}

fn rows(scene: &str) -> Vec<Instance> {
    let name = project(scene);
    let mut rows = vec![
        ("ci", "runner"),
        ("default", "sample-web"),
        ("docs", "site"),
    ];
    match scene {
        "ProjectEmpty" | "ProjectEmptyWaiting" | "ProjectGone" => {}
        "ProjectNoNormal" => rows.push((&name, "api-tests")),
        "ProjectFolder" => rows.push((&name, "link-check")),
        _ => rows.extend([(name.as_str(), "postgres"), (name.as_str(), "web-build")]),
    }
    let long = long("sample-container");
    let rows = rows.into_iter().map(|(project, instance)| Instance {
        project: project.into(),
        name: match scene {
            "ProjectLongNames" if instance == "postgres" => long.clone(),
            _ => instance.into(),
        },
        kind: "container".into(),
        status: "Running".into(),
        image: Some("Debian 12".into()),
    });
    let mut rows: Vec<_> = rows.collect();
    rows.sort_by(|a, b| (&a.project, &a.name).cmp(&(&b.project, &b.name)));
    rows
}

fn update(scene: &str, lost: bool) -> Update {
    Update {
        instances: Some(Instances {
            state: match lost {
                true => InstanceState::NotCurrent(Outdated::Interrupted),
                false => InstanceState::Current,
            },
            rows: rows(scene).into_iter().map(Arc::new).collect(),
            more: false,
            making: None,
        }),
        ..sample(match lost {
            true => Scenario::Interrupted,
            false => Scenario::Healthy,
        })
    }
}

const CLAUDE: Agent = Agent::ClaudeCode;
const CODEX: Agent = Agent::Codex;

/// What the two agents can do with Macus.
fn access(scene: &str) -> agents::Scene {
    match scene {
        "ProjectTwoAgents" => agents::Scene::BothChange,
        _ => agents::Scene::Both,
    }
}

/// The agents of the project, in line with their access to Macus: a project
/// gives an agent no more than its token does.
fn members(scene: &str) -> Vec<(Agent, Option<Access>, Option<Normal>)> {
    let claude = |normal| (CLAUDE, Some(Access::Changes), normal);
    match scene {
        "ProjectNoAgents" | "ProjectOther" => Vec::new(),
        "ProjectNoNormal" | "ProjectEmpty" | "ProjectEmptyWaiting" | "ProjectNotRead" => {
            vec![claude(None)]
        }
        "ProjectTwoAgents" => vec![
            claude(Some(normal(1))),
            (CODEX, Some(Access::Changes), Some(normal(2))),
        ],
        "ProjectLookOnly" | "ProjectMayBeOld" => {
            vec![
                claude(Some(normal(1))),
                (CODEX, Some(Access::LookOnly), None),
            ]
        }
        // It has access to Macus, and to this project not yet.
        "ProjectNotConfirmed" => vec![claude(Some(normal(1))), (CODEX, None, None)],
        _ => vec![claude(Some(normal(1)))],
    }
}

pub fn show(index: usize, window: &mut Window, cx: &mut App) -> AnyView {
    let (scene, _) = scene(index).expect("a scene");
    // Build the sample when the answer arrives. The callback keeps no details.
    let sample = move || {
        let name = project(scene);
        let some = |amount: u64| Some(amount * GIB);
        let begin = Workspace::agent_project(name.clone(), "sample-1");
        let begin = (members(scene).into_iter()).fold(begin, |project, (agent, access, normal)| {
            project.agent(agent, access, normal)
        });
        let source = Source::Repository(format!("acme/{name}"));
        let shop = begin.clone().source(source.clone(), Some(CLAUDE));
        let used = shop.clone().uses(2, some(2), some(20));
        match scene {
            // It stays as it was, whatever Macus says about the others.
            "ProjectOther" => Workspace::agent_project("shop", "sample-2"),
            "ProjectOneAgent" => used.waiting(1),
            "ProjectManyWaiting" | "ProjectManyWaitingList" => used.waiting(12),
            "ProjectNoNormal" => shop.uses(1, some(2), some(10)),
            "ProjectExceeded" => used.uses(2, some(5), some(20)),
            "ProjectNoLimit" => used.uses(2, None, some(20)),
            // The owner opened it with the +.
            "ProjectEmpty" | "ProjectEmptyWaiting" => {
                let empty = begin.source(source, None).uses(0, some(0), some(0));
                match scene {
                    "ProjectEmpty" => empty,
                    _ => empty.waiting(1),
                }
            }
            "ProjectFolder" => {
                (begin.source(Source::Folder(name), Some(CLAUDE))).uses(1, some(1), some(10))
            }
            "ProjectOwn" => begin.made_by_owner().uses(2, some(2), some(20)),
            "ProjectGone" | "ProjectGoneRows" => used.gone(Some(
                "macus mcp project open acme/shop --agent claude".into(),
            )),
            "ProjectMayBeOld" => used.waiting(1).may_be_old(),
            "ProjectLastKnown" => used.waiting(1).last_known(),
            "ProjectReturned" => used.waiting(1),
            // The agents and what waits are known before the rest.
            "ProjectNotRead" => begin.waiting(1),
            _ => used,
        }
    };
    let view = cx.new(|cx| {
        let first = update(scene, scene == "ProjectLastKnown");
        let mut view = Workspace::new(first.observation.clone(), window, cx);
        view.embed();
        view.use_clock(clock);
        view.bind(window, cx, |_, _| {});
        view.offer_instances(|| {}, |_| {}, cx);
        view.offer_actions(|_, _| 1, |_| {}, || {}, cx);
        view.offer_shell(|_, _, _| None, cx);
        view.offer_agents(agents::host(access(scene)), window, cx);
        view.receive(first, cx);
        // The page asks for its details when it opens, and gets them after
        // that, as from Macus.
        let (page, app) = (cx.weak_entity(), cx.to_async());
        let read = move |_: &str, _: &str, reading| {
            let page = page.clone();
            let answer = async move |cx: &mut AsyncApp| {
                let receive = |view: &mut Workspace, cx: &mut Context<Workspace>| {
                    view.receive_project_read(reading, Some(sample()), cx);
                };
                page.update(cx, receive).ok();
            };
            app.spawn(answer).detach();
        };
        view.offer_agent_projects(|_, _, _| {}, read, cx);
        if !scene.starts_with("ProjectEmpty") {
            view.rehearse_project(&project(scene), window, cx);
        }
        view.receive_agent_projects(vec![sample()], cx);
        if scene == "ProjectReturned" {
            view.receive(update(scene, true), cx);
            view.receive(update(scene, false), cx);
        }
        view
    });
    view.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use observation::pairing::Standing;

    /// An agent can do in a project what its token allows, and the page beside
    /// it, which shows the access to Macus, says the same.
    #[test]
    fn a_project_and_the_access_of_its_agents_agree() {
        let mut both = [false; 2];
        for (scene, _) in SCENES {
            let grants = agents::grants(access(scene));
            let grants = grants.unwrap_or_else(|_| panic!("{scene}"));
            for (agent, there, normal) in members(scene) {
                let Standing::HasAccess { access, .. } = grants.standing(agent, clock()) else {
                    panic!("{scene}: {agent:?} has no access to Macus");
                };
                assert!(
                    there.is_none_or(|there| there == access),
                    "{scene}: {agent:?}"
                );
                // Only what can ask for containers has a normal.
                assert!(
                    normal.is_none() || there == Some(Access::Changes),
                    "{scene}"
                );
                if agent == CODEX {
                    both[usize::from(access == Access::Changes)] = true;
                }
            }
        }
        assert_eq!(both, [true; 2]);
    }
}
