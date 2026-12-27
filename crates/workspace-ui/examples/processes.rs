//! Half of task 4.2 of `add-macus-instance-detail`: how long the UI thread
//! takes for a changed reading of 4,096 processes with long command lines,
//! every 2 seconds for ten minutes. The test `the_largest_readings_for_ten_minutes`
//! of `macus-observer` measures the other half. All processes are invented.
//! Pass how many of them are coding agents, for task 4.2 of
//! `add-macus-instance-agents`. An agent is then selected in both tables.
//!
//! The window has the platform's text system and an accessibility client, but
//! no GPU. Run it in a release build.

use gpui_kit::{AppContext, Entity, Keystroke, TestAppContext, TestDispatcher, VisualTestContext};
use observation::{
    Details, Event, Health, Instance, InstanceKey, Observation, PROCESS_LIMIT, PROTOCOL, Process,
    Product, Reading, Report, Resources, Roster, Snapshot, Update, Visit,
};
use std::{
    process::Command,
    time::{Duration, Instant, SystemTime},
};
use workspace_ui::{Desktop, WindowLayout, Workspace};

const READINGS: u32 = 300;
const EVERY: Duration = Duration::from_secs(2);

fn reading(cpu_seconds: f64, agents: usize) -> Report {
    let long = "x".repeat(3_900);
    let every = PROCESS_LIMIT.checked_div(agents).unwrap_or(usize::MAX) as u64;
    let program = |pid: u64| match pid.is_multiple_of(every) && pid / every <= agents as u64 {
        true => "claude",
        false => "sample-task",
    };
    let processes = (1..=PROCESS_LIMIT as u64).map(|pid| Process {
        pid,
        parent: pid / 2,
        name: "sample-task".into(),
        state: "S".into(),
        started_at: Some(1_700_000_000 + pid as i64),
        cpu_seconds,
        memory: 1 << 20,
        details: Details::new(
            [program(pid), "--token", "example-one", &long]
                .map(str::to_owned)
                .into(),
            Some("/srv/sample".into()),
        ),
    });
    let total = PROCESS_LIMIT as u64;
    Report::Reading(Reading::new(
        processes.collect(),
        total,
        vec![],
        Resources::default(),
    ))
}

/// The memory of this process in MiB.
fn resident() -> u64 {
    let output = Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .expect("ps");
    let kib = String::from_utf8(output.stdout).unwrap();
    kib.trim().parse::<u64>().unwrap() / 1_024
}

fn press(window: &mut VisualTestContext, keys: &'static str) {
    for key in keys.split_whitespace() {
        window.update(|w, cx| {
            w.draw(cx).clear(cx);
            w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
        });
        window.run_until_parked();
    }
}

fn main() {
    let agents = std::env::args().nth(1).map_or(0, |n| n.parse().unwrap());
    assert!(agents <= PROCESS_LIMIT);
    let instance = Instance {
        project: "default".into(),
        name: "sample".into(),
        kind: "container".into(),
        status: "Running".into(),
        image: None,
    };
    let key: InstanceKey = instance.key();
    let mut roster = Roster::default();
    roster.complete(vec![instance]);
    let mut observation = Observation::new(Product::Macus, "Sample");
    let generation = observation.begin();
    observation.apply(
        &generation,
        Event::Authenticated(Snapshot {
            principal: "owner".into(),
            target: "Sample".into(),
            protocol: PROTOCOL,
            health: Health::Ready,
            access_history: true,
        }),
    );
    let update = |visit: Option<&Visit>| Update {
        observation: observation.clone(),
        detail: String::new(),
        restricted: false,
        access: None,
        instances: Some(roster.snapshot()),
        opened: visit.map(Visit::snapshot),
    };

    let text = gpui_kit::platform::current_platform(true).text_system();
    let mut cx = TestAppContext::build_with_text_system(TestDispatcher::new(0), None, text);
    cx.update(workspace_ui::initialize);
    let mut views: Option<Entity<Workspace>> = None;
    let (_, window) = cx.add_window_view(|w, cx| {
        let view = cx.new(|cx| {
            let mut view = Workspace::new(observation.clone(), w, cx);
            view.bind(w, cx, |_, _| {});
            view.offer_instances(|| {}, |_| {}, cx);
            view
        });
        views = Some(view.clone());
        let desktop = cx.new(|cx| Desktop::new(view, WindowLayout::Sidebar, w, cx));
        gpui_kit::base::Root::new(desktop, w, cx)
    });
    window.simulate_accessibility_activation();
    let view = views.unwrap();
    let send = |window: &mut VisualTestContext, visit: Option<&Visit>| {
        let update = update(visit);
        let start = Instant::now();
        // This also draws the window, and drops the reading shown before.
        view.update(window, |view, cx| view.receive(update, cx));
        start.elapsed()
    };

    // Open the instance and select a process.
    press(window, "down");
    send(window, None);
    press(window, "tab tab tab down enter");
    let mut visit = Visit::new(key);
    visit.follow(&roster, SystemTime::now());
    visit.report(reading(0., agents), SystemTime::now());
    send(window, Some(&visit));
    press(window, "tab down down down");

    let start = Instant::now();
    let mut times = vec![];
    for i in 1..=READINGS {
        visit.report(reading(f64::from(i), agents), SystemTime::now());
        std::thread::sleep((start + EVERY * i).saturating_duration_since(Instant::now()));
        times.push(send(window, Some(&visit)));
        let tree = window.update(|w, _| w.debug_a11y_tree_json().unwrap());
        assert!(tree.contains("--token hidden value"), "no process selected");
        assert_eq!(
            tree.contains(&format!(", agent 3 of {agents}\"")),
            agents > 0
        );
        // The frame of this reading, not of the one before.
        assert!(i >= 60 || tree.contains(&format!("{i}.0 s")), "not drawn");
        if i % 30 == 0 {
            println!("{} s: {} MiB", start.elapsed().as_secs(), resident());
        }
    }
    times.sort();
    let (median, longest) = (times[times.len() / 2], times[times.len() - 1]);
    println!("median {median:?}, longest {longest:?}");
    assert!(longest < Duration::from_millis(16));
}
