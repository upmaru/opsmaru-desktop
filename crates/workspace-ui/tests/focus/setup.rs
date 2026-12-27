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
            "Allow changes",
            "Try Again",
            "Remove Access",
            "Copy the command for Claude Code",
            "Done",
        ],
        &["ready-done"],
    ),
];

pub fn find(rig: &mut Rig, name: &str, _: u32) -> Option<(Bounds<Pixels>, Ring)> {
    Some(match name {
        "Connect to workloads" => (rig.bounds("connect-workloads"), own([8.; 4])),
        "Continue" => (rig.bounds("continue"), own([8.; 4])),
        "Not Now" => (rig.bounds("not-now"), BORDER),
        "Open Macus" | "Done" => (rig.bounds("ready-done"), own([8.; 4])),
        "Claude Code" => (rig.bounds("agent-0"), own([8.; 4])),
        "Allow changes" => (rig.bounds("allow-changes"), own([8.; 4])),
        "Codex" => (rig.bounds("agent-1"), own([8.; 4])),
        "Remove Access" => (rig.bounds("remove-access"), BORDER),
        "Try Again" => (rig.bounds("repeat-access"), BORDER),
        "Copy the command for Claude Code" => (rig.bounds("copy-command"), BORDER),
        _ => return None,
    })
}
