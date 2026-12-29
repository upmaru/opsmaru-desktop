//! All instances and processes here are invented. Values that must stay
//! private contain `example`, so that a test can look for them.
use super::*;
use crate::tests::{activate, announced, buttons, labels, nodes, observe, tree};
use gpui_kit::{Pixels, TestAppContext, VisualTestContext, component::ThemeMode};
use observation::{Address, Event, PROTOCOL, Report, Resources, Roster, Snapshot, Update, Visit};
use std::{
    cell::RefCell,
    collections::BTreeSet,
    rc::Rc,
    time::{Duration, SystemTime},
};

type Cx<'a> = &'a mut VisualTestContext;
/// What the page asked the product to open or close.
type Asked = Rc<RefCell<Vec<Option<InstanceKey>>>>;

pub(super) fn live() -> Observation {
    observe(Event::Authenticated(Snapshot {
        principal: "owner".into(),
        target: "Host A".into(),
        protocol: PROTOCOL,
        health: Health::Ready,
        access_history: true,
    }))
}

pub(super) fn instance(project: &str, name: &str) -> Instance {
    Instance {
        project: project.into(),
        name: name.into(),
        kind: "container".into(),
        status: "Running".into(),
        image: Some("Sample 1".into()),
    }
}

pub(super) fn process(pid: u64, parent: u64, name: &str, args: &[&str]) -> Process {
    Process {
        pid,
        parent,
        name: name.into(),
        state: "S".into(),
        started_at: Some(1_700_000_000 + pid as i64),
        cpu_seconds: 1.5,
        memory: 3 << 20,
        details: Details::new(
            args.iter().map(|arg| (*arg).to_owned()).collect(),
            Some("/srv/example-place".into()),
        ),
    }
}

pub(super) fn reading(processes: Vec<Process>) -> Reading {
    let total = processes.len() as u64;
    Reading::new(processes, total, vec![], Resources::default())
}

/// The product, without a connection.
pub(super) struct Product {
    pub(super) roster: Roster,
    visit: Option<Visit>,
}

const NOW: SystemTime = SystemTime::UNIX_EPOCH;

impl Product {
    fn new(instances: &[(&str, &str)]) -> Self {
        let mut roster = Roster::default();
        roster.complete(instances.iter().map(|(p, n)| instance(p, n)).collect());
        Self {
            roster,
            visit: None,
        }
    }

    pub(super) fn open(&mut self, project: &str, name: &str) {
        self.visit = Some(Visit::new((project.into(), name.into())));
    }

    pub(super) fn report(&mut self, report: Report) {
        let visit = self.visit.as_mut().expect("open instance");
        visit.follow(&self.roster, NOW);
        visit.report(report, NOW + Duration::from_secs(86_400));
    }

    pub(super) fn update(&mut self) -> Update {
        if let Some(visit) = &mut self.visit {
            visit.follow(&self.roster, NOW);
        }
        Update {
            observation: live(),
            detail: String::new(),
            restricted: false,
            access: None,
            instances: Some(self.roster.snapshot()),
            opened: self.visit.as_ref().map(Visit::snapshot),
        }
    }
}

pub(super) struct Fixture<'a> {
    pub(super) view: Entity<Workspace>,
    asked: Asked,
    pub(super) product: Product,
    pub(super) w: Cx<'a>,
}

impl<'a> Fixture<'a> {
    fn new(cx: &'a mut TestAppContext, instances: &[(&str, &str)]) -> Self {
        cx.update(crate::initialize);
        let asked = Asked::default();
        let record = asked.clone();
        let mut slot = None;
        let (_, w) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| {
                let mut view = Workspace::new(live(), w, cx);
                view.bind(w, cx, |_, _| {});
                view.offer_instances(|| {}, move |key| record.borrow_mut().push(key), cx);
                view.select(Page::Instances, w, cx);
                view
            });
            slot = Some(view.clone());
            crate::window_root(view, crate::WindowLayout::Sidebar, w, cx)
        });
        let view = slot.unwrap();
        w.simulate_accessibility_activation();
        w.update(|w, _| w.activate_window());
        let mut page = Self {
            view,
            asked,
            product: Product::new(instances),
            w,
        };
        page.show();
        page
    }

    /// With `default/web` open and these processes.
    pub(super) fn reading(cx: &'a mut TestAppContext, processes: Vec<Process>) -> Self {
        let mut page = Self::new(cx, &[("default", "web")]);
        page.open(0);
        page.product.open("default", "web");
        page.report(Report::Reading(reading(processes)));
        page
    }

    pub(super) fn show(&mut self) -> String {
        let update = self.product.update();
        self.view.update(self.w, |v, cx| v.receive(update, cx));
        tree(self.w)
    }

    pub(super) fn report(&mut self, report: Report) -> String {
        self.product.report(report);
        self.show()
    }

    /// Select an instance of the project by keyboard and press Enter.
    fn open(&mut self, row: usize) -> String {
        self.focus_list();
        self.keys("home");
        for _ in 0..row {
            self.keys("right");
        }
        self.keys("enter")
    }

    pub(super) fn keys(&mut self, keys: &str) -> String {
        self.w.simulate_keystrokes(keys);
        tree(self.w)
    }

    /// The page of the project that was open last.
    fn project(&mut self) {
        let view = &self.view;
        self.w.update(|w, cx| {
            view.update(cx, |view, cx| view.select(Page::Instances, w, cx));
        });
        tree(self.w);
    }

    fn focus_list(&mut self) {
        let view = &self.view;
        self.w.update(|w, cx| {
            let handle = view.read(cx).projects.read(cx).instances.focus_handles(cx)[0].clone();
            w.focus(&handle, cx)
        });
        tree(self.w);
    }

    pub(super) fn opened<T>(&mut self, f: impl FnOnce(&Open, &Window, &App) -> T) -> Option<T> {
        let view = &self.view;
        self.w.update(|w, cx| {
            let open = view.read(cx).projects.read(cx).instances.opened.as_ref()?;
            Some(f(open, w, cx))
        })
    }

    pub(super) fn focus(&mut self, pick: impl FnOnce(&Open, &App) -> FocusHandle) {
        let handle = self.opened(|open, _, cx| pick(open, cx)).unwrap();
        self.w.update(|w, cx| w.focus(&handle, cx));
        tree(self.w);
    }

    pub(super) fn focus_processes(&mut self) {
        self.focus(|open, cx| open.table.as_ref().unwrap().0.focus_handle(cx));
    }

    pub(super) fn on_back(&mut self) -> bool {
        self.opened(|open, w, _| open.back.is_focused(w)).unwrap()
    }

    pub(super) fn on_processes(&mut self) -> bool {
        self.opened(|open, w, cx| {
            let table = open.table.as_ref();
            table.is_some_and(|(table, _)| table.focus_handle(cx).is_focused(w))
        })
        .unwrap()
    }

    pub(super) fn on_list(&mut self) -> bool {
        let view = &self.view;
        self.w.update(|w, cx| {
            let list = &view.read(cx).projects.read(cx).instances;
            list.shows_rows() && list.focus_handles(cx)[0].is_focused(w)
        })
    }

    fn on_sidebar(&mut self) -> bool {
        let view = &self.view;
        self.w
            .update(|w, cx| view.read(cx).focus(Page::Instances).is_focused(w))
    }

    /// The PID of the selected process.
    pub(super) fn selected(&mut self) -> Option<u64> {
        self.opened(|open, _, cx| {
            let table = open.table.as_ref()?.0.read(cx);
            let row = table.delegate().reading.rows().get(table.selected_row()?)?;
            assert_eq!(open.selected.as_ref().unwrap().key, row.process.key());
            Some(row.process.pid)
        })
        .flatten()
    }

    pub(super) fn asked(&self) -> Vec<Option<InstanceKey>> {
        self.asked.take()
    }
}

fn key(project: &str, name: &str) -> InstanceKey {
    (project.into(), name.into())
}

pub(super) fn command(tree: &str) -> String {
    let found = labels(tree, "Group");
    let mut found = found
        .iter()
        .filter_map(|l| l.strip_prefix("Command line: "));
    found.next().expect("command line").to_owned()
}

/// The one note about hidden values below the command line, if it is there.
fn note(tree: &str) -> Option<String> {
    let mut found = labels(tree, "Group");
    found.retain(|l| [REDACTED, REVEALED].contains(&l.as_str()));
    assert!(found.len() < 2, "{found:?}");
    found.pop()
}

const TREE: [(u64, u64, &str); 5] = [
    (1, 0, "init"),
    (20, 1, "web"),
    (21, 20, "worker"),
    (22, 20, "worker"),
    (30, 1, "cron"),
];

fn sample() -> Vec<Process> {
    TREE.map(|(pid, parent, name)| process(pid, parent, name, &[name, "--example-flag"]))
        .into()
}

#[gpui_kit::test]
fn enter_opens_the_instance_and_escape_returns_to_it(cx: &mut TestAppContext) {
    let mut page = Fixture::new(cx, &[("default", "db"), ("default", "web")]);
    let opened = page.open(1);
    assert_eq!(page.asked(), [Some(key("default", "web"))]);
    assert!(page.on_back());
    // The list already knows these. Nothing is announced before an answer.
    assert!(labels(&opened, "Heading").contains(&"web".into()));
    assert!(opened.contains("Status: Running") && announced(&opened).is_empty());
    assert_eq!(buttons(&opened), ["Back to default"]);

    page.product.open("default", "web");
    let first = page.report(Report::Pending);
    assert_eq!(
        announced(&first),
        "web in project default. Waiting for the first reading. Macus has not sent the processes yet."
    );
    // The name is announced once.
    let next = page.report(Report::Reading(reading(sample())));
    assert_eq!(announced(&next), "Live processes.");
    let again = page.report(Report::Reading(reading(sample()[..3].into())));
    assert_eq!(announced(&again), "Live processes.");

    let back = page.keys("escape");
    assert_eq!(page.asked(), [None]);
    assert!(labels(&back, "Heading").contains(&"Instances".into()));
    assert!(back.contains("Open web in project default"));
    assert!(page.on_list());
}

#[gpui_kit::test]
fn every_way_in_and_out(cx: &mut TestAppContext) {
    let mut page = Fixture::new(cx, &[("default", "db"), ("default", "web")]);
    page.focus_list();
    let list = page.keys("right");
    // The button names the instance for assistive technology.
    assert_eq!(
        buttons(&list),
        ["Icons", "List", "Open web in project default"]
    );
    let button = page.w.debug_bounds("open-instance").unwrap().center();
    page.w.simulate_click(button, Default::default());
    assert_eq!(page.asked(), [Some(key("default", "web"))]);
    tree(page.w);

    let back = page.w.debug_bounds("back").unwrap().center();
    page.w.simulate_click(back, Default::default());
    tree(page.w);
    assert_eq!(page.asked(), [None]);
    assert!(page.on_list());

    // A double-click on the first tile.
    let row = page.w.debug_bounds("tile-default/db").unwrap().center();
    page.w.simulate_event(gpui_kit::MouseDownEvent {
        position: row,
        button: gpui_kit::MouseButton::Left,
        click_count: 2,
        ..Default::default()
    });
    page.w.simulate_event(gpui_kit::MouseUpEvent {
        position: row,
        button: gpui_kit::MouseButton::Left,
        click_count: 2,
        ..Default::default()
    });
    tree(page.w);
    assert_eq!(page.asked(), [Some(key("default", "db"))]);

    page.keys("cmd-[");
    assert_eq!(page.asked(), [None]);
    assert!(page.on_list());

    page.keys("enter");
    page.asked();
    let sidebar = page.w.debug_bounds("project-default").unwrap().center();
    page.w.simulate_click(sidebar, Default::default());
    let list = tree(page.w);
    assert_eq!(page.asked(), [None]);
    assert!(list.contains("Open db in project default") && page.on_list());

    // The button takes Enter and Space.
    for press in ["enter", "space"] {
        let view = page.view.clone();
        page.w.update(|w, cx| {
            let open = view.read(cx).projects.read(cx).instances.panel[1].clone();
            w.focus(&open, cx)
        });
        tree(page.w);
        activate(page.w, press);
        assert_eq!(page.asked(), [Some(key("default", "db"))], "{press}");
        tree(page.w);
        activate(page.w, press);
        tree(page.w);
        assert_eq!(page.asked(), [None], "{press}");
    }

    // Another page leaves the instance for good.
    page.keys("enter");
    page.asked();
    let overview = page.w.debug_bounds("go-now").unwrap().center();
    page.w.simulate_click(overview, Default::default());
    assert_eq!(page.asked(), [None]);
    let sidebar = page.w.debug_bounds("project-default").unwrap().center();
    page.w.simulate_click(sidebar, Default::default());
    let list = page.show();
    assert!(list.contains("Live list"));
    assert_eq!(buttons(&list), ["Icons", "List"]);
}

#[gpui_kit::test]
fn a_deleted_instance_says_so_and_no_namesake_takes_its_place(cx: &mut TestAppContext) {
    let mut page = Fixture::new(cx, &[("default", "db"), ("default", "web")]);
    page.open(1);
    page.product.open("default", "web");
    page.report(Report::Reading(reading(sample())));
    page.focus_processes();
    let live = page.keys("down");
    assert!(live.contains(SCRIPT));
    page.product.roster.remove(&[key("default", "web")]);
    let gone = page.show();
    // Nothing runs in it any more.
    assert!(!gone.contains(SCRIPT));
    assert!(announced(&gone).starts_with("This instance no longer exists. It was deleted"));
    assert!(labels(&gone, "Heading").contains(&"web".into()));
    assert!(gone.contains("Status: Running, last known"));
    assert!(!gone.contains("worker") && !gone.contains("example"));
    // Its table had focus.
    assert!(page.on_back());

    page.product.roster.upsert(vec![instance("default", "web")]);
    let still = page.show();
    assert!(still.contains("This instance no longer exists"));
    page.asked();
    let back = page.keys("escape");
    assert_eq!(page.asked(), [None]);
    assert!(!back.contains("Open web") && !back.contains("Open db"));
    assert!(page.on_list());

    // Without rows there is no table to focus.
    page.keys("home right enter");
    page.product.open("default", "web");
    page.product
        .roster
        .remove(&[key("default", "web"), key("default", "db")]);
    page.show();
    page.keys("escape");
    assert!(page.on_sidebar());
}

#[gpui_kit::test]
fn hiding_keeps_the_instance_open_without_its_data(cx: &mut TestAppContext) {
    use gpui_kit::WindowVisibility;
    let mut page = Fixture::reading(cx, sample());
    page.focus_processes();
    page.keys("down");
    page.asked();
    page.w.simulate_visibility_change(WindowVisibility::Hidden);
    page.w.run_until_parked();
    let empty =
        page.opened(|o, _, _| o.data.is_none() && o.table.is_none() && o.selected.is_none());
    assert_eq!(empty, Some(true));
    assert!(page.asked().is_empty());

    page.w.simulate_visibility_change(WindowVisibility::Visible);
    page.product.visit.as_mut().unwrap().hide();
    let shown = page.show();
    assert!(shown.contains("Waiting for the first reading"));
    let shown = page.report(Report::Reading(reading(sample())));
    assert!(shown.contains("Live processes"));
    assert_eq!(page.selected(), None);
    // The list was dropped too. It selects the instance when it returns.
    let back = page.keys("escape");
    assert!(back.contains("Open web in project default"));
    assert!(page.on_list());
}

#[gpui_kit::test]
fn going_back_waits_for_a_list_that_is_on_its_way(cx: &mut TestAppContext) {
    use gpui_kit::WindowVisibility;
    let mut page = Fixture::new(cx, &[("default", "db"), ("default", "web")]);
    // Whether the instance is still there, and whether the owner moves on.
    for (exists, moves) in [(true, false), (true, true), (false, false)] {
        page.focus_list();
        page.keys("home right enter");
        page.product.open("default", "web");
        page.report(Report::Reading(reading(sample())));
        page.w.simulate_visibility_change(WindowVisibility::Hidden);
        page.w.simulate_visibility_change(WindowVisibility::Visible);
        page.product.visit.as_mut().unwrap().hide();
        page.product.roster = Roster::default();
        page.show();
        let waiting = page.keys("escape");
        page.product.visit = None;
        assert!(waiting.contains("Waiting for the first list"));
        assert!(page.on_sidebar());
        page.product
            .roster
            .outdated(observation::Outdated::Interrupted);
        assert!(page.show().contains("No current list"));
        if moves {
            page.keys("up");
        }
        let mut rows = vec![instance("default", "db")];
        rows.extend(exists.then(|| instance("default", "web")));
        page.product.roster.complete(rows);
        let list = page.show();
        assert_eq!(list.contains("Open web in project default"), exists);
        assert!(!list.contains("Open db"));
        assert_eq!(page.on_list(), !moves);
        assert_eq!(page.on_sidebar(), moves);
    }

    // Without the gateway there is no list either.
    page.product
        .roster
        .complete(vec![instance("default", "web")]);
    page.show();
    let back = |page: &mut Fixture, update: Update| {
        page.focus_list();
        page.keys("home enter");
        page.view.update(page.w, |v, cx| v.receive(update, cx));
        page.keys("escape");
        assert!(page.on_sidebar());
    };
    let mut lost = page.product.update();
    lost.observation = observe(Event::Offline);
    back(&mut page, lost);
    assert!(page.show().contains("Open web in project default"));
    assert!(page.on_list());

    // Any other answer ends the wait. A later list selects nothing.
    use InstanceState::*;
    let refused = Failed(observation::ConnectFailure::Refused);
    for state in [Current, NotConnected, Connecting, refused, Removed] {
        for state in [Waiting, state] {
            let mut next = page.product.update();
            let list = next.instances.as_mut().unwrap();
            (list.state, list.rows) = (state, Default::default());
            if state == Waiting {
                back(&mut page, next);
            } else {
                page.view.update(page.w, |v, cx| v.receive(next, cx));
                tree(page.w);
            }
        }
        page.show();
        // Without access, the page gave way to Now.
        page.project();
        let list = page.show();
        assert!(list.contains("Live list"), "{state:?}");
        assert!(!list.contains("Open web"), "{state:?}");
        assert!(page.on_sidebar(), "{state:?}");
    }
}

#[gpui_kit::test]
fn losing_access_closes_the_instance(cx: &mut TestAppContext) {
    let remove = |page: &mut Fixture| {
        page.asked();
        let mut update = page.product.update();
        update.opened = None;
        update.instances = Some(observation::Instances {
            state: InstanceState::Removed,
            ..Default::default()
        });
        page.view.update(page.w, |v, cx| v.receive(update, cx));
        let removed = tree(page.w);
        assert!(removed.contains("Access to workloads was removed"));
        page.w
            .update(|_, cx| assert_eq!(page.view.read(cx).page, Page::Now));
        assert!(!removed.contains("worker"));
        assert_eq!(page.asked(), [None]);
        assert!(page.on_sidebar());
    };
    let mut page = Fixture::reading(cx, sample());
    remove(&mut page);
    // Also before the first answer about the instance.
    page.product.visit = None;
    page.show();
    page.project();
    page.open(0);
    remove(&mut page);

    // An answer about the instance opened before is not shown for this one.
    let mut page_product = Product::new(&[("default", "db"), ("default", "web")]);
    page_product.open("default", "db");
    page_product.report(Report::Reading(reading(sample())));
    page.product = page_product;
    page.show();
    page.project();
    page.open(1);
    let other = page.show();
    assert!(!other.contains("worker") && announced(&other).is_empty());

    // Neither is anything kept after a refusal by the service.
    page.asked();
    page.view.update(page.w, |v, cx| {
        v.replace(observe(Event::Denied), cx);
    });
    tree(page.w);
    assert_eq!(page.asked(), [None]);
    assert!(page.opened(|_, _, _| ()).is_none());
}

#[gpui_kit::test]
fn a_long_name_ends_at_the_gutter(cx: &mut TestAppContext) {
    let name = "w".repeat(63);
    let mut page = Fixture::new(cx, &[("default", &name)]);
    for (width, height) in [(960., 640.), (800., 540.)] {
        page.w.simulate_resize(size(px(width), px(height)));
        let opened = page.open(0);
        // The heading has the whole name for assistive technology.
        assert!(labels(&opened, "Heading").contains(&name));
        let title = page.w.debug_bounds("page-title").unwrap();
        let back = page.w.debug_bounds("back").unwrap();
        assert!(back.right() < title.left() && title.right() <= px(width - 14.));
        page.keys("escape");
    }
}

#[gpui_kit::test]
fn keys_stay_inside_the_instance(cx: &mut TestAppContext) {
    let mut page = Fixture::reading(cx, sample());
    page.w.simulate_resize(size(px(800.), px(540.)));
    // On the button, arrows do not change the page.
    page.keys("down up down");
    assert!(page.on_back());
    // Escape in the table clears the selection first.
    page.focus_processes();
    page.keys("down down");
    assert_eq!(page.selected(), Some(20));
    page.keys("escape");
    assert_eq!(page.selected(), None);
    assert!(page.on_processes());
    page.keys("escape");
    assert!(page.on_list());
    // Then the selection of the project goes, and then the project.
    let view = page.view.clone();
    let shows = |page: &mut Fixture| page.w.update(|_, cx| view.read(cx).page);
    page.keys("escape");
    assert_eq!(shows(&mut page), Page::Instances);
    assert!(page.w.debug_bounds("details-panel").is_none());
    page.keys("escape");
    assert_eq!(shows(&mut page), Page::Now);

    // From the sidebar they still do.
    let sidebar = page.w.debug_bounds("project-default").unwrap().center();
    page.w.simulate_click(sidebar, Default::default());
    page.show();
    page.focus_list();
    page.keys("right");
    page.keys("enter");
    page.asked();
    let view = page.view.clone();
    page.w
        .update(|w, cx| w.focus(&view.read(cx).focus(Page::Instances).clone(), cx));
    // They do not leave before Return.
    page.keys("up");
    assert_eq!(page.asked(), []);
    crate::tests::activate(page.w, "enter");
    assert_eq!(page.asked(), [None]);
    page.w
        .update(|_, cx| assert_eq!(view.read(cx).page, Page::History));
}

#[gpui_kit::test]
fn rows_give_the_level_and_the_parent(cx: &mut TestAppContext) {
    let mut processes = sample();
    processes.push(process(40, 39, "from-outside", &[]));
    let mut page = Fixture::reading(cx, processes);
    let shown = page.show();
    assert!(labels(&shown, "Heading").contains(&"Processes".into()));
    assert!(shown.contains("6 processes, live"));
    assert_eq!(
        labels(&shown, "Row")
            .into_iter()
            .filter(|row| row.contains("PID "))
            .collect::<BTreeSet<_>>(),
        [
            "init, PID 1, level 1",
            "web, PID 20, level 2, child of init",
            "worker, PID 21, level 3, child of web",
            "worker, PID 22, level 3, child of web",
            "cron, PID 30, level 2, child of init",
            "from-outside, PID 40, level 1",
        ]
        .map(String::from)
        .into()
    );
    let indent = |page: &mut Fixture, row: &'static str| page.w.debug_bounds(row).unwrap().left();
    let root = indent(&mut page, "process-cell-0-0");
    assert_eq!(indent(&mut page, "process-cell-1-0") - root, px(INDENT));
    assert_eq!(
        indent(&mut page, "process-cell-2-0") - root,
        px(2. * INDENT)
    );
    assert_eq!(indent(&mut page, "process-cell-5-0"), root);

    page.focus_processes();
    let selected = page.keys("end");
    assert!(selected.contains("PID 40 · State: Sleeping · Parent: PID 39, not listed"));
}

#[gpui_kit::test]
fn deep_trees_stop_indenting(cx: &mut TestAppContext) {
    let deep = |pid| process(pid, pid - 1, "deep", &[]);
    let mut page = Fixture::reading(cx, (1..=12).map(deep).collect());
    page.w.simulate_resize(size(px(960.), px(900.)));
    let shown = tree(page.w);
    assert!(shown.contains("deep, PID 12, level 12, child of deep"));
    let left = |page: &mut Fixture, row: &'static str| page.w.debug_bounds(row).unwrap().left();
    let deepest = left(&mut page, "process-cell-8-0");
    assert_eq!(left(&mut page, "process-cell-11-0"), deepest);
    assert!(left(&mut page, "process-cell-7-0") < deepest);
}

/// Where a process's row is on the screen.
fn top(page: &mut Fixture, pid: u64) -> Pixels {
    tree(page.w);
    page.opened(|open, _, cx| {
        let table = open.table.as_ref().unwrap().0.read(cx);
        let rows = table.delegate().reading.rows();
        let row = rows.iter().position(|row| row.process.pid == pid).unwrap();
        let list = table.vertical_scroll_handle.0.borrow();
        px(ROW) * row as f32 + list.base_handle.offset().y
    })
    .unwrap()
}

#[gpui_kit::test]
fn selection_and_scroll_follow_a_process(cx: &mut TestAppContext) {
    let many = |pids: &mut dyn Iterator<Item = u64>| -> Vec<Process> {
        let row = |pid| process(pid, 0, &format!("p{pid}"), &["p"]);
        pids.map(row).collect()
    };
    let mut page = Fixture::reading(cx, many(&mut (100..200)));
    page.focus_processes();
    page.keys("pagedown pagedown down");
    let pid = page.selected().unwrap();
    let place = top(&mut page, pid);
    let said = announced(&tree(page.w));

    // Others start before it, exit before it, and it changes itself.
    for pids in [90..200, 95..200, 100..200, pid - 1..200] {
        page.report(Report::Reading(reading(many(&mut pids.clone()))));
        assert_eq!(page.selected(), Some(pid), "{pids:?}");
        // The top of the list is as far as it can go.
        let row = px(ROW);
        let highest = row * (pid - pids.start) as f32;
        assert_eq!(top(&mut page, pid), place.min(highest), "{pids:?}");
        assert!(page.on_processes());
        assert_eq!(announced(&tree(page.w)), said);
    }

    // The same PID with another start time is another process.
    let mut reused = many(&mut (100..200));
    let same = reused.iter_mut().find(|p| p.pid == pid).unwrap();
    same.started_at = Some(1);
    page.report(Report::Reading(reading(reused)));
    assert_eq!(page.selected(), None);
    assert!(page.on_processes());

    // Without a selection, the first row in view stays where it is.
    page.report(Report::Reading(reading(many(&mut (100..200)))));
    let list = page.opened(|open, _, cx| {
        let table = open.table.as_ref().unwrap().0.read(cx);
        table.vertical_scroll_handle.clone()
    });
    let list = list.unwrap();
    list.0
        .borrow()
        .base_handle
        .set_offset(point(px(0.), px(-1_000.)));
    page.w.update(|w, _| w.refresh());
    let first = 100 + (1_000. / ROW) as u64;
    let place = top(&mut page, first);
    page.report(Report::Reading(reading(many(&mut (80..200)))));
    assert_eq!(top(&mut page, first), place);
    // If it has gone, the next one that is still there does.
    let place = top(&mut page, first + 1);
    let left = many(&mut (100..200).filter(|pid| *pid != first));
    page.report(Report::Reading(reading(left)));
    assert_eq!(top(&mut page, first + 1), place);
}

#[gpui_kit::test]
fn details_are_shown_for_the_selected_process_only(cx: &mut TestAppContext) {
    let long = "example-long ".repeat(400);
    let mut plain = process(4, 0, "plain", &[]);
    plain.details = Details::new(vec![], None);
    let processes = vec![
        process(1, 0, "one", &["one", "--file", "two example words"]),
        process(2, 1, "two", &["two", "example-second"]),
        process(3, 1, "three", &["three", &long]),
        plain,
    ];
    let mut page = Fixture::reading(cx, processes);
    page.w.simulate_resize(size(px(800.), px(540.)));
    let none = page.show();
    assert!(!none.contains("example"), "{none}");
    assert!(!none.contains("Command line"));

    page.focus_processes();
    let first = page.keys("down");
    assert_eq!(command(&first), "one --file \"two example words\"");
    assert!(first.contains("Working directory: /srv/example-place"));
    assert!(first.contains("PID 1 · State: Sleeping · Parent: None"));
    assert_eq!(note(&first).as_deref(), Some(REDACTED));
    assert!(!first.contains("may be missing"));
    // One node has the arguments, and it is not the table or a message.
    let with = |tree: &str, value: &str| {
        let nodes = nodes(tree).into_iter();
        nodes
            .filter(|node| node.to_string().contains(value))
            .count()
    };
    assert_eq!(with(&first, "example words"), 1);
    assert_eq!(with(&first, "example-place"), 1);
    assert!(!first.contains("example-second"));

    let second = page.keys("down");
    assert_eq!(command(&second), "two example-second");
    assert!(second.contains("Parent: one (PID 1)") && !second.contains("example words"));

    // A long command line scrolls in its own box, also by keyboard.
    let third = page.keys("down");
    assert!(third.contains("Macus sends at most 4 KiB"));
    let area = page.w.debug_bounds("process-command").unwrap();
    assert!(area.size.height <= px(COMMAND) && area.bottom() <= px(540.));
    page.focus(|open, _| open.command.clone());
    let offset = |page: &mut Fixture| {
        page.opened(|open, _, _| open.command_scroll.offset().y)
            .unwrap()
    };
    page.keys("pagedown");
    let down = offset(&mut page);
    assert!(down < px(0.));
    page.keys("end");
    assert!(offset(&mut page) < down);
    page.keys("up");
    page.keys("home");
    assert_eq!(offset(&mut page), px(0.));
    assert_eq!(page.selected(), Some(3));

    page.focus_processes();
    let fourth = page.keys("down");
    assert_eq!(command(&fourth), "This process has no command line.");
    assert!(fourth.contains("Working directory: —"));
    assert_eq!(note(&fourth).as_deref(), Some(REDACTED));
}

/// Hidden values for process 1, and none for process 2.
fn secrets() -> Vec<Process> {
    let mut first = process(1, 0, "one", &["one", "--password", "example-one", "-v"]);
    first.details = Details::new(
        first_arguments("example-one"),
        Some("/srv/token=example-two".into()),
    );
    vec![first, process(2, 0, "two", &["two", "--port", "80"])]
}

fn first_arguments(password: &str) -> Vec<String> {
    ["one", "--password", password, "-v"]
        .map(String::from)
        .into()
}

const HIDDEN: &str = "one --password hidden value -v";
const SHOWN: &str = "one --password example-one -v";

#[gpui_kit::test]
fn values_are_hidden_until_the_owner_shows_them(cx: &mut TestAppContext) {
    let mut page = Fixture::reading(cx, secrets());
    page.focus_processes();
    let hidden = page.keys("down");
    assert_eq!(command(&hidden), HIDDEN);
    assert!(hidden.contains("Working directory: /srv/token=hidden value"));
    assert!(!hidden.contains("example-one") && !hidden.contains("example-two"));
    assert_eq!(note(&hidden).as_deref(), Some(REDACTED));
    assert_eq!(buttons(&hidden), ["Back to default", "Show hidden values"]);
    // The visible text has the same words around a mask.
    let drawn = page.opened(|open, _, _| {
        let selected = open.selected.as_ref().unwrap();
        (selected.command(), selected.directory().unwrap())
    });
    let ((command_text, command_spoken), (directory_text, directory_spoken)) = drawn.unwrap();
    assert_eq!(
        command_text.replace("••••••", "hidden value"),
        command_spoken
    );
    assert_eq!(
        directory_text.replace("••••••", "hidden value"),
        directory_spoken
    );
    assert_eq!(command_text, "one --password •••••• -v");

    let toggle = |page: &mut Fixture, how: &str| {
        if how == "click" {
            let button = page.w.debug_bounds("hidden-values").unwrap().center();
            page.w.simulate_click(button, Default::default());
        } else {
            page.focus(|open, _| open.values.clone());
            activate(page.w, how);
        }
        tree(page.w)
    };
    for how in ["click", "enter", "space"] {
        // A click leaves focus in the table.
        let holds_focus = |page: &mut Fixture| {
            let on_button = page.opened(|open, w, _| open.values.is_focused(w));
            on_button.unwrap() != (how == "click") && page.on_processes() == (how == "click")
        };
        let shown = toggle(&mut page, how);
        assert_eq!(command(&shown), SHOWN, "{how}");
        assert!(shown.contains("Working directory: /srv/token=example-two"));
        assert_eq!(buttons(&shown), ["Back to default", "Hide values"]);
        assert_eq!(announced(&shown), "Hidden values shown");
        assert!(holds_focus(&mut page), "{how}");
        assert_eq!(note(&shown).as_deref(), Some(REVEALED));
        let hidden = toggle(&mut page, how);
        assert_eq!(command(&hidden), HIDDEN, "{how}");
        assert_eq!(announced(&hidden), "Values hidden");
        assert_eq!(note(&hidden).as_deref(), Some(REDACTED));
        assert!(holds_focus(&mut page), "{how}");
    }

    // Nothing to hide, so no button. The usual note stays.
    page.focus_processes();
    let plain = page.keys("down");
    assert_eq!(command(&plain), "two --port 80");
    assert_eq!(buttons(&plain), ["Back to default"]);
    assert_eq!(note(&plain).as_deref(), Some(REDACTED));
}

#[gpui_kit::test]
fn shown_values_are_hidden_again(cx: &mut TestAppContext) {
    use gpui_kit::WindowVisibility;
    let mut page = Fixture::reading(cx, secrets());
    let select = |page: &mut Fixture| {
        page.focus_processes();
        // Hidden again, and the note with them, whatever came before.
        let hidden = page.keys("home");
        assert_eq!(command(&hidden), HIDDEN);
        assert_eq!(note(&hidden).as_deref(), Some(REDACTED));
        page.focus(|open, _| open.values.clone());
        activate(page.w, "enter");
        let tree = tree(page.w);
        assert_eq!(command(&tree), SHOWN);
        assert_eq!(note(&tree).as_deref(), Some(REVEALED));
    };
    // The note says that values show exactly when one does.
    let visible = |page: &mut Fixture| {
        let tree = tree(page.w);
        assert!(!announced(&tree).contains("alue"), "{}", announced(&tree));
        let visible = tree.contains("example-one") || tree.contains("example-two");
        assert_eq!(note(&tree).as_deref() == Some(REVEALED), visible);
        visible
    };

    // The same process in a new reading keeps them, whatever its figures.
    select(&mut page);
    let mut busy = secrets();
    busy[0].cpu_seconds = 9.;
    let kept = page.report(Report::Reading(reading(busy)));
    assert_eq!(command(&kept), SHOWN);
    assert_eq!(note(&kept).as_deref(), Some(REVEALED));

    // Another selection and back.
    page.focus_processes();
    page.keys("down");
    assert!(!visible(&mut page));
    page.keys("up");
    let back = tree(page.w);
    assert_eq!(command(&back), HIDDEN);
    assert_eq!(note(&back).as_deref(), Some(REDACTED));

    // Another command line, or another directory, of the same process.
    select(&mut page);
    let mut changed = secrets();
    changed[0].details = Details::new(
        first_arguments("example-other"),
        Some("/srv/token=example-two".into()),
    );
    let next = page.report(Report::Reading(reading(changed.clone())));
    assert_eq!(page.selected(), Some(1));
    assert_eq!(command(&next), HIDDEN);
    assert_eq!(note(&next).as_deref(), Some(REDACTED));
    assert!(!next.contains("example-other") && !visible(&mut page));
    page.report(Report::Reading(reading(secrets())));
    select(&mut page);
    changed[0].details = Details::new(first_arguments("example-one"), None);
    let next = page.report(Report::Reading(reading(changed)));
    assert_eq!(command(&next), HIDDEN);
    assert_eq!(note(&next).as_deref(), Some(REDACTED));
    page.report(Report::Reading(reading(secrets())));

    // The process ends while the button has focus.
    select(&mut page);
    page.report(Report::Reading(reading(secrets()[1..].into())));
    assert_eq!(page.selected(), None);
    assert!(!visible(&mut page));
    assert!(page.on_processes());
    page.report(Report::Reading(reading(secrets())));
    assert!(!visible(&mut page));

    // The reading is cleared, with the control that had focus.
    select(&mut page);
    page.report(Report::NotRunning);
    assert!(!visible(&mut page));
    assert!(page.on_back());
    page.report(Report::Reading(reading(secrets())));
    assert!(!visible(&mut page));

    select(&mut page);
    page.w.simulate_visibility_change(WindowVisibility::Hidden);
    page.w.simulate_visibility_change(WindowVisibility::Visible);
    page.show();
    assert!(!visible(&mut page));

    select(&mut page);
    page.keys("cmd-[ enter");
    page.show();
    assert!(!visible(&mut page));
}

#[gpui_kit::test]
fn every_state_has_its_words_and_no_control(cx: &mut TestAppContext) {
    let mut page = Fixture::reading(cx, sample());
    let first = |page: &mut Fixture| {
        page.product
            .roster
            .complete(vec![instance("default", "web")]);
        page.product.open("default", "web");
    };
    fn stopped(product: &mut Product) {
        let mut web = instance("default", "web");
        web.status = "Stopped".into();
        product.roster.upsert(vec![web]);
        product.report(Report::NotRunning);
    }
    fn closed(product: &mut Product) {
        product.roster.outdated(observation::Outdated::Closed);
        product.report(Report::Closed);
    }
    // What the state does to an earlier reading, if there was one.
    #[derive(Clone, Copy, PartialEq)]
    enum Earlier {
        Kept,
        Cleared,
    }
    use Earlier::*;
    type State = (fn(&mut Product), &'static str, &'static str, Earlier);
    let states: [State; 10] = [
        (
            stopped,
            "The instance is not running",
            "reads only running",
            Cleared,
        ),
        (
            |p| p.report(Report::NoShell),
            "Macus cannot read the processes",
            "can still be running",
            Cleared,
        ),
        (
            |p| p.report(Report::BadName),
            "This instance cannot be watched",
            "does not accept",
            Cleared,
        ),
        (
            |p| p.report(Report::AgentSilent),
            "",
            "has no Incus agent",
            Kept,
        ),
        (closed, "", "Incus is closed", Kept),
        (
            |p| p.report(Report::TooLarge),
            "",
            "larger than Macus can read",
            Kept,
        ),
        (
            |p| p.report(Report::Busy),
            "",
            "already watches eight",
            Kept,
        ),
        (|p| p.report(Report::Lost), "", "was interrupted", Kept),
        (
            |p| p.report(Report::Incompatible),
            "",
            "Check the installed versions",
            Kept,
        ),
        (
            |p| p.report(Report::Pending),
            "Waiting for the first reading",
            "not sent",
            Kept,
        ),
    ];
    for (width, height) in [(960., 640.), (800., 540.)] {
        page.w.simulate_resize(size(px(width), px(height)));
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            page.w.update(|_, cx| theme::apply(cx, mode, None));
            for (report, title, words, earlier) in states {
                for before in [false, true] {
                    first(&mut page);
                    if before {
                        page.report(Report::Reading(reading(sample())));
                    }
                    report(&mut page.product);
                    let shown = page.show();
                    let kept = before && earlier == Kept;
                    let mut words = words;
                    let title = match title {
                        "Waiting for the first reading" if before => {
                            // A server that starts to read again.
                            words = "was interrupted";
                            "Last known processes"
                        }
                        "" if before => "Last known processes",
                        "" => "No current reading",
                        title => title,
                    };
                    let at = format!("{title} {words} {before} {width} {mode:?}");
                    // One note has all of it.
                    let mut notes = labels(&shown, "Group");
                    notes.retain(|l| l.starts_with(&format!("{title}. ")));
                    assert_eq!(notes.len(), 1, "{at}");
                    assert!(notes[0].contains(words), "{at}");
                    let said = announced(&shown);
                    assert!(said.contains(title) && said.contains(words), "{at}: {said}");
                    assert_eq!(shown.contains("child of init"), kept, "{at}");
                    let dated = "Not current since 1970-01-02 00:00 UTC.";
                    assert_eq!(shown.contains(dated), kept, "{at}");
                    assert!(!said.contains("since"), "{at}: {said}");
                    assert!(!shown.contains("Live processes"), "{at}");
                    assert_eq!(buttons(&shown), ["Back to default"], "{at}");
                    assert!(shown.contains("small script inside the running instance"));
                    let mut inside = |id| {
                        let area = page.w.debug_bounds(id)?;
                        assert!(area.right() <= px(width), "{at} {id}");
                        Some(area)
                    };
                    let summary = inside("instance-summary").unwrap();
                    let note = inside("instance-reading").unwrap();
                    let title = inside("processes-title").unwrap();
                    assert!(summary.bottom() <= title.top(), "{at}");
                    if !kept {
                        // In place of the processes.
                        assert!(title.bottom() <= note.top(), "{at}");
                        assert!(inside("processes").is_none(), "{at}");
                    } else {
                        // Before anything that is not current.
                        assert!(note.bottom() <= summary.top(), "{at}");
                        let table = inside("processes").unwrap();
                        assert!(title.bottom() <= table.top(), "{at}");
                        assert!(table.size.height >= px(TABLE), "{at}");
                        assert!(table.bottom() <= px(height), "{at}");
                    }
                    // Only a new reading makes it live again.
                    let web = vec![instance("default", "web")];
                    page.product.roster.complete(web);
                    let live = page.report(Report::Reading(reading(sample())));
                    assert!(live.contains("5 processes, live"), "{at}");
                    assert!(page.w.debug_bounds("instance-reading").is_none(), "{at}");
                    assert!(!live.contains("since") && live.contains("child of init"));
                }
            }
        }
    }
}

#[gpui_kit::test]
fn an_outage_says_which_part_is_missing(cx: &mut TestAppContext) {
    let mut page = Fixture::reading(cx, sample());
    let mut lost = live();
    let generation = lost.begin();
    lost.apply(&generation, Event::Offline);
    // The runtime reports the outage before the instance does.
    let mut update = page.product.update();
    update.observation = lost.clone();
    page.view.update(page.w, |v, cx| v.receive(update, cx));
    let shown = tree(page.w);
    assert!(shown.contains("Last known processes") && shown.contains("was interrupted"));
    assert!(shown.contains("child of init") && shown.contains("Status: Running, last known"));

    page.product.open("default", "web");
    page.product.report(Report::Lost);
    let mut update = page.product.update();
    update.observation = lost;
    page.view.update(page.w, |v, cx| v.receive(update, cx));
    let shown = tree(page.w);
    assert!(announced(&shown).starts_with("Connection lost"));
    assert!(!shown.contains("child of init"));
}

#[gpui_kit::test]
fn the_summary_shows_missing_values_as_missing(cx: &mut TestAppContext) {
    let mut page = Fixture::reading(cx, vec![]);
    let empty = page.show();
    for fact in ["Started", "CPU", "Memory", "Addresses"] {
        let label = format!("{fact}: —");
        assert!(labels(&empty, "Group").contains(&label), "{label}");
    }
    assert!(empty.contains("0 processes, live"));
    assert!(page.w.debug_bounds("processes").is_none());

    let address = |n: u32| Address {
        address: format!("192.0.2.{n}"),
        interface: (n == 1).then(|| "eth\u{202E}0".into()),
    };
    let resources = Resources {
        cpus: Some(4),
        cpu_percent: None,
        memory_total: Some(2 << 30),
        memory_available: Some((2 << 30) - (412 << 20)),
    };
    let with = |addresses: u32| {
        let addresses = (1..=addresses).map(address).collect();
        Report::Reading(Reading::new(sample(), 5_210, addresses, resources))
    };
    let shown = page.report(with(11));
    let groups = labels(&shown, "Group");
    for fact in [
        "Type: Container",
        "Status: Running",
        "Image: Sample 1",
        "Started: 2023-11-14 22:13 UTC",
        "CPU: — of 4 CPUs",
        "Memory: 412 MiB of 2 GiB",
    ] {
        assert!(groups.contains(&fact.into()), "{fact} in {groups:?}");
    }
    let addresses = groups.iter().find(|l| l.starts_with("Addresses")).unwrap();
    assert!(addresses.starts_with("Addresses: 192.0.2.1 (eth0), 192.0.2.2,"));
    assert!(addresses.ends_with("192.0.2.8, 3 more"), "{addresses}");
    assert!(shown.contains("5 of 5,210 processes, live. The rest are not listed."));

    // Two columns. More than two addresses have the whole width, and in a
    // small window any have.
    for (width, addresses, whole) in [
        (1280., 0, false),
        (1280., 2, false),
        (1280., 3, true),
        (1280., 11, true),
        (960., 1, false),
        (960., 2, false),
        (960., 3, true),
        (800., 0, true),
        (800., 2, true),
        (800., 3, true),
    ] {
        page.w.simulate_resize(size(px(width), px(820.)));
        page.report(with(addresses));
        tree(page.w);
        let mut area = |id| page.w.debug_bounds(id).unwrap();
        let [kind, image, started] = ["fact-Type", "fact-Image", "fact-Started"].map(&mut area);
        let [cpu, memory, addresses] = ["fact-CPU", "fact-Memory", "fact-Addresses"].map(area);
        for [above, below] in [[kind, image], [image, started], [started, addresses]] {
            assert!(above.bottom() <= below.top(), "{width}");
            assert_eq!(above.left(), below.left(), "{width}");
        }
        assert_eq!((cpu.top(), memory.left()), (kind.top(), cpu.left()));
        assert!(kind.right() < cpu.left(), "{width}");
        // From one gutter to the other.
        let end = px(width - theme::PAGE);
        assert_eq!(cpu.right(), end, "{width}");
        assert_eq!(addresses.right() == end, whole, "{width}");
        assert!(whole || addresses.right() == kind.right(), "{width}");
    }
}

#[gpui_kit::test]
fn the_facts_stand_below_the_bar_as_approved(cx: &mut TestAppContext) {
    let page = Fixture::reading(cx, sample());
    for (width, height) in [(1280., 820.), (960., 640.), (800., 540.)] {
        page.w.simulate_resize(size(px(width), px(height)));
        tree(page.w);
        let facts = page.w.debug_bounds("instance-summary").unwrap();
        assert_eq!(facts.top(), px(theme::HEADER + 10.), "{width}");
    }
}

#[gpui_kit::test]
fn the_tables_use_the_width_of_the_page(cx: &mut TestAppContext) {
    let mut page = Fixture::reading(cx, sample());
    for width in [1280., 960., 800., 1600.] {
        page.w.simulate_resize(size(px(width), px(820.)));
        tree(page.w);
        let widths = page.opened(|open, _, cx| {
            let table = open.table.as_ref().unwrap().0.read(cx);
            let columns = &table.delegate().columns;
            columns.all.iter().map(|(_, width)| *width).sum::<f32>()
        });
        let table = page.w.debug_bounds("processes").unwrap();
        let room = table.size.width - px(2. * AROUND);
        assert_eq!(px(widths.unwrap()), room, "{width}");
        assert_eq!(table.right(), px(width - theme::PAGE + AROUND));
    }
}

#[test]
fn columns_share_the_room_and_keep_their_least_widths() {
    let least: f32 = COLUMNS.iter().map(|(_, least, _)| least).sum();
    let shares: f32 = COLUMNS.iter().map(|(.., share)| share).sum();
    assert!((shares - 1.).abs() < 0.001);
    for room in [0., least, 540., 700.5, 1_020., 3_000.] {
        let columns = Columns::new(&COLUMNS, room);
        let all: f32 = columns.all.iter().map(|(_, width)| width).sum();
        assert!((all - room.max(least)).abs() < 0.01, "{room}: {all}");
        for ((_, width), (name, least, _)) in columns.all.iter().zip(COLUMNS) {
            assert!(*width >= least, "{room} {name}");
        }
    }
}

#[test]
fn figures_are_short_and_never_round_into_the_next_unit() {
    assert_eq!(utc(0), "1970-01-01 00:00");
    assert_eq!(utc(-1), "1969-12-31 23:59");
    assert_eq!(utc(951_825_600), "2000-02-29 12:00");
    assert_eq!(utc(4_107_542_399), "2100-02-28 23:59");
    assert_eq!(utc(4_107_542_400), "2100-03-01 00:00");
    assert_eq!(utc(1_798_761_599), "2026-12-31 23:59");
    for wrong in [i64::MIN, i64::MAX, -1_000_000_000_000, 1_000_000_000_000] {
        assert_eq!(utc(wrong), MISSING);
    }
    for (value, text) in [
        (0, "0 KiB"),
        (1_536, "1.5 KiB"),
        (1_048_575, "1 MiB"),
        (99 << 20, "99 MiB"),
        ((1 << 30) - 1, "1 GiB"),
        ((3 << 30) / 2, "1.5 GiB"),
        (128 << 30, "128 GiB"),
        (5 << 40, "5 TiB"),
        (u64::MAX, "16777216 TiB"),
    ] {
        assert_eq!(bytes(value), text);
    }
    for (value, text) in [
        (f64::NAN, "0.0 s"),
        (-1., "0.0 s"),
        (0.04, "0.0 s"),
        (59.99, "59.9 s"),
        (60., "1 min 0 s"),
        (3_599.9, "59 min 59 s"),
        (3_600., "1 h 0 min"),
        (86_399., "23 h 59 min"),
        (90_000., "1 d 1 h"),
    ] {
        assert_eq!(duration(value), text);
    }
    assert_eq!(
        [0, 999, 1_000, 1_234_567].map(count),
        ["0", "999", "1,000", "1,234,567"]
    );
}
