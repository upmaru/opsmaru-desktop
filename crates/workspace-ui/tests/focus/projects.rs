//! The page of a project, and an instance that is open on it.
use super::*;

const COMMAND: &str = "Command line: sample-web --port 8080 --password hidden value";

/// The tile of the only instance.
const TILE: &str = "sample-web, Container, Running";
const OPEN: &str = "Open sample-web in project default";

pub const SCENES: &[Scene] = &[
    scene(&["Icons", "List", TILE], |rig| look(rig, "show-tiles")),
    scene(&["Icons", "List", TILE, OPEN], |rig| {
        look(rig, "show-tiles");
        reach(rig, TILE);
        rig.key("right");
    }),
    scene(&["Icons", "List", "Instances table", OPEN], |rig| {
        look(rig, "show-list");
        reach(rig, "Instances table");
        rig.key("down");
    }),
    scene(
        &[
            "Back to default",
            "Processes",
            "Show hidden values",
            COMMAND,
        ],
        open_instance,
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

/// As the owner does: open the instance, then select a process.
fn open_instance(rig: &mut Rig) {
    rig.receive(opened);
    look(rig, "show-tiles");
    reach(rig, TILE);
    rig.key("enter");
    rig.receive(opened);
    rig.key("tab");
    rig.key("tab");
    rig.key("down");
    rig.key("down");
}

fn find(rig: &mut Rig, name: &str, _: u32) -> Option<(Bounds<Pixels>, Ring)> {
    Some(match name {
        "Instances table" => (rig.bounds("instances"), own([8.; 4])),
        "Icons" => (rig.bounds("show-tiles"), own([15.; 4])),
        "List" => (rig.bounds("show-list"), own([15.; 4])),
        TILE => (rig.bounds("tile-default/sample-web"), own([14.; 4])),
        OPEN => (rig.bounds("open-instance"), BORDER),
        "Back to default" => (rig.bounds("back"), own([16.; 4])),
        "Processes" => (rig.bounds("processes"), own([8.; 4])),
        "Show hidden values" => (rig.bounds("hidden-values"), BORDER),
        // Its name holds the command line.
        COMMAND => (rig.bounds("process-command"), own([8.; 4])),
        _ => return None,
    })
}
