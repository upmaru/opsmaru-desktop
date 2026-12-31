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
    ready::{ProjectAccess, Projects},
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

/// Use the same memberships in Ready and on the map and Now. An agent's
/// token alone does not confirm access to any of these projects.
fn ready_projects(scene: &str) -> [Projects; 3] {
    let mut all = Agent::ALL.map(|_| Projects::Known(Vec::new()));
    if matches!(scene, "ProjectGone" | "ProjectGoneRows") {
        return all;
    }
    for (agent, access, _) in members(scene) {
        let name = project(scene);
        let permission = match (scene, access) {
            ("ProjectLastKnown" | "ProjectReturned", _) | (_, None) => ProjectAccess::Waiting(name),
            (_, Some(Access::Changes)) => ProjectAccess::Ask(name),
            (_, Some(Access::LookOnly)) => ProjectAccess::Look(name),
        };
        all[agent as usize] = Projects::Known(vec![permission]);
    }
    all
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
        view.offer_agents(agents::project_host(access(scene)), window, cx);
        view.rehearse_agent_projects(ready_projects(scene), None, cx);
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

    #[test]
    fn ready_distinguishes_access_to_the_project_from_a_token() {
        use ProjectAccess::{Ask, Look, Waiting};
        let none = Projects::Known(Vec::new());
        let ask = Projects::Known(vec![Ask("shop".into())]);
        let look = Projects::Known(vec![Look("shop".into())]);
        let waiting = Projects::Known(vec![Waiting("shop".into())]);
        for (scene, claude, codex) in [
            ("ProjectOneAgent", &ask, &none),
            ("ProjectTwoAgents", &ask, &ask),
            ("ProjectLookOnly", &ask, &look),
            ("ProjectMayBeOld", &ask, &look),
            ("ProjectNotConfirmed", &ask, &waiting),
            ("ProjectLastKnown", &waiting, &none),
            ("ProjectReturned", &waiting, &none),
            ("ProjectGone", &none, &none),
            ("ProjectGoneRows", &none, &none),
            ("ProjectNoAgents", &none, &none),
            ("ProjectOther", &none, &none),
        ] {
            let all = ready_projects(scene);
            assert_eq!(&all[CLAUDE as usize], claude, "{scene}");
            assert_eq!(&all[CODEX as usize], codex, "{scene}");
            assert_eq!(all[Agent::Other as usize], none, "{scene}");
        }
    }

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

    #[gpui_kit::test]
    fn codex_has_the_same_project_access_on_ready_now_and_map(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{VisualTestContext, base::Root, px, size};

        fn tree(window: &mut VisualTestContext) -> String {
            window.run_until_parked();
            window.update(|w, cx| {
                w.draw(cx).clear(cx);
                w.debug_a11y_tree_json().unwrap()
            })
        }
        fn click(window: &mut VisualTestContext, id: &'static str) -> String {
            let center = window.debug_bounds(id).expect(id).center();
            window.simulate_click(center, Default::default());
            tree(window)
        }
        cx.update(workspace_ui::initialize);
        for (name, expected) in [
            ("ProjectNotConfirmed", "Access isn’t confirmed for shop."),
            ("ProjectLookOnly", "Can look in shop."),
            (
                "ProjectTwoAgents",
                "Can look and ask for containers in shop.",
            ),
        ] {
            let index = SCENES.iter().position(|(scene, _)| *scene == name).unwrap();
            for (page, control) in [
                (None, "agent-1"),
                (Some("go-now"), "row-agent-1"),
                (Some("go-map"), "map-item Codex"),
            ] {
                let (_, window) = cx.add_window_view(|w, cx| {
                    let project = show(index, w, cx);
                    Root::new(project, w, cx)
                });
                window.simulate_accessibility_activation();
                window.update(|w, _| w.activate_window());
                window.simulate_resize(size(px(1280.), px(1100.)));
                tree(window);
                if let Some(page) = page {
                    click(window, page);
                }
                let shown = click(window, control);
                assert!(shown.contains(expected), "{name} on {control}: {expected}");
                if name == "ProjectNotConfirmed" {
                    assert!(!shown.contains("Can look in shop."));
                    // The map also describes Claude Code, which really can ask.
                    let pending = match control {
                        "map-item Codex" => {
                            "Codex. Not confirmed. Access isn’t confirmed for shop."
                        }
                        "row-agent-1" => "Codex, Not confirmed. Current token ends",
                        _ => "Not confirmed",
                    };
                    assert!(shown.contains(pending), "{control}: {pending}");
                    assert!(!shown.contains("List my Macus instances in shop"));
                }
            }
        }
    }
}
