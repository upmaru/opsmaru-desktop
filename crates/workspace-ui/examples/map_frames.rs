//! How long the UI thread takes to drag and zoom the map with 500 instances,
//! to take a new list, and to do nothing. All instances are invented. The
//! frames are drawn by the platform's renderer without a window on the screen.
//! Run it in a release build. Pass a number for another count.
use gpui_kit::{
    AppContext, Bounds, HeadlessAppContext, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PinchEvent, PlatformInput, TouchPhase, point, px, size,
};
use observation::{
    Connection, Health, Instance, InstanceState, Instances,
    pairing::{Access, Agent, Standing},
};
use std::{
    process::Command,
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};
use workspace_ui::map::{Facts, Map};

const FRAMES: usize = 240;

/// `change` renames the state of one instance.
fn facts(count: usize, change: usize) -> Facts {
    let access = |access| Standing::HasAccess {
        access,
        expires: SystemTime::now() + Duration::from_secs(86_400),
        earlier: None,
    };
    let row = |n: usize| {
        Arc::new(Instance {
            project: format!("project-{:03}", n / 100),
            name: format!("instance-{n:05}"),
            kind: "container".into(),
            status: match n == change % count {
                true => format!("Stopped {change}"),
                false => "Running".into(),
            },
            image: Some("Sample Linux 13".into()),
        })
    };
    Facts {
        connection: Connection::Live,
        health: Some(Health::Ready),
        agents: vec![
            (Agent::ClaudeCode, access(Access::Changes)),
            (Agent::Codex, access(Access::LookOnly)),
        ],
        instances: Some(Instances {
            state: InstanceState::Current,
            rows: (0..count).map(row).collect(),
            more: false,
            making: None,
        }),
        found: vec![],
    }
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

fn main() {
    let count = std::env::args()
        .nth(1)
        .map_or(500, |n| n.parse().expect("A number"));
    let mut app = HeadlessAppContext::with_platform(
        gpui_kit::platform::current_platform(true).text_system(),
        Arc::new(workspace_ui::assets::Source),
        gpui_kit::platform::current_headless_renderer,
    );
    app.update(workspace_ui::initialize);
    let mut map = None;
    let window = app
        .open_window(size(px(1_280.), px(820.)), |window, cx| {
            let view = cx.new(|cx| Map::new(window, cx));
            map = Some(view.clone());
            cx.new(|cx| gpui_kit::base::Root::new(view, window, cx))
        })
        .expect("Headless window")
        .into();
    let map = map.unwrap();
    let draw = |app: &mut HeadlessAppContext| {
        app.update_window(window, |_, w, cx| w.draw(cx).clear(cx))
            .unwrap();
    };
    let send = |app: &mut HeadlessAppContext, input: PlatformInput| {
        app.update_window(window, |_, w, cx| {
            w.dispatch_event(input, cx);
            w.draw(cx).clear(cx);
        })
        .unwrap();
    };
    let start = Instant::now();
    app.update(|cx| map.update(cx, |map, cx| map.receive(facts(count, 0), cx)));
    draw(&mut app);
    report(
        &format!("First frame, {count} instances"),
        vec![start.elapsed()],
    );

    let from = point(px(900.), px(30.));
    let modifiers = Modifiers::default();
    let button = MouseButton::Left;
    let press = MouseDownEvent {
        button,
        position: from,
        modifiers,
        click_count: 1,
        first_mouse: false,
    };
    send(&mut app, PlatformInput::MouseDown(press));
    let mut times = vec![];
    let mut position = from;
    for frame in 0..FRAMES {
        // Across the instances and back.
        let wave = (frame as f32 / FRAMES as f32 * std::f32::consts::TAU).sin();
        position = from + point(px(-700. * wave.abs()), px(500. * wave));
        let start = Instant::now();
        let input = MouseMoveEvent {
            position,
            pressed_button: Some(button),
            modifiers,
        };
        send(&mut app, PlatformInput::MouseMove(input));
        times.push(start.elapsed());
    }
    let release = MouseUpEvent {
        button,
        position,
        modifiers,
        click_count: 1,
    };
    send(&mut app, PlatformInput::MouseUp(release));
    report("Drag, each frame", times);

    let mut times = vec![];
    for frame in 0..FRAMES {
        let start = Instant::now();
        let pinch = PinchEvent {
            position: Bounds::new(point(px(0.), px(0.)), size(px(1_280.), px(820.))).center(),
            delta: if frame % 80 < 40 { -0.03 } else { 0.03 },
            modifiers,
            phase: TouchPhase::Moved,
        };
        send(&mut app, PlatformInput::Pinch(pinch));
        times.push(start.elapsed());
    }
    report("Zoom, each frame", times);

    let mut times = vec![];
    for change in 1..=60 {
        let facts = facts(count, change);
        let start = Instant::now();
        app.update(|cx| map.update(cx, |map, cx| map.receive(facts, cx)));
        draw(&mut app);
        times.push(start.elapsed());
    }
    report("New list with one change", times);

    // Nothing may be left to do, or it would run here.
    app.run_until_parked();
    let before = used();
    std::thread::sleep(Duration::from_secs(10));
    app.run_until_parked();
    let share = (used() - before) * 10.;
    println!("Shown for 10 seconds without input: {share:.1}% of one core");
}
