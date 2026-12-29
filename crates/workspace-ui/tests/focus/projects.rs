//! The page of a project, and an instance that is open on it.
use super::*;
use observation::{
    Action, Actions, Ask, AskState, CreationOutcome, CreationStage, Creations, Defaults, Facts,
    Image, InstanceKind, InstanceName, Order, Outcome, Run, Subject,
};

const COMMAND: &str = "Command line: sample-web --port 8080 --password hidden value";

/// The tile of the only instance.
const TILE: &str = "sample-web, Container, Running";

/// Others that are listed around it: the first, and the last of the first row
/// without the details.
const FIRST: &str = "sample-a, Container, Running";
const LAST: &str = "sample-y, Container, Running";

/// The buttons of its details, and those of a confirmation there.
const TERMINAL: &str = "Open terminal of sample-web in project default";
const OPEN: &str = "Open sample-web in project default";
const RESTART: &str = "Restart sample-web in project default";
const STOP: &str = "Stop sample-web in project default";
const FORCE: &str = "Force stop sample-web in project default";
const DISMISS: &str = "Dismiss this result";

const OPEN_SHELL: &str = "Open shell";
/// The form for a new instance.
const CREATE: &str = "Create instance";
const BACK: &str = "Back to default";
const SEND: &str = "Create and start";
const UNREAD: &str = "Create and start. The app could not check Macus.";
const AGAIN: &str = "Back to the form for debian";

/// Kit's ring on one of several choices.
const CHOICE: Ring = Ring {
    radii: [6.; 4],
    ..BORDER
};

pub const SCENES: &[Scene] = &[
    scene(&[CREATE, "Icons", "List", TILE], |rig| {
        offer_form(rig);
        look(rig, "show-tiles");
    }),
    scene(
        &[CREATE, "Icons", "List", TILE, TERMINAL, OPEN, RESTART, STOP],
        select,
    ),
    scene(
        &[
            CREATE,
            "Icons",
            "List",
            "Instances table",
            TERMINAL,
            OPEN,
            RESTART,
            STOP,
        ],
        |rig| {
            look(rig, "show-list");
            reach(rig, "Instances table");
            rig.key("down");
        },
    ),
    row(&[CREATE, "Icons", "List", FIRST], |rig| only_focus(rig, 0)),
    row(&[CREATE, "Icons", "List", LAST], |rig| only_focus(rig, 4)),
    // The last of the first row beside the details.
    row(
        &[CREATE, "Icons", "List", TILE, TERMINAL, OPEN, RESTART, STOP],
        |rig| go_to(rig, 2),
    ),
    // In place of the buttons.
    scene(&[CREATE, "Icons", "List", TILE, "Cancel", STOP], |rig| {
        select(rig);
        ask(rig);
    }),
    scene(
        &[
            CREATE, "Icons", "List", TILE, TERMINAL, OPEN, RESTART, STOP, FORCE, DISMISS,
        ],
        |rig| {
            // The confirmation of the scene before is still there.
            let cancel = rig.bounds("action-cancel");
            rig.click(cancel.center());
            select(rig);
            late(rig);
        },
    ),
    scene(
        &[
            BACK,
            RESTART,
            STOP,
            "Details",
            "Processes",
            "Show hidden values",
            COMMAND,
        ],
        open_instance,
    ),
    scene(
        &[BACK, RESTART, STOP, "Terminal", "User", OPEN_SHELL],
        |rig| {
            open_instance(rig);
            let tab = rig.bounds("tab-Terminal");
            rig.click(tab.center());
        },
    ),
    scene(
        &[BACK, "Name", "Container", "Debian 13", "Cancel", SEND],
        |rig| {
            open_form(rig, Some(true));
        },
    ),
    // The app could not check Macus.
    scene(
        &[
            BACK,
            "Name",
            "Container",
            "Debian 13",
            "Check again",
            "Cancel",
            UNREAD,
        ],
        |rig| open_form(rig, None),
    ),
    // What became of it, above the list with the instance that was selected.
    scene(
        &[
            CREATE, "Icons", "List", AGAIN, DISMISS, TILE, TERMINAL, OPEN, RESTART, STOP,
        ],
        |rig| {
            open_form(rig, Some(true));
            let cancel = rig.bounds("create-cancel");
            rig.click(cancel.center());
            create(rig, failed);
            rig.point(gpui_kit::point(px(1.), px(1.)));
        },
    ),
    scene(
        &[CREATE, "Icons", "List", TILE, TERMINAL, OPEN, RESTART, STOP],
        |rig| {
            create(rig, Creations::default);
            look(rig, "show-tiles");
        },
    ),
];

const fn scene(controls: &'static [&'static str], prepare: fn(&mut Rig)) -> Scene {
    Scene {
        page: "default",
        controls,
        update: listed,
        prepare,
        find,
    }
}

/// The same with six instances.
const fn row(controls: &'static [&'static str], prepare: fn(&mut Rig)) -> Scene {
    Scene {
        update: several,
        ..scene(controls, prepare)
    }
}

fn several() -> observation::Update {
    let names = ["a", "b", "web", "x", "y", "z"];
    let mut roster = observation::Roster::default();
    roster.complete(
        names
            .map(|name| observation::Instance {
                project: "default".into(),
                name: format!("sample-{name}"),
                kind: "container".into(),
                status: "Running".into(),
                image: None,
            })
            .into(),
    );
    observation::Update {
        instances: Some(roster.snapshot()),
        ..listed()
    }
}

fn go_to(rig: &mut Rig, index: usize) {
    look(rig, "show-tiles");
    while !rig.focused().ends_with(", Container, Running") {
        rig.key("tab");
    }
    rig.key("home");
    for _ in 0..index {
        rig.key("right");
    }
}

/// The focus stays there without the selection.
fn only_focus(rig: &mut Rig, index: usize) {
    go_to(rig, index);
    rig.key("escape");
    rig.exposed();
}

/// The listed instance, open with a process that has hidden values.
fn opened() -> observation::Update {
    let mut roster = observation::Roster::default();
    roster.complete(sample::instance_rows());
    let key = ("default".into(), "sample-web".into());
    observation::Update {
        instances: Some(roster.snapshot()),
        opened: Some(sample::opened(sample::Scene::Live, &key)),
        ..sample::sample(sample::Scenario::Healthy)
    }
}

fn reach(rig: &mut Rig, name: &str) {
    for _ in 0..20 {
        if rig.focused() == name {
            return;
        }
        rig.key("tab");
    }
    panic!("Tab does not reach {name}");
}

/// The page keeps its look from one scene to the next.
fn look(rig: &mut Rig, control: &'static str) {
    let control = rig.bounds(control);
    rig.click(control.center());
    // Nothing is hovered.
    rig.point(gpui_kit::point(px(1.), px(1.)));
}

fn select(rig: &mut Rig) {
    look(rig, "show-tiles");
    reach(rig, TILE);
    rig.key("right");
}

fn act(rig: &mut Rig, actions: fn() -> Actions) {
    rig.both(|views, w, cx| {
        let workspace = &views.workspace;
        workspace.update(cx, |view, cx| view.receive_actions(actions(), w, cx));
    });
}

/// Choose **Stop** and get the answer.
fn ask(rig: &mut Rig) {
    let stop = rig.bounds("action-stop");
    rig.click(stop.center());
    act(rig, || Actions {
        ask: Some(Ask {
            id: 1,
            key: key(),
            action: Action::Stop,
            state: AskState::Ready(subject()),
            subject: None,
        }),
        run: None,
    });
    rig.point(gpui_kit::point(px(1.), px(1.)));
}

/// The instance did not stop in time.
fn late(rig: &mut Rig) {
    act(rig, || Actions {
        ask: None,
        run: Some(Run {
            key: key(),
            action: Action::Stop,
            subject: subject(),
            left: false,
            elsewhere: false,
            outcome: Some(Outcome::OutOfTime { force: true }),
        }),
    });
}

fn key() -> observation::InstanceKey {
    ("default".into(), "sample-web".into())
}

fn subject() -> Subject {
    Subject {
        kind: "container".into(),
        status: "Running".into(),
        created: std::time::UNIX_EPOCH,
        uuid: None,
        temporary: false,
        saved_memory: false,
    }
}

/// As the owner does: open the instance, then select a process.
fn open_instance(rig: &mut Rig) {
    act(rig, Actions::default);
    rig.receive(opened);
    look(rig, "show-tiles");
    reach(rig, TILE);
    rig.key("enter");
    rig.receive(opened);
    reach(rig, "Processes");
    rig.key("down");
    rig.key("down");
}

/// The ring of a tile follows its plinth.
pub const TILES: Shaped = (&[TILE, FIRST, LAST], outline);

/// How far the line may be from the color of the focus. The shadow of the
/// plinth lies on its front.
const SHADED: f64 = 1.4;

/// Measures the ring of a tile in a frame. Then it checks that the same frame
/// with a fault in it does not pass.
fn outline(rig: &mut Rig, name: &str, frame: &Frame, color: u32) -> Result<f64, String> {
    let tile = rig.bounds(match name {
        TILE => "tile-default/sample-web",
        FIRST => "tile-default/sample-a",
        LAST => "tile-default/sample-y",
        _ => return Err("this is no tile".into()),
    });
    // From the middle of the plinth to the middle of a pixel.
    let middle = tile.origin + gpui_kit::point(px(94.), px(102.));
    let seen = |x: f32, y: f32| {
        let half = 0.5 / ring::SCALE;
        let place = middle + gpui_kit::point(px(x - half), px(y - half));
        let pixel = Bounds::new(place, size(px(2. * half), px(2. * half)));
        frame.within(pixel).next().unwrap()
    };
    let lowest = follow(seen, color)?;

    let page = seen(-92., -60.);
    let near = |x: f32, y: f32, to: [f32; 2]| (x - to[0]).hypot(y - to[1]) < 1.;
    // On a straight edge, on the front corner and behind the plinth.
    for gap in [[-51., 27.1], [0., 49.], [72., -16.]] {
        let broken = |x, y| if near(x, y, gap) { page } else { seen(x, y) };
        fails(follow(broken, color), "the outline is", "a gap");
    }
    // Where a tile of 178 px or the part that scrolls would end.
    let cuts: [fn(f32, f32) -> bool; 4] = [
        |x, _| x < -89.,
        |x, _| x > 89.,
        |_, y| y > 48.,
        |_, y| y < -20.,
    ];
    for cut in cuts {
        let broken = |x, y| if cut(x, y) { page } else { seen(x, y) };
        fails(follow(broken, color), "the outline is", "a side cut off");
    }
    let grays = || (0..=255).map(|v| v * 0x010101);
    let ratio = |gray: &u32| ring::contrast(*gray, color);
    let other = grays().find(|gray| (1.5..2.).contains(&ratio(gray)));
    let broken = |x, y| match seen(x, y) {
        c if ring::contrast(c, color) <= SHADED => other.unwrap(),
        c => c,
    };
    fails(follow(broken, color), "the outline is", "another color");
    let faint = grays().find(|gray| (2.8..3.).contains(&ratio(gray)));
    let broken = |x, y| match seen(x, y) {
        c if ring::contrast(c, color) > SHADED => faint.unwrap(),
        c => c,
    };
    fails(follow(broken, color), "beside", "too little contrast");
    Ok(lowest)
}

fn fails(result: Result<f64, String>, reason: &str, fault: &str) {
    let found = result.expect_err(fault);
    assert!(found.contains(reason), "{fault}: {found}");
}

/// Follows the outline of the plinth, 1.4 times as large, and the colors at
/// both sides of it. The instance stands in front of some of the back, which is
/// left out. Gives the lowest contrast, or what is wrong.
fn follow(seen: impl Fn(f32, f32) -> u32, color: u32) -> Result<f64, String> {
    const STEPS: usize = 160;
    // A point, and the way out from there, square to the line.
    let bend = |from: [f32; 2], tip: [f32; 2], to: [f32; 2], t: f32| {
        let back = 1. - t;
        let at = |i: usize| back * back * from[i] + 2. * back * t * tip[i] + t * t * to[i];
        let along = |i: usize| back * (tip[i] - from[i]) + t * (to[i] - tip[i]);
        let length = along(0).hypot(along(1));
        ([at(0), at(1)], [-along(1) / length, along(0) / length])
    };
    let (front, side) = ([13.9, 31.3], [58.9, 7.4]);
    let mut lowest = f64::MAX;
    for step in 0..=STEPS {
        let t = step as f32 / STEPS as f32;
        let edge = [0, 1].map(|i| front[i] + (side[i] - front[i]) * t);
        for ([x, y], [right, down]) in [
            bend([-13.9, 31.3], [0., 38.7], front, t),
            (edge, [0.469, 0.883]),
            ([edge[0], -edge[1]], [0.469, -0.883]),
            bend(side, [72.8, 0.], [58.9, -7.4], t),
        ] {
            let [x, y] = [x * 1.4, y * 1.4];
            if y < 0. && x < 58. {
                continue;
            }
            for flip in [1., -1.] {
                let at = |by: f32| seen((x + right * by) * flip, y + down * by);
                let place = format!("{:.0}, {y:.0}", x * flip);
                let line = at(0.);
                if ring::contrast(line, color) > SHADED {
                    return Err(format!("the outline is {line:06x} at {place}"));
                }
                for other in [at(-2.), at(2.5)] {
                    let ratio = ring::contrast(line, other);
                    if ratio < 3. {
                        return Err(format!("{ratio:.2} beside {other:06x} at {place}"));
                    }
                    lowest = lowest.min(ratio);
                }
            }
        }
    }
    Ok(lowest)
}

fn offer_form(rig: &mut Rig) {
    rig.both(|views, _, cx| {
        views.workspace.update(cx, |view, cx| {
            view.offer_creation(|| 1, || {}, || {}, |_, _| {}, cx);
        });
    });
}

fn create(rig: &mut Rig, state: fn() -> Creations) {
    rig.both(|views, w, cx| {
        let workspace = &views.workspace;
        workspace.update(cx, |view, cx| view.receive_creations(state(), w, cx));
    });
}

/// The form with what Macus says about itself, `None` if it cannot be read.
fn answered(machines: Option<bool>) -> Creations {
    let mut state = Creations::default();
    state.open(1);
    state.checked(machines.map(|machines| Facts {
        machines,
        defaults: Defaults {
            root_disk: true,
            ..Default::default()
        },
        free: 24 << 30,
    }));
    state
}

fn open_form(rig: &mut Rig, machines: Option<bool>) {
    look(rig, "create-instance");
    create(
        rig,
        match machines {
            Some(_) => || answered(Some(true)),
            None => || answered(None),
        },
    );
}

fn failed() -> Creations {
    let mut state = answered(Some(true));
    let order = Order {
        name: InstanceName::new("debian").unwrap(),
        kind: InstanceKind::Container,
        image: Image::Debian,
    };
    assert!(state.send(1, order, &listed().instances.unwrap()));
    state.advance(CreationStage::Creating);
    state.finish(CreationOutcome::NotCreated(None));
    state.close();
    state
}

fn find(rig: &mut Rig, name: &str, _: u32) -> Option<(Bounds<Pixels>, Ring)> {
    // The main button has its ring around it. Only a confirmation has one.
    if name == STOP && rig.screen.debug_bounds("action-confirm").is_some() {
        return Some((rig.bounds("action-confirm").dilate(px(4.)), own([12.; 4])));
    }
    if let Some(found) = find_in_form(rig, name) {
        return Some(found);
    }
    // On the page of an instance they are in the title bar.
    let ring = match rig.screen.debug_bounds("back") {
        Some(_) => own([15.; 4]),
        None => own([8.; 4]),
    };
    Some(match name {
        "Instances table" => (rig.bounds("instances"), own([8.; 4])),
        "Icons" => (rig.bounds("show-tiles"), own([15.; 4])),
        "List" => (rig.bounds("show-list"), own([15.; 4])),
        TERMINAL => (rig.bounds("open-terminal"), own([8.; 4])),
        OPEN => (rig.bounds("open-instance"), own([8.; 4])),
        RESTART => (rig.bounds("action-restart"), ring),
        STOP => (rig.bounds("action-stop"), ring),
        FORCE => (rig.bounds("action-force"), own([8.; 4])),
        DISMISS => (rig.bounds("action-dismiss"), own([8.; 4])),
        "Cancel" => (rig.bounds("action-cancel"), own([8.; 4])),
        CREATE => (rig.bounds("create-instance"), own([16.; 4])),
        BACK => (rig.bounds("back"), own([16.; 4])),
        "Details" => (rig.bounds("tab-Details"), own([15.; 4])),
        "Terminal" => (rig.bounds("tab-Terminal"), own([15.; 4])),
        "User" => (rig.bounds("shell-user"), BORDER),
        OPEN_SHELL => (rig.bounds("open-shell"), own([8.; 4])),
        "Processes" => (rig.bounds("processes"), own([8.; 4])),
        "Show hidden values" => (rig.bounds("hidden-values"), own([8.; 4])),
        // Its name holds the command line.
        COMMAND => (rig.bounds("process-command"), own([8.; 4])),
        _ => return None,
    })
}

/// The form, and the line about what became of it.
fn find_in_form(rig: &mut Rig, name: &str) -> Option<(Bounds<Pixels>, Ring)> {
    Some(match name {
        AGAIN => (rig.bounds("creation-again"), BORDER),
        DISMISS if rig.screen.debug_bounds("creation-dismiss").is_some() => {
            (rig.bounds("creation-dismiss"), BORDER)
        }
        _ if rig.screen.debug_bounds("create-page").is_none() => return None,
        "Name" => (rig.bounds("create-name"), BORDER),
        "Container" => (rig.bounds("create-container"), CHOICE),
        "Debian 13" => (rig.bounds("create-Debian 13"), CHOICE),
        "Check again" => (rig.bounds("create-check"), own([8.; 4])),
        "Cancel" => (rig.bounds("create-cancel"), own([8.; 4])),
        // The main button has its ring around it.
        SEND | UNREAD => (rig.bounds("create-send").dilate(px(4.)), own([12.; 4])),
        _ => return None,
    })
}
