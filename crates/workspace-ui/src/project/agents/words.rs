//! What the page says about a project of agents, as data.
use super::*;

pub(super) const NOBODY: &str = "No agent has this project";
pub(super) const ADD: &str = "Add an agent…";
pub(super) const OTHERS: &str = "Your other agents don’t see this project";
pub(super) const APPROVAL: &str = "Macus asks you for every container";
pub(super) const MAY_USE: &str =
    "Memory and disk are what the containers may use, not what they use now.";
pub(super) const OWN: [&str; 2] = [
    "You made this project",
    "Macus did not make it, so it has no repository here. Only a command closes it.",
];
pub(super) const OLD: [&str; 2] = [
    "These limits may be old",
    "The project changed after they were read.",
];
pub(super) const LAST: [&str; 2] = [
    "Last known values",
    "Macus isn’t answering, so nothing can be changed here now.",
];
/// Macus answers again, but what is here was read before.
pub(super) const RETURNED: [&str; 2] = [
    "Last known values",
    "Macus answers again. Read the project before you change it.",
];
/// The page dropped them while the window was hidden, or never had them.
pub(super) const UNREAD: [&str; 2] = [
    "Details not read",
    "Read the project to see its repository and limits.",
];
/// Macus did not confirm a change.
pub(super) fn unsure(change: Change) -> [&'static str; 2] {
    let title = match change {
        Change::Close => "Not known if it was closed",
        _ => "Not known if it was changed",
    };
    [
        title,
        "Macus didn’t confirm it. Read the project before you change it.",
    ]
}
pub(super) const WAITS: &str = "Waiting for you";
pub(super) const GONE: &str = "This project is gone from Incus";
const AGAIN: &str = "Macus does not make it again by itself. This command makes it again, empty:";
const NO_COMMAND: &str = "Macus does not make it again by itself.";

/// Why the project is not there, before the command if there is one.
pub(super) fn gone(command: Option<&str>) -> &'static str {
    match command {
        Some(_) => AGAIN,
        None => NO_COMMAND,
    }
}

/// Such as 3 GiB or 1.5 GiB. Less than that is in whole MiB, rounded up.
pub(in crate::project) fn size(bytes: u64) -> String {
    match gib(bytes) {
        Some(gib) => format!("{gib} GiB"),
        None => format!("{} MiB", bytes.div_ceil(1 << 20)),
    }
}

/// The number of GiB, if one decimal says it exactly.
fn gib(bytes: u64) -> Option<String> {
    const GIB: u128 = 1 << 30;
    let tenths = u128::from(bytes) * 10;
    if u128::from(bytes) < GIB || !tenths.is_multiple_of(GIB) {
        return None;
    }
    let tenths = tenths / GIB;
    Some(match tenths % 10 {
        0 => (tenths / 10).to_string(),
        rest => format!("{}.{rest}", tenths / 10),
    })
}

/// What an agent can do in the project, and what is normal for it there.
pub(super) fn member(member: &Member, project: &AgentProject) -> String {
    if project.gone {
        return "Can’t work here until the project is there again.".into();
    }
    let can = match member.access {
        None => "Its access is not confirmed yet.",
        Some(Access::LookOnly) => "Can only look.",
        Some(Access::Changes) => "Can ask for containers.",
    };
    match &member.normal {
        Some(normal) => {
            let each = normal.each;
            let cpus = match each.cpus {
                1 => "1 CPU".to_owned(),
                cpus => format!("{cpus} CPUs"),
            };
            let (memory, disk) = (size(each.memory), size(each.disk));
            format!("{can} Normal: {cpus}, {memory} of memory, {disk} of disk.")
        }
        None if member.access == Some(Access::Changes) && project.is_read() => {
            format!("{can} No normal yet.")
        }
        None => can.to_owned(),
    }
}

/// What the project is for: the field, the value and who says so.
pub(super) fn source(project: &AgentProject) -> [String; 3] {
    let missing = || instance::MISSING.to_owned();
    let Some((source, said)) = &project.source else {
        return ["Repository".into(), missing(), String::new()];
    };
    let (field, value) = match source {
        Source::Repository(address) => ("Repository", address),
        Source::Folder(name) => ("Folder", name),
    };
    let said = match said {
        Some(agent) => format!("{} says so", agent_name(*agent)),
        None => "You said so".into(),
    };
    [field.into(), visible(value), said]
}

/// What waits, in place of the names that agents want. Those are not known
/// before the owner opens the card.
pub(super) fn wanted(count: u64) -> String {
    match count {
        1 => "New container".into(),
        count => format!("{count} new containers"),
    }
}

/// Why they are not among the instances.
pub(super) fn not_made(count: u64) -> &'static str {
    match count {
        1 => "An agent asks for this container. It is not made yet.",
        _ => "There is a request for each of these containers. They are not made yet.",
    }
}

/// The containers that wait, for a screen reader. They must not sound like
/// some that are there.
pub(super) fn waiting(count: u64, past: bool) -> String {
    let past = if past { ", last known" } else { "" };
    format!("{}. {WAITS}{past}. {}", wanted(count), not_made(count))
}

/// Such as 2, and 1 waiting. What waits is known before the rest.
pub(super) fn containers(project: &AgentProject) -> String {
    let there = match project.uses.map(|uses| uses.containers) {
        None => instance::MISSING.to_owned(),
        Some(0) => "None".into(),
        Some(count) => count.to_string(),
    };
    match (project.waiting, project.uses) {
        (0, _) => there,
        (waiting, None) => format!("Not known, and {waiting} waiting"),
        (waiting, _) => format!("{there}, and {waiting} waiting"),
    }
}

/// What the containers may use, beside the total of the normal, and how much
/// of it that is.
pub(super) fn amount(
    uses: Option<Use>,
    of: impl Fn(Use) -> Option<u64>,
    total: Option<u64>,
) -> (String, Option<f32>) {
    let Some(uses) = uses else {
        return (instance::MISSING.into(), None);
    };
    let Some(used) = of(uses) else {
        return ("Not known, because a container has no limit".into(), None);
    };
    let Some(total) = total else {
        let used = match used {
            0 => "None".into(),
            used => size(used),
        };
        return (used, None);
    };
    let share = match total {
        0 => f32::from(u8::from(used > 0)),
        total => used as f32 / total as f32,
    };
    // The unit stands once if both have the same.
    let used_here = match (used, gib(used), gib(total)) {
        (0, _, Some(_)) => "0".into(),
        (_, Some(used), Some(_)) => used,
        _ => size(used),
    };
    let more = if used > total {
        ", more than normal"
    } else {
        ""
    };
    (format!("{used_here} of {}{more}", size(total)), Some(share))
}
