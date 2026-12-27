//! The requests recorded on this Mac.
use super::*;

pub const SCENES: &[Scene] = &[Scene {
    page: "History",
    controls: &["Filter requests", "Requests"],
    update,
    prepare: |_| (),
    find,
}];

pub fn update() -> observation::Update {
    observation::Update {
        instances: listed().instances,
        access: Some(observation::Access {
            source: observation::AccessSource::Live,
            ..sample::history(40)
        }),
        ..sample::sample(sample::Scenario::Healthy)
    }
}

fn find(rig: &mut Rig, name: &str, focus: u32) -> Option<(Bounds<Pixels>, Ring)> {
    Some(match name {
        "Requests" => (rig.bounds("requests-ring"), own([8.; 4])),
        "Filter requests" => (rig.focused_border(focus), own([16.; 4])),
        _ => return None,
    })
}
