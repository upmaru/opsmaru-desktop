//! The cards that open and change a project, over its page. The app opens and
//! draws them itself. Only Macus is played, by [`host`]: it keeps the invented
//! facts of one scene, and forgets them with it. Nothing is sent.
use super::{CLAUDE, GIB, agents, members_now, project, rows, source, uses, waiting};
use gpui_kit::{Context, Window};
use observation::pairing::{Access, Agent, Standing};
use std::{
    cell::RefCell,
    future::{pending, ready},
    rc::Rc,
};
use workspace_ui::{
    Workspace,
    project_card::{Change, Host, Key, Member, Outcome, Project, Wish},
};

/// The project of the scene.
const SHOWN: &str = "sample-1";
/// The project that the owner opens with the card.
pub const OPENED: &str = "sample-9";
/// Another project with the name of the first.
const REPLACEMENT: &str = "sample-10";

/// The keys go from **Cancel** back over the agents to the field.
pub const SCENES: [(&str, &str); 32] = [
    (
        "ProjectOpenByHand",
        "shift-tab shift-tab a c m e / b i l l i n g tab tab",
    ),
    // Nothing is typed, so there is nothing to open.
    ("ProjectOpenEmpty", "tab shift-tab"),
    (
        "ProjectOpenAgents",
        "shift-tab shift-tab a c m e / b i l l i n g tab down",
    ),
    // The link is gone with its first character that no address has.
    ("ProjectOpenLink", "shift-tab shift-tab h t t p s :"),
    (
        "ProjectOpenHost",
        "shift-tab shift-tab g i t . e x a m p l e . c o m / a c m e / b i l l i n g tab tab",
    ),
    ("ProjectOpenPart", "shift-tab shift-tab a c m e tab"),
    (
        "ProjectOpenRefused",
        "shift-tab shift-tab a c m e / b i l l i n g tab tab tab enter",
    ),
    (
        "ProjectOpenExists",
        "shift-tab shift-tab a c m e / s h o p tab tab tab enter",
    ),
    ("ProjectOpenNoAgent", "tab shift-tab"),
    (
        "ProjectOpenSending",
        "shift-tab shift-tab a c m e / b i l l i n g tab tab tab enter",
    ),
    (
        "ProjectOpenUnknown",
        "shift-tab shift-tab a c m e / b i l l i n g tab tab tab enter",
    ),
    (
        "ProjectOpened",
        "shift-tab shift-tab a c m e / b i l l i n g tab tab tab enter",
    ),
    ("ProjectAddAgent", "tab shift-tab"),
    ("ProjectAddOther", "shift-tab down"),
    ("ProjectAddNotSent", "tab enter"),
    ("ProjectAddNoAccess", "tab enter"),
    ("ProjectAdded", "tab enter"),
    ("ProjectRemoveAgent", "tab shift-tab"),
    ("ProjectRemoved", "tab enter"),
    (
        "ProjectRepository",
        "shift-tab home shift-end a c m e / w e b s h o p tab",
    ),
    ("ProjectRepositorySame", "tab shift-tab"),
    (
        "ProjectRepositoryChanged",
        "shift-tab home shift-end a c m e / w e b s h o p tab tab enter",
    ),
    ("ProjectClose", "tab shift-tab"),
    ("ProjectCloseMain", "tab"),
    ("ProjectCloseEmpty", "tab shift-tab"),
    ("ProjectCloseLongNames", "tab shift-tab"),
    ("ProjectCloseChanged", "tab enter"),
    ("ProjectCloseReplaced", "tab enter"),
    ("ProjectCloseGone", "tab enter"),
    ("ProjectCloseUnknown", "tab enter"),
    // What the page says after that card is closed.
    ("ProjectCloseNotKnown", "tab enter enter"),
    ("ProjectClosed", "tab enter"),
];

pub fn is_card(scene: &str) -> bool {
    SCENES.iter().any(|(name, _)| *name == scene)
}

/// What the owner has changed in this scene.
#[derive(Default)]
pub struct Changes {
    pub added: Vec<Agent>,
    pub removed: Vec<Agent>,
    pub repository: Option<String>,
    pub closed: bool,
    /// Another project has the name now.
    pub replaced: bool,
    /// The name, the repository and the agent.
    pub opened: Option<(String, String, Agent)>,
    /// Macus did not confirm the last wish, and does not answer about the
    /// project.
    pub unknown: bool,
}

impl Changes {
    /// The ID of the project of the scene.
    pub fn id(&self) -> &'static str {
        if self.replaced { REPLACEMENT } else { SHOWN }
    }
}

/// Every agent with access, and what it can do.
pub fn access(scene: agents::Scene) -> Vec<(Agent, Access)> {
    let Ok(grants) = agents::grants(scene) else {
        return Vec::new();
    };
    let clock = crate::sample::clock();
    let all = Agent::ALL.into_iter();
    all.filter_map(|agent| match grants.standing(agent, clock) {
        Standing::HasAccess { access, .. } => Some((agent, access)),
        _ => None,
    })
    .collect()
}

/// The project as Macus describes it in an answer. The page and the card get
/// the same facts from [`super::catalog`].
fn seen(scene: &str, changes: &Changes) -> Project {
    let name = project(scene);
    let there = rows(scene).into_iter().filter(|row| row.project == name);
    let (_, memory, disk) = uses(scene);
    let members = members_now(scene, changes).into_iter();
    let members = members.map(|(agent, _, normal)| Member {
        agent,
        has_normal: normal.is_some(),
        waiting: Some(if agent == CLAUDE { waiting(scene) } else { 0 }),
    });
    Project {
        id: changes.id().into(),
        source: source(scene, changes).map(|(source, _)| source),
        containers: Some(there.map(|row| row.name).collect()),
        memory: memory.map(|amount| amount * GIB),
        disk: disk.map(|amount| amount * GIB),
        waiting: waiting(scene),
        agents: members.collect(),
        name,
    }
}

/// What Macus would say.
fn answer(scene: &str, wish: Wish, changes: &mut Changes) -> Option<Outcome> {
    let now = seen(scene, changes);
    Some(match scene {
        "ProjectOpenSending" => return None,
        "ProjectOpenRefused" => Outcome::Refused,
        "ProjectOpenUnknown" | "ProjectCloseUnknown" | "ProjectCloseNotKnown" => {
            changes.unknown = true;
            Outcome::Unknown
        }
        "ProjectAddNotSent" => Outcome::NotSent,
        "ProjectAddNoAccess" => Outcome::NoAccess(Agent::Codex),
        "ProjectCloseChanged" if now.memory == Some(2 * GIB) => {
            Outcome::Changed(Box::new(Project {
                containers: Some(vec!["postgres".into(), "web-build".into(), "queue".into()]),
                memory: Some(3 * GIB),
                disk: Some(30 * GIB),
                ..now
            }))
        }
        "ProjectCloseReplaced" if !changes.replaced => {
            changes.replaced = true;
            Outcome::Changed(Box::new(seen(scene, changes)))
        }
        "ProjectCloseGone" => {
            changes.closed = true;
            Outcome::Gone
        }
        _ => match wish {
            Wish::Open { repository, agent } => {
                let shop = matches!(&now.source, Some(workspace_ui::request::Source::Repository(at))
                    if at.eq_ignore_ascii_case(&repository));
                if shop {
                    return Some(Outcome::Exists(Key::from(&now)));
                }
                let name = repository.rsplit('/').next().unwrap_or_default().to_owned();
                changes.opened = Some((name.clone(), repository, agent));
                Outcome::Opened(Key {
                    id: OPENED.into(),
                    name,
                })
            }
            Wish::AddAgent { agent, .. } => {
                changes.removed.retain(|other| *other != agent);
                changes.added.push(agent);
                Outcome::Done
            }
            Wish::RemoveAgent { agent, .. } => {
                changes.added.retain(|other| *other != agent);
                changes.removed.push(agent);
                Outcome::Done
            }
            Wish::Repository { repository, .. } => {
                changes.repository = Some(repository);
                Outcome::Done
            }
            Wish::Close { .. } => {
                changes.closed = true;
                Outcome::Done
            }
        },
    })
}

/// Macus of this scene. What it changes shows everywhere at once.
pub fn host(
    scene: &'static str,
    changes: Rc<RefCell<Changes>>,
    cx: &mut Context<Workspace>,
) -> Host {
    let (page, app) = (cx.weak_entity(), cx.to_async());
    let send = move |wish: Wish| -> workspace_ui::setup::Later<Outcome> {
        let Some(outcome) = answer(scene, wish, &mut changes.borrow_mut()) else {
            return Box::pin(pending());
        };
        // It says nothing more about a change that it did not confirm.
        if !changes.borrow().unknown {
            let (page, changes) = (page.clone(), changes.clone());
            app.spawn(async move |cx| {
                let changes = changes.borrow();
                page.update(cx, |view, cx| super::tell(view, scene, &changes, cx))
                    .ok();
            })
            .detach();
        }
        Box::pin(ready(outcome))
    };
    Host {
        send: Rc::new(send),
        check: Rc::new(|_| Box::pin(ready(Outcome::Unknown))),
        confirms: true,
    }
}

/// Open the card of the scene as soon as the app knows which agents have
/// access, as a press of the owner then does.
pub fn open(scene: &'static str, window: &mut Window, cx: &mut Context<Workspace>) {
    if !is_card(scene) {
        return;
    }
    let this = cx.entity();
    let mut waits = true;
    cx.observe_in(&this, window, move |view, _, window, cx| {
        if waits && view.rehearse_project_card(first(scene), window, cx) {
            waits = false;
        }
    })
    .detach();
}

/// The button that opens the card of the scene.
fn first(scene: &str) -> Option<Change> {
    match scene {
        "ProjectRemoveAgent" | "ProjectRemoved" => Some(Change::RemoveAgent(CLAUDE)),
        name if name.starts_with("ProjectAdd") => Some(Change::AddAgent),
        name if name.starts_with("ProjectRepository") => Some(Change::Repository),
        name if name.starts_with("ProjectClose") => Some(Change::Close),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{
        KeyUpEvent, Keystroke, TestAppContext, VisualTestContext, base::Root, px, size,
    };

    fn tree(window: &mut VisualTestContext) -> String {
        window.run_until_parked();
        window.update(|w, cx| {
            w.draw(cx).clear(cx);
            w.debug_a11y_tree_json().unwrap()
        })
    }

    fn click(window: &mut VisualTestContext, id: &'static str) -> String {
        tree(window);
        let center = window.debug_bounds(id).expect(id).center();
        window.simulate_click(center, Default::default());
        tree(window)
    }

    fn open<'a>(cx: &'a mut TestAppContext, scene: &str) -> &'a mut VisualTestContext {
        cx.update(workspace_ui::initialize);
        let mut scenes = (0..).map_while(super::super::scene);
        let index = scenes.position(|(name, _)| name == scene).unwrap();
        let (_, window) = cx.add_window_view(|w, cx| {
            let page = super::super::show(index, w, cx);
            Root::new(page, w, cx)
        });
        window.simulate_accessibility_activation();
        window.update(|w, _| w.activate_window());
        window.simulate_resize(size(px(1280.), px(1100.)));
        tree(window);
        window
    }

    fn is_open(shown: &str) -> bool {
        shown.contains("\"Dialog\"")
    }

    /// A button of the page opens its card, and the page shows what became of
    /// it only after that.
    #[gpui_kit::test]
    fn the_buttons_of_a_page_open_their_cards(cx: &mut TestAppContext) {
        for (button, title, after) in [
            (
                "remove-claude-code",
                "Remove Claude Code from shop?",
                "No agent has this project",
            ),
            ("add-agent", "Add an agent to shop", "Codex. Can only look."),
            ("close-project", "Close shop?", ""),
        ] {
            let window = open(cx, "ProjectOneAgent");
            let shown = click(window, button);
            assert!(is_open(&shown) && shown.contains(title), "{button}");
            // Cancel has the focus, and gives it back to the button.
            window.simulate_keystrokes("escape");
            assert!(!is_open(&tree(window)));
            // A button acts when the key goes up.
            window.simulate_keystrokes("enter");
            let keystroke = Keystroke::parse("enter").unwrap();
            window.simulate_event(KeyUpEvent { keystroke });
            assert!(is_open(&tree(window)), "{button}");
            let shown = click(window, "project-card-main");
            assert!(!is_open(&shown) && shown.contains(after), "{button}");
            if button == "close-project" {
                // Its containers stay. It is no project of agents any more.
                assert!(shown.contains("web-build"));
                assert!(window.debug_bounds("agents").is_none());
            }
        }
    }

    #[gpui_kit::test]
    fn an_unconfirmed_close_does_not_show_as_closed(cx: &mut TestAppContext) {
        let window = open(cx, "ProjectCloseUnknown");
        let shown = click(window, "project-card-main");
        assert!(shown.contains("Did shop close?"));
        let shown = click(window, "project-card-close");
        assert!(!is_open(&shown));
        assert!(shown.contains("Not known if it was closed"));
        assert!(window.debug_bounds("agents").is_some());
    }

    #[gpui_kit::test]
    fn without_an_agent_the_card_leads_to_the_page_for_agents(cx: &mut TestAppContext) {
        let window = open(cx, "ProjectOpenNoAgent");
        let shown = click(window, "project-card-main");
        assert!(!is_open(&shown));
        assert!(shown.contains("Run this in Terminal to connect Claude Code."));
    }

    /// What Macus answers is about the project that the page shows.
    #[test]
    fn an_answer_has_the_facts_of_the_page() {
        for (scene, _) in SCENES {
            let project = seen(scene, &Changes::default());
            let (count, ..) = uses(scene);
            let containers = project.containers.unwrap();
            assert_eq!(containers.len() as u64, count, "{scene}");
            let waiting = project.agents.iter().filter_map(|member| member.waiting);
            assert_eq!(waiting.sum::<u64>(), project.waiting, "{scene}");
        }
    }
}
