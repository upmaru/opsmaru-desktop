//! How long the UI thread takes to drag and zoom the page Map with 500
//! instances in the window of Macus, to take a new list, and to do nothing. All instances are invented. The
//! frames are drawn by the platform's renderer without a window on the screen.
//! Run it in a release build. Pass a number for another count.
use gpui_kit::{
    AppContext, Bounds, HeadlessAppContext, KeyUpEvent, Keystroke, Modifiers, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent, PlatformInput, TouchPhase, point, px,
    size,
};
use observation::{
    Event, Health, Instance, InstanceState, Instances, Observation, PROTOCOL, Product, Snapshot,
    Update,
};
use std::{
    process::Command,
    sync::Arc,
    time::{Duration, Instant},
};
use workspace_ui::{Desktop, WindowLayout, Workspace};

const FRAMES: usize = 240;

/// `change` renames the state of one instance.
fn update(count: usize, change: usize) -> Update {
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
    let mut workspace = None;
    let window = app
        .open_window(size(px(1_280.), px(820.)), |window, cx| {
            let view = cx.new(|cx| {
                let first = update(count, 0).observation;
                let mut view = Workspace::new(first, window, cx);
                view.bind(window, cx, |_, _| {});
                view.offer_instances(|| {}, |_| {}, cx);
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
    app.update(|cx| workspace.update(cx, |view, cx| view.receive(update(count, 0), cx)));
    draw(&mut app);
    // From Now to the entry below it.
    let start = Instant::now();
    for key in ["down", "enter"] {
        app.update_window(window, |_, w, cx| {
            let keystroke = Keystroke::parse(key).unwrap();
            w.dispatch_keystroke(keystroke.clone(), cx);
            // An entry opens when the key is released.
            w.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
            w.draw(cx).clear(cx);
        })
        .unwrap();
    }
    report(
        &format!("First frame, {count} instances"),
        vec![start.elapsed()],
    );

    // Below the title bar, which moves the window.
    let from = point(px(900.), px(80.));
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
        let update = update(count, change);
        let start = Instant::now();
        app.update(|cx| workspace.update(cx, |view, cx| view.receive(update, cx)));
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
