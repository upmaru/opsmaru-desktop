//! All projects, agents and limits here are invented. Nothing is sent: the
//! page only asks for a card, which closes again at once. What the cards do is
//! tested with the overlay.
use super::{
    super::{place::Place, tiles::Look},
    *,
};
use crate::{
    WindowLayout,
    parts::DetailsPanel,
    request::{Image, Limits, Totals},
    tests::{activate, announced, buttons, labels, observe, tree},
};
use Agent::{ClaudeCode, Codex};
use gpui_kit::{
    Bounds, Modifiers, MouseButton, Pixels, TestAppContext, VisualTestContext, WindowVisibility,
};
use observation::{Event, Instance, Observation, PROTOCOL, Product, Roster, Snapshot, Update};
use std::{cell::RefCell, time::UNIX_EPOCH};

const GIB: u64 = 1 << 30;
const ASKS: Option<Access> = Some(Access::Changes);
const LOOKS: Option<Access> = Some(Access::LookOnly);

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
            made: UNIX_EPOCH,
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

fn project(name: &str) -> AgentProject {
    let source = Source::Repository(format!("acme/{name}"));
    Workspace::agent_project(name, name).source(source, Some(ClaudeCode))
}

/// Two containers and one agent.
fn shop() -> AgentProject {
    project("shop")
        .uses(2, Some(2 * GIB), Some(20 * GIB))
        .agent(ClaudeCode, ASKS, Some(normal(1)))
}

fn live() -> Event {
    Event::Authenticated(Snapshot {
        principal: "owner".into(),
        target: "Host A".into(),
        protocol: PROTOCOL,
        health: Health::Ready,
        access_history: true,
    })
}

/// No test here says yes to a card.
fn nothing_sent() -> card::Host {
    card::Host {
        send: Rc::new(|_| unreachable!()),
        check: Rc::new(|_| unreachable!()),
        confirms: false,
    }
}

struct Page<'a> {
    view: Entity<Workspace>,
    pressed: Rc<RefCell<Vec<(String, Change)>>>,
    reads: Rc<RefCell<Vec<Reading>>>,
    w: &'a mut VisualTestContext,
}

impl<'a> Page<'a> {
    /// The page of `name`, with these instances in it.
    fn new(cx: &'a mut TestAppContext, name: &str, instances: &[&str]) -> Self {
        cx.update(crate::initialize);
        let slot = Rc::new(RefCell::new(None));
        let made = slot.clone();
        let (_, w) = cx.add_window_view(move |w, cx| {
            let view = cx.new(|cx| {
                let mut view = Workspace::new(observe(live()), w, cx);
                view.bind(w, cx, |_, _| {});
                view.offer_instances(|| {}, |_| {}, cx);
                view
            });
            *made.borrow_mut() = Some(view.clone());
            crate::window_root(view, WindowLayout::Sidebar, w, cx)
        });
        w.simulate_accessibility_activation();
        w.update(|w, _| w.activate_window());
        let view = slot.borrow_mut().take().unwrap();
        let pressed = Rc::<RefCell<Vec<_>>>::default();
        let asks = pressed.clone();
        w.update(|w, cx| {
            view.update(cx, |view, cx| {
                let projects = view.projects.clone();
                cx.subscribe_in(&projects, w, move |view, _, ask, _, cx| {
                    if let Ask::Change(id, change) = ask {
                        asks.borrow_mut().push((id.clone(), *change));
                        view.close_card(cx);
                    }
                })
                .detach();
            })
        });
        let mut page = Self {
            view,
            pressed,
            reads: Rc::default(),
            w,
        };
        page.resize(1280., 820.);
        page.list(&[(name, instances)]);
        page.open(name);
        page
    }

    /// The same, where the window can hand over what the owner wants.
    fn offered(cx: &'a mut TestAppContext, known: AgentProject, instances: &[&str]) -> Self {
        let name = known.name.clone();
        let mut page = Self::new(cx, &name, instances);
        page.grants(&Agent::ALL);
        page.offer();
        page.know(known);
        page
    }

    fn grants(&mut self, agents: &[Agent]) {
        let grants: observation::pairing::Grants = agents
            .iter()
            .map(|a| {
                let grant = observation::pairing::Grant {
                    access: if *a == Agent::Other {
                        Access::LookOnly
                    } else {
                        Access::Changes
                    },
                    expires: UNIX_EPOCH + std::time::Duration::from_secs(4_000_000_000),
                    active: true,
                    in_file: true,
                };
                (*a, grant)
            })
            .collect();
        let host = crate::ready::Host {
            location: Rc::new(|| crate::Location::System),
            command: Rc::new(|_| None),
            list: Rc::new(move || Box::pin(std::future::ready(Ok(grants.clone())))),
            add: Rc::new(|_, _| panic!("no token requested")),
            remove: Rc::new(|_| panic!("no removal requested")),
        };
        self.change(|view, w, cx| {
            view.offer_agents(host, w, cx);
            view.read_agents(cx);
        });
    }

    fn offer(&mut self) {
        let asks = self.pressed.clone();
        let reads = self.reads.clone();
        self.change(move |view, _, cx| {
            let read = move |name: &str, id: &str, reading| {
                assert!(id.starts_with(name));
                asks.borrow_mut().push((id.into(), Change::Read));
                reads.borrow_mut().push(reading);
            };
            view.offer_project_cards(nothing_sent(), read, cx);
        });
    }

    fn reading(&self) -> Reading {
        self.reads.borrow_mut().pop().expect("a pending read")
    }

    fn answer(&mut self, reading: Reading, answer: AgentProject) -> String {
        self.change(|view, _, cx| view.receive_project_read(reading, Some(answer), cx));
        tree(self.w)
    }

    fn change(&mut self, f: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
        let view = self.view.clone();
        self.w
            .update(|w, cx| view.update(cx, |view, cx| f(view, w, cx)));
        tree(self.w);
    }

    fn list(&mut self, projects: &[(&str, &[&str])]) -> String {
        self.listed(observe(live()), projects)
    }

    /// The connection ended after it was there.
    fn lose(&mut self, projects: &[(&str, &[&str])]) -> String {
        let mut lost = Observation::new(Product::Macus, "Test installation");
        let generation = lost.begin();
        assert!(lost.apply(&generation, live()));
        assert!(lost.apply(&generation, Event::Offline));
        self.listed(lost, projects)
    }

    fn listed(&mut self, observation: Observation, projects: &[(&str, &[&str])]) -> String {
        let mut roster = Roster::default();
        let rows = projects.iter().flat_map(|(project, names)| {
            names.iter().map(|name| Instance {
                project: (*project).into(),
                name: (*name).into(),
                kind: "container".into(),
                status: "Running".into(),
                image: None,
            })
        });
        roster.complete(rows.collect());
        let update = Update {
            observation,
            detail: String::new(),
            restricted: false,
            access: None,
            instances: Some(roster.snapshot()),
            opened: None,
        };
        self.change(|view, _, cx| view.receive(update, cx));
        tree(self.w)
    }

    fn know(&mut self, project: AgentProject) -> String {
        self.change(|view, _, cx| view.receive_agent_projects(vec![project], cx));
        tree(self.w)
    }

    /// Press the entry in the sidebar, as an owner does.
    fn enter(&mut self, name: &str) -> String {
        self.click(&format!("project-{name}"))
    }

    fn has_entry(&mut self, name: &str) -> bool {
        self.tree();
        self.area(&format!("project-{name}")).is_some()
    }

    fn hide(&mut self, hidden: bool) -> String {
        self.w.simulate_visibility_change(match hidden {
            true => WindowVisibility::Hidden,
            false => WindowVisibility::Visible,
        });
        tree(self.w)
    }

    /// What is in memory about the projects.
    fn kept(&self) -> Vec<AgentProject> {
        self.view.read_with(self.w, |view, cx| {
            view.projects.read(cx).agents.projects.clone()
        })
    }

    fn open(&mut self, name: &str) -> String {
        self.change(|view, w, cx| view.rehearse_project(name, w, cx));
        tree(self.w)
    }

    fn resize(&mut self, width: f32, height: f32) {
        self.w
            .simulate_resize(gpui_kit::size(px(width), px(height)));
        tree(self.w);
    }

    fn tree(&mut self) -> String {
        tree(self.w)
    }

    fn keys(&mut self, keys: &str) -> String {
        for key in keys.split(' ') {
            activate(self.w, key);
            tree(self.w);
        }
        tree(self.w)
    }

    fn area(&mut self, id: &str) -> Option<Bounds<Pixels>> {
        self.w
            .debug_bounds(Box::leak(id.to_owned().into_boxed_str()))
    }

    fn click(&mut self, id: &str) -> String {
        let area = self.area(id).unwrap_or_else(|| panic!("{id}"));
        self.w.simulate_click(area.center(), Default::default());
        tree(self.w)
    }

    fn pressed(&self) -> Vec<(String, Change)> {
        std::mem::take(&mut self.pressed.borrow_mut())
    }

    fn focused(&mut self) -> String {
        let dump: serde_json::Value = serde_json::from_str(&tree(self.w)).unwrap();
        let id = dump["gpui_focus"].as_str().unwrap_or_default();
        let label = &dump["nodes"][id]["aria"]["label"];
        label.as_str().unwrap_or_default().to_owned()
    }

    fn tab(&mut self) -> String {
        self.w.update(|w, cx| w.focus_next(cx));
        self.focused()
    }

    fn tab_to(&mut self, label: &str) {
        let found = (0..20).any(|_| self.tab() == label);
        assert!(found, "{label}");
    }
}

/// The value of a fact, if the details have it.
fn fact(tree: &str, name: &str) -> Option<String> {
    let start = format!("{name}: ");
    let labels = labels(tree, "Group");
    let mut found = labels.iter().filter_map(|l| l.strip_prefix(&start));
    let value = found.next().map(str::to_owned);
    assert_eq!(found.next(), None, "{name}");
    value
}

fn facts(tree: &str) -> [String; 3] {
    ["Containers", "Memory", "Disk"].map(|name| fact(tree, name).expect(name))
}

/// What the page says about each agent.
fn agents(tree: &str) -> Vec<String> {
    let mut found = labels(tree, "Group");
    let names = Agent::ALL.map(|agent| format!("{}. ", agent_name(agent)));
    found.retain(|label| names.iter().any(|name| label.starts_with(name)));
    found.sort();
    found
}

const REMOVE: &str = "Remove Claude Code from shop";
const REPOSITORY: &str = "Change the repository of shop";
const CLOSE: &str = "Close the project shop";
const CAN_ASK: &str =
    "Claude Code. Can ask for containers. Normal: 2 CPUs, 1 GiB of memory, 10 GiB of disk.";

fn is_add(label: &str) -> bool {
    label.starts_with(words::ADD)
}

/// The buttons of the project and its agents, in the order of the tree.
fn changes(tree: &str) -> Vec<String> {
    let mut found = buttons(tree);
    let starts = ["Remove ", "Change the ", "Close the ", "Read "];
    found.retain(|label| is_add(label) || starts.iter().any(|s| label.starts_with(s)));
    found.sort();
    found
}

#[gpui_kit::test]
fn one_agent_stands_below_the_instances_and_the_facts_beside_them(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, shop().waiting(1), &["postgres", "web-build"]);
    let shown = page.tree();
    assert_eq!(agents(&shown), [CAN_ASK]);
    assert_eq!(
        facts(&shown),
        ["2, and 1 waiting", "2 of 3 GiB", "20 of 30 GiB"]
    );
    assert_eq!(
        fact(&shown, "Repository").unwrap(),
        "acme/shop. Claude Code says so"
    );
    assert_eq!(fact(&shown, "Approval").unwrap(), words::APPROVAL);
    // They are limits and not a reading.
    assert!(shown.contains(words::MAY_USE));
    let below = page.area("agents").unwrap();
    assert!(below.top() > page.area("tile-shop/web-build").unwrap().bottom());
    let panel = page.area("details-panel").unwrap();
    assert!(panel.left() >= below.right());
    assert_eq!(panel.size.width, px(DetailsPanel::WIDTH));
    // The arrival of it is no news.
    assert_eq!(announced(&shown), "Live list.");
}

#[gpui_kit::test]
fn with_two_agents_the_largest_total_counts(cx: &mut TestAppContext) {
    let two = shop().agent(Codex, ASKS, Some(normal(2)));
    let mut page = Page::offered(cx, two, &["web"]);
    let shown = page.tree();
    let codex = "Codex. Can ask for containers. Normal: 2 CPUs, 2 GiB of memory, 10 GiB of disk.";
    assert_eq!(agents(&shown), [CAN_ASK, codex]);
    // Both cover the whole project, so they do not add up.
    assert_eq!(facts(&shown), ["2", "2 of 6 GiB", "20 of 30 GiB"]);
    page.click("remove-codex");
    page.click("remove-claude-code");
    let expected = [Codex, ClaudeCode].map(|a| ("shop".to_owned(), Change::RemoveAgent(a)));
    assert_eq!(page.pressed(), expected);
}

#[gpui_kit::test]
fn without_an_agent_the_page_says_so(cx: &mut TestAppContext) {
    let nobody = project("shop").uses(2, Some(2 * GIB), Some(20 * GIB));
    let mut page = Page::offered(cx, nobody, &["web"]);
    let shown = page.tree();
    assert!(agents(&shown).is_empty());
    assert!(shown.contains(words::NOBODY));
    // There is no normal, so there is no total either.
    assert_eq!(facts(&shown), ["2", "2 GiB", "20 GiB"]);
    page.click("add-agent");
    assert_eq!(page.pressed(), [("shop".into(), Change::AddAgent)]);
}

#[gpui_kit::test]
fn looking_and_not_confirmed_are_not_the_same(cx: &mut TestAppContext) {
    let both = |access| shop().agent(Codex, access, None);
    let mut page = Page::offered(cx, both(LOOKS), &["web"]);
    assert_eq!(agents(&page.tree()), [CAN_ASK, "Codex. Can only look."]);
    let waits = page.know(both(None));
    assert_eq!(
        agents(&waits),
        [CAN_ASK, "Codex. Its access is not confirmed yet."]
    );
    // It can be taken away meanwhile.
    page.click("remove-codex");
    let removed = Change::RemoveAgent(Codex);
    assert_eq!(page.pressed(), [("shop".into(), removed)]);
}

#[gpui_kit::test]
fn an_agent_without_a_normal_says_so(cx: &mut TestAppContext) {
    let first = project("shop")
        .uses(1, Some(GIB / 2), Some(10 * GIB))
        .agent(ClaudeCode, ASKS, None);
    let mut page = Page::offered(cx, first, &["web"]);
    let shown = page.tree();
    let words = "Claude Code. Can ask for containers. No normal yet.";
    assert_eq!(agents(&shown), [words]);
    assert_eq!(facts(&shown), ["1", "512 MiB", "10 GiB"]);
}

#[gpui_kit::test]
fn no_number_is_invented(cx: &mut TestAppContext) {
    let over = shop().uses(2, Some(5 * GIB), Some(20 * GIB));
    let mut page = Page::offered(cx, over, &["web"]);
    let shown = page.tree();
    assert_eq!(
        facts(&shown),
        ["2", "5 of 3 GiB, more than normal", "20 of 30 GiB"]
    );
    // A container without a limit.
    let shown = page.know(shop().uses(2, None, Some(20 * GIB)));
    assert_eq!(
        fact(&shown, "Memory").unwrap(),
        "Not known, because a container has no limit"
    );
    assert_eq!(fact(&shown, "Disk").unwrap(), "20 of 30 GiB");
    // Not read yet.
    let agents_only = Workspace::agent_project("shop", "shop").agent(ClaudeCode, ASKS, None);
    let shown = page.know(agents_only);
    assert_eq!(facts(&shown), [instance::MISSING; 3]);
    assert_eq!(fact(&shown, "Repository").unwrap(), instance::MISSING);
}

#[test]
fn an_amount_is_exact_or_in_smaller_units() {
    let uses = |memory| {
        Some(Use {
            containers: 1,
            memory: Some(memory),
            disk: None,
        })
    };
    let words = |used, total| words::amount(uses(used), |u| u.memory, total).0;
    for (used, total, expected) in [
        (0, Some(3 * GIB), "0 of 3 GiB"),
        (0, None, "None"),
        (GIB * 3 / 2, Some(3 * GIB), "1.5 of 3 GiB"),
        (GIB / 2, Some(3 * GIB), "512 MiB of 3 GiB"),
        // Never less than it is.
        (GIB + 1, Some(3 * GIB), "1025 MiB of 3 GiB"),
        (3 * GIB, Some(3 * GIB), "3 of 3 GiB"),
        (
            3 * GIB + 1,
            Some(3 * GIB),
            "3073 MiB of 3 GiB, more than normal",
        ),
    ] {
        assert_eq!(words(used, total), expected);
    }
    let share = |used, total| words::amount(uses(used), |u| u.memory, Some(total)).1;
    assert_eq!(share(GIB, 4 * GIB), Some(0.25));
    assert_eq!(share(0, 0), Some(0.));
    assert_eq!(share(1, 0), Some(1.));
}

#[gpui_kit::test]
fn a_truncated_list_cannot_say_a_project_is_empty(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["web"]);
    // The list ends in ci, before shop's first instance.
    let names: Vec<_> = (0..observation::INSTANCE_LIMIT)
        .map(|n| n.to_string())
        .collect();
    let rows: Vec<_> = names.iter().map(String::as_str).collect();
    let shown = page.list(&[("ci", &rows), ("shop", &["web"])]);
    let more = access::more();
    assert!(!shown.contains("There are no instances in this project."));
    assert!(!shown.contains("0 instances on"));
    assert!(!shown.contains("No instances"));
    assert!(labels(&shown, "Heading").contains(&"Incomplete list".into()));
    assert!(shown.contains(&more));
    assert!(announced(&shown).contains(&more));
    assert_eq!(agents(&shown), [CAN_ASK]);
    assert_eq!(waits(&shown), [WAITS]);
    assert!(page.pressed().is_empty());

    let gone = page.know(full().gone(None));
    assert!(gone.contains(words::GONE));
    assert!(announced(&gone).contains(words::GONE));
    assert!(!gone.contains(&more));

    page.know(empty());
    let complete = page.list(&[("ci", &["runner"])]);
    assert!(complete.contains("There are no instances in this project."));
    assert!(announced(&complete).contains("No instances"));
    assert!(!complete.contains(&more));
}

#[gpui_kit::test]
fn an_empty_project_keeps_its_agents(cx: &mut TestAppContext) {
    let source = Source::Repository("acme/shop".into());
    let empty = Workspace::agent_project("shop", "shop")
        .source(source, None)
        .uses(0, Some(0), Some(0))
        .agent(ClaudeCode, ASKS, None);
    let mut page = Page::offered(cx, empty, &[]);
    let shown = page.tree();
    assert!(shown.contains("There are no instances in this project."));
    assert_eq!(agents(&shown).len(), 1);
    assert_eq!(facts(&shown), ["None"; 3]);
    // The owner opened it.
    assert_eq!(
        fact(&shown, "Repository").unwrap(),
        "acme/shop. You said so"
    );
    assert_eq!(changes(&shown).len(), 4);
    page.click("close-project");
    page.click("change-repository");
    let expected = [Change::Close, Change::Repository].map(|c| ("shop".to_owned(), c));
    assert_eq!(page.pressed(), expected);
}

#[gpui_kit::test]
fn a_folder_is_called_a_folder(cx: &mut TestAppContext) {
    let folder = Source::Folder("no\u{202e}tes".into());
    let notes = Workspace::agent_project("shop", "shop").source(folder, Some(Codex));
    let mut page = Page::offered(cx, notes, &["web"]);
    let shown = page.tree();
    // Without the character that would turn the text around.
    assert_eq!(fact(&shown, "Folder").unwrap(), "notes. Codex says so");
    assert_eq!(fact(&shown, "Repository"), None);
}

#[gpui_kit::test]
fn a_project_of_the_owner_has_no_repository_and_is_not_closed_here(cx: &mut TestAppContext) {
    let own = Workspace::agent_project("shop", "shop")
        .made_by_owner()
        .uses(2, Some(2 * GIB), Some(20 * GIB))
        .agent(ClaudeCode, ASKS, Some(normal(1)));
    let mut page = Page::offered(cx, own, &["web"]);
    let shown = page.tree();
    assert_eq!(fact(&shown, "Repository"), None);
    assert_eq!(facts(&shown), ["2", "2 of 3 GiB", "20 of 30 GiB"]);
    assert!(words::OWN.iter().all(|words| shown.contains(words)));
    let offered = changes(&shown);
    assert_eq!(offered.len(), 2, "{offered:?}");
    assert!(is_add(&offered[0]));
    assert_eq!(offered[1], REMOVE);
}

#[gpui_kit::test]
fn a_project_that_is_gone_is_not_an_empty_one(cx: &mut TestAppContext) {
    let command = "macus mcp project open acme/shop --agent claude";
    let gone = |command: Option<&str>| shop().gone(command.map(Into::into));
    let mut page = Page::offered(cx, gone(Some(command)), &[]);
    let shown = page.tree();
    assert!(shown.contains(words::GONE) && !shown.contains("There are no instances"));
    assert!(!shown.contains("0 instances"));
    assert_eq!(
        fact(&shown, "Command").as_deref(),
        Some(command),
        "the command"
    );
    // The announcement points at it. It stays for longer than the page.
    assert!(announced(&shown).contains(words::GONE));
    assert!(!announced(&shown).contains(command));
    assert_eq!(
        agents(&shown),
        ["Claude Code. Can’t work here until the project is there again."]
    );
    // Nothing here makes it again, and it has no amounts.
    assert_eq!(changes(&shown), [""; 0]);
    assert_eq!(fact(&shown, "Memory"), None);
    assert!(fact(&shown, "Repository").is_some());

    let shown = page.know(gone(None));
    assert_eq!(fact(&shown, "Command"), None);
    assert!(shown.contains(words::GONE));

    // Only Macus can say that it is there again.
    let shown = page.know(shop());
    assert!(!shown.contains(words::GONE));
    assert_eq!(changes(&shown).len(), 4);
}

#[gpui_kit::test]
fn limits_that_may_be_old_are_read_again_only_when_asked(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, shop(), &["web"]);
    assert!(!page.tree().contains(words::OLD[0]));
    let old = page.know(shop().agent(Codex, LOOKS, None).may_be_old());
    assert!(announced(&old).contains("shop. These limits may be old."));
    // The agents are current, and all can still be changed.
    assert_eq!(agents(&old).len(), 2);
    assert_eq!(changes(&old).len(), 6);
    assert!(page.pressed().is_empty());
    page.click("read-project");
    assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
    let read = page.know(shop());
    assert!(!read.contains(words::OLD[0]));
    assert!(!changes(&read).contains(&"Read shop again".into()));
}

#[gpui_kit::test]
fn last_known_values_cannot_be_changed(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, shop().last_known(), &["web"]);
    let check = |page: &mut Page| {
        let shown = page.tree();
        assert!(shown.contains(words::LAST[0]));
        assert_eq!(facts(&shown), ["2", "2 of 3 GiB", "20 of 30 GiB"]);
        for id in [
            "remove-claude-code",
            "add-agent",
            "change-repository",
            "close-project",
        ] {
            page.click(id);
        }
        assert!(page.pressed().is_empty());
    };
    check(&mut page);
    // The same if only the connection of the app is lost.
    page.know(shop());
    page.click("add-agent");
    assert_eq!(page.pressed().len(), 1);
    page.lose(&[("shop", &["web"])]);
    check(&mut page);
}

#[gpui_kit::test]
fn other_projects_stay_as_they_were(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, shop(), &["web"]);
    let names = ["ci", CREATION_PROJECT, "macus-docker", "shop"];
    page.list(&names.map(|name| (name, &["web"][..])));
    // Even if Macus names them, `default` and the projects of Docker are none.
    let docker = names[2];
    assert!(is_dockers(docker));
    let all = [CREATION_PROJECT, docker, "shop"].map(|name| {
        let project = project(name).uses(1, Some(GIB), Some(GIB));
        project.agent(ClaudeCode, ASKS, None)
    });
    page.change(|view, _, cx| view.receive_agent_projects(all.into(), cx));
    for (name, has) in names.into_iter().zip([false, false, false, true]) {
        let shown = page.open(name);
        assert_eq!(!agents(&shown).is_empty(), has, "{name}");
        assert_eq!(!changes(&shown).is_empty(), has, "{name}");
        assert_eq!(page.area("details-panel").is_some(), has, "{name}");
        assert_eq!(page.area("agents").is_some(), has, "{name}");
    }
}

#[gpui_kit::test]
fn without_a_source_there_is_nothing_and_without_a_way_no_button(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "shop", &["web"]);
    assert!(page.area("agents").is_none() && page.area("details-panel").is_none());
    let shown = page.know(shop());
    assert_eq!(agents(&shown), [CAN_ASK]);
    assert_eq!(changes(&shown), [""; 0]);
}

/// The list gives the same room to either panel. The status of the first
/// row is visible beside its name without scrolling the table sideways.
fn check_list(page: &mut Page, expected: &[&str]) {
    let tree = page.tree();
    let headers = labels(&tree, "ColumnHeader");
    assert_eq!(headers.len(), expected.len(), "{headers:?}");
    for name in expected {
        assert!(headers.iter().any(|label| label == name), "{headers:?}");
    }
    let status = expected.iter().position(|name| *name == "Status").unwrap();
    let list = page.area("instances").unwrap();
    let name = page.area("instance-cell-0-0").unwrap();
    let value = page.area(&format!("instance-cell-0-{status}")).unwrap();
    assert!(name.left() >= list.left() && name.right() <= value.left());
    assert!(value.size.width > px(0.) && value.right() <= list.right());
    assert!(labels(&tree, "Cell").contains(&"Running".into()));
}

const ALL_COLUMNS: &[&str] = &["Name", "Type", "Status", "Image"];
const COMPACT: &[&str] = &["Name", "Status"];

#[gpui_kit::test]
fn the_list_fits_beside_project_and_instance_details(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, shop(), &["postgres", "web"]);
    page.resize(800., 540.);
    let shown = page.click("show-list");
    assert!(fact(&shown, "Repository").is_some());
    check_list(&mut page, COMPACT);
    page.tab_to("Instances");
    let selected = page.keys("down");
    assert_eq!(fact(&selected, "Type").as_deref(), Some("Container"));
    check_list(&mut page, COMPACT);
    page.resize(960., 640.);
    check_list(&mut page, &["Name", "Type", "Status"]);
    let back = page.keys("escape");
    assert!(fact(&back, "Repository").is_some());
    check_list(&mut page, &["Name", "Type", "Status"]);
    page.resize(1280., 820.);
    check_list(&mut page, ALL_COLUMNS);
    page.resize(800., 540.);
    check_list(&mut page, COMPACT);
}

#[gpui_kit::test]
fn only_visible_details_take_room_from_the_list(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "shop", &["web"]);
    page.resize(800., 540.);
    page.click("show-list");
    check_list(&mut page, ALL_COLUMNS);
    page.know(shop());
    check_list(&mut page, COMPACT);
    page.change(|view, _, cx| view.receive_agent_projects(Vec::new(), cx));
    assert!(page.area("details-panel").is_none());
    check_list(&mut page, ALL_COLUMNS);

    // Even a catalog naming default cannot give it project details.
    page.list(&[(CREATION_PROJECT, &["db"])]);
    page.open(CREATION_PROJECT);
    page.know(project(CREATION_PROJECT));
    page.click("show-list");
    assert!(page.area("details-panel").is_none());
    check_list(&mut page, ALL_COLUMNS);
}

#[gpui_kit::test]
fn an_instance_takes_the_place_of_the_facts_and_gives_it_back(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, shop(), &["postgres", "web"]);
    for look in ["show-tiles", "show-list"] {
        page.click(look);
        let agents_at = page.area("agents").unwrap();
        page.tab_to(match look {
            "show-tiles" => "postgres, Container, Running",
            _ => "Instances",
        });
        let selected = page.keys("down");
        assert_eq!(fact(&selected, "Containers"), None, "{look}");
        assert_eq!(fact(&selected, "Type").unwrap(), "Container");
        // The agents stay where they are, with their buttons.
        assert_eq!(page.area("agents"), Some(agents_at));
        assert_eq!(changes(&selected).len(), 2);
        let back = page.keys("escape");
        assert_eq!(fact(&back, "Containers").unwrap(), "2", "{look}");
        assert_eq!(changes(&back).len(), 4);
        assert!(page.view.read_with(page.w, |view, cx| {
            matches!(view.place(cx), Place::Project(name) if name == "shop")
        }));
    }
}

#[gpui_kit::test]
fn tab_goes_from_the_instances_to_the_agents_and_then_to_the_details(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, shop(), &["web"]);
    for look in [Look::Tiles, Look::List] {
        let button = if look == Look::Tiles {
            "show-tiles"
        } else {
            "show-list"
        };
        page.click(button);
        page.tab_to(if look == Look::Tiles {
            "web, Container, Running"
        } else {
            "Instances"
        });
        assert_eq!(page.tab(), REMOVE);
        assert!(is_add(&page.tab()));
        assert_eq!(page.tab(), REPOSITORY);
        assert_eq!(page.tab(), CLOSE);
        page.keys("enter");
        assert_eq!(page.pressed(), [("shop".into(), Change::Close)]);
    }
    page.tab_to(REMOVE);
    page.keys("space");
    let removed = Change::RemoveAgent(ClaudeCode);
    assert_eq!(page.pressed(), [("shop".into(), removed)]);
}

#[gpui_kit::test]
fn the_focus_stays_on_the_page_when_its_button_goes(cx: &mut TestAppContext) {
    let two = shop().agent(Codex, LOOKS, None);
    let mut page = Page::offered(cx, two, &["web"]);
    page.tab_to("Remove Codex from shop");
    page.know(shop());
    let focused = page.focused();
    assert!(!focused.is_empty());
    assert_ne!(focused, "Remove Codex from shop");
    // The next key still belongs to the page.
    page.tab_to(REMOVE);
}

#[gpui_kit::test]
fn every_agent_can_be_reached_in_a_small_window(cx: &mut TestAppContext) {
    let two = shop().agent(Codex, ASKS, Some(normal(2)));
    let mut page = Page::offered(cx, two, &["postgres", "web"]);
    page.resize(800., 540.);
    for look in ["show-tiles", "show-list"] {
        page.click(look);
        for (id, label) in [
            ("remove-claude-code", REMOVE),
            ("remove-codex", "Remove Codex from shop"),
            ("close-project", CLOSE),
        ] {
            page.tab_to(label);
            let area = page.area(id).unwrap();
            assert!(
                area.top() >= px(52.) && area.bottom() <= px(540.),
                "{look} {id}: {area:?}"
            );
            assert!(area.right() <= px(800.), "{look} {id}: {area:?}");
        }
        // The button is below the words, which keep their width.
        let row = page.area("agent-codex").unwrap();
        let button = page.area("remove-codex").unwrap();
        assert!(button.top() - row.top() > px(40.), "{look}");
        assert!(row.right() <= px(800. - DetailsPanel::WIDTH), "{look}");
    }
}

/// Nothing is left that only the page may have.
fn is_bare(project: &AgentProject) -> bool {
    let AgentProject {
        source,
        uses,
        command,
        members,
        ..
    } = project;
    source.is_none()
        && uses.is_none()
        && command.is_none()
        && members.iter().all(|member| member.normal.is_none())
}

/// The facts of [`full`] before they are read.
const UNREAD: [&str; 3] = [
    "Not known, and 1 waiting",
    instance::MISSING,
    instance::MISSING,
];

const SHOP: &[(&str, &[&str])] = &[("shop", &["web"])];

/// What stands for one container that waits.
const ONE: &str = "New container";
const WAITS: &str =
    "New container. Waiting for you. An agent asks for this container. It is not made yet.";

/// All that is private about it, and one container that waits.
fn full() -> AgentProject {
    shop().waiting(1)
}

fn other_installation() -> Observation {
    let mut other = Observation::new(Product::Macus, "Another installation");
    let generation = other.begin();
    assert!(other.apply(&generation, live()));
    other
}

fn has_press(page: &Page) -> bool {
    page.view.read_with(page.w, |view, cx| {
        view.projects.read(cx).agents.read.is_some()
    })
}

#[gpui_kit::test]
fn another_installation_and_lost_access_drop_everything(cx: &mut TestAppContext) {
    type End = fn(&mut Page) -> String;
    let ends: [(&str, End); 3] = [
        ("another installation", |page| {
            page.listed(other_installation(), SHOP)
        }),
        ("denied", |page| page.listed(observe(Event::Denied), SHOP)),
        ("no workloads", |page| {
            let update = Update {
                observation: observe(live()),
                detail: String::new(),
                restricted: false,
                access: None,
                instances: Some(Instances {
                    state: InstanceState::Removed,
                    ..Roster::default().snapshot()
                }),
                opened: None,
            };
            page.change(|view, _, cx| view.receive(update, cx));
            page.tree()
        }),
    ];
    let mut page = Page::offered(cx, full(), &["web"]);
    for (why, end) in ends {
        page.know(full().may_be_old());
        page.click("read-project");
        let late = page.reading();
        assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
        let shown = end(&mut page);
        assert!(page.kept().is_empty(), "{why}");
        assert!(!has_press(&page), "{why}");
        for private in ["acme/shop", ONE] {
            assert!(!shown.contains(private), "{why}: {private}");
        }
        // The same name in the list is only that.
        page.list(SHOP);
        let shown = page.enter("shop");
        assert!(agents(&shown).is_empty(), "{why}");
        assert_eq!(changes(&shown), [""; 0], "{why}");
        assert!(page.pressed().is_empty(), "{why}");
        // Even a live connection with the same name accepts no old answer.
        page.answer(late, full());
        assert!(page.kept().is_empty(), "{why}");
        // What the product says and offers from then on counts again.
        let shown = page.know(full());
        assert_eq!(changes(&shown), [""; 0], "{why}");
        page.offer();
        page.grants(&Agent::ALL);
        assert_eq!(changes(&page.tree()).len(), 4, "{why}");
    }
}

#[gpui_kit::test]
fn returning_to_the_same_page_does_not_revive_a_read(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full().may_be_old(), &["web"]);
    page.click("read-project");
    let hidden = page.reading();
    page.hide(true);
    page.hide(false);
    page.list(SHOP);
    let shown = page.answer(hidden, full());
    assert!(is_bare(&page.kept()[0]));
    assert!(shown.contains(words::UNREAD[0]));
    assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);

    page.click("go-now");
    page.enter("shop");
    let first = page.reading();
    page.click("go-now");
    page.enter("shop");
    let second = page.reading();
    page.answer(first, full());
    assert!(is_bare(&page.kept()[0]));
    assert!(page.answer(second, full()).contains("acme/shop"));
}

#[gpui_kit::test]
fn only_the_newest_read_can_answer_once_for_its_own_project(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full().may_be_old(), &["web"]);
    page.change(|view, _, cx| {
        view.receive_agent_projects(vec![full().may_be_old(), project("ci")], cx)
    });
    page.click("read-project");
    let old = page.reading();
    page.click("read-project");
    let latest = page.reading();
    let duplicate = Reading(latest.0.clone());
    page.answer(old, full().waiting(2));
    assert_eq!(page.kept()[0].waiting, 1);
    page.answer(latest, full().waiting(3));
    page.answer(duplicate, full().waiting(4));
    let kept = page.kept();
    assert_eq!(kept[0].waiting, 3);
    assert_eq!(kept[1].name, "ci");
    assert!(is_bare(&kept[1]));
}

#[gpui_kit::test]
fn a_read_cannot_overwrite_a_new_catalog_or_another_id(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full().may_be_old(), &["web"]);
    let other = Workspace::agent_project("shop", "shop-2").waiting(2);
    page.click("read-project");
    let wrong = page.reading();
    page.answer(wrong, other.clone());
    assert_eq!(page.kept()[0].id, "shop");
    page.click("read-project");
    let late = page.reading();
    page.know(full().waiting(3).may_be_old());
    page.answer(late, full());
    assert_eq!(page.kept()[0].waiting, 3);
    page.click("read-project");
    let late = page.reading();
    page.know(other);
    page.answer(late, full());
    let kept = page.kept();
    assert_eq!(kept[0].id, "shop-2");
    assert!(is_bare(&kept[0]));
}

#[gpui_kit::test]
fn a_failed_read_needs_an_owner_retry(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["web"]);
    page.click("go-now");
    page.enter("shop");
    let read = page.reading();
    page.change(|view, _, cx| view.receive_project_read(read, None, cx));
    let shown = page.list(SHOP);
    assert!(shown.contains(words::UNREAD[0]));
    assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
    page.click("read-project");
    assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
    let retry = page.reading();
    assert!(page.answer(retry, full()).contains("acme/shop"));
}

#[gpui_kit::test]
fn reading_one_project_after_reconnecting_leaves_the_other_stale(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["web"]);
    let both: &[(&str, &[&str])] = &[("ci", &["runner"]), ("shop", &["web"])];
    page.list(both);
    page.change(|view, _, cx| {
        view.receive_agent_projects(vec![full().may_be_old(), project("ci")], cx)
    });
    page.click("read-project");
    let interrupted = page.reading();
    page.lose(both);
    page.list(both);
    assert!(
        page.answer(interrupted, full())
            .contains(words::RETURNED[1])
    );
    // The product offers its cards again.
    page.offer();
    page.click("read-project");
    let shop = page.reading();
    assert!(!page.answer(shop, full()).contains(words::RETURNED[1]));
    assert!(page.enter("ci").contains(words::RETURNED[1]));
    let ci = page.reading();
    page.pressed();
    page.click("add-agent");
    assert!(page.pressed().is_empty());
    page.change(|view, _, cx| view.receive_project_read(ci, None, cx));
    assert!(page.tree().contains(words::RETURNED[1]));
    page.click("add-agent");
    assert!(page.pressed().is_empty());
    page.click("read-project");
    let retry = page.reading();
    let live = project("ci").uses(1, None, None);
    assert!(!page.answer(retry, live).contains(words::RETURNED[1]));
    page.click("add-agent");
    assert_eq!(
        page.pressed(),
        [("ci".into(), Change::Read), ("ci".into(), Change::AddAgent)]
    );
}

#[gpui_kit::test]
fn a_delayed_first_catalog_can_finish_the_owner_visit(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "shop", &["web"]);
    page.offer();
    assert!(page.pressed().is_empty());
    page.know(project("shop"));
    assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
    page.know(project("shop"));
    assert!(page.pressed().is_empty());
}

#[gpui_kit::test]
fn a_later_catalog_does_not_start_a_read_for_an_ordinary_project(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "shop", &["web"]);
    page.offer();
    for catalog in [vec![], vec![project("ci")]] {
        page.change(|view, _, cx| view.receive_agent_projects(catalog, cx));
        page.enter("shop");
        let shown = page.know(project("shop"));
        assert!(page.pressed().is_empty());
        assert!(shown.contains(words::UNREAD[0]));
        page.click("read-project");
        assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
    }
}

#[gpui_kit::test]
fn a_mouse_press_cannot_follow_navigation_to_another_project(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, shop(), &["web"]);
    page.list(&[("site", &["web"]), ("shop", &["web"])]);
    let site = || {
        project("site")
            .uses(2, Some(2 * GIB), Some(20 * GIB))
            .agent(ClaudeCode, ASKS, Some(normal(1)))
    };
    for (id, keyboard) in [
        ("add-agent", false),
        ("remove-claude-code", true),
        ("close-project", true),
    ] {
        page.open("shop");
        page.change(|view, _, cx| view.receive_agent_projects(vec![shop(), site()], cx));
        page.pressed();
        let at = page.area(id).unwrap().center();
        let none = Modifiers::default();
        page.w.simulate_mouse_down(at, MouseButton::Left, none);
        if keyboard {
            page.tab_to("shop");
            page.keys("down enter");
        } else {
            page.open("site");
        }
        assert_eq!(page.pressed(), [("site".into(), Change::Read)]);
        if keyboard {
            page.answer(page.reading(), site());
        }
        assert!(page.area(id).unwrap().contains(&at), "{id}");
        page.w.simulate_mouse_up(at, MouseButton::Left, none);
        page.tree();
        assert!(page.pressed().is_empty(), "{id}");
        page.click(id);
        let pressed = page.pressed();
        assert_eq!(pressed.len(), 1, "{id}");
        assert_eq!(pressed[0].0, "site", "{id}");
    }
}

#[gpui_kit::test]
fn a_replacement_with_the_same_name_gets_nothing_of_the_old_one(cx: &mut TestAppContext) {
    let next = || {
        let source = Source::Repository("acme/other".into());
        Workspace::agent_project("shop", "shop-2")
            .source(source, None)
            .uses(1, Some(GIB), Some(GIB))
            .agent(ClaudeCode, LOOKS, None)
    };
    let mut page = Page::offered(cx, full(), &["web"]);
    for id in ["remove-claude-code", "add-agent", "close-project"] {
        page.know(full());
        // The press begins on the old project and ends on the new one.
        let at = page.area(id).unwrap().center();
        let none = Modifiers::default();
        page.w.simulate_mouse_down(at, MouseButton::Left, none);
        let shown = page.know(next());
        page.w.simulate_mouse_up(at, MouseButton::Left, none);
        page.tree();
        assert_eq!(page.pressed(), [], "{id}");
        for private in ["acme/shop", ONE] {
            assert!(!shown.contains(private), "{id}: {private}");
        }
        assert_eq!(
            fact(&shown, "Repository").unwrap(),
            "acme/other. You said so"
        );
        // A press on what stands there now is for the new one.
        page.click(id);
        let pressed = page.pressed();
        assert_eq!(pressed.len(), 1, "{id}");
        assert_eq!(pressed[0].0, "shop-2", "{id}");
    }
    // Nor does a key reach the new one through the focus of the old.
    page.know(full());
    page.tab_to(REMOVE);
    page.know(next());
    page.keys("enter space");
    // The focus is on the entry of the page, which only opens it again.
    let mut pressed = page.pressed().into_iter();
    assert!(pressed.all(|(_, change)| change == Change::Read));
    // The details of an instance of the old one close.
    page.know(full());
    let selected = page.click("tile-shop/web");
    assert_eq!(fact(&selected, "Type").unwrap(), "Container");
    let shown = page.know(next());
    assert_eq!(fact(&shown, "Type"), None);
}

#[gpui_kit::test]
fn an_older_wish_does_not_reach_the_replacement(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["web"]);
    page.change(|view, _, cx| {
        view.projects.update(cx, |projects, cx| {
            projects.wish("shop-1", Change::Close, cx);
            projects.wish("shop", Change::Repository, cx);
        });
    });
    assert_eq!(page.pressed(), [("shop".into(), Change::Repository)]);
}

#[gpui_kit::test]
fn details_are_in_memory_only_while_the_page_shows_them(cx: &mut TestAppContext) {
    type Way = fn(&mut Page) -> String;
    let away: [(&str, Way, Way); 3] = [
        ("Now", |p| p.click("go-now"), |p| p.enter("shop")),
        ("another project", |p| p.enter("ci"), |p| p.enter("shop")),
        (
            "an open instance",
            |p| {
                p.click("tile-shop/web");
                p.keys("enter")
            },
            |p| p.keys("escape escape"),
        ),
    ];
    let mut page = Page::offered(cx, full(), &["web"]);
    page.list(&[("ci", &["runner"]), ("shop", &["web"])]);
    for (why, leave, back) in away {
        page.know(full());
        assert!(!is_bare(&page.kept()[0]), "{why}");
        assert!(page.pressed().is_empty(), "{why}");
        leave(&mut page);
        let kept = page.kept();
        assert!(is_bare(&kept[0]), "{why}");
        // The names stay for the sidebar, and who works there.
        assert_eq!((kept.len(), kept[0].members.len()), (1, 1), "{why}");
        // What arrives meanwhile does not stay either.
        page.know(full());
        assert!(is_bare(&page.kept()[0]), "{why}");
        assert!(page.pressed().is_empty(), "{why}");
        // The way back asks once, and shows no old value until then.
        let shown = back(&mut page);
        assert_eq!(facts(&shown), UNREAD, "{why}");
        assert!(!shown.contains("acme/shop"), "{why}");
        // Not "No normal yet", because nobody has read that.
        assert_eq!(agents(&shown), ["Claude Code. Can ask for containers."]);
        page.tree();
        assert_eq!(page.pressed(), [("shop".into(), Change::Read)], "{why}");
        assert_eq!(facts(&page.know(full()))[1], "2 of 3 GiB", "{why}");
        assert!(page.pressed().is_empty(), "{why}");
    }
}

#[gpui_kit::test]
fn a_window_that_shows_again_reads_nothing_by_itself(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["web"]);
    page.hide(true);
    assert!(is_bare(&page.kept()[0]));
    // What arrives meanwhile does not stay either.
    page.know(full());
    assert!(is_bare(&page.kept()[0]));
    page.hide(false);
    let shown = page.list(SHOP);
    assert_eq!(page.pressed(), []);
    assert!(shown.contains(words::UNREAD[0]) && !shown.contains("acme/shop"));
    assert_eq!(facts(&shown), UNREAD);
    // Only the owner can ask for them.
    page.click("read-project");
    assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
    let shown = page.know(full());
    assert!(!shown.contains(words::UNREAD[0]));
    assert_eq!(facts(&shown)[1], "2 of 3 GiB");
    // Nor does a page that was opened while Macus was away.
    page.lose(SHOP);
    page.click("go-now");
    page.enter("shop");
    let shown = page.list(SHOP);
    assert_eq!(page.pressed(), []);
    assert!(shown.contains(words::RETURNED[0]));
    // Opening it again does.
    page.enter("shop");
    assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
}

#[gpui_kit::test]
fn values_stay_while_macus_is_away_and_need_a_reading_after(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["web"]);
    let shown = page.lose(SHOP);
    assert!(shown.contains(words::LAST[1]) && shown.contains("acme/shop"));
    assert_eq!(facts(&shown)[1], "2 of 3 GiB");
    // Macus answers, but the project can be another one by now.
    let shown = page.list(SHOP);
    assert!(shown.contains(words::RETURNED[1]) && !shown.contains(words::LAST[1]));
    assert_eq!(facts(&shown)[1], "2 of 3 GiB");
    for id in [
        "remove-claude-code",
        "add-agent",
        "change-repository",
        "close-project",
    ] {
        page.click(id);
    }
    assert_eq!(page.pressed(), []);
    page.click("read-project");
    assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
    let shown = page.know(full());
    assert!(!shown.contains(words::RETURNED[0]));
    // The cards that were offered before the connection was lost are gone.
    page.click("add-agent");
    assert_eq!(page.pressed(), []);
    page.offer();
    page.click("add-agent");
    assert_eq!(page.pressed(), [("shop".into(), Change::AddAgent)]);
    // Leaving meanwhile drops them all the same, and nothing is asked.
    page.lose(SHOP);
    page.click("go-now");
    assert!(is_bare(&page.kept()[0]));
    let shown = page.enter("shop");
    assert!(shown.contains(words::LAST[0]) && !shown.contains("acme/shop"));
    assert_eq!(page.pressed(), []);
}

#[gpui_kit::test]
fn older_rows_do_not_bring_a_gone_project_back(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["postgres", "web"]);
    // With focus back in the sidebar, Down must not open an agent's page.
    page.grants(&[]);
    for look in ["show-tiles", "show-list"] {
        page.know(full());
        page.click(look);
        page.tab_to(match look {
            "show-tiles" => "postgres, Container, Running",
            _ => "Instances",
        });
        page.keys("down");
        for old in [false, true] {
            let gone = full().gone(Some("make it".into()));
            page.know(if old { gone.may_be_old() } else { gone });
            // The list still has both, also after it is read again.
            let shown = page.list(&[("shop", &["postgres", "web"])]);
            assert!(shown.contains(words::GONE), "{look}");
            assert!(page.area("tile-shop/web").is_none(), "{look}");
            assert!(page.area("waiting").is_none(), "{look}");
            assert_eq!(fact(&shown, "Type"), None, "{look}");
            assert!(!shown.contains("2 instances"), "{look}");
            let read = Vec::from_iter(old.then(|| "Read shop again".to_owned()));
            assert_eq!(changes(&shown), read, "{look}");
            // No key gets to an instance that does not show.
            page.keys("down enter");
            assert!(
                !page
                    .view
                    .read_with(page.w, |v, cx| v.projects.read(cx).is_inside())
            );
        }
        assert_eq!(page.pressed(), [], "{look}");
        page.change(|view, _, cx| {
            view.projects.update(cx, |projects, cx| {
                for change in [Change::AddAgent, Change::Close, Change::Repository] {
                    projects.wish("shop", change, cx);
                }
            });
        });
        assert_eq!(page.pressed(), [], "{look}");
    }
    page.grants(&Agent::ALL);
    let shown = page.know(full());
    assert_eq!(changes(&shown).len(), 4);
}

/// An empty project, as it is right after an agent opened it.
fn empty() -> AgentProject {
    project("shop")
        .uses(0, Some(0), Some(0))
        .agent(ClaudeCode, ASKS, None)
}

#[gpui_kit::test]
fn an_empty_project_opens_from_the_sidebar(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, empty(), &[]);
    page.list(&[("ci", &["runner"])]);
    page.click("go-now");
    assert!(page.has_entry("shop"));
    let shown = page.enter("shop");
    assert!(shown.contains("There are no instances in this project."));
    assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
    let shown = page.know(empty());
    assert_eq!(facts(&shown), ["None"; 3]);
    assert_eq!(changes(&shown).len(), 4);
    // The keys get there too, after the +. The names are in one order, Docker
    // at the end.
    page.click("go-now");
    page.pressed();
    page.keys("down down down down down down enter");
    let place = |page: &Page| page.view.read_with(page.w, |view, cx| view.place(cx));
    assert!(matches!(place(&page), Place::Project(name) if name == "shop"));
    assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
    // It stays while Macus is away, and goes with it.
    page.click("go-now");
    page.lose(&[("ci", &["runner"])]);
    assert!(page.has_entry("shop"));
    page.listed(observe(Event::Denied), &[]);
    assert!(!page.has_entry("shop"));
    page.list(&[("ci", &["runner"])]);
    assert!(page.has_entry("ci") && !page.has_entry("shop"));
}

#[gpui_kit::test]
fn a_gone_project_opens_from_the_sidebar_too(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, empty(), &[]);
    page.click("go-now");
    page.know(empty().gone(Some("incus project create".into())));
    let shown = page.enter("shop");
    assert!(shown.contains(words::GONE) && !shown.contains("incus project create"));
    // Its command comes with a new reading.
    assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
    let shown = page.know(empty().gone(Some("incus project create".into())));
    assert_eq!(fact(&shown, "Command").unwrap(), "incus project create");
    // Macus names it no more, and the owner leaves.
    page.change(|view, _, cx| view.receive_agent_projects(Vec::new(), cx));
    page.click("go-now");
    assert!(!page.has_entry("shop"));
}

#[gpui_kit::test]
fn what_waits_is_never_an_instance(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["postgres", "web"]);
    let shown = page.tree();
    // It stands after them in the same row, and as large.
    let [web, waits] = ["tile-shop/web", "waiting"].map(|id| page.area(id).unwrap());
    assert_eq!((web.top(), web.size), (waits.top(), waits.size));
    assert_eq!(waits.left() - web.right(), px(tiles::BESIDE));
    assert!(labels(&shown, "Group").contains(&WAITS.into()));
    assert!(shown.contains("2 instances on") && !shown.contains("3 instances"));
    assert_eq!(fact(&shown, "Containers").unwrap(), "2, and 1 waiting");
    assert!(!buttons(&shown).iter().any(|label| label.contains(ONE)));
    // Neither a press, a key nor Find gets there.
    page.click("waiting");
    page.click("waiting");
    page.tab_to("postgres, Container, Running");
    let last = page.keys("end right right down enter");
    assert!(!last.contains(WAITS), "{last}");
    page.keys("escape escape");
    assert!(
        page.pressed()
            .iter()
            .all(|(_, change)| *change == Change::Read)
    );
    page.know(full());
    assert_eq!(page.tab(), REMOVE);
    // In a window with one column it is below them, and the agents below it.
    page.resize(800., 540.);
    let [web, waits, agents] =
        ["tile-shop/web", "waiting", "agents"].map(|id| page.area(id).unwrap());
    assert_eq!(waits.top() - web.bottom(), px(tiles::GAP));
    assert!(agents.top() >= waits.bottom());
    // The list says it in words, below the table.
    page.resize(1280., 820.);
    let list = page.click("show-list");
    assert!(labels(&list, "Group").contains(&WAITS.into()));
    assert!(page.area("waiting").unwrap().top() > page.area("instances").unwrap().top());
    // While Macus is away it can be answered already.
    let away = page.lose(&[("shop", &["postgres", "web"])]);
    assert!(away.contains("Waiting for you, last known."));
    // An empty project can have one too.
    page.list(&[]);
    let first = page.know(empty().waiting(1));
    assert!(labels(&first, "Group").contains(&WAITS.into()));
    assert!(first.contains("There are no instances in this project."));
}

/// The groups of the page that speak of a container that waits.
fn waits(tree: &str) -> Vec<String> {
    let mut found = labels(tree, "Group");
    found.retain(|label| label.contains(words::WAITS));
    found
}

/// The number comes from requests of agents, so it decides nothing about how
/// much is drawn or said.
#[gpui_kit::test]
fn however_many_wait_there_is_one_place(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["postgres", "web"]);
    let rows: &[(&str, &[&str])] = &[("shop", &["postgres", "web"])];
    for (why, instances, look, known) in [
        ("tiles", rows, "show-tiles", shop as fn() -> AgentProject),
        ("list", rows, "show-list", shop),
        ("empty", &[], "show-tiles", empty),
    ] {
        page.list(instances);
        if !instances.is_empty() {
            page.click(look);
        }
        assert_eq!(waits(&page.know(known())), [""; 0], "{why}");
        assert!(page.area("waiting").is_none(), "{why}");
        assert_eq!(waits(&page.know(known().waiting(1))), [WAITS], "{why}");
        let places = |page: &mut Page| ["waiting", "agents"].map(|id| page.area(id).unwrap());
        let one = places(&mut page);
        for count in [2, 64, u64::MAX] {
            let shown = page.know(known().waiting(count));
            let many = format!(
                "{count} new containers. Waiting for you. There is a request for each of these \
                 containers. They are not made yet."
            );
            assert_eq!(waits(&shown), [many], "{why}");
            assert_eq!(places(&mut page), one, "{why}: {count}");
            let said = fact(&shown, "Containers").unwrap();
            assert!(said.ends_with(&format!(", and {count} waiting")), "{said}");
        }
        // The last known number stays, and the words say that it is.
        page.know(known().waiting(3));
        let away = page.lose(instances);
        let [away] = &waits(&away)[..] else {
            panic!("{why}");
        };
        assert!(away.starts_with("3 new containers. Waiting for you, last known. "));
    }
}

#[gpui_kit::test]
fn the_place_begins_a_row_of_its_own_if_the_last_is_full(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, shop().waiting(1), &["a"]);
    let mut names = vec!["a"];
    for next in ["b", "c", "d", "e", "f"] {
        let id = format!("tile-shop/{}", names.last().unwrap());
        let [last, waits] = [id.as_str(), "waiting"].map(|id| page.area(id).unwrap());
        let beside = waits.top() == last.top() && waits.left() - last.right() == px(tiles::BESIDE);
        let first = page.area("tile-shop/a").unwrap();
        let below = waits.top() - last.bottom() == px(tiles::GAP) && waits.left() == first.left();
        assert!(beside || below, "{next}");
        assert!(
            page.area("agents").unwrap().top() >= waits.bottom(),
            "{next}"
        );
        names.push(next);
        page.list(&[("shop", &names)]);
    }
}

/// Macus says how many wait without a reading, as it says who works there. So
/// the page never looks as if nothing waited.
#[gpui_kit::test]
fn what_waits_is_known_without_the_details(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["web"]);
    page.hide(true);
    page.hide(false);
    let shown = page.list(SHOP);
    assert!(shown.contains(words::UNREAD[0]) && !shown.contains("acme/shop"));
    assert_eq!(waits(&shown), [WAITS]);
    assert_eq!(facts(&shown)[0], "Not known, and 1 waiting");
    // It is the present number, also before anybody reads the rest.
    let begin = || Workspace::agent_project("shop", "shop").agent(ClaudeCode, ASKS, None);
    assert_eq!(waits(&page.know(begin())), [""; 0]);
    assert_eq!(facts(&page.tree()), [instance::MISSING; 3]);
    assert_eq!(waits(&page.know(begin().waiting(1))), [WAITS]);
    // A project that is gone has none.
    let gone = page.know(full().gone(None));
    assert_eq!(waits(&gone), [""; 0]);
    assert!(page.area("waiting").is_none());
}

/// The keyboard ring as the window shows it, without what is clipped.
fn ring(w: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    w.run_until_parked();
    w.update(|w, cx| {
        w.draw(cx).clear(cx);
        let focus = gpui_kit::Hsla::from(rgb(palette(cx).focus));
        let scale = w.scale_factor();
        w.painted_quads()
            .into_iter()
            .filter(|q| q.border_color == focus && q.border_widths.top.as_f32() == 2. * scale)
            .map(|q| q.content_mask.bounds.intersect(&q.bounds))
            .reduce(|a, b| a.union(&b))
            .map(|b| b.map(|v| px(v.as_f32() / scale)))
    })
}

#[gpui_kit::test]
fn add_needs_a_known_agent_outside_the_project(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, "shop", &["web"]);
    page.offer();
    page.know(shop());
    let absent = |page: &mut Page| {
        let shown = page.tree();
        assert!(page.area("add-agent").is_none());
        assert!(!changes(&shown).iter().any(|label| is_add(label)));
        assert!(!shown.contains("Your other agents"));
        page.change(|view, _, cx| {
            view.projects.update(cx, |projects, cx| {
                assert!(!projects.offers().contains(&Change::AddAgent));
                projects.wish("shop", Change::AddAgent, cx);
            });
        });
        assert!(page.pressed().is_empty());
    };
    absent(&mut page); // Grants are unknown.
    page.grants(&[]);
    absent(&mut page);
    page.grants(&[ClaudeCode]);
    absent(&mut page);
    page.grants(&[ClaudeCode, Codex]);
    page.know(shop().agent(Codex, None, None));
    absent(&mut page); // Waiting for confirmation is already a membership.
    page.know(shop());
    let label = changes(&page.tree())
        .into_iter()
        .find(|label| is_add(label))
        .unwrap();
    page.tab_to(&label);
    page.grants(&[ClaudeCode]);
    absent(&mut page);
    assert!(!page.focused().is_empty());
    assert_ne!(page.focused(), label);
    page.tab_to(REMOVE);
    assert_eq!(page.tab(), REPOSITORY);
    page.grants(&[ClaudeCode, Codex]);
    assert_eq!(page.focused(), REPOSITORY);
    page.tab_to(&label);
    page.keys("enter");
    assert_eq!(page.pressed(), [("shop".into(), Change::AddAgent)]);
}

#[gpui_kit::test]
fn add_an_agent_works_with_the_keyboard(cx: &mut TestAppContext) {
    let two = || full().agent(Codex, ASKS, Some(normal(2)));
    let mut page = Page::offered(cx, two(), &["postgres", "web"]);
    let label = {
        let shown = page.tree();
        changes(&shown).into_iter().find(|l| is_add(l)).unwrap()
    };
    for choice in [crate::Choice::Light, crate::Choice::Dark] {
        page.w
            .update(|w, cx| crate::appearance::choose(choice, w.appearance(), cx));
        for (width, height) in [(1280., 820.), (960., 640.), (800., 540.)] {
            page.resize(width, height);
            for look in ["show-tiles", "show-list"] {
                let at = format!("{choice:?} {width} {look}");
                page.click(look);
                // The mouse shows no ring.
                page.tab_to(&label);
                page.click("add-agent");
                assert_eq!(page.pressed().len(), 1, "{at}");
                assert_eq!(ring(page.w), None, "{at}");
                page.tab_to("Remove Codex from shop");
                page.keys("tab");
                assert_eq!(page.focused(), label, "{at}");
                let area = page.area("add-agent").unwrap();
                assert_eq!(ring(page.w), Some(area), "{at}");
                let window = Bounds::new(
                    gpui_kit::point(px(0.), px(52.)),
                    gpui_kit::size(px(width), px(height - 52.)),
                );
                assert!(area.is_contained_within(&window), "{at}: {area:?}");
                for key in ["enter", "space"] {
                    page.keys(key);
                    let once = [("shop".into(), Change::AddAgent)];
                    assert_eq!(page.pressed(), once, "{at} {key}");
                    assert_eq!(page.focused(), label, "{at} {key}");
                }
                page.keys("tab shift-tab");
                assert_eq!(page.focused(), label, "{at}");
            }
        }
    }
    // No key gets through while nothing may change.
    page.lose(&[("shop", &["postgres", "web"])]);
    page.keys("enter space");
    page.list(&[("shop", &["postgres", "web"])]);
    page.keys("enter space");
    page.know(two().last_known());
    page.keys("enter space");
    assert_eq!(page.pressed(), []);
}

#[gpui_kit::test]
fn replacing_a_client_during_a_read_offers_an_owner_retry(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["web"]);
    page.click("go-now");
    page.enter("shop");
    let first = page.reading();
    assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
    page.offer();
    let shown = page.tree();
    assert!(shown.contains(words::UNREAD[0]));
    assert!(page.pressed().is_empty());
    page.click("read-project");
    let next = page.reading();
    assert!(!page.answer(first, full()).contains("acme/shop"));
    assert!(page.answer(next, full()).contains("acme/shop"));
}

#[gpui_kit::test]
fn an_open_instance_goes_with_its_project(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["web"]);
    let calls = Rc::new(RefCell::new(Vec::new()));
    let opens = calls.clone();
    page.change(|view, _, cx| {
        view.offer_instances(|| {}, move |key| opens.borrow_mut().push(key), cx);
    });
    let web = page.view.read_with(page.w, |v, cx| {
        v.projects.read(cx).list().unwrap().rows[0].clone()
    });
    page.click("tile-shop/web");
    page.keys("enter");
    assert_eq!(*calls.borrow(), [Some(web.key())]);
    let shown = page.know(full().gone(Some("make it".into())));
    assert!(shown.contains(words::GONE));
    assert_eq!(fact(&shown, "Command").as_deref(), Some("make it"));
    assert!(!shown.contains("Back to shop"));
    assert_eq!(*calls.borrow(), [Some(web.key()), None]);
    assert!(page.pressed().is_empty());
    page.hide(true);
    assert!(is_bare(&page.kept()[0]));
    page.know(full().gone(Some("while hidden".into())));
    assert!(is_bare(&page.kept()[0]));
    page.hide(false);
    assert_eq!(fact(&page.list(SHOP), "Command"), None);
    assert!(page.pressed().is_empty());
    // A search result can still name the old instance.
    for old in [Place::Instance(web.clone()), Place::Details(web.clone())] {
        page.click("go-now");
        page.change(|view, w, cx| view.go(old, w, cx));
        let shown = page.tree();
        assert!(shown.contains(words::GONE));
        assert_eq!(fact(&shown, "Type"), None);
        assert_eq!(*calls.borrow(), [Some(web.key()), None]);
    }
}

#[gpui_kit::test]
fn setup_covers_a_project_without_keeping_its_details(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["web"]);
    let host = crate::setup::Host {
        location: crate::Location::System,
        standing: Default::default(),
        follow: Rc::new(|| Box::pin(std::future::pending())),
        check: Rc::new(|| Box::pin(std::future::pending())),
        start: Rc::new(|_| panic!("no setup requested")),
        diagnostics: Rc::new(|| panic!("no diagnostics requested")),
        enrolled: Rc::new(|| false),
    };
    assert!(!is_bare(&page.kept()[0]));
    page.change(|view, w, cx| view.offer_setup(host, w, cx));
    assert!(page.area("setup").is_some());
    assert!(is_bare(&page.kept()[0]));
    page.know(full());
    assert!(is_bare(&page.kept()[0]));
    assert!(page.pressed().is_empty());
}

#[gpui_kit::test]
fn ready_drops_details_and_returning_reads_once(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["web"]);
    let host = crate::ready::Host {
        location: Rc::new(|| crate::Location::System),
        command: Rc::new(|_| None),
        list: Rc::new(|| Box::pin(std::future::pending())),
        add: Rc::new(|_, _| panic!("no token requested")),
        remove: Rc::new(|_| panic!("no removal requested")),
    };
    page.change(|view, w, cx| {
        view.offer_agents(host, w, cx);
        view.connect_agent(w, cx);
    });
    assert!(is_bare(&page.kept()[0]));
    page.know(full().gone(Some("while covered".into())));
    assert!(is_bare(&page.kept()[0]));
    page.know(full());
    assert!(is_bare(&page.kept()[0]));
    assert!(page.pressed().is_empty());
    let shown = page.keys("escape");
    assert_eq!(facts(&shown), UNREAD);
    assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
    let next = page.reading();
    assert!(page.answer(next, full()).contains("acme/shop"));
}

#[gpui_kit::test]
fn only_the_visible_project_keeps_details_when_names_match(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["web"]);
    let mut gone = full().gone(Some("old command".into()));
    gone.id = "shop-old".into();
    for catalog in [vec![gone.clone(), full()], vec![full(), gone]] {
        page.change(|view, _, cx| view.receive_agent_projects(catalog, cx));
        let kept = page.kept();
        assert_eq!(kept.len(), 2);
        for project in kept {
            assert_eq!(is_bare(&project), project.id == "shop-old");
        }
        assert!(page.tree().contains("acme/shop"));
    }
}

#[gpui_kit::test]
fn choosing_the_same_project_keeps_a_manual_read_in_progress(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full().may_be_old(), &["web"]);
    for returned in [false, true] {
        if returned {
            page.lose(SHOP);
            page.list(SHOP);
        }
        page.click("read-project");
        let reading = page.reading();
        page.enter("shop");
        assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
        page.answer(reading, full().waiting(2));
        assert_eq!(page.kept()[0].age, Age::Current);
        assert_eq!(page.kept()[0].waiting, 2);
    }
}

#[gpui_kit::test]
fn omitting_a_project_drops_selection_without_saying_it_is_gone(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["web"]);
    let selected = page.click("tile-shop/web");
    assert_eq!(fact(&selected, "Type").as_deref(), Some("Container"));

    // Macus still lists the instance but no longer names shop for agents.
    let shown = page.know(project("ci"));
    assert_eq!(fact(&shown, "Type"), None);
    assert_eq!(fact(&shown, "Command"), None);
    assert!(!shown.contains(words::GONE));
    assert!(changes(&shown).is_empty());
    assert!(page.area("tile-shop/web").is_some());
    assert!(page.area("details-panel").is_none());
    assert!(page.pressed().is_empty());

    // Only an explicit Gone takes precedence over the list.
    let shown = page.know(full().gone(Some("make it".into())));
    assert!(shown.contains(words::GONE));
    assert_eq!(fact(&shown, "Command").as_deref(), Some("make it"));
    assert!(page.area("tile-shop/web").is_none());
}

#[gpui_kit::test]
fn a_change_that_is_not_confirmed_needs_a_reading(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["web"]);
    for (change, title) in [
        (Change::Close, "Not known if it was closed"),
        (Change::Repository, "Not known if it was changed"),
    ] {
        page.pressed();
        page.change(|view, _, cx| view.project_change_unknown("shop", change, cx));
        // The page reads by itself, once.
        assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
        let shown = page.tree();
        assert!(shown.contains(title) && shown.contains("acme/shop"));
        assert!(page.has_entry("shop"));
        for button in ["close-project", "change-repository", "add-agent"] {
            page.click(button);
        }
        assert!(page.pressed().is_empty());
        // Neither a failure nor an older list says what became of it.
        let failed = page.reading();
        page.change(|view, _, cx| view.receive_project_read(failed, None, cx));
        assert!(page.know(full()).contains(title));
        page.click("read-project");
        let read = page.reading();
        assert!(!page.answer(read, full()).contains(title));
        page.pressed();
        page.click("close-project");
        assert_eq!(page.pressed(), [("shop".into(), Change::Close)]);
    }
}

#[gpui_kit::test]
fn a_change_that_is_not_confirmed_belongs_to_one_project(cx: &mut TestAppContext) {
    let mut page = Page::offered(cx, full(), &["web"]);
    let title = words::unsure(Change::Close)[0];
    page.pressed();
    page.change(|view, _, cx| view.project_change_unknown("shop-2", Change::Close, cx));
    assert!(page.pressed().is_empty() && !page.tree().contains(title));

    page.change(|view, _, cx| view.project_change_unknown("shop", Change::Close, cx));
    assert!(page.tree().contains(title));
    // Another project with the same name has no such question.
    let source = Source::Repository("acme/shop".into());
    let other = Workspace::agent_project("shop", "shop-2").source(source, None);
    assert!(!page.know(other).contains(title));
    // Macus says that the first is there no more, so nothing is left to know.
    assert!(!page.know(full()).contains(title));

    page.change(|view, _, cx| view.project_change_unknown("shop", Change::Close, cx));
    page.click("go-now");
    page.pressed();
    // Coming back reads it once more, as for every page.
    assert!(page.enter("shop").contains(title));
    assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
}

/// Two projects, and the page of the first is open and read.
fn two_projects(cx: &mut TestAppContext) -> Page<'_> {
    let mut page = Page::offered(cx, full(), &["web"]);
    page.list(&[("ci", &["runner"]), ("shop", &["web"])]);
    page.change(|view, _, cx| view.receive_agent_projects(vec![full(), project("ci")], cx));
    page.pressed();
    page
}

fn not_confirmed(page: &mut Page) {
    page.change(|view, _, cx| view.project_change_unknown("shop", Change::Close, cx));
}

/// The buttons that change a project do nothing.
fn only_reads(page: &mut Page) {
    page.pressed();
    page.click("change-repository");
    page.click("close-project");
    assert!(page.pressed().is_empty());
}

const CLOSED: &str = "Not known if it was closed";
const CHANGED: &str = "Not known if it was changed";

#[gpui_kit::test]
fn reading_another_project_keeps_what_is_not_known(cx: &mut TestAppContext) {
    let mut page = two_projects(cx);
    page.change(|view, _, cx| view.project_change_unknown("shop", Change::Close, cx));
    assert!(page.tree().contains(CLOSED));
    // The other project is read, and has no such note.
    assert!(!page.enter("ci").contains(CLOSED));
    let ci = page.reading();
    assert!(page.answer(ci, project("ci")).contains("acme/ci"));
    page.pressed();
    page.click("close-project");
    assert_eq!(page.pressed(), [("ci".into(), Change::Close)]);

    // Neither coming back nor a reading that fails says what became of it.
    assert!(page.enter("shop").contains(CLOSED));
    only_reads(&mut page);
    let failed = page.reading();
    page.change(|view, _, cx| view.receive_project_read(failed, None, cx));
    assert!(page.tree().contains(CLOSED));
    only_reads(&mut page);
    page.click("read-project");
    let read = page.reading();
    assert!(!page.answer(read, full()).contains(CLOSED));
    page.pressed();
    page.click("close-project");
    assert_eq!(page.pressed(), [("shop".into(), Change::Close)]);
}

#[gpui_kit::test]
fn two_changes_can_be_unknown_at_once(cx: &mut TestAppContext) {
    let mut page = two_projects(cx);
    page.change(|view, _, cx| {
        view.project_change_unknown("shop", Change::Close, cx);
        view.project_change_unknown("ci", Change::Repository, cx);
    });
    // Only the project that shows is read.
    assert_eq!(page.pressed(), [("shop".into(), Change::Read)]);
    let shown = page.tree();
    assert!(shown.contains(CLOSED) && !shown.contains(CHANGED));
    let shown = page.enter("ci");
    assert!(shown.contains(CHANGED) && !shown.contains(CLOSED));
    only_reads(&mut page);
    let ci = page.reading();
    assert!(!page.answer(ci, project("ci")).contains(CHANGED));
    assert!(page.enter("shop").contains(CLOSED));
    only_reads(&mut page);

    // The list ends only what was about a project that it leaves out.
    page.change(|view, _, cx| {
        view.project_change_unknown("ci", Change::Repository, cx);
        view.receive_agent_projects(vec![full()], cx);
        view.receive_agent_projects(vec![full(), project("ci")], cx);
    });
    assert!(page.tree().contains(CLOSED));
    assert!(!page.enter("ci").contains(CHANGED));
    page.change(|view, _, cx| {
        view.project_change_unknown("ci", Change::Repository, cx);
        view.receive_agent_projects(vec![full().gone(None), project("ci")], cx);
        view.receive_agent_projects(vec![full(), project("ci")], cx);
    });
    assert!(page.tree().contains(CHANGED));
    assert!(!page.enter("shop").contains(CLOSED));

    // Another installation ends both.
    page.change(|view, _, cx| {
        view.project_change_unknown("shop", Change::Close, cx);
        view.project_change_unknown("ci", Change::Repository, cx);
    });
    page.listed(other_installation(), SHOP);
    let kept = page
        .view
        .read_with(page.w, |v, cx| v.projects.read(cx).agents.unsure.len());
    assert_eq!(kept, 0);
}

/// A reading can be on its way when a change becomes unknown, and its answer
/// can be from before that change.
#[gpui_kit::test]
fn an_older_reading_does_not_say_what_became_of_a_change(cx: &mut TestAppContext) {
    type Way = fn(&mut Page);
    let ways: [(&str, Way); 6] = [
        ("the page shows", not_confirmed),
        ("another page", |p| {
            p.click("go-now");
            not_confirmed(p);
            p.enter("shop");
        }),
        ("a hidden window", |p| {
            p.hide(true);
            not_confirmed(p);
            p.hide(false);
            p.list(SHOP);
        }),
        ("an open instance", |p| {
            p.click("tile-shop/web");
            p.keys("enter");
            not_confirmed(p);
            p.keys("escape escape");
        }),
        // Nothing is drawn between opening it and going back.
        ("an instance for a moment", |p| {
            p.change(|view, w, cx| {
                let list = view.projects.read(cx).list().unwrap();
                let web = list.rows[0].clone();
                view.go(Place::Instance(web), w, cx);
                assert!(view.projects.read(cx).is_inside());
                view.project_change_unknown("shop", Change::Close, cx);
                view.projects.update(cx, |p, cx| p.go_back(w, cx));
            });
            // Its details give way to those of the project.
            p.keys("escape");
        }),
        ("a lost connection", |p| {
            p.lose(SHOP);
            not_confirmed(p);
            p.list(SHOP);
        }),
    ];
    let mut page = Page::offered(cx, full(), &["web"]);
    for (why, way) in ways {
        page.know(full().may_be_old());
        page.click("read-project");
        let older = page.reading();
        way(&mut page);
        page.answer(older, full());
        // The list says nothing about it either.
        assert!(page.know(full()).contains(CLOSED), "{why}");
        only_reads(&mut page);
        page.click("read-project");
        let read = page.reading();
        assert!(!page.answer(read, full()).contains(CLOSED), "{why}");
        page.reads.borrow_mut().clear();
    }
}
