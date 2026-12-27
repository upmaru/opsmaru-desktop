//! The page of a project, and an instance that is open on it.
use super::*;

const COMMAND: &str = "Command line: sample-web --port 8080 --password hidden value";

pub const SCENES: &[Scene] = &[
    scene(&["Instances table"], |_| ()),
    scene(
        &["Open sample-web in project default", "Instances table"],
        select_instance,
    ),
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

/// As the owner does: select the row and open it, then select a process.
fn select_instance(rig: &mut Rig) {
    while rig.focused() != "Instances table" {
        rig.key("tab");
    }
    rig.key("down");
}

fn open_instance(rig: &mut Rig) {
    rig.receive(opened);
    select_instance(rig);
    for _ in 0..3 {
        rig.key("down");
    }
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
        "Open sample-web in project default" => (rig.bounds("open-instance"), BORDER),
        "Back to default" => (rig.bounds("back"), own([16.; 4])),
        "Processes" => (rig.bounds("processes"), own([8.; 4])),
        "Show hidden values" => (rig.bounds("hidden-values"), BORDER),
        // Its name holds the command line.
        COMMAND => (rig.bounds("process-command"), own([8.; 4])),
        _ => return None,
    })
}
