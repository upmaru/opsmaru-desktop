//! The pages after setup, which take the whole window.
use super::*;

/// The scene of the review app, every control in it, and the buttons that lead
/// back to the pages.
type Step = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

pub const SCENES: &[Step] = &[
    (
        "ConnectNotConnected",
        &["Connect to workloads", "Not Now"],
        &["not-now"],
    ),
    (
        "ConnectConnected",
        &["Continue"],
        &["continue", "ready-done"],
    ),
    (
        "ReadyEarlierToken",
        &[
            "Claude Code",
            "Copy the command for Claude Code",
            "Try Again",
            "Remove Access",
            "Allow changes",
            "Done",
        ],
        &["ready-done"],
    ),
];

/// The ring of a primary button stands clear of its fill. That of **Copy** goes
/// around the command, because the focus color is too close to the dark box.
fn around(rig: &mut Rig, id: &'static str) -> (Bounds<Pixels>, Ring) {
    (rig.bounds(id).dilate(px(4.)), own([12.; 4]))
}

pub fn find(rig: &mut Rig, name: &str, _: u32) -> Option<(Bounds<Pixels>, Ring)> {
    let action = own([8.; 4]);
    Some(match name {
        "Connect to workloads" => around(rig, "connect-workloads"),
        "Continue" => around(rig, "continue"),
        "Not Now" => (rig.bounds("not-now"), action),
        "Open Macus" | "Done" => around(rig, "ready-done"),
        "Claude Code" => (rig.bounds("agent-0"), own([6.; 4])),
        "Allow changes" => (rig.bounds("allow-changes"), action),
        "Remove Access" => (rig.bounds("remove-access"), action),
        "Try Again" => (rig.bounds("repeat-access"), action),
        "Copy the command for Claude Code" => around(rig, "command-box"),
        _ => return None,
    })
}
