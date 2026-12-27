//! Now, with **Connect an agent** in its bar.
use super::*;

const BAR: &str = "Connect an agent";
const AGENT: &str = "Claude Code in the list";

pub const SCENES: &[Scene] = &[
    scene(&[BAR, "sample-web, default, Running", AGENT], listed),
    scene(&[BAR, "Connect to workloads", AGENT], unconnected),
    scene(&[BAR, "Try Again", AGENT], offline),
];

const fn scene(controls: &'static [&'static str], update: Sample) -> Scene {
    Scene {
        page: "Now",
        controls,
        update,
        prepare: |_| (),
        find,
    }
}

fn unconnected() -> observation::Update {
    observation::Update {
        instances: Some(Default::default()),
        ..sample::sample(sample::Scenario::Healthy)
    }
}

/// The connection was lost, and nothing is known.
fn offline() -> observation::Update {
    sample::sample(sample::Scenario::Offline)
}

fn find(rig: &mut Rig, name: &str, _: u32) -> Option<(Bounds<Pixels>, Ring)> {
    // The main button has the ring around it.
    let mut main = |id| (rig.bounds(id).dilate(px(4.)), own([12.; 4]));
    Some(match name {
        "Connect to workloads" => main("connect-workloads"),
        "Try Again" => main("try-again"),
        BAR => (rig.bounds("connect-agent"), own([16.; 4])),
        "sample-web, default, Running" => (rig.bounds("row-default/sample-web"), own([10.; 4])),
        AGENT => (rig.bounds("row-agent-0"), own([10.; 4])),
        _ => return None,
    })
}
