//! The cards that open and change a project, over its page. Macus is played by
//! [`Page::host`]: it keeps the invented facts of one scene, and forgets them
//! with it. Nothing is sent.
use super::{CLAUDE, GIB, agents, members_now, page, project, rows, source, uses, waiting};
use gpui_kit::{
    App, AsyncApp, Context, Entity, FocusHandle, IntoElement, Render, Subscription, Window, div,
    prelude::*,
};
use observation::pairing::{Access, Agent, Standing};
use std::{
    cell::RefCell,
    future::{pending, ready},
    rc::Rc,
};
use workspace_ui::{
    Workspace,
    project_card::{Card, Change, Host, Key, Left, Member, Outcome, Project, Question, Wish},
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

/// The project as a card has it. The page shows the same facts.
fn seen(scene: &str, changes: &Changes) -> Project {
    let name = project(scene);
    let there = rows(scene).into_iter().filter(|row| row.project == name);
    let (_, memory, disk) = uses(scene);
    let members = members_now(scene, changes).into_iter();
    let members = members.map(|(agent, _, normal)| Member {
        agent,
        has_normal: normal.is_some(),
        waiting: if agent == CLAUDE { waiting(scene) } else { 0 },
    });
    Project {
        id: changes.id().into(),
        source: source(scene, changes).map(|(source, _)| source),
        containers: Some(there.map(|row| row.name).collect()),
        memory: memory.map(|amount| amount * GIB),
        disk: disk.map(|amount| amount * GIB),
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

struct Open {
    card: Entity<Card>,
    /// What had the focus before.
    from: Option<FocusHandle>,
    _left: Subscription,
}

/// A scene: the app with the page of a project, and the card over it.
pub struct Page {
    scene: &'static str,
    app: Entity<Workspace>,
    changes: Rc<RefCell<Changes>>,
    open: Option<Open>,
}

impl Page {
    pub fn new(scene: &'static str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let changes = Rc::new(RefCell::new(Changes::default()));
        let (this, at, app) = (cx.weak_entity(), window.window_handle(), cx.to_async());
        // A button of the page has no window, so its card opens after it.
        let press = move |change| {
            let this = this.clone();
            let open = async move |cx: &mut AsyncApp| {
                let open = |window: &mut Window, cx: &mut App| {
                    let open = |page: &mut Self, cx: &mut Context<Self>| {
                        page.show(Some(change), window, cx);
                    };
                    this.update(cx, open).ok();
                };
                at.update(cx, |_, window, cx| open(window, cx)).ok();
            };
            app.spawn(open).detach();
        };
        let app = page(scene, changes.clone(), press, window, cx);
        let mut page = Self {
            scene,
            app,
            changes,
            open: None,
        };
        if is_card(scene) {
            page.show(first(scene), window, cx);
        }
        page
    }

    /// None opens a project by hand.
    fn show(&mut self, change: Option<Change>, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_some() {
            return;
        }
        let project = seen(self.scene, &self.changes.borrow());
        let question = match change {
            None => Question::Open,
            Some(Change::AddAgent) => Question::AddAgent(project),
            Some(Change::RemoveAgent(agent)) => Question::RemoveAgent(project, agent),
            Some(Change::Repository) => Question::Repository(project),
            Some(Change::Close) => Question::Close(project),
            Some(Change::Read) => return,
        };
        let from = window.focused(cx);
        let (access, host) = (access(super::access(self.scene)), self.host(change, cx));
        let card = cx.new(|cx| Card::new(question, access, host, window, cx));
        let left = cx.subscribe_in(&card, window, |page, _, left: &Left, window, cx| {
            page.leave(left.clone(), window, cx);
        });
        self.open = Some(Open {
            card,
            from,
            _left: left,
        });
        cx.notify();
    }

    fn host(&self, change: Option<Change>, cx: &mut Context<Self>) -> Host {
        let (scene, changes) = (self.scene, self.changes.clone());
        let (page, app) = (self.app.downgrade(), cx.to_async());
        let send = move |wish: Wish| -> workspace_ui::setup::Later<Outcome> {
            let Some(outcome) = answer(scene, wish, &mut changes.borrow_mut()) else {
                return Box::pin(pending());
            };
            if outcome == Outcome::Unknown
                && let Some(change) = change
            {
                let (page, id) = (page.clone(), changes.borrow().id());
                app.spawn(async move |cx| {
                    let unknown = |view: &mut Workspace, cx: &mut Context<Workspace>| {
                        view.project_change_unknown(id, change, cx);
                    };
                    page.update(cx, unknown).ok();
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

    fn leave(&mut self, left: Left, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open.take() else { return };
        if let Some(from) = open.from {
            window.focus(&from, cx);
        }
        let changes = self.changes.borrow();
        let projects = super::catalog(self.scene, &changes);
        let ready = super::ready_projects(self.scene, &changes);
        self.app.update(cx, |app, cx| {
            if !changes.unknown {
                app.rehearse_agent_projects(ready, None, cx);
                app.receive_agent_projects(projects, cx);
            }
            match &left {
                Left::Closed => {}
                Left::ForProject(key) => app.rehearse_project(&key.name, window, cx),
                Left::ForAgents => app.connect_agent(window, cx),
            }
        });
        cx.notify();
    }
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

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .child(self.app.clone())
            .children(self.open.as_ref().map(|open| open.card.clone()))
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

    /// A card and the page behind it are about the same project.
    #[test]
    fn a_card_has_the_facts_of_the_page() {
        for (scene, _) in SCENES {
            let project = seen(scene, &Changes::default());
            let (count, ..) = uses(scene);
            let containers = project.containers.unwrap();
            assert_eq!(containers.len() as u64, count, "{scene}");
            let waiting = project.agents.iter().map(|member| member.waiting);
            assert_eq!(waiting.sum::<u64>(), super::waiting(scene), "{scene}");
        }
    }
}
