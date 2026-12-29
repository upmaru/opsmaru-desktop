//! All folders and processes here are invented.
use super::super::tests::{Fixture, command, live, process, reading};
use super::*;
use crate::tests::{announced, buttons, labels, nodes, tree};
use gpui_kit::{Point, TestAppContext, WindowVisibility, component::ThemeMode};
use observation::{Details, Event, Report, Resources};
use std::cell::Cell;

/// When process 0 of the fixture starts. Process N starts N seconds later.
const START: u64 = 1_700_000_000;

thread_local!(static TIME: Cell<u64> = const { Cell::new(START + 3_600) });

fn clock() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(TIME.get())
}

fn agent(pid: u64, parent: u64, program: &str, folder: Option<&str>) -> Process {
    let mut agent = process(pid, parent, program, &[]);
    agent.details = Details::new(vec![program.into()], folder.map(Into::into));
    agent
}

/// Two agents in one folder, one with processes below it, and a third.
fn several() -> Vec<Process> {
    vec![
        process(1, 0, "init", &["init"]),
        agent(20, 1, "claude", Some("/srv/one")),
        process(21, 20, "bash", &["bash"]),
        process(22, 21, "sleep", &["sleep", "5"]),
        process(30, 1, "cron", &["cron"]),
        agent(40, 1, "claude", Some("/srv/two")),
        agent(50, 1, "codex", Some("/srv/one")),
    ]
}

fn plain(pids: std::ops::Range<u64>) -> impl Iterator<Item = Process> {
    pids.map(|pid| process(pid, 0, &format!("p{pid}"), &["p"]))
}

impl<'a> Fixture<'a> {
    fn agents(cx: &'a mut TestAppContext, processes: Vec<Process>) -> Self {
        TIME.set(START + 3_600);
        let page = Self::reading(cx, processes);
        page.view.update(page.w, |view, _| view.use_clock(clock));
        page.w.update(|w, _| w.refresh());
        tree(page.w);
        page
    }

    fn read(&mut self, processes: Vec<Process>) -> String {
        self.report(Report::Reading(reading(processes)))
    }

    fn focus_agents(&mut self) {
        self.focus(|open, cx| open.agents.focus_handle(cx).unwrap());
    }

    /// Tab, or Shift and Tab. The window around the page handles the key.
    fn tab(&mut self, forward: bool) {
        self.w.update(|w, cx| match forward {
            true => w.focus_next(cx),
            false => w.focus_prev(cx),
        });
        tree(self.w);
    }

    fn on_agents(&mut self) -> bool {
        self.opened(|open, w, cx| open.agents.is_focused(w, cx))
            .unwrap()
    }

    /// The PID of the selected agent, which must be the selected process.
    fn selected_agent(&mut self) -> Option<u64> {
        let agent = self.opened(|open, _, cx| open.agents.selected(cx)).unwrap();
        let process = self.selected();
        let pid = agent.map(|agent| agent.pid);
        assert!(pid.is_none() || pid == process, "{pid:?} {process:?}");
        pid
    }

    /// The bounds of a part that is there.
    fn area(&mut self, part: &'static str) -> gpui_kit::Bounds<Pixels> {
        tree(self.w);
        self.w.debug_bounds(part).expect(part)
    }

    /// The middle of a row of the agents.
    fn row(&mut self, row: usize) -> Point<Pixels> {
        let table = self.area("agents");
        table.origin + point(px(40.), px(HEADINGS + ROW * (row as f32 + 0.5)))
    }

    fn click(&mut self, at: Point<Pixels>, count: usize) -> String {
        self.w.simulate_event(gpui_kit::MouseDownEvent {
            position: at,
            button: gpui_kit::MouseButton::Left,
            click_count: count,
            ..Default::default()
        });
        tree(self.w);
        self.w.simulate_event(gpui_kit::MouseUpEvent {
            position: at,
            button: gpui_kit::MouseButton::Left,
            click_count: count,
            ..Default::default()
        });
        tree(self.w)
    }

    /// Where the page and the tree are scrolled to, and where the tree is.
    fn place(&mut self) -> (Pixels, Pixels, Pixels) {
        let top = self.area("processes").top();
        let view = self.view.clone();
        let page = self.w.update(|_, cx| view.read(cx).scroll.offset().y);
        (page, self.tree_offset(), top)
    }

    fn scrolled(&mut self) -> Pixels {
        let view = self.view.clone();
        self.w.update(|_, cx| view.read(cx).scroll.offset().y)
    }

    fn scroll_to(&mut self, y: Pixels) {
        let view = self.view.clone();
        self.w
            .update(|_, cx| view.read(cx).scroll.set_offset(point(px(0.), y)));
        tree(self.w);
    }

    fn tree_offset(&mut self) -> Pixels {
        self.opened(|open, _, cx| {
            let table = open.table.as_ref().unwrap().0.read(cx);
            let list = table.vertical_scroll_handle.0.borrow();
            list.base_handle.offset().y
        })
        .unwrap()
    }

    /// The first process in view in the tree.
    fn first(&mut self) -> u64 {
        let row = -self.tree_offset() / px(ROW);
        self.opened(|open, _, cx| {
            let table = open.table.as_ref().unwrap().0.read(cx);
            table.delegate().reading.rows()[row.round() as usize]
                .process
                .pid
        })
        .unwrap()
    }

    fn counts_minutes(&mut self) -> bool {
        self.opened(|open, _, _| open.agents.minutes.is_some())
            .unwrap()
    }
}

fn title(tree: &str) -> Option<String> {
    let mut found = labels(tree, "Heading");
    found.retain(|l| l.to_lowercase().contains("agents"));
    assert!(found.len() < 2, "{found:?}");
    found.pop()
}

fn note(tree: &str) -> String {
    let mut found = labels(tree, "Group");
    found.retain(|l| l.starts_with("Found by") || l.starts_with("The app looks for"));
    assert!(found.len() < 2, "{found:?}");
    found.pop().unwrap_or_default()
}

fn rows(tree: &str) -> Vec<String> {
    let mut rows = labels(tree, "Row");
    rows.retain(|row| row.contains(", agent "));
    rows.sort_by_key(|row| row.split(", agent ").last().unwrap().to_owned());
    rows
}

/// The values of one agent, as assistive technology gets them.
fn cells(page: &mut Fixture, row: usize) -> [String; 6] {
    page.opened(|open, _, cx| {
        let table = open.agents.table.as_ref().unwrap().0.read(cx);
        std::array::from_fn(|col| table.delegate().cell_label(row, col, cx).unwrap().into())
    })
    .unwrap()
}

#[test]
fn ages_have_whole_units() {
    const MIN: i64 = 60;
    const HOUR: i64 = 60 * MIN;
    const DAY: i64 = 24 * HOUR;
    for (seconds, text) in [
        // The clocks can differ a little.
        (-60, "Under 1 min"),
        (-1, "Under 1 min"),
        (0, "Under 1 min"),
        (59, "Under 1 min"),
        (60, "1 min"),
        (12 * MIN + 59, "12 min"),
        (HOUR - 1, "59 min"),
        (HOUR, "1 h 0 min"),
        (3 * HOUR + 5 * MIN, "3 h 5 min"),
        (DAY - 1, "23 h 59 min"),
        (DAY, "1 d 0 h"),
        (2 * DAY + 4 * HOUR + 59 * MIN, "2 d 4 h"),
        (400 * DAY, "400 d 0 h"),
        (-61, MISSING),
        (-DAY, MISSING),
    ] {
        assert_eq!(age(Some(0), Some(seconds)), text, "{seconds}");
        assert_eq!(
            age(Some(1_700_000_000), Some(1_700_000_000 + seconds)),
            text
        );
    }
    assert_eq!(age(None, Some(0)), MISSING);
    assert_eq!(age(Some(0), None), MISSING);
    assert_eq!(age(Some(i64::MAX), Some(i64::MIN)), MISSING);
    age(Some(i64::MIN), Some(i64::MAX));
}

#[gpui_kit::test]
fn each_agent_has_its_folder_and_figures(cx: &mut TestAppContext) {
    let mut processes = several();
    let mut bare = agent(60, 1, "goose", None);
    bare.started_at = None;
    processes.push(bare);
    let mut page = Fixture::agents(cx, processes);
    let shown = tree(page.w);
    assert_eq!(title(&shown).unwrap(), "Agents");
    assert!(labels(&shown, "Group").contains(&"4 agents".into()));
    assert_eq!(note(&shown), CURRENT);
    assert_eq!(
        rows(&shown),
        [
            "Claude Code in /srv/one, PID 20, agent 1 of 4",
            "Claude Code in /srv/two, PID 40, agent 2 of 4",
            "Codex in /srv/one, PID 50, agent 3 of 4",
            "Goose, folder not known, PID 60, agent 4 of 4",
        ]
    );
    let figures = |agent: &str, folder: &str, age: &str, below: &str| {
        [agent, folder, age, "1.5 s", "3 MiB", below].map(String::from)
    };
    assert_eq!(
        [0, 1, 2, 3].map(|row| cells(&mut page, row)),
        [
            figures("Claude Code", "/srv/one", "59 min", "2"),
            figures("Claude Code", "/srv/two", "59 min", "0"),
            figures("Codex", "/srv/one", "59 min", "0"),
            figures("Goose", MISSING, MISSING, "0"),
        ]
    );
    let columns = labels(&shown, "ColumnHeader");
    for (name, ..) in COLUMNS {
        assert!(columns.contains(&name.into()), "{name} in {columns:?}");
    }
    // Every process keeps its place in the tree.
    for row in [
        "claude, PID 20, level 2, child of init",
        "bash, PID 21, level 3, child of claude",
        "codex, PID 50, level 2, child of init",
    ] {
        assert!(labels(&shown, "Row").contains(&row.into()), "{row}");
    }
    let one = page.read(several()[..5].into());
    assert_eq!(
        rows(&one),
        ["Claude Code in /srv/one, PID 20, agent 1 of 1"]
    );
    // One is as easy to see as its number.
    assert!(page.w.debug_bounds("agents-count").is_none());
}

#[gpui_kit::test]
fn a_folder_never_shows_a_hidden_value(cx: &mut TestAppContext) {
    let secret = "/srv/token=example-one";
    let processes = vec![
        process(1, 0, "init", &["init"]),
        agent(20, 1, "claude", Some(secret)),
        agent(30, 1, "codex", Some("/srv/two")),
    ];
    let mut page = Fixture::agents(cx, processes);
    let hidden = "/srv/token=hidden value";
    let shown = tree(page.w);
    assert!(!shown.contains("example-one"));
    assert_eq!(
        rows(&shown)[0],
        format!("Claude Code in {hidden}, PID 20, agent 1 of 2")
    );
    assert_eq!(cells(&mut page, 0)[1], hidden);
    let drawn = |page: &mut Fixture| {
        page.opened(|open, _, cx| {
            let table = open.agents.table.as_ref().unwrap().0.read(cx);
            table.delegate().cell(0, 1).unwrap().0
        })
        .unwrap()
    };
    assert_eq!(drawn(&mut page), "/srv/token=••••••");

    // The details show it when asked, and only they do.
    page.focus_agents();
    page.keys("down");
    page.focus(|open, _| open.values.clone());
    crate::tests::activate(page.w, "enter");
    let shown = tree(page.w);
    assert!(shown.contains(&format!("Working directory: {secret}")));
    let with = nodes(&shown).into_iter();
    let with = with.filter(|node| node.to_string().contains("example-one"));
    assert_eq!(with.count(), 1);
    assert_eq!(drawn(&mut page), "/srv/token=••••••");
    assert!(rows(&shown)[0].contains(hidden));
    // The folder of a process that is no agent is not among them.
    assert!(!shown.contains("example-place"));
}

#[gpui_kit::test]
fn a_long_folder_stays_in_its_column(cx: &mut TestAppContext) {
    let long = format!("/srv/{}/project", "example-folder".repeat(20));
    let processes = vec![agent(1, 0, "claude", Some(&long))];
    let mut page = Fixture::agents(cx, processes);
    for (width, height) in [(1280., 820.), (800., 540.)] {
        page.w.simulate_resize(size(px(width), px(height)));
        let shown = tree(page.w);
        assert_eq!(cells(&mut page, 0)[1], long);
        assert!(rows(&shown)[0].contains(&long));
        let folder = page.area("agent-cell-0-1");
        let age = page.area("agent-cell-0-2");
        assert!(folder.right() <= age.left(), "{width}");
        // These columns are in view at every size, and all at the larger one.
        let table = page.area("agents");
        let last = if width < 900. { 3 } else { 5 };
        let end: f32 = COLUMNS[..=last].iter().map(|(_, width, _)| width).sum();
        assert!(px(end) <= table.size.width, "{width}");
        assert!(table.right() <= px(width));
    }
}

#[gpui_kit::test]
fn an_agent_is_selected_in_both_tables(cx: &mut TestAppContext) {
    let mut page = Fixture::agents(cx, several());
    // By pointer.
    for (row, pid) in [(1, 40), (0, 20)] {
        let at = page.row(row);
        let shown = page.click(at, 1);
        assert_eq!(page.selected_agent(), Some(pid));
        assert!(page.on_agents(), "a click keeps focus in the list");
        assert!(shown.contains(&format!("PID {pid} · State")));
    }
    // By keyboard, to the last agent and no further.
    for pid in [40, 50, 50] {
        page.keys("down");
        assert_eq!(page.selected_agent(), Some(pid));
        assert!(page.on_agents());
    }
    let shown = page.keys("up");
    assert_eq!(page.selected_agent(), Some(40));
    assert_eq!(command(&shown), "claude");
    assert!(shown.contains("Working directory: /srv/two"));
    // Rows take a press from assistive technology, which GPUI turns into a
    // click on their center.
    let pressed = nodes(&shown).into_iter().filter(|node| {
        let label = node["label"].as_str().unwrap_or_default();
        label.contains(", agent ") && !node["on_action"].is_null()
    });
    assert_eq!(pressed.count(), 3);

    // From the tree.
    page.focus_processes();
    page.keys("home");
    assert_eq!((page.selected(), page.selected_agent()), (Some(1), None));
    page.keys("down");
    assert_eq!(page.selected_agent(), Some(20));
    page.keys("down");
    assert_eq!((page.selected(), page.selected_agent()), (Some(21), None));
    assert!(page.on_processes());
    page.keys("end");
    assert_eq!(page.selected_agent(), Some(50));
    page.keys("escape");
    assert_eq!((page.selected(), page.selected_agent()), (None, None));
}

#[gpui_kit::test]
fn enter_and_a_double_click_continue_in_the_tree(cx: &mut TestAppContext) {
    let mut page = Fixture::agents(cx, several());
    page.focus_agents();
    // Nothing is selected yet.
    page.keys("enter");
    assert!(page.on_agents());
    page.keys("down down enter");
    assert!(page.on_processes());
    assert_eq!(page.selected_agent(), Some(40));
    page.keys("up");
    assert_eq!(page.selected(), Some(30));

    // In the smallest window the page moves to the tree.
    page.w.simulate_resize(size(px(800.), px(540.)));
    page.focus_agents();
    assert_eq!(page.place().0, px(0.));
    page.keys("down down enter");
    assert!(page.on_processes() && page.place().0 < px(0.));
    assert!(page.area("processes").bottom() <= px(540.));

    page.w.simulate_resize(size(px(960.), px(640.)));
    page.focus(|open, _| open.back.clone());
    let at = page.row(0);
    page.click(at, 1);
    assert!(page.on_agents());
    page.click(at, 2);
    assert!(page.on_processes());
    assert_eq!(page.selected_agent(), Some(20));
}

#[gpui_kit::test]
fn escape_among_the_agents_clears_and_then_goes_back(cx: &mut TestAppContext) {
    let mut page = Fixture::agents(cx, several());
    page.focus_agents();
    page.keys("down escape");
    assert_eq!((page.selected(), page.selected_agent()), (None, None));
    assert!(page.on_agents());
    // A process that is no agent is selected too, if only in the tree.
    page.focus_processes();
    page.keys("home");
    page.focus_agents();
    assert_eq!(page.selected(), Some(1));
    page.keys("escape");
    assert_eq!(page.selected(), None);
    assert!(page.on_agents());
    page.keys("escape");
    assert!(page.on_list());

    // From the button it goes back at once, as before.
    page.keys("enter");
    page.product.open("default", "web");
    page.read(several());
    page.focus_agents();
    page.keys("down");
    page.focus(|open, _| open.back.clone());
    page.keys("escape");
    assert!(page.on_list());
}

#[gpui_kit::test]
fn tab_reaches_the_agents_between_the_button_and_the_processes(cx: &mut TestAppContext) {
    let mut page = Fixture::agents(cx, several());
    assert!(page.on_back(), "opening focuses the button");
    // Past Find in the bar.
    page.tab(true);
    page.tab(true);
    assert!(page.on_agents());
    page.tab(true);
    assert!(page.on_processes());
    page.tab(false);
    assert!(page.on_agents());
    page.tab(false);
    page.tab(false);
    assert!(page.on_back());
    // Without agents it is as before.
    page.read(vec![process(1, 0, "init", &["init"])]);
    page.tab(true);
    page.tab(true);
    assert!(page.on_processes());
    page.tab(false);
    page.tab(false);
    assert!(page.on_back());
}

#[gpui_kit::test]
fn selecting_an_agent_keeps_the_list_in_view(cx: &mut TestAppContext) {
    let mut processes: Vec<_> = plain(100..200).collect();
    processes.extend((0..6).map(|n| agent(120 + n * 10, 0, "claude", Some("/srv/one"))));
    processes.retain({
        let agents: Vec<_> = (0..6).map(|n| 120 + n * 10).collect();
        move |p| p.name == "claude" || !agents.contains(&p.pid)
    });
    let mut page = Fixture::agents(cx, processes);
    page.w.simulate_resize(size(px(800.), px(540.)));
    page.focus_agents();
    let (scrolled, _, _) = page.place();
    for pid in (0..6).map(|n| 120 + n * 10) {
        page.keys("down");
        assert_eq!(page.selected_agent(), Some(pid));
        // The page stays, and the tree starts at the agent.
        assert_eq!(page.place().0, scrolled, "{pid}");
        assert_eq!(page.first(), pid);
        let list = page.area("agents");
        assert!(list.top() >= px(0.) && list.bottom() <= px(540.), "{pid}");
    }
    // Four rows and the header, and the others scroll.
    let rows = page.area("agents").size.height;
    assert_eq!(rows, px(HEADINGS + 4. * ROW));
    // The tree can still be reached and used.
    page.tab(true);
    assert!(page.on_processes());
    let table = page.area("processes");
    assert!(table.size.height >= px(TABLE) && table.bottom() <= px(540.));
    // A reading leaves the list where the owner scrolled it.
    let offset = |page: &mut Fixture, to: Option<f32>| {
        page.opened(|open, _, cx| {
            let table = open.agents.table.as_ref().unwrap().0.read(cx);
            let list = table.vertical_scroll_handle.0.borrow();
            if let Some(to) = to {
                list.base_handle.set_offset(point(px(0.), px(to)));
            }
            list.base_handle.offset().y
        })
        .unwrap()
    };
    assert_eq!(page.selected_agent(), Some(170));
    offset(&mut page, Some(0.));
    let same = page.opened(|open, _, _| open.data.as_ref().unwrap().reading.clone());
    page.report(Report::Reading(Reading::clone(&same.flatten().unwrap())));
    assert_eq!(offset(&mut page, None), px(0.));
    offset(&mut page, Some(-64.));
    // An agent selected there comes into view among the agents.
    page.keys("home");
    for _ in 0..20 {
        page.keys("down");
    }
    assert_eq!(page.selected_agent(), Some(120));
    assert_eq!(offset(&mut page, None), px(0.));
}

#[gpui_kit::test]
fn agents_come_and_go_around_the_selected_one(cx: &mut TestAppContext) {
    let with = |agents: &[u64]| -> Vec<Process> {
        let mut processes: Vec<_> = plain(100..200).collect();
        for process in &mut processes {
            if agents.contains(&process.pid) {
                *process = agent(process.pid, 0, "claude", Some("/srv/one"));
            }
        }
        processes
    };
    let mut page = Fixture::agents(cx, with(&[150]));
    page.w.simulate_resize(size(px(800.), px(540.)));
    page.focus_agents();
    let said = announced(&page.keys("down"));
    let first = page.first();
    for agents in [
        &[110, 150][..],
        &[110, 150, 160],
        &[110, 120, 150, 160],
        &[110, 111, 112, 120, 150, 160, 170],
        &[150, 170],
        &[150],
    ] {
        let shown = page.read(with(agents));
        assert_eq!(page.selected_agent(), Some(150), "{agents:?}");
        assert!(page.on_agents());
        assert_eq!(page.first(), first, "{agents:?}");
        assert_eq!(announced(&shown), said);
        assert_eq!(title(&shown).unwrap(), "Agents");
    }
    // It ends while another one runs.
    page.read(with(&[120, 150]));
    let mut ended = with(&[120]);
    ended.retain(|process| process.pid != 150);
    let shown = page.read(ended);
    assert_eq!((page.selected(), page.selected_agent()), (None, None));
    assert!(page.on_agents());
    assert_eq!(announced(&shown), said);

    // The last one ends.
    page.keys("down");
    assert_eq!(page.selected_agent(), Some(120));
    let mut none = with(&[]);
    none.retain(|process| process.pid != 120);
    let shown = page.read(none);
    assert_eq!(page.selected(), None);
    assert!(page.on_processes());
    assert_eq!(announced(&shown), said);
}

#[gpui_kit::test]
fn a_selection_follows_the_process_and_not_the_agent(cx: &mut TestAppContext) {
    let mut page = Fixture::agents(cx, several());
    page.focus_agents();
    page.keys("down down");
    assert_eq!(page.selected_agent(), Some(40));

    // It runs another program now.
    let mut replaced = several();
    replaced[5].details = Details::new(vec!["bash".into()], Some("/srv/two".into()));
    let shown = page.read(replaced);
    assert_eq!((page.selected(), page.selected_agent()), (Some(40), None));
    assert_eq!(command(&shown), "bash");
    assert!(page.on_agents());
    // And an agent again.
    page.read(several());
    assert_eq!(page.selected_agent(), Some(40));

    // The same PID, used again, is another agent.
    let mut reused = several();
    reused[5].started_at = Some(1);
    page.read(reused);
    assert_eq!((page.selected(), page.selected_agent()), (None, None));
    assert!(page.on_agents());

    // A launcher gives its place to the agent it starts, and stays selected.
    let mut launcher = process(60, 1, "node", &["node", "/usr/local/bin/codex"]);
    launcher.cpu_seconds = 0.1;
    let mut processes = several();
    processes.push(launcher);
    page.read(processes.clone());
    page.keys("end");
    assert_eq!(page.selected_agent(), Some(60));
    processes.push(agent(61, 60, "codex", Some("/srv/one")));
    let shown = page.read(processes);
    assert_eq!((page.selected(), page.selected_agent()), (Some(60), None));
    assert_eq!(rows(&shown).len(), 4);
    assert!(rows(&shown)[3].contains("PID 61"));

    // The first agents of an instance find the selection of the tree.
    page.read(vec![process(1, 0, "init", &["init"])]);
    page.focus_processes();
    page.keys("home");
    let mut first = vec![process(1, 0, "init", &["init"])];
    first[0].details = Details::new(vec!["claude".into()], None);
    page.read(first);
    assert_eq!(page.selected_agent(), Some(1));
    assert!(page.on_processes());
}

#[gpui_kit::test]
fn the_tree_holds_its_place_when_the_list_changes_its_height(cx: &mut TestAppContext) {
    let with = |agents: u64| -> Vec<Process> {
        let agents = (0..agents).map(|n| agent(300 + n, 0, "claude", Some("/srv/one")));
        plain(100..200).chain(agents).collect()
    };
    let mut page = Fixture::agents(cx, with(1));
    page.w.simulate_resize(size(px(800.), px(540.)));
    // Selecting a process scrolls the page to its details.
    page.focus_processes();
    page.keys("pagedown pagedown down");
    let before = page.place();
    assert!(before.0 < px(0.));
    let (pid, first) = (page.selected(), page.first());
    // Also from and to no agents, which changes the words as well.
    for agents in [2, 4, 3, 9, 0, 1, 0, 4, 1] {
        page.read(with(agents));
        assert_eq!((page.selected(), page.first()), (pid, first), "{agents}");
        assert!(page.on_processes());
        assert_eq!(page.place().2, before.2, "{agents}");
    }
    // Without changes the page is where it was.
    assert_eq!(page.place(), before);
    // At the top the list grows and the page does not move.
    page.focus(|open, _| open.back.clone());
    page.scroll_to(px(0.));
    for agents in [4, 0, 2] {
        page.read(with(agents));
        assert_eq!(page.place().0, px(0.), "{agents}");
    }
}

#[gpui_kit::test]
fn ages_grow_with_the_minutes_of_a_current_reading(cx: &mut TestAppContext) {
    let mut page = Fixture::agents(cx, several());
    // Everything the page asks the product for.
    page.asked();
    let age = |page: &mut Fixture| {
        let shown = tree(page.w);
        let age = cells(page, 0)[2].clone();
        assert!(labels(&shown, "Cell").contains(&age), "{age} is not shown");
        age
    };
    let pass = |page: &mut Fixture, seconds: u64| {
        TIME.set(TIME.get() + seconds);
        page.w
            .executor()
            .advance_clock(Duration::from_secs(seconds));
        page.w.run_until_parked();
    };
    assert_eq!(age(&mut page), "59 min");
    assert!(page.counts_minutes());
    let drawn = std::rc::Rc::new(Cell::new(0));
    let (view, draws) = (page.view.clone(), drawn.clone());
    let watch = page
        .w
        .update(|_, cx| cx.observe(&view, move |_, _| draws.set(draws.get() + 1)));
    pass(&mut page, 59);
    assert_eq!(drawn.get(), 0);
    pass(&mut page, 1);
    assert_eq!(drawn.get(), 1, "each minute draws the page");
    drop(watch);
    assert_eq!(age(&mut page), "1 h 0 min");
    pass(&mut page, 60);
    assert_eq!(age(&mut page), "1 h 1 min");
    assert!(page.asked().is_empty(), "it asks for nothing");

    // The connection is lost before the instance reports it.
    let mut lost = live();
    let generation = lost.begin();
    lost.apply(&generation, Event::Offline);
    let mut update = page.product.update();
    update.observation = lost;
    page.view.update(page.w, |v, cx| v.receive(update, cx));
    let shown = tree(page.w);
    assert_eq!(title(&shown).unwrap(), "Last known agents");
    assert!(!page.counts_minutes());
    pass(&mut page, 600);
    page.w.update(|w, _| w.refresh());
    assert_eq!(age(&mut page), "1 h 1 min");

    // It is back, and then the reading ends at a time of its own: a day after
    // 1970, which is before the agents of this fixture started.
    page.read(several());
    assert_eq!(age(&mut page), "1 h 11 min");
    assert!(page.counts_minutes());
    page.report(Report::Lost);
    assert!(!page.counts_minutes());
    assert_eq!(age(&mut page), MISSING);
    let mut old = several();
    old[1].started_at = Some(86_400 - 7_200);
    page.read(old);
    page.report(Report::Lost);
    pass(&mut page, 600);
    assert_eq!(age(&mut page), "2 h 0 min");

    // No agents, a hidden window and another page need no minutes.
    page.read(several());
    assert!(page.counts_minutes());
    page.read(several()[..1].into());
    assert!(!page.counts_minutes());
    page.read(several());
    assert!(page.counts_minutes());
    page.w.simulate_visibility_change(WindowVisibility::Hidden);
    tree(page.w);
    assert!(!page.counts_minutes());
    // Nothing of the reading stays.
    let empty = page.opened(|open, _, _| open.data.is_none() && open.agents.table.is_none());
    assert_eq!(empty, Some(true));
}

#[gpui_kit::test]
fn only_the_keyboard_scrolls_the_page_to_the_list(cx: &mut TestAppContext) {
    let mut page = Fixture::agents(cx, several());
    page.w.simulate_resize(size(px(800.), px(540.)));
    // The page is longer with details. Scroll past the start of the list.
    page.focus_processes();
    page.keys("home");
    let view = page.view.clone();
    let top = page.w.update(|_, cx| view.read(cx).scroll.bounds().top());
    let to = page.scrolled() - (page.row(1).y - top) + px(80.);
    page.scroll_to(to);
    let scrolled = page.scrolled();
    assert!(page.area("agents-section").top() < top);
    let at = page.row(1);
    page.click(at, 1);
    assert!(page.on_agents());
    assert_eq!(page.selected_agent(), Some(40));
    assert_eq!(page.scrolled(), scrolled);
    page.keys("up");
    page.tab(true);
    page.tab(false);
    assert!(page.on_agents());
    assert!(page.area("agents-section").top() >= top);
}

#[gpui_kit::test]
fn a_changed_list_moves_nothing_that_the_owner_reads_or_opens(cx: &mut TestAppContext) {
    let with = |agents: u64| -> Vec<Process> {
        let agents = (0..agents).map(|n| agent(300 + n, 0, "claude", Some("/srv/one")));
        plain(100..200).chain(agents).collect()
    };
    let mut page = Fixture::agents(cx, with(1));
    page.w.simulate_resize(size(px(800.), px(540.)));
    // In the list, its start stays and the tree gives way.
    page.focus_agents();
    page.scroll_to(px(-20.));
    let list = page.area("agents").top();
    page.read(with(3));
    assert_eq!(page.area("agents").top(), list);
    page.read(with(1));
    assert_eq!(page.area("agents").top(), list);

    // The list gets focus in the frame of a reading and still comes into view.
    page.focus_processes();
    page.keys("home");
    page.scroll_to(px(-1_000.));
    let view = page.view.clone();
    let top = page.w.update(|_, cx| view.read(cx).scroll.bounds().top());
    assert!(page.area("agents-section").top() < top);
    page.product.report(Report::Reading(reading(with(2))));
    let update = page.product.update();
    page.view.update(page.w, |view, cx| {
        view.projects.update(cx, |projects, _| {
            let open = projects.instances.opened.as_mut().unwrap();
            open.show_focus(SECTION, &projects.scroll);
        });
        view.receive(update, cx);
    });
    assert!(page.area("agents-section").top() >= top);

    // A process selected in the frame of a reading still shows its details.
    page.focus_processes();
    page.product.report(Report::Reading(reading(with(4))));
    let update = page.product.update();
    page.view.update(page.w, |view, cx| {
        let open = view.projects.read(cx).instances.opened.as_ref().unwrap();
        let table = open.table.as_ref().unwrap().0.clone();
        table.update(cx, |table, cx| table.set_selected_row(3, cx));
        view.receive(update, cx);
    });
    assert_eq!(page.selected(), Some(103));
    let details = page.area("process-command");
    assert!(details.bottom() <= px(540.), "{details:?}");
}

#[gpui_kit::test]
fn each_state_says_only_what_is_known(cx: &mut TestAppContext) {
    let none = "The app looks for Claude Code, Codex, pi, Gemini CLI, OpenCode, Aider, Amp and Goose. Others are only in the process list.";
    let without = || several()[..1].to_vec();
    let mut page = Fixture::agents(cx, without());
    for (width, height) in [(960., 640.), (800., 540.)] {
        page.w.simulate_resize(size(px(width), px(height)));
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            page.w.update(|_, cx| theme::apply(cx, mode, None));
            let shown = page.read(without());
            assert_eq!(title(&shown).unwrap(), "No known agents");
            assert_eq!(note(&shown), none);
            assert!(rows(&shown).is_empty());
            // No words about activity, and no control.
            let shown = page.read(several());
            assert_eq!(title(&shown).unwrap(), "Agents");
            assert_eq!(note(&shown), CURRENT);
            assert_eq!(buttons(&shown), ["Back to default"]);
            let [section, tree_] = ["agents-section", "processes"].map(|part| page.area(part));
            assert!(section.bottom() <= tree_.top());
            let summary = page.area("instance-summary");
            assert!(summary.bottom() <= section.top() && section.right() <= px(width));
            assert!(tree_.size.height >= px(TABLE));
        }
    }

    // Not all processes are listed.
    let more = |processes: Vec<Process>| {
        let listed = Reading::new(processes, 5_210, vec![], Resources::default());
        Report::Reading(listed)
    };
    let many = |first: &[Process]| -> Vec<Process> {
        let rest = plain(1_000..1_000 + 4_096 - first.len() as u64);
        first.iter().cloned().chain(rest).collect()
    };
    let checked = " Only the 4,096 listed processes were checked.";
    let shown = page.report(more(many(&several())));
    assert_eq!(note(&shown), format!("{CURRENT}{checked}"));
    let shown = page.report(more(many(&without())));
    assert_eq!(note(&shown), format!("{none}{checked}"));

    // An earlier reading, with and without agents.
    for lost in [
        Report::Lost,
        Report::AgentSilent,
        Report::Busy,
        Report::Pending,
    ] {
        page.read(several());
        let shown = page.report(lost.clone());
        assert_eq!(title(&shown).unwrap(), "Last known agents", "{lost:?}");
        assert_eq!(note(&shown), LAST);
        assert!(!shown.contains("agent's process exists"));
        assert_eq!(rows(&shown).len(), 3);
        page.read(without());
        let shown = page.report(lost.clone());
        assert_eq!((title(&shown), note(&shown)), (None, String::new()));
        assert!(shown.contains("Last known processes"), "{lost:?}");
    }
    // No reading: not a word about agents.
    for gone in [Report::NoShell, Report::BadName] {
        page.read(several());
        let shown = page.report(gone);
        assert_eq!((title(&shown), note(&shown)), (None, String::new()));
        assert!(!shown.contains("Claude Code"));
        page.product.open("default", "web");
    }
    // Stopped, started and read again.
    let run = |page: &mut Fixture, status: &str| {
        let mut web = super::super::tests::instance("default", "web");
        web.status = status.into();
        page.product.roster.upsert(vec![web]);
        page.show()
    };
    page.read(several());
    page.focus_agents();
    let shown = run(&mut page, "Stopped");
    assert!(shown.contains("The instance is not running"));
    assert_eq!((title(&shown), note(&shown)), (None, String::new()));
    assert!(!page.counts_minutes() && page.on_back());
    let shown = run(&mut page, "Running");
    assert!(shown.contains("Waiting for the first reading"));
    assert_eq!((title(&shown), note(&shown)), (None, String::new()));
    let shown = page.read(several());
    assert_eq!(rows(&shown).len(), 3);
    assert_eq!(page.selected(), None);
}

#[gpui_kit::test]
fn only_the_details_beside_the_list_name_agents(cx: &mut TestAppContext) {
    let mut page = Fixture::agents(cx, several());
    page.asked();
    let shown = page.keys("escape");
    assert!(page.on_list());
    assert_eq!(page.asked(), [None], "it stops reading");
    assert_eq!((title(&shown), note(&shown)), (None, String::new()));
    let details = |shown: &str| -> Vec<String> {
        let mut found = labels(shown, "Group");
        found.retain(|label| label.to_lowercase().contains("agent"));
        found
    };
    assert_eq!(details(&shown), ["Agents: —"]);
    // What the product reads for the details.
    let shown = page.show();
    for role in ["Cell", "ListBoxOption"] {
        let found = labels(&shown, role);
        let named = |agent: Agent| found.iter().any(|label| label.contains(agent.name()));
        assert!(!Agent::ALL.into_iter().any(named));
    }
    // Their names and number, and nothing else.
    assert_eq!(details(&shown), ["Agents: Claude Code (2), Codex"]);
    assert!(page.asked().is_empty());
}

#[gpui_kit::test]
fn every_process_can_be_an_agent(cx: &mut TestAppContext) {
    let many = |cpu: f64| -> Vec<Process> {
        let agent = |pid| agent(pid, pid / 2, "claude", Some("/srv/one"));
        let mut many: Vec<_> = (1..=4_096).map(agent).collect();
        many[0].cpu_seconds = cpu;
        many
    };
    let mut page = Fixture::agents(cx, many(1.));
    assert!(tree(page.w).contains("4,096 agents"));
    page.focus_agents();
    page.keys("end");
    let pid = page.selected_agent().unwrap();
    page.read(many(2.));
    assert_eq!(page.selected_agent(), Some(pid));
    assert_eq!(cells(&mut page, 0)[5], "4,095");
}

#[gpui_kit::test]
fn a_reading_without_processes_has_no_known_agents(cx: &mut TestAppContext) {
    let mut page = Fixture::agents(cx, vec![]);
    let shown = tree(page.w);
    assert!(shown.contains("0 processes"));
    assert_eq!(title(&shown).unwrap(), "No known agents");
    assert!(note(&shown).starts_with("The app looks for Claude Code"));

    // All processes end, and later there are some again.
    let shown = page.read(several());
    assert_eq!(title(&shown).unwrap(), "Agents");
    page.focus_agents();
    let shown = page.read(vec![]);
    assert_eq!(title(&shown).unwrap(), "No known agents");
    assert!(rows(&shown).is_empty());
    assert!(page.on_back());
    assert_eq!(rows(&page.read(several())).len(), 3);

    // An old reading cannot say that there are none now.
    page.read(vec![]);
    let shown = page.report(Report::Lost);
    assert_eq!(title(&shown), None);
}
