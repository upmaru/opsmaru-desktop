//! How long the UI thread takes for the window of Macus with many instances:
//! to open each page, to scroll a project, to type in Find, to drag and zoom
//! the map, to take a new list, and to do nothing on Now. All instances and
//! requests are invented. The frames are drawn without a window on the screen.
//!
//! Run it in a release build. Pass a number for another count than 10,000, and
//! a folder for a picture of what each measurement showed.
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Entity, HeadlessAppContext, KeyBinding, KeyUpEvent,
    Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent,
    PlatformInput, Point, ScrollDelta, ScrollEvent, ScrollSource, TouchPhase, point, px, size,
};
use observation::{
    Access, AccessSource, Event, Health, Instance, InstanceState, Instances, Observation, PROTOCOL,
    Product, RequestFields, Requests, Snapshot, Update,
};
use std::{
    path::PathBuf,
    process::Command,
    sync::Arc,
    time::{Duration, Instant},
};
use workspace_ui::{
    Desktop, WindowLayout, Workspace,
    settings::{ShowHistory, ShowHome, ShowMap},
    titlebar::Find,
};

const FRAMES: usize = 240;
/// Each page opens in this many new windows.
const TIMES: usize = 10;
/// As many as the app keeps.
const REQUESTS: usize = 50_000;
/// From Now past Map, History and the empty project `default`.
const TO_PROJECT: [&str; 4] = ["down"; 4];

/// `change` renames the state of one instance.
fn update(count: usize, in_project: usize, change: usize) -> Update {
    let mut observation = Observation::new(Product::Macus, "Sample");
    let generation = observation.begin();
    let snapshot = Snapshot {
        principal: "owner".into(),
        target: "Host A".into(),
        protocol: PROTOCOL,
        health: Health::Ready,
        access_history: true,
    };
    observation.apply(&generation, Event::Authenticated(snapshot));
    let row = |n: usize| {
        Arc::new(Instance {
            project: format!("project-{:03}", n / in_project),
            name: format!("instance-{n:05}"),
            kind: "container".into(),
            status: match n == change % count {
                true => format!("Stopped {change}"),
                false => "Running".into(),
            },
            image: Some("Sample Linux 13".into()),
        })
    };
    let instances = Instances {
        state: InstanceState::Current,
        rows: (0..count).map(row).collect(),
        more: false,
        making: None,
    };
    Update {
        observation,
        detail: String::new(),
        restricted: false,
        access: None,
        instances: Some(instances),
        opened: None,
    }
}

/// One request every ten seconds.
fn requests() -> Requests {
    let row = |n: usize| {
        let seconds = n * 10;
        let [day, hour] = [seconds / 86_400 + 1, seconds / 3_600 % 24];
        let [minute, second] = [seconds / 60 % 60, seconds % 60];
        RequestFields {
            id: format!("sample-{n}"),
            time: Some(format!(
                "2026-11-{day:02}T{hour:02}:{minute:02}:{second:02}Z"
            )),
            protocol: Some("http".into()),
            method: Some("GET".into()),
            path: Some(format!("/1.0/instances/instance-{:05}", n % 10_000)),
            status: Some(200),
            admitted_as: Some("caller".into()),
            outcome: Some("sent".into()),
            dropped_before: None,
            sequence_gap: None,
        }
        .into_shared()
    };
    (0..REQUESTS).map(row).collect()
}

fn report(what: &str, mut times: Vec<Duration>) {
    times.sort();
    let ms = |at: usize| times[at].as_secs_f64() * 1_000.;
    let last = times.len() - 1;
    let (median, high, most) = (ms(last / 2), ms(last * 99 / 100), ms(last));
    println!("{what}: median {median:.2} ms, 99% {high:.2} ms, longest {most:.2} ms");
}

/// Processor time of this process in seconds.
fn used() -> f64 {
    let output = Command::new("ps")
        .args(["-o", "time=", "-p", &std::process::id().to_string()])
        .output()
        .expect("ps");
    let text = String::from_utf8(output.stdout).unwrap();
    text.trim()
        .split(':')
        .fold(0., |sum, part| sum * 60. + part.parse::<f64>().unwrap())
}

struct Stage {
    app: HeadlessAppContext,
    window: AnyWindowHandle,
    workspace: Entity<Workspace>,
}

impl Stage {
    /// The window of Macus on Now, before the first list.
    fn new() -> Self {
        let mut app = HeadlessAppContext::with_platform(
            gpui_kit::platform::current_platform(true).text_system(),
            Arc::new(workspace_ui::assets::Source),
            gpui_kit::platform::current_headless_renderer,
        );
        app.update(|cx| {
            workspace_ui::initialize(cx);
            // As the app does.
            cx.bind_keys([
                KeyBinding::new("cmd-k", Find, None),
                KeyBinding::new("cmd-1", ShowHome, None),
                KeyBinding::new("cmd-2", ShowMap, None),
                KeyBinding::new("cmd-3", ShowHistory, None),
            ]);
        });
        let mut workspace = None;
        let window = app
            .open_window(size(px(1_280.), px(820.)), |window, cx| {
                let view = cx.new(|cx| {
                    let first = update(1, 1, 0).observation;
                    let mut view = Workspace::new(first, window, cx);
                    view.bind(window, cx, |_, _| {});
                    view.offer_instances(|| {}, |_| {}, cx);
                    view.offer_details(|_| {}, cx);
                    view
                });
                workspace = Some(view.clone());
                let layout = WindowLayout::Sidebar;
                let desktop = cx.new(|cx| Desktop::new(view, layout, window, cx));
                cx.new(|cx| gpui_kit::base::Root::new(desktop, window, cx))
            })
            .expect("Headless window")
            .into();
        let workspace = workspace.unwrap();
        let mut stage = Self {
            app,
            window,
            workspace,
        };
        stage.draw();
        stage.settle();
        stage
    }

    fn on_now(update: Update) -> Self {
        let mut stage = Self::new();
        stage.receive(update);
        stage.settle();
        stage
    }

    fn draw(&mut self) {
        self.app
            .update_window(self.window, |_, w, cx| w.draw(cx).clear(cx))
            .unwrap();
    }

    /// Everything that is left to do, such as reading the pictures.
    fn settle(&mut self) {
        for _ in 0..3 {
            self.app.run_until_parked();
            self.draw();
        }
    }

    /// Until the new list is drawn.
    fn receive(&mut self, update: Update) -> Duration {
        let start = Instant::now();
        let workspace = self.workspace.clone();
        self.app
            .update(|cx| workspace.update(cx, |view, cx| view.receive(update, cx)));
        self.draw();
        start.elapsed()
    }

    /// Until the next frame is drawn.
    fn send(&mut self, input: PlatformInput) -> Duration {
        let start = Instant::now();
        self.app
            .update_window(self.window, |_, w, cx| {
                w.dispatch_event(input, cx);
                w.draw(cx).clear(cx);
            })
            .unwrap();
        start.elapsed()
    }

    /// Until the frame after this key is drawn. An entry of the sidebar opens
    /// when the key is released.
    fn press(&mut self, key: &'static str) -> Duration {
        let keystroke = Keystroke::parse(key).expect("Known key");
        let start = Instant::now();
        self.app
            .update_window(self.window, |_, w, cx| {
                w.dispatch_keystroke(keystroke.clone(), cx);
                w.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
                w.draw(cx).clear(cx);
            })
            .unwrap();
        start.elapsed()
    }

    fn save(&mut self, out: &Option<PathBuf>, name: &str) {
        let Some(out) = out else { return };
        self.settle();
        let frame = self
            .app
            .capture_screenshot(self.window)
            .expect("GPUI renderer");
        frame
            .save(out.join(format!("{name}.png")))
            .expect("Write frame");
    }
}

/// Each page in a new window that already has the list, so that nothing is
/// ready from an earlier visit.
fn open_pages(count: usize, in_project: usize, out: &Option<PathBuf>) {
    let list = || update(count, in_project, 0);
    let first = (0..TIMES).map(|_| Stage::new().receive(list())).collect();
    report("Now, with the first list", first);
    let pages: [(&str, &[&str], &str); 5] = [
        ("Map", &[], "cmd-2"),
        ("History, before its records", &[], "cmd-3"),
        ("Project", &TO_PROJECT, "enter"),
        ("Find", &[], "cmd-k"),
        ("Now again", &["cmd-3"], "cmd-1"),
    ];
    for (page, before, key) in pages {
        let mut times = vec![];
        for time in 0..TIMES {
            let mut stage = Stage::on_now(list());
            for key in before {
                stage.press(key);
                stage.settle();
            }
            times.push(stage.press(key));
            if time == 0 {
                let page = page.split(',').next().unwrap();
                stage.save(out, &format!("{page}-{in_project}"));
            }
        }
        report(page, times);
    }

    // The product sends them only while the page is open.
    let requests = requests();
    let mut times = vec![];
    for time in 0..TIMES {
        let mut stage = Stage::on_now(list());
        stage.press("cmd-3");
        stage.settle();
        let access = Access {
            source: AccessSource::Live,
            rows: requests.clone(),
            ..Access::default()
        };
        times.push(stage.receive(Update {
            access: Some(access),
            ..list()
        }));
        if time == 0 {
            stage.save(out, "requests");
        }
    }
    report("History, with 50,000 records", times);
}

fn scroll(count: usize, out: &Option<PathBuf>) {
    let mut stage = Stage::on_now(update(count, count, 0));
    for key in TO_PROJECT {
        stage.press(key);
    }
    stage.press("enter");
    stage.settle();
    let mut times = vec![];
    for frame in 0..FRAMES {
        let down = if frame < FRAMES * 3 / 4 { -400. } else { 400. };
        times.push(stage.send(PlatformInput::Scroll(ScrollEvent {
            position: point(px(760.), px(500.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(down))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        })));
        if frame == FRAMES / 2 {
            stage.save(out, "scrolled");
        }
    }
    report("Scroll of the project, each frame", times);
}

fn find(count: usize, in_project: usize, out: &Option<PathBuf>) {
    let mut stage = Stage::on_now(update(count, in_project, 0));
    stage.press("cmd-k");
    stage.settle();
    let mut times = vec![];
    // The first letter finds every instance, and the last two find nothing.
    let typed = "i n s t a n c e - 0 9 9 9 9 z z";
    for letter in typed.split(' ') {
        times.push(stage.press(letter));
        stage.settle();
        if letter == "e" {
            stage.save(out, "find-many");
        }
    }
    stage.save(out, "find-none");
    for _ in typed.split(' ') {
        times.push(stage.press("backspace"));
        stage.settle();
    }
    report("Find, each key", times);
}

fn map(count: usize, in_project: usize, out: &Option<PathBuf>) {
    let list = |change| update(count, in_project, change);
    let mut stage = Stage::on_now(list(0));
    stage.press("cmd-2");
    stage.settle();

    // Below the title bar, which moves the window.
    let from: Point<_> = point(px(900.), px(80.));
    let modifiers = Modifiers::default();
    let button = MouseButton::Left;
    stage.send(PlatformInput::MouseDown(MouseDownEvent {
        button,
        position: from,
        modifiers,
        click_count: 1,
        first_mouse: false,
    }));
    let mut times = vec![];
    let mut position = from;
    for frame in 0..FRAMES {
        // Across the instances and back.
        let wave = (frame as f32 / FRAMES as f32 * std::f32::consts::TAU).sin();
        position = from + point(px(-700. * wave.abs()), px(500. * wave));
        times.push(stage.send(PlatformInput::MouseMove(MouseMoveEvent {
            position,
            pressed_button: Some(button),
            modifiers,
        })));
        if frame == FRAMES / 4 {
            stage.save(out, "dragged");
        }
    }
    stage.send(PlatformInput::MouseUp(MouseUpEvent {
        button,
        position,
        modifiers,
        click_count: 1,
    }));
    report("Map, drag, each frame", times);

    let mut times = vec![];
    for frame in 0..FRAMES {
        times.push(stage.send(PlatformInput::Pinch(PinchEvent {
            position: Bounds::new(point(px(0.), px(0.)), size(px(1_280.), px(820.))).center(),
            delta: if frame % 80 < 40 { -0.03 } else { 0.03 },
            modifiers,
            phase: TouchPhase::Moved,
        })));
    }
    report("Map, zoom, each frame", times);

    let times = (1..=60).map(|change| stage.receive(list(change))).collect();
    report("Map, new list with one change", times);
}

/// The clock of the headless app stands still, so this moves it. That runs
/// every timer that would have run in this minute.
fn idle(count: usize, in_project: usize) {
    let stage = Stage::on_now(update(count, in_project, 0));
    let before = used();
    let mut busy = Duration::ZERO;
    for _ in 0..60 {
        std::thread::sleep(Duration::from_secs(1));
        let start = Instant::now();
        stage.app.advance_clock(Duration::from_secs(1));
        stage.app.run_until_parked();
        busy += start.elapsed();
    }
    let share = (used() - before) / 60. * 100.;
    println!(
        "Now, one minute without input: {:.2} ms of work, {share:.2}% of one core",
        busy.as_secs_f64() * 1_000.
    );
}

fn main() {
    let mut args = std::env::args().skip(1);
    let count = args.next().map_or(10_000, |n| n.parse().expect("A number"));
    let out = args.next().map(PathBuf::from);
    if let Some(out) = &out {
        std::fs::create_dir_all(out).unwrap();
    }
    let in_project = 100.min(count);
    println!("{count} instances, {in_project} in each project");
    open_pages(count, in_project, &out);
    find(count, in_project, &out);
    map(count, in_project, &out);
    idle(count, in_project);
    println!("{count} instances in one project");
    open_pages(count, count, &out);
    scroll(count, &out);
}
