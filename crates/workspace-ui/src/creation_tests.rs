//! All instances here are invented. The product's own rules decide, without a
//! connection.
use super::*;
use crate::place::Place;
use crate::tests::{activate, observe, tree};
use gpui_kit::{KeyBinding, TestAppContext, VisualTestContext};
use observation::{
    Defaults, DownloadProgress, Event, Extra, Instance, InstanceKey, Message, Opened, Outdated,
    PROTOCOL, Roster, Snapshot, Update, Visit,
};
use std::{cell::RefCell, sync::Arc, time::SystemTime};

const GIB: u64 = 1 << 30;

/// What the page asked of the product.
#[derive(Clone, Debug, PartialEq)]
enum Call {
    Open,
    Check,
    Close,
    Create(u64, Order),
    Shell,
}

#[derive(Default)]
struct Product {
    roster: Roster,
    visit: Option<Visit>,
    state: Creations,
    forms: u64,
    calls: Vec<Call>,
    /// Macus does not trust the app, or not yet.
    access: Option<InstanceState>,
    /// Clicks wait here, as they do on the way to the product.
    slow: bool,
}

impl Product {
    /// As the adapter does: another instance, or none after one, ends a form.
    fn follow(&mut self, key: Option<InstanceKey>) {
        if key.is_some() || self.visit.is_some() {
            self.visit = key.map(Visit::new);
            self.state.close();
        }
    }
}

fn listed(name: &str) -> Instance {
    inside("default", name)
}

fn inside(project: &str, name: &str) -> Instance {
    Instance {
        project: project.into(),
        name: name.into(),
        kind: "container".into(),
        status: "Running".into(),
        image: None,
    }
}

fn facts() -> Facts {
    Facts {
        machines: true,
        defaults: Defaults {
            root_disk: true,
            cpu: None,
            memory: None,
            extras: vec![],
        },
        free: 30 * GIB,
    }
}

fn live(target: &str) -> Observation {
    observe(Event::Authenticated(Snapshot {
        principal: "owner".into(),
        target: target.into(),
        protocol: PROTOCOL,
        health: Health::Ready,
        access_history: true,
    }))
}

struct Page<'a> {
    view: Entity<Workspace>,
    product: Rc<RefCell<Product>>,
    w: &'a mut VisualTestContext,
}

impl<'a> Page<'a> {
    /// The Instances page with these instances in the project `default`.
    fn new(cx: &'a mut TestAppContext, names: &[&str]) -> Self {
        cx.update(crate::initialize);
        let product = Rc::new(RefCell::new(Product::default()));
        let rows = names.iter().map(|name| listed(name)).collect();
        product.borrow_mut().roster.complete(rows);
        let slot = Rc::new(RefCell::new(None));
        let (made, owner) = (slot.clone(), product.clone());
        let (_, w) = cx.add_window_view(move |w, cx| {
            let view = cx.new(|cx| {
                let mut view = Workspace::new(live("Host A"), w, cx);
                view.bind(w, cx, |_, _| {});
                let visits = owner.clone();
                view.offer_instances(|| {}, move |key| visits.borrow_mut().follow(key), cx);
                let details = owner.clone();
                view.offer_details(move |key| details.borrow_mut().follow(key), cx);
                view.offer_actions(|_, _| 1, |_| {}, || {}, cx);
                let shells = owner.clone();
                view.offer_shell(
                    move |_, _, _| {
                        shells.borrow_mut().calls.push(Call::Shell);
                        None
                    },
                    cx,
                );
                let [open, check, close, create] = std::array::from_fn(|_| owner.clone());
                view.offer_creation(
                    move || {
                        let product = &mut *open.borrow_mut();
                        product.calls.push(Call::Open);
                        product.forms += 1;
                        product.state.open(product.forms);
                        product.forms
                    },
                    move || {
                        let product = &mut *check.borrow_mut();
                        product.calls.push(Call::Check);
                        product.state.check();
                    },
                    move || {
                        let product = &mut *close.borrow_mut();
                        product.calls.push(Call::Close);
                        product.state.close();
                    },
                    move |ticket, order| {
                        let product = &mut *create.borrow_mut();
                        product.calls.push(Call::Create(ticket, order.clone()));
                        if !product.slow {
                            let list = product.roster.snapshot();
                            product.state.send(ticket, order, &list);
                        }
                    },
                    cx,
                );
                view.select(crate::Page::Instances, w, cx);
                view
            });
            *made.borrow_mut() = Some(view.clone());
            crate::window_root(view, WindowLayout::Sidebar, w, cx)
        });
        w.simulate_accessibility_activation();
        w.update(|w, _| w.activate_window());
        let view = slot.borrow_mut().take().unwrap();
        let mut page = Self { view, product, w };
        page.show();
        page
    }

    /// The form, with these facts about Macus.
    fn form(cx: &'a mut TestAppContext, facts: Facts) -> Self {
        let mut page = Self::new(cx, &["web"]);
        page.click("create-instance");
        page.facts(Some(facts));
        page.calls();
        page
    }

    /// A creation of `debian` that was sent.
    fn sent(cx: &'a mut TestAppContext) -> Self {
        let mut page = Self::form(cx, facts());
        page.click("create-send");
        page.stage(CreationStage::Sending);
        page.calls();
        page
    }

    fn show(&mut self) -> String {
        let observation = self
            .view
            .read_with(self.w, |view, _| view.observation.clone());
        self.show_as(observation)
    }

    /// Send the product's state to the window.
    fn show_as(&mut self, observation: Observation) -> String {
        let product = self.product.clone();
        let mut held = product.borrow_mut();
        let product = &mut *held;
        product.roster.making(product.state.making());
        if let Some(visit) = &mut product.visit {
            visit.follow(&product.roster, SystemTime::UNIX_EPOCH);
        }
        let mut list = product.roster.snapshot();
        if let Some(state) = product.access {
            (list.state, list.rows) = (state, Default::default());
        }
        let update = Update {
            observation,
            detail: String::new(),
            restricted: false,
            access: None,
            instances: Some(list),
            opened: product
                .visit
                .as_ref()
                .map(|visit| -> Opened { visit.snapshot() }),
        };
        let state = product.state.clone();
        // The page may call the product.
        drop(held);
        let view = self.view.clone();
        self.w.update(|w, cx| {
            view.update(cx, |view, cx| {
                view.receive(update, cx);
                view.receive_creations(state, w, cx);
            })
        });
        tree(self.w);
        tree(self.w)
    }

    fn change(&mut self, change: impl FnOnce(&mut Product)) -> String {
        change(&mut self.product.borrow_mut());
        self.show()
    }

    fn facts(&mut self, facts: Option<Facts>) -> String {
        self.change(|product| product.state.checked(facts))
    }

    fn stage(&mut self, stage: CreationStage) -> String {
        self.change(|product| product.state.advance(stage))
    }

    fn finish(&mut self, outcome: CreationOutcome) -> String {
        self.change(|product| product.state.finish(outcome))
    }

    /// Press and release each key.
    fn keys(&mut self, keys: &str) -> String {
        for key in keys.split(' ') {
            activate(self.w, key);
            // A radio group moves its tab stop with the next frame.
            tree(self.w);
        }
        self.show()
    }

    fn click(&mut self, id: &'static str) -> String {
        tree(self.w);
        let bounds = self.w.debug_bounds(id).unwrap_or_else(|| panic!("{id}"));
        self.w.simulate_click(bounds.center(), Default::default());
        self.show()
    }

    /// Replace the name as the owner does.
    fn name(&mut self, name: &str) -> String {
        let input = self.view.read_with(self.w, |view, cx| {
            let view = view.projects.read(cx);
            view.creation.form.as_ref().unwrap().name.clone()
        });
        self.w
            .update(|w, cx| input.update(cx, |input, cx| input.focus(w, cx)));
        tree(self.w);
        self.keys("secondary-a backspace");
        if !name.is_empty() {
            self.w.simulate_input(name);
        }
        self.show()
    }

    fn named(&mut self) -> String {
        self.view.read_with(self.w, |view, cx| {
            let form = view.projects.read(cx).creation.form.as_ref().unwrap();
            form.name.read(cx).value().to_string()
        })
    }

    fn calls(&self) -> Vec<Call> {
        std::mem::take(&mut self.product.borrow_mut().calls)
    }

    /// What was asked to be created.
    fn orders(&self) -> Vec<Order> {
        let orders = self.calls().into_iter().filter_map(|call| match call {
            Call::Create(_, order) => Some(order),
            _ => None,
        });
        orders.collect()
    }

    fn focused(&mut self, pick: impl FnOnce(&Board) -> FocusHandle) -> bool {
        let handle = self
            .view
            .read_with(self.w, |view, cx| pick(&view.projects.read(cx).creation));
        self.w
            .update(|w, cx| handle.is_focused(w) || handle.contains_focused(w, cx))
    }

    fn go(&mut self, place: Place) -> String {
        let view = self.view.clone();
        self.w
            .update(|w, cx| view.update(cx, |view, cx| view.go(place, w, cx)));
        self.show()
    }

    /// Find this and open the first result.
    fn find(&mut self, words: &str) -> String {
        self.w.update(|_, cx| {
            cx.bind_keys([KeyBinding::new("cmd-k", crate::titlebar::Find, None)]);
        });
        self.keys("cmd-k");
        self.w.simulate_input(words);
        self.keys("enter")
    }

    /// The name of the control with the focus.
    fn at(&mut self) -> String {
        let shown: serde_json::Value = serde_json::from_str(&tree(self.w)).unwrap();
        let focus = shown["gpui_focus"].as_str().expect("a focused control");
        let name = &shown["nodes"][focus]["aria"]["label"];
        name.as_str().unwrap_or_default().to_owned()
    }

    /// Tab goes from `first` through these and on to `after`, and Shift-Tab
    /// the same way back.
    fn tab_stops(&mut self, first: &str, others: &[&str]) {
        assert_eq!(self.at(), first);
        for name in others {
            self.keys("tab");
            assert_eq!(self.at(), *name);
        }
        for name in others.iter().rev().skip(1).chain([&first]) {
            self.keys("shift-tab");
            assert_eq!(self.at(), *name, "back");
        }
    }

    /// The form is on the page of `default`, with the focus in its name.
    fn is_form(&mut self, from: &str) {
        let place = self
            .view
            .read_with(self.w, |view, cx| (view.page, view.place(cx)));
        let project = Place::Project("default".into());
        assert_eq!(place, (crate::Page::Instances, project), "{from}");
        assert!(self.has("create-page") && self.has("back"), "{from}");
        assert!(!self.has("instances"), "{from}");
        assert!(self.focused(|b| part(b, 0)), "{from}");
    }

    fn has(&mut self, id: &'static str) -> bool {
        self.w.debug_bounds(id).is_some()
    }
}

fn part(board: &Board, part: usize) -> FocusHandle {
    board.form.as_ref().unwrap().parts[part].clone()
}

fn order(name: &str, kind: InstanceKind, image: Image) -> Order {
    let name = InstanceName::new(name).unwrap();
    Order { name, kind, image }
}

fn debian() -> Order {
    order("debian", InstanceKind::Container, Image::Debian)
}

fn nodes(tree: &str) -> Vec<serde_json::Value> {
    let dump: serde_json::Value = serde_json::from_str(tree).unwrap();
    let nodes = dump["nodes"].as_object().unwrap();
    nodes.values().map(|node| node["aria"].clone()).collect()
}

fn labels(tree: &str, role: &str) -> Vec<String> {
    let nodes = nodes(tree).into_iter().filter(|node| node["role"] == role);
    nodes
        .map(|node| node["label"].as_str().unwrap_or_default().to_owned())
        .collect()
}

/// Why **Create and start** cannot be used.
fn blocked(tree: &str) -> Option<String> {
    let buttons = labels(tree, "Button");
    let mut names = buttons.iter().filter_map(|name| name.strip_prefix(SEND));
    let why = names.next().expect("The button is there");
    why.strip_prefix(". ").map(str::to_owned)
}

fn said(tree: &str) -> String {
    let mut live = labels(tree, "Status");
    live.retain(|text| !text.is_empty());
    live.join(" | ")
}

fn download(percent: u8, still: bool) -> CreationStage {
    CreationStage::Downloading {
        progress: Some(DownloadProgress {
            percent,
            speed: "3.10MB/s".into(),
        }),
        still,
    }
}

// The form

#[gpui_kit::test]
fn an_empty_list_leads_to_the_first_instance(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, &[]);
    let shown = page.show();
    assert!(shown.contains("There are no instances in this project."));
    assert!(!shown.contains("Create them with the incus command"));
    page.click("create-instance");
    page.facts(Some(facts()));
    page.click("create-send");
    assert_eq!(
        page.calls(),
        [Call::Open, Call::Create(1, debian())],
        "One container from the first image"
    );
}

#[gpui_kit::test]
fn the_form_shows_everything_before_the_click(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    let shown = page.show();
    assert!(labels(&shown, "Heading").contains(&"Create an instance".into()));
    let groups = labels(&shown, "Group");
    for fact in [
        "Size: 5 GiB of disk. It can use all CPUs and memory of Macus.",
        "Space: 30 GiB are free in Macus. The image needs space too.",
        "Source: images.linuxcontainers.org, the public image server for Incus and LXC. Macus downloads the image if it does not have it yet.",
        "Project: default",
    ] {
        assert!(groups.contains(&fact.into()), "{fact}: {groups:?}");
    }
    assert!(shown.contains("Starts in seconds and shares the Linux system of Macus."));
    assert_eq!(blocked(&shown), None);
    // The list is not on the page.
    assert!(!page.has("create-instance") && !shown.contains("Live list"));

    page.click("create-machine");
    let shown = page.show();
    assert!(shown.contains("Has its own Linux system. Slower to start and uses more memory."));
    let size = "Size: 10 GiB of disk, 2 CPUs and 1 GiB of memory.";
    assert!(labels(&shown, "Group").contains(&size.into()));
    assert!(page.orders().is_empty());
    page.click("create-send");
    let machine = order("debian", InstanceKind::Machine, Image::Debian);
    assert_eq!(page.orders(), [machine]);
}

#[test]
fn a_limit_of_the_profile_applies_to_both_kinds() {
    use InstanceKind::*;
    let with = |cpu: Option<&str>, memory: Option<&str>| {
        let mut facts = facts();
        facts.defaults.cpu = cpu.map(Into::into);
        facts.defaults.memory = memory.map(Into::into);
        facts
    };
    for (kind, cpu, memory, words) in [
        (
            Container,
            Some("2"),
            Some("2GiB"),
            "5 GiB of disk. 2 CPUs and 2GiB of memory, from your default profile.",
        ),
        (
            Machine,
            Some("2"),
            Some("2GiB"),
            "10 GiB of disk. 2 CPUs and 2GiB of memory, from your default profile.",
        ),
        (
            Container,
            None,
            Some("2GiB"),
            "5 GiB of disk. 2GiB of memory, from your default profile. It can use all CPUs of Macus.",
        ),
        (
            Machine,
            None,
            Some("2GiB"),
            "10 GiB of disk, 2 CPUs. 2GiB of memory, from your default profile.",
        ),
        (
            Machine,
            Some("1"),
            None,
            "10 GiB of disk, 1 GiB of memory. 1 CPU, from your default profile.",
        ),
        (
            Container,
            Some("0-1"),
            None,
            "5 GiB of disk. CPUs 0-1, from your default profile. It can use all memory of Macus.",
        ),
    ] {
        assert_eq!(size(kind, Some(&with(cpu, memory))), words);
    }
}

#[gpui_kit::test]
fn the_form_names_what_the_profile_adds(cx: &mut TestAppContext) {
    let mut own = facts();
    own.defaults.extras = vec![
        Extra {
            name: "projects".into(),
            device: Some("disk".into()),
        },
        Extra {
            name: "limits.processes".into(),
            device: None,
        },
    ];
    let mut page = Page::form(cx, own);
    let shown = page.show();
    assert!(labels(&shown, "Group").contains(
        &"Profile: Your default profile also adds: projects (disk), limits.processes.".into()
    ));
    page.facts(Some(facts()));
    assert!(!page.has("fact-Profile"));
}

#[gpui_kit::test]
fn the_name_follows_the_image_until_the_owner_types(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, &["debian", "ubuntu"]);
    page.click("create-instance");
    page.facts(Some(facts()));
    assert_eq!(page.named(), "debian-2");
    page.click("create-Ubuntu 26.04 LTS");
    assert_eq!(page.named(), "ubuntu-2");
    page.name("mine");
    page.click("create-Debian 13");
    assert_eq!(page.named(), "mine");
}

#[gpui_kit::test]
fn a_wrong_name_is_explained_while_typing(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    for (name, why) in [
        ("", "Enter a name."),
        ("Web", "Use lowercase letters only."),
        ("my web", "Use only lowercase letters, digits and hyphens."),
        ("1web", "Start the name with a letter."),
        ("web-", "A name cannot end with a hyphen."),
        (
            "a234567890a234567890a234567890a234567890a234567890a234567890abcd",
            "Use at most 63 characters.",
        ),
        ("web", "Another instance has this name. Choose another one."),
    ] {
        let shown = page.name(name);
        assert_eq!(blocked(&shown).as_deref(), Some(why), "{name}");
        assert_eq!(said(&shown), why, "{name}");
        assert!(labels(&shown, "Group").iter().any(|label| label == why));
        page.click("create-send");
        assert_eq!(page.orders(), [], "{name}");
    }
    let shown = page.name("web-2");
    assert_eq!(blocked(&shown), None);
    page.click("create-send");
    let own = order("web-2", InstanceKind::Container, Image::Debian);
    assert_eq!(page.orders(), [own]);
}

#[gpui_kit::test]
fn each_obstacle_disables_the_button_with_its_reason(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, &["web"]);
    let shown = page.click("create-instance");
    assert_eq!(blocked(&shown).as_deref(), Some("Checking Macus…"));
    assert!(shown.contains("5 GiB of disk."), "The sizes are known");

    // The read failed.
    let shown = page.facts(None);
    let unread = "The app could not check Macus.";
    assert_eq!(blocked(&shown).as_deref(), Some(unread));
    page.click("create-check");
    assert_eq!(page.calls(), [Call::Open, Call::Check]);
    assert!(!page.has("create-check"));

    let no_disk = Facts {
        defaults: Defaults {
            root_disk: false,
            ..facts().defaults
        },
        ..facts()
    };
    for (facts, why) in [
        (
            no_disk,
            "Your default profile has no root disk, so there is no place for an instance.",
        ),
        (
            Facts {
                free: 3 * GIB,
                ..facts()
            },
            "Macus has 3 GiB of free space. This instance needs 5 GiB.",
        ),
        (
            // Almost enough does not look like enough.
            Facts {
                free: 5 * GIB - 1,
                ..facts()
            },
            "Macus has 4.9 GiB of free space. This instance needs 5 GiB.",
        ),
    ] {
        let shown = page.facts(Some(facts));
        assert_eq!(blocked(&shown).as_deref(), Some(why));
        assert_eq!(said(&shown), why);
        page.click("create-send");
    }

    // The list, and then the access.
    page.name("mine");
    page.facts(Some(facts()));
    let shown = page.change(|product| product.roster.outdated(Outdated::Interrupted));
    let old = "The list of instances is not current.";
    assert_eq!(blocked(&shown).as_deref(), Some(old));
    page.click("create-send");
    page.keys("enter space");
    assert_eq!(page.named(), "mine");
    let shown = page.change(|product| product.access = Some(InstanceState::NotConnected));
    // Now says that the access is gone.
    assert!(!page.has("create-page") && shown.contains("Not connected to workloads"));
    assert_eq!(page.orders(), []);
}

#[gpui_kit::test]
fn without_nested_virtualization_only_containers_are_offered(cx: &mut TestAppContext) {
    let mut own = facts();
    own.machines = false;
    let mut page = Page::form(cx, own);
    let shown = page.show();
    assert!(shown.contains("This Mac cannot run virtual machines inside Macus."));
    page.click("create-machine");
    page.click("create-send");
    assert_eq!(page.orders(), [debian()]);
}

#[gpui_kit::test]
fn an_image_that_is_a_container_only_says_so(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    let Some(only) = Image::ALL
        .into_iter()
        .find(|image| !image.offered_as(InstanceKind::Machine))
    else {
        return;
    };
    let why = obstacle(Obstacle::ContainerOnly, only);
    assert!(!page.show().contains(&why));
    page.click("create-machine");
    assert!(page.show().contains(&why));
    // Chosen before the kind.
    page.click("create-container");
    let view = page.view.clone();
    page.w.update(|w, cx| {
        let view = view.read(cx).projects.clone();
        view.update(cx, |view, cx| view.choose_image(only, w, cx));
    });
    page.show();
    let shown = page.click("create-machine");
    assert_eq!(blocked(&shown), Some(why));
    page.click("create-send");
    assert_eq!(page.orders(), []);
}

// Keyboard and focus

#[gpui_kit::test]
fn tab_goes_through_the_form_in_order(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    assert!(page.focused(|b| part(b, 0)), "It starts on the name");
    page.keys("tab");
    assert!(page.focused(|b| part(b, 1)));
    page.keys("right");
    assert!(page.focused(|b| part(b, 1)));
    assert!(page.show().contains("10 GiB of disk"), "Arrows choose");
    page.keys("left tab");
    assert!(page.focused(|b| part(b, 2)));
    page.keys("tab");
    assert!(page.focused(|b| b.form.as_ref().unwrap().cancel.clone()));
    page.keys("tab");
    assert!(page.focused(|b| b.form.as_ref().unwrap().send.clone()));
    page.keys("shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab");
    assert!(page.focused(|b| b.form.as_ref().unwrap().back.clone()));
    // Up and Down change the page from the list, and not from here.
    page.keys("down up down");
    assert!(page.has("create-page"));
    assert_eq!(page.calls(), []);
}

#[gpui_kit::test]
fn only_the_button_sends(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    page.keys("enter cmd-enter shift-enter cmd-s cmd-n cmd-.");
    page.keys("tab enter space tab enter space");
    assert_eq!(page.orders(), []);
    assert!(page.has("create-page"));
    page.keys("tab tab enter");
    assert_eq!(page.orders(), [debian()]);
}

#[gpui_kit::test]
fn the_choices_are_named(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    let shown = page.show();
    let mut radios = labels(&shown, "RadioButton");
    radios.sort();
    let mut names = Image::ALL.map(|image| image.title().to_owned()).to_vec();
    names.extend(["Container".into(), "Virtual machine".into()]);
    names.sort();
    assert_eq!(radios, names);
    assert!(labels(&shown, "TextInput").contains(&"Name".into()));
    for group in ["Kind", "Image"] {
        assert!(labels(&shown, "Group").contains(&group.into()));
    }
}

#[gpui_kit::test]
fn the_form_opens_while_details_show(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, &["web"]);
    page.click("tile-default/web");
    assert!(page.product.borrow().visit.is_some());
    page.click("create-instance");
    assert!(page.product.borrow().visit.is_none());
    assert!(page.product.borrow().state.form.is_some());
    let shown = page.facts(Some(facts()));
    assert_eq!(blocked(&shown), None);
    assert_eq!(page.calls(), [Call::Open]);
    page.click("create-send");
    assert_eq!(page.orders(), [debian()]);
}

#[gpui_kit::test]
fn leaving_the_form_sends_nothing_and_forgets_it(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    for way in ["click", "back", "escape", "cmd-[", "sidebar"] {
        page.name("mine");
        match way {
            "click" => page.click("create-cancel"),
            "back" => page.click("back"),
            "sidebar" => page.click("project-default"),
            key => page.keys(key),
        };
        assert!(!page.has("create-page"), "{way}");
        if way != "sidebar" {
            assert!(page.focused(|board| board.create.clone()), "{way}");
        }
        assert_eq!(page.calls(), [Call::Close], "{way}");
        page.click("create-instance");
        page.facts(Some(facts()));
        assert_eq!(page.named(), "debian", "{way}");
        assert_eq!(page.calls(), [Call::Open], "{way}");
    }
    // Another page
    let view = page.view.clone();
    page.w.update(|w, cx| {
        view.update(cx, |view, cx| view.select(crate::Page::Now, w, cx));
    });
    page.show();
    assert_eq!(page.calls(), [Call::Close]);
    page.w.update(|w, cx| {
        view.update(cx, |view, cx| view.select(crate::Page::Instances, w, cx));
    });
    page.show();
    assert!(!page.has("create-page") && page.has("create-instance"));
}

/// `default` has no instance, so that Now offers to create one.
fn empty(cx: &mut TestAppContext) -> Page<'_> {
    let page = Page::new(cx, &[]);
    page.calls();
    page
}

#[gpui_kit::test]
fn each_way_in_opens_the_same_form(cx: &mut TestAppContext) {
    let shop = || Place::Project("shop".into());
    let mut page = empty(cx);
    page.go(Place::Now);
    page.click("create-instance");
    page.is_form("Now");
    assert_eq!(page.calls(), [Call::Open]);
    page.keys("escape");
    assert!(page.focused(|board| board.create.clone()));
    assert_eq!(page.calls(), [Call::Close]);
    page.click("create-instance");
    page.is_form("the empty page");
    page.keys("escape");
    page.change(|product| {
        let rows = vec![listed("web"), inside("shop", "cart")];
        product.roster.upsert(rows);
    });
    page.click("create-instance");
    page.is_form("the bar of the page");
    page.keys("escape");
    page.calls();
    for from in [
        Place::Now,
        Place::Map,
        Place::History,
        shop(),
        Place::Project("default".into()),
        Place::Instance(Arc::new(inside("shop", "cart"))),
    ] {
        let name = format!("Find from {from:?}");
        page.go(from);
        page.find("create instance");
        page.is_form(&name);
        assert_eq!(page.calls(), [Call::Open], "{name}");
        // The way back is the page of `default`, wherever the owner was.
        page.keys("escape");
        assert!(page.has("instances") && page.has("tile-default/web"));
        assert!(!page.has("tile-shop/cart"), "{name}");
        assert!(page.focused(|board| board.create.clone()), "{name}");
        assert_eq!(page.calls(), [Call::Close], "{name}");
    }
}

#[gpui_kit::test]
fn find_over_the_form_leaves_it_alone(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    page.name("mine");
    page.find("create instance");
    // Closed again without a choice.
    page.keys("cmd-k");
    page.w.simulate_input("history");
    page.keys("escape");
    assert_eq!(page.named(), "mine");
    page.is_form("the form");
    assert_eq!(page.calls(), []);
    page.find("history");
    assert!(!page.has("create-page"));
    assert_eq!(page.calls(), [Call::Close]);
}

#[gpui_kit::test]
fn the_form_is_forgotten_on_every_other_page(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    page.change(|product| product.roster.upsert(vec![inside("shop", "cart")]));
    for to in [
        Place::Now,
        Place::Map,
        Place::History,
        Place::Project("shop".into()),
        Place::Details(Arc::new(listed("web"))),
        Place::Instance(Arc::new(listed("web"))),
    ] {
        let name = format!("{to:?}");
        page.name("mine");
        page.go(to);
        assert!(!page.has("create-page"), "{name}");
        assert!(page.calls().contains(&Call::Close), "{name}");
        page.go(Place::Project("default".into()));
        assert!(!page.has("create-page") && page.has("instances"), "{name}");
        page.click("create-instance");
        page.facts(Some(facts()));
        page.is_form(&name);
        assert_eq!(page.named(), "debian", "{name}");
        assert_eq!(page.calls(), [Call::Open], "{name}");
    }
}

#[gpui_kit::test]
fn other_projects_do_not_offer_it(cx: &mut TestAppContext) {
    let mut page = Page::sent(cx);
    page.stage(CreationStage::Creating);
    let names = ["shop", "macus-containers", "macus-docker"];
    page.change(|product| {
        let rows = names.map(|name| inside(name, "cart"));
        product.roster.upsert(rows.to_vec());
    });
    // Neither do they show what goes on in `default`.
    let nothing = |page: &mut Page, at: &str| {
        for id in ["create-instance", "create-page", "creation-line"] {
            assert!(!page.has(id), "{at}: {id}");
        }
        let shown = page.show();
        let buttons = labels(&shown, "Button");
        assert!(!buttons.iter().any(|b| b.contains("Create")), "{buttons:?}");
    };
    for name in names {
        page.go(Place::Project(name.into()));
        nothing(&mut page, name);
        page.keys("tab");
        assert!(!page.focused(|board| board.create.clone()), "{name}");
    }
    page.finish(CreationOutcome::NotCreated(None));
    nothing(&mut page, "with a result");
    // Its last instance is gone.
    page.change(|product| product.roster.complete(vec![listed("web")]));
    nothing(&mut page, "without instances");
    page.go(Place::Project("default".into()));
    assert!(page.has("create-instance") && page.has("creation-line"));
    assert_eq!(page.orders(), []);
}

#[gpui_kit::test]
fn tab_reaches_every_button_and_goes_back(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    let [cancel, last] = ["Cancel", SEND];
    page.tab_stops("Name", &["Container", "Debian 13", cancel, last]);
    page.keys("shift-tab shift-tab");
    // Find is at the right end of the bar.
    page.tab_stops("Back to default", &["Find", "Name"]);
    page.keys("tab tab");
    // One more while the app could not check Macus.
    page.facts(None);
    let blocked = format!("{SEND}. The app could not check Macus.");
    let stops = ["Container", "Debian 13", "Check again", cancel, &blocked];
    page.tab_stops("Name", &stops);
    page.keys("tab tab tab enter");
    assert_eq!(page.calls(), [Call::Check]);
    // The button is gone, and the focus stays in the form.
    page.facts(Some(facts()));
    page.keys("tab");
    assert!(!page.has("create-check") && page.has("create-page"));
    assert_eq!(page.orders(), []);
}

#[gpui_kit::test]
fn tab_reaches_the_buttons_of_each_result(cx: &mut TestAppContext) {
    use CreationOutcome::*;
    let mut page = Page::sent(cx);
    page.stage(CreationStage::Creating);
    page.change(|product| product.roster.upsert(vec![listed("debian")]));
    let sent = page.product.borrow().state.clone();
    let (open, again) = ("Open debian", "Back to the form for debian");
    for (outcome, way) in [
        (Done, Some(open)),
        (NotStarted(None), Some(open)),
        (Exists, Some(open)),
        (NotCreated(None), Some(again)),
        (MadeByAnother(None), Some(again)),
        (Failed(None), Some(again)),
        (NotFound, Some(again)),
        (Unknown, None),
    ] {
        page.change(|product| product.state = sent.clone());
        // It ends while the owner is somewhere else, and is there later.
        page.go(Place::History);
        page.finish(outcome);
        for place in [Place::Now, Place::Project("default".into())] {
            page.go(place);
            assert!(page.has("creation-line"));
        }
        let (view, w) = (page.view.clone(), &mut *page.w);
        let create = view.read_with(w, |view, cx| view.projects.read(cx).creation.create.clone());
        w.update(|w, cx| w.focus(&create, cx));
        let stops = ["Icons", "List", "Find"].into_iter();
        let stops = stops.chain(way).chain(["Dismiss this result"]);
        page.tab_stops("Create instance", &stops.collect::<Vec<_>>());
    }
    assert_eq!(page.calls(), []);
}

#[gpui_kit::test]
fn another_installation_closes_the_form(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    let mut other = Observation::new(observation::Product::Macus, "Another installation");
    let generation = other.begin();
    other.apply(
        &generation,
        Event::Authenticated(Snapshot {
            principal: "owner".into(),
            target: "Host B".into(),
            protocol: PROTOCOL,
            health: Health::Ready,
            access_history: true,
        }),
    );
    page.show_as(other);
    assert!(!page.has("create-page"));
    assert_eq!(page.orders(), []);
}

// The click

#[gpui_kit::test]
fn a_double_click_sends_once(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    page.product.borrow_mut().slow = true;
    let send = page.w.debug_bounds("create-send").unwrap().center();
    page.w.simulate_click(send, Default::default());
    page.w.simulate_click(send, Default::default());
    // An older state arrives, which does not know the click.
    let shown = page.show();
    page.w.simulate_click(send, Default::default());
    page.click("create-send");
    page.click("create-cancel");
    assert!(page.has("create-page"));
    // Neither do the entries change any more.
    page.click("create-machine");
    page.click("create-Alpine 3.25");
    page.name("other");
    assert_eq!(page.named(), "debian");
    assert!(page.show().contains("5 GiB of disk."));
    assert_eq!(page.calls(), [Call::Create(1, debian())]);
    assert_eq!(said(&shown), "");
}

#[gpui_kit::test]
fn a_click_without_an_answer_shows_once_there_is_one(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    page.product.borrow_mut().slow = true;
    page.click("create-send");
    assert_eq!(page.orders(), [debian()]);
    // The owner leaves and opens the form again before the product answers.
    page.click("back");
    page.click("create-instance");
    let shown = page.change(|product| {
        let list = product.roster.snapshot();
        product.state.open(1);
        product.state.checked(Some(facts()));
        let ticket = product.state.form.as_ref().unwrap().ticket;
        assert!(product.state.send(ticket, debian(), &list));
        product.state.advance(CreationStage::Creating);
        product.state.open(2);
        product.state.checked(Some(facts()));
    });
    assert!(said(&shown).contains("Macus is creating debian."));
    page.click("create-cancel");
    assert!(page.has("creation-line"));
    let shown = page.finish(CreationOutcome::Unknown);
    assert!(said(&shown).contains("It is not known whether debian was created"));
    assert!(page.has("creation-line") && page.has("creation-dismiss"));
    assert_eq!(page.orders(), []);
}

#[gpui_kit::test]
fn an_older_state_changes_nothing(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    let before = page.product.borrow().state.clone();
    let receive = |page: &mut Page, state: &Creations| {
        let (view, state) = (page.view.clone(), state.clone());
        page.w
            .update(|w, cx| view.update(cx, |view, cx| view.receive_creations(state, w, cx)));
        tree(page.w)
    };
    // The last result is not the one of the new click.
    page.click("create-send");
    page.finish(CreationOutcome::NotSent(Unsent::NoConnection));
    let failed = page.product.borrow().state.clone();
    page.product.borrow_mut().slow = true;
    assert!(page.has("creation-line"));
    page.click("create-send");
    let shown = receive(&mut page, &failed);
    assert!(!page.has("creation-line"));
    assert_eq!(said(&shown), "");
    // The next form has to wait for its own facts.
    page.click("back");
    tree(page.w);
    let create = page.w.debug_bounds("create-instance").unwrap().center();
    page.w.simulate_click(create, Default::default());
    page.calls();
    for old in [&before, &Creations::default()] {
        let shown = receive(&mut page, old);
        assert!(page.has("create-page"));
        assert_eq!(blocked(&shown).as_deref(), Some("Checking Macus…"));
        assert!(!page.has("fact-Space"));
        let send = page.w.debug_bounds("create-send").unwrap().center();
        page.w.simulate_click(send, Default::default());
        assert_eq!(page.calls(), []);
    }
}

#[gpui_kit::test]
fn nothing_sent_leaves_the_form_as_it_was(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    page.name("mine");
    page.click("create-machine");
    let own = order("mine", InstanceKind::Machine, Image::Debian);
    for (outcome, title, body) in [
        (
            CreationOutcome::NotSent(Unsent::NoConnection),
            "mine was not created",
            "The app could not reach Macus. Nothing was sent.",
        ),
        (
            CreationOutcome::NotSent(Unsent::Changed),
            "mine was not created",
            "Your default profile has changed. Check what the instance gets now. Nothing was sent.",
        ),
        (
            CreationOutcome::NotSent(Unsent::Obstacle(Obstacle::Taken)),
            "mine was not created",
            "Another instance has this name. Choose another one. Nothing was sent.",
        ),
        (
            CreationOutcome::Refused(Message::new("Not allowed: /sample/path")),
            "Macus refused to create mine",
            "Nothing was created.",
        ),
    ] {
        let shown = page.click("create-send");
        assert_eq!(page.orders(), std::slice::from_ref(&own));
        assert!(said(&shown).contains("Creating mine. The app is checking Macus once more."));
        let shown = page.finish(outcome);
        assert!(page.has("create-page") && page.has("creation-line"));
        assert_eq!(page.named(), "mine");
        assert_eq!(said(&shown), format!("{title}. {body}"));
        assert_eq!(blocked(&shown), None);
        assert_eq!(page.orders(), [], "It waits for another click");
    }
    // The reason goes with the entries it was about.
    assert!(
        page.show()
            .contains("Incus says: Not allowed: /sample/path")
    );
    page.name("other");
    assert!(!page.has("creation-line"));
}

#[gpui_kit::test]
fn a_result_comes_into_view(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    page.w.simulate_resize(gpui_kit::size(px(800.), px(400.)));
    page.show();
    let scroll = page.view.read_with(page.w, |view, _| view.scroll.clone());
    page.product.borrow_mut().slow = true;
    page.click("create-send");
    scroll.set_offset(gpui_kit::point(px(0.), px(-60.)));
    page.show();
    assert_eq!(scroll.offset().y, px(-60.));
    page.change(|product| {
        let list = product.roster.snapshot();
        product.state.send(1, debian(), &list);
        let why = CreationOutcome::NotSent(Unsent::NoConnection);
        product.state.finish(why);
    });
    assert_eq!(scroll.offset().y, px(0.));
    // The keyboard brings each part into view.
    let end = -scroll.max_offset().y;
    scroll.set_offset(gpui_kit::point(px(0.), end));
    page.show();
    assert_eq!(scroll.offset().y, end);
    assert_eq!(page.at(), SEND);
    page.keys("shift-tab shift-tab shift-tab shift-tab");
    assert!(scroll.offset().y > end);
    assert!(page.focused(|b| part(b, 0)));
    let name = page.w.debug_bounds("create-name").unwrap();
    let top = page.w.debug_bounds("title-bar").unwrap().bottom();
    assert!(name.top() >= top, "{name:?}");
}

// Progress

#[gpui_kit::test]
fn the_form_closes_once_the_request_is_with_macus(cx: &mut TestAppContext) {
    let mut page = Page::sent(cx);
    assert!(page.has("create-page"));
    let shown = page.stage(CreationStage::Preparing);
    assert!(!page.has("create-page") && page.has("creation-line"));
    assert!(page.focused(|board| board.create.clone()));
    let words = "Creating debian. Macus is getting Debian 13 ready.";
    assert_eq!(said(&shown), words);
    assert_eq!(page.calls(), []);
}

#[gpui_kit::test]
fn each_step_is_said_once_and_no_percentage(cx: &mut TestAppContext) {
    let mut page = Page::sent(cx);
    let mut heard = vec![];
    for (stage, line) in [
        (
            CreationStage::Preparing,
            "Macus is getting Debian 13 ready.",
        ),
        (
            download(7, false),
            "Macus is downloading Debian 13: 7 % at 3.10MB/s.",
        ),
        (
            download(42, false),
            "Macus is downloading Debian 13: 42 % at 3.10MB/s.",
        ),
        (
            download(42, true),
            "Macus is downloading Debian 13: 42 % at 3.10MB/s. The download has not moved for 2 minutes.",
        ),
        (
            CreationStage::Downloading {
                progress: None,
                still: false,
            },
            "Macus is downloading Debian 13.",
        ),
        (
            CreationStage::Preparing,
            "Macus is getting Debian 13 ready.",
        ),
        (CreationStage::Creating, "Macus is creating debian."),
    ] {
        let bar = matches!(
            stage,
            CreationStage::Downloading {
                progress: Some(_),
                ..
            }
        );
        let shown = page.stage(stage);
        assert!(labels(&shown, "Group").contains(&line.into()), "{line}");
        assert_eq!(page.has("creation-progress"), bar);
        let now = said(&shown);
        assert!(!now.contains('%') && !now.contains("MB"));
        if heard.last() != Some(&now) {
            heard.push(now);
        }
    }
    assert_eq!(
        heard,
        [
            "Creating debian. Macus is getting Debian 13 ready.",
            "Creating debian. Macus is downloading Debian 13.",
            "Creating debian. Macus is creating debian.",
        ]
    );
}

#[gpui_kit::test]
fn the_bar_has_its_value(cx: &mut TestAppContext) {
    let mut page = Page::sent(cx);
    let shown = page.stage(download(42, false));
    let nodes = nodes(&shown);
    let bar = nodes
        .iter()
        .find(|node| node["label"] == "Download of Debian 13")
        .unwrap();
    assert_eq!(bar["role"], "ProgressIndicator");
    assert!(bar.to_string().contains("42"), "{bar}");
}

#[gpui_kit::test]
fn the_line_is_there_after_leaving_the_page(cx: &mut TestAppContext) {
    let mut page = Page::sent(cx);
    page.stage(download(42, false));
    let view = page.view.clone();
    for to in [crate::Page::Now, crate::Page::Instances] {
        page.w.update(|w, cx| {
            view.update(cx, |view, cx| view.select(to, w, cx));
        });
        page.show();
    }
    assert!(page.has("creation-line") && page.has("creation-progress"));
    // A second one has to wait.
    page.click("create-instance");
    let shown = page.facts(Some(facts()));
    let busy = "Macus is still creating another instance.";
    assert_eq!(blocked(&shown).as_deref(), Some(busy));
    page.click("create-send");
    assert_eq!(page.orders(), []);
}

#[gpui_kit::test]
fn a_result_waits_while_the_next_form_is_filled_in(cx: &mut TestAppContext) {
    for (outcome, title) in [
        (
            CreationOutcome::Unknown,
            "It is not known whether debian was created",
        ),
        (
            CreationOutcome::NotStarted(None),
            "debian was created but did not start",
        ),
        (CreationOutcome::NotCreated(None), "debian was not created"),
    ] {
        let mut page = Page::sent(cx);
        page.stage(CreationStage::Creating);
        page.click("create-instance");
        page.facts(Some(facts()));
        assert!(!page.has("creation-line"), "The form has its own line");
        let shown = page.finish(outcome);
        assert!(page.has("create-page") && page.has("creation-line"));
        assert!(said(&shown).contains(title), "{}", said(&shown));
        // Entries of this form say nothing about the other one.
        page.click("create-Ubuntu 26.04 LTS");
        assert!(page.has("creation-line"));
        page.click("create-cancel");
        assert!(page.has("creation-line") && page.has("creation-dismiss"));
        // The next form begins without it.
        page.click("create-instance");
        page.facts(Some(facts()));
        assert!(!page.has("creation-line"));
    }
}

#[gpui_kit::test]
fn an_unfinished_instance_offers_nothing(cx: &mut TestAppContext) {
    let mut page = Page::sent(cx);
    page.stage(CreationStage::Creating);
    page.change(|product| {
        // Incus starts it before it is done with everything.
        product.roster.upsert(vec![listed("debian")]);
    });
    let view = page.view.clone();
    page.w.update(|w, cx| {
        let view = view.read(cx).projects.clone();
        view.update(cx, |view, cx| {
            let list = view.instances.data.clone().unwrap();
            let row = list.rows.iter().position(|row| row.name == "debian");
            view.open_instance(row.unwrap(), w, cx);
        })
    });
    let shown = page.show();
    assert!(shown.contains("Macus is still creating this instance."));
    assert!(!shown.contains("Stop debian in project default"));
    page.click("tab-Terminal");
    page.click("open-shell");
    assert_eq!(page.calls(), []);
    let shown = page.finish(CreationOutcome::Done);
    assert!(!shown.contains("Macus is still creating this instance."));
    assert!(shown.contains("Stop debian in project default"));
    page.click("open-shell");
    assert_eq!(page.calls(), [Call::Shell]);
}

// Results

#[gpui_kit::test]
fn each_result_has_its_words_and_its_way_on(cx: &mut TestAppContext) {
    use CreationOutcome::*;
    let mut page = Page::sent(cx);
    page.stage(CreationStage::Creating);
    page.change(|product| product.roster.upsert(vec![listed("debian")]));
    let sent = page.product.borrow().state.clone();
    let message = || Message::new("Sample failure in /sample/path");
    for (outcome, words, open, again) in [
        (Done, "debian was created and started.", true, false),
        (
            NotStarted(message()),
            "debian was created but did not start. Start is on its page. To delete it, use incus delete. Check that this Mac is online and that Macus has free space.",
            true,
            false,
        ),
        (
            NotCreated(message()),
            "debian was not created. Check that this Mac is online and that Macus has free space.",
            false,
            true,
        ),
        (
            MadeByAnother(message()),
            "debian was not created. Another client made an instance with this name.",
            false,
            true,
        ),
        (
            Failed(message()),
            "Creating debian failed. The list shows whether it exists. Check that this Mac is online and that Macus has free space.",
            false,
            true,
        ),
        (
            Exists,
            "debian exists. Macus did not say whether everything worked.",
            true,
            false,
        ),
        (
            NotFound,
            "Macus does not show debian. The app did not send the request again.",
            false,
            true,
        ),
        (
            Unknown,
            "It is not known whether debian was created. The app did not send the request again. The list shows it once it is current.",
            false,
            false,
        ),
    ] {
        page.change(|product| product.state = sent.clone());
        let has_message = format!("{outcome:?}").contains("Some(");
        let shown = page.finish(outcome);
        assert_eq!(said(&shown), words);
        assert!(!said(&shown).contains("/sample/path"));
        assert_eq!(shown.contains("Incus says: Sample failure"), has_message);
        assert_eq!(page.has("creation-open"), open, "{words}");
        assert_eq!(page.has("creation-again"), again, "{words}");
        assert!(page.has("creation-dismiss"));
    }
    page.click("creation-dismiss");
    assert!(!page.has("creation-line"));
    assert_eq!(page.calls(), []);
}

#[gpui_kit::test]
fn a_new_machine_may_still_be_starting(cx: &mut TestAppContext) {
    let mut page = Page::form(cx, facts());
    page.click("create-machine");
    page.click("create-send");
    let shown = page.finish(CreationOutcome::Done);
    let words = "debian was created and started. It may still be starting.";
    assert_eq!(said(&shown), words);
}

#[gpui_kit::test]
fn the_new_instance_opens_only_when_asked(cx: &mut TestAppContext) {
    let mut page = Page::sent(cx);
    page.stage(CreationStage::Creating);
    let shown = page.finish(CreationOutcome::Done);
    // The list is a moment behind.
    let nodes = nodes(&shown);
    let open = nodes.iter().find(|node| node["label"] == "Open debian");
    let open = open.unwrap();
    assert_eq!(
        open["description"],
        "Not available until the list shows it."
    );
    page.change(|product| product.roster.upsert(vec![listed("debian")]));
    assert!(page.product.borrow().visit.is_none());
    page.click("creation-open");
    let visit = page.product.borrow().visit.is_some();
    assert!(visit);
    assert!(
        labels(&page.show(), "Heading")
            .iter()
            .any(|h| h.contains("debian"))
    );
}

#[gpui_kit::test]
fn back_to_the_form_keeps_the_entries(cx: &mut TestAppContext) {
    for (outcome, late) in [
        (CreationOutcome::NotCreated(None), false),
        (CreationOutcome::NotFound, true),
    ] {
        let mut page = Page::form(cx, facts());
        page.name("mine");
        page.click("create-machine");
        page.click("create-Ubuntu 26.04 LTS");
        page.click("create-send");
        page.stage(CreationStage::Creating);
        page.finish(outcome);
        page.calls();
        page.click("creation-again");
        let shown = page.facts(Some(facts()));
        assert_eq!(page.named(), "mine");
        assert_eq!(page.calls(), [Call::Open], "Nothing is sent by itself");
        assert_eq!(shown.contains("Keep this name."), late);
        page.click("create-Debian 13");
        assert_eq!(page.named(), "mine");
        page.click("create-Ubuntu 26.04 LTS");
        page.click("create-send");
        let own = order("mine", InstanceKind::Machine, Image::Ubuntu);
        assert_eq!(page.orders(), [own]);
    }
}

#[gpui_kit::test]
fn a_result_of_another_installation_says_so(cx: &mut TestAppContext) {
    let mut page = Page::sent(cx);
    page.stage(CreationStage::Creating);
    page.change(|product| product.roster.upsert(vec![listed("debian")]));
    let shown = page.change(|product| product.state.move_away(true));
    let words = format!(
        "It is not known whether debian was created. The app did not send the request again. {ELSEWHERE}"
    );
    assert_eq!(said(&shown), words);
    assert!(!page.has("creation-open") && !page.has("creation-again"));
    // The same for a result from before.
    for outcome in [CreationOutcome::Done, CreationOutcome::NotCreated(None)] {
        let ended = page.change(|product| {
            product.state = Creations::default();
            product.state.open(1);
            product.state.checked(Some(facts()));
            let list = Instances {
                rows: Default::default(),
                ..product.roster.snapshot()
            };
            assert!(product.state.send(1, debian(), &list));
            product.state.advance(CreationStage::Creating);
            product.state.finish(outcome);
            product.state.move_away(false);
        });
        assert!(said(&ended).ends_with(ELSEWHERE), "{}", said(&ended));
        assert!(!page.has("creation-open") && !page.has("creation-again"));
    }
}

#[gpui_kit::test]
fn without_access_there_is_no_button(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, &["web"]);
    assert!(page.has("create-instance"));
    for state in [
        InstanceState::NotConnected,
        InstanceState::Connecting,
        InstanceState::Waiting,
    ] {
        page.change(|product| product.access = Some(state));
        assert!(!page.has("create-instance"), "{state:?}");
    }
    page.change(|product| product.access = None);
    page.click("project-default");
    assert!(page.has("create-instance"));
    // And none if the product does not offer it.
    let view = page.view.clone();
    page.w.update(|_, cx| {
        let view = view.read(cx).projects.clone();
        view.update(cx, |view, _| view.creation.control = None);
    });
    page.show();
    assert!(!page.has("create-instance"));
}
