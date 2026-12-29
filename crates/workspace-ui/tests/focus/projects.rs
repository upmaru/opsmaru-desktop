//! The page of a project, and an instance that is open on it.
use super::*;
use observation::{
    Action, Actions, Ask, AskState, CreationOutcome, CreationStage, Creations, Defaults, Facts,
    Image, InstanceKind, InstanceName, Order, Outcome, Run, Subject,
};

const COMMAND: &str = "Command line: sample-web --port 8080 --password hidden value";

/// The tile of the only instance.
const TILE: &str = "sample-web, Container, Running";

/// The buttons of its details, and those of a confirmation there.
const TERMINAL: &str = "Open terminal of sample-web in project default";
const OPEN: &str = "Open sample-web in project default";
const RESTART: &str = "Restart sample-web in project default";
const STOP: &str = "Stop sample-web in project default";
const FORCE: &str = "Force stop sample-web in project default";
const DISMISS: &str = "Dismiss this result";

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
            "Processes tab",
            "Processes",
            "Show hidden values",
            COMMAND,
        ],
        open_instance,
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
    // Kit draws those on the page of an instance.
    let ring = match rig.screen.debug_bounds("back") {
        Some(_) => BORDER,
        None => own([8.; 4]),
    };
    Some(match name {
        "Instances table" => (rig.bounds("instances"), own([8.; 4])),
        "Icons" => (rig.bounds("show-tiles"), own([15.; 4])),
        "List" => (rig.bounds("show-list"), own([15.; 4])),
        TILE => (rig.bounds("tile-default/sample-web"), own([14.; 4])),
        TERMINAL => (rig.bounds("open-terminal"), own([8.; 4])),
        OPEN => (rig.bounds("open-instance"), own([8.; 4])),
        RESTART => (rig.bounds("action-restart"), ring),
        STOP => (rig.bounds("action-stop"), ring),
        FORCE => (rig.bounds("action-force"), own([8.; 4])),
        DISMISS => (rig.bounds("action-dismiss"), own([8.; 4])),
        "Cancel" => (rig.bounds("action-cancel"), own([8.; 4])),
        CREATE => (rig.bounds("create-instance"), own([16.; 4])),
        BACK => (rig.bounds("back"), own([16.; 4])),
        "Processes tab" => (rig.bounds("tab-Processes"), own([8.; 4])),
        "Processes" => (rig.bounds("processes"), own([8.; 4])),
        "Show hidden values" => (rig.bounds("hidden-values"), BORDER),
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
