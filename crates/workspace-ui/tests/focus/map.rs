//! The map, its zoom buttons, and the card of an item.
use super::*;

const MAP: &str = "Map of agents";
const FIT: &str = "Fit the map, 100%";

pub const SCENES: &[Scene] = &[
    scene(&[MAP, "Zoom out", FIT, "Zoom in"], |_| ()),
    scene(
        &[MAP, "Open instance", "Zoom out", FIT, "Zoom in"],
        open_card,
    ),
];

const fn scene(controls: &'static [&'static str], prepare: fn(&mut Rig)) -> Scene {
    Scene {
        page: "Map",
        controls,
        update: listed,
        prepare,
        find,
    }
}

/// From the sidebar to the last item, which is the instance.
fn open_card(rig: &mut Rig) {
    while rig.focused() != MAP {
        rig.key("tab");
    }
    rig.key("end");
    rig.key("enter");
}

fn find(rig: &mut Rig, name: &str, _: u32) -> Option<(Bounds<Pixels>, Ring)> {
    Some(match name {
        // The ring goes around the item that the arrow keys have reached.
        MAP => (rig.bounds("map-ring"), own([18.; 4])),
        "Open instance" => (rig.bounds("map-open"), own([8.; 4])),
        "Zoom out" => (rig.bounds("map-zoom-out"), own([16.; 4])),
        FIT => (rig.bounds("map-fit"), own([16.; 4])),
        "Zoom in" => (rig.bounds("map-zoom-in"), own([16.; 4])),
        _ => return None,
    })
}
