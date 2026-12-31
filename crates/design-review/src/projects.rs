//! A project's page with its agents, limits and buttons, with invented facts.
//! No agent has any of these projects. A button opens its card, and what the
//! owner says yes to changes only the invented facts of its scene.
use crate::{
    agents,
    sample::{self, Scenario, clock},
};
use cards::{Changes, OPENED};
use gpui_kit::{AnyView, App, AsyncApp, Context, Window, prelude::*};
use observation::{
    Instance, InstanceState, Instances, Outdated, Update,
    pairing::{Access, Agent},
};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::Arc,
    time::{Duration, UNIX_EPOCH},
};
use workspace_ui::{
    Workspace,
    project_card::AgentProject,
    ready::{ProjectAccess, Projects},
    request::{Image, Limits, Normal, Source, Totals},
};

// A path of its own, because an example has this file in another place.
#[path = "projects/cards.rs"]
mod cards;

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
    // These two open from the sidebar, as an owner opens them, after the +.
    ("ProjectEmpty", "down down down down enter"),
    ("ProjectEmptyWaiting", "down down down down enter"),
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

/// The pages, and then the cards that their buttons open.
pub fn scene(index: usize) -> Option<(&'static str, &'static str)> {
    let mut scenes = SCENES.iter().chain(&cards::SCENES);
    scenes.nth(index).copied()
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
        "ProjectCloseEmpty" => "billing".into(),
        "ProjectFolder" => "notes".into(),
        "ProjectOwn" => "lab".into(),
        "ProjectLongNames" | "ProjectCloseLongNames" => long("sample-project"),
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
        "ProjectEmpty" | "ProjectEmptyWaiting" | "ProjectGone" | "ProjectCloseEmpty" => {}
        "ProjectNoNormal" => rows.push((&name, "api-tests")),
        "ProjectFolder" => rows.push((&name, "link-check")),
        _ => rows.extend([(name.as_str(), "postgres"), (name.as_str(), "web-build")]),
    }
    let long = long("sample-container");
    let rows = rows.into_iter().map(|(project, instance)| Instance {
        project: project.into(),
        name: match scene {
            "ProjectLongNames" | "ProjectCloseLongNames" if instance == "postgres" => long.clone(),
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
        ..sample::sample(match lost {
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
        "ProjectOpenNoAgent" => agents::Scene::NoAccess,
        name if cards::is_card(name) => agents::Scene::Three,
        _ => agents::Scene::Both,
    }
}

/// The agents of the project, in line with their access to Macus: a project
/// gives an agent no more than its token does.
fn members(scene: &str) -> Vec<(Agent, Option<Access>, Option<Normal>)> {
    let claude = |normal| (CLAUDE, Some(Access::Changes), normal);
    match scene {
        "ProjectNoAgents" | "ProjectOther" | "ProjectOpenNoAgent" => Vec::new(),
        "ProjectNoNormal"
        | "ProjectEmpty"
        | "ProjectEmptyWaiting"
        | "ProjectNotRead"
        | "ProjectCloseEmpty" => {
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

/// The same after what the owner did with the cards.
fn members_now(scene: &str, changes: &Changes) -> Vec<(Agent, Option<Access>, Option<Normal>)> {
    let mut members = members(scene);
    members.retain(|(agent, ..)| !changes.removed.contains(agent));
    let added = changes
        .added
        .iter()
        .map(|agent| (*agent, given(scene, *agent), None));
    members.extend(added);
    members
}

/// What an agent can do in a project that the owner has just given it, which
/// is what its access to Macus allows.
fn given(scene: &str, agent: Agent) -> Option<Access> {
    let all = cards::access(access(scene));
    all.into_iter()
        .find_map(|(other, access)| (other == agent).then_some(access))
}

/// Use the same memberships in Ready and on the map and Now. An agent's
/// token alone does not confirm access to any of these projects.
fn ready_projects(scene: &str, changes: &Changes) -> [Projects; 3] {
    let mut all = Agent::ALL.map(|_| Vec::new());
    if !matches!(scene, "ProjectGone" | "ProjectGoneRows") && !changes.closed {
        for (agent, access, _) in members_now(scene, changes) {
            let name = project(scene);
            let permission = match (scene, access) {
                ("ProjectLastKnown" | "ProjectReturned", _) | (_, None) => {
                    ProjectAccess::Waiting(name)
                }
                (_, Some(Access::Changes)) => ProjectAccess::Ask(name),
                (_, Some(Access::LookOnly)) => ProjectAccess::Look(name),
            };
            all[agent as usize].push(permission);
        }
    }
    if let Some((name, _, agent)) = &changes.opened {
        all[*agent as usize].push(match given(scene, *agent) {
            Some(Access::Changes) => ProjectAccess::Ask(name.clone()),
            _ => ProjectAccess::Look(name.clone()),
        });
    }
    all.map(Projects::Known)
}

/// The containers of the project, and the memory and disk in GiB that they may
/// use together. None if one of them has no limit.
fn uses(scene: &str) -> (u64, Option<u64>, Option<u64>) {
    match scene {
        "ProjectNoNormal" => (1, Some(2), Some(10)),
        "ProjectExceeded" => (2, Some(5), Some(20)),
        "ProjectNoLimit" => (2, None, Some(20)),
        "ProjectEmpty" | "ProjectEmptyWaiting" | "ProjectCloseEmpty" => (0, Some(0), Some(0)),
        "ProjectFolder" => (1, Some(1), Some(10)),
        _ => (2, Some(2), Some(20)),
    }
}

/// How many containers wait for the owner. Claude Code asks for them.
fn waiting(scene: &str) -> u64 {
    match scene {
        "ProjectOneAgent"
        | "ProjectEmptyWaiting"
        | "ProjectMayBeOld"
        | "ProjectLastKnown"
        | "ProjectReturned"
        | "ProjectNotRead" => 1,
        "ProjectManyWaiting" | "ProjectManyWaitingList" => 12,
        "ProjectCloseEmpty" | "ProjectOpenNoAgent" => 0,
        name if cards::is_card(name) => 1,
        _ => 0,
    }
}

/// The repository or folder of the project, and who says so.
fn source(scene: &str, changes: &Changes) -> Option<(Source, Option<Agent>)> {
    let name = project(scene);
    if let Some(address) = &changes.repository {
        return Some((Source::Repository(address.clone()), None));
    }
    let repository = Source::Repository(format!("acme/{name}"));
    match scene {
        "ProjectOwn" => None,
        "ProjectFolder" => Some((Source::Folder(name), Some(CLAUDE))),
        // The owner opened it with the +.
        "ProjectEmpty" | "ProjectEmptyWaiting" | "ProjectCloseEmpty" => Some((repository, None)),
        _ => Some((repository, Some(CLAUDE))),
    }
}

/// The project that the scene is about, as Macus describes it.
fn sample(scene: &str, changes: &Changes) -> AgentProject {
    let begin = Workspace::agent_project(project(scene), changes.id());
    let members = members_now(scene, changes).into_iter();
    let begin = members.fold(begin, |project, (agent, access, normal)| {
        project.agent(agent, access, normal)
    });
    let waiting = match changes.removed.contains(&CLAUDE) {
        true => 0,
        false => waiting(scene),
    };
    let begin = begin.waiting(waiting);
    match scene {
        // It stays as it was, whatever Macus says about the others.
        "ProjectOther" => return Workspace::agent_project("shop", "sample-2"),
        // The agents and what waits are known before the rest.
        "ProjectNotRead" => return begin,
        _ => {}
    }
    let some = |amount: Option<u64>| amount.map(|amount| amount * GIB);
    let (containers, memory, disk) = uses(scene);
    let begin = begin.uses(containers, some(memory), some(disk));
    let begin = match source(scene, changes) {
        Some((source, said)) => begin.source(source, said),
        None => begin,
    };
    match scene {
        "ProjectOwn" => begin.made_by_owner(),
        "ProjectGone" | "ProjectGoneRows" => begin.gone(Some(
            "macus mcp project open acme/shop --agent claude".into(),
        )),
        "ProjectMayBeOld" => begin.may_be_old(),
        "ProjectLastKnown" => begin.last_known(),
        _ => begin,
    }
}

/// The project that the owner has opened with a card. It is empty.
fn opened(scene: &str, changes: &Changes) -> Option<AgentProject> {
    let (name, address, agent) = changes.opened.as_ref()?;
    let source = Source::Repository(address.clone());
    Some(
        Workspace::agent_project(name, OPENED)
            .agent(*agent, given(scene, *agent), None)
            .source(source, None)
            .uses(0, Some(0), Some(0)),
    )
}

/// Every project of agents.
fn catalog(scene: &str, changes: &Changes) -> Vec<AgentProject> {
    let shown = (!changes.closed).then(|| sample(scene, changes));
    shown.into_iter().chain(opened(scene, changes)).collect()
}

/// Macus says what it knows now.
fn tell(view: &mut Workspace, scene: &str, changes: &Changes, cx: &mut Context<Workspace>) {
    view.rehearse_agent_projects(ready_projects(scene, changes), None, cx);
    view.receive_agent_projects(catalog(scene, changes), cx);
}

/// The window with the page of the project, and the card of the scene over it.
pub fn show(index: usize, window: &mut Window, cx: &mut App) -> AnyView {
    let (scene, _) = scene(index).expect("a scene");
    let changes = Rc::new(RefCell::new(Changes::default()));
    cx.new(|cx| {
        let first = update(scene, false);
        let mut view = Workspace::new(first.observation.clone(), window, cx);
        view.embed();
        view.use_clock(clock);
        view.bind(window, cx, |_, _| {});
        view.offer_instances(|| {}, |_| {}, cx);
        view.offer_actions(|_, _| 1, |_| {}, || {}, cx);
        view.offer_shell(|_, _, _| None, cx);
        view.offer_agents(agents::project_host(access(scene)), window, cx);
        view.rehearse_agent_projects(ready_projects(scene, &changes.borrow()), None, cx);
        view.receive(first, cx);
        // The page asks for its details when it opens, and gets them after
        // that, as from Macus. The sample is built then. The callback keeps
        // no details.
        let (page, app) = (cx.weak_entity(), cx.to_async());
        let changes_now = changes.clone();
        let read = move |_: &str, id: &str, reading| {
            let (page, changes) = (page.clone(), changes_now.clone());
            let is_opened = id == OPENED;
            let answer = async move |cx: &mut AsyncApp| {
                let answer = {
                    let changes = changes.borrow();
                    match is_opened {
                        true => opened(scene, &changes),
                        // Macus answers nothing after it did not confirm.
                        false => (!changes.unknown).then(|| sample(scene, &changes)),
                    }
                };
                let receive = |view: &mut Workspace, cx: &mut Context<Workspace>| {
                    view.receive_project_read(reading, answer, cx);
                };
                page.update(cx, receive).ok();
            };
            app.spawn(answer).detach();
        };
        let host = cards::host(scene, changes.clone(), cx);
        view.offer_project_cards(host, read, cx);
        if !scene.starts_with("ProjectEmpty") {
            view.rehearse_project(&project(scene), window, cx);
        }
        if scene == "ProjectLastKnown" {
            view.receive(update(scene, true), cx);
        }
        view.receive_agent_projects(catalog(scene, &changes.borrow()), cx);
        if scene == "ProjectReturned" {
            view.receive(update(scene, true), cx);
            view.receive(update(scene, false), cx);
        }
        cards::open(scene, window, cx);
        view
    })
    .into()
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
            let all = ready_projects(scene, &Changes::default());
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
        for (scene, _) in SCENES.iter().chain(&cards::SCENES) {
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
