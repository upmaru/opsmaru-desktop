//! The messages of one `instance:PROJECT:NAME` topic, as
//! `MacusWeb.InstanceChannel` sends them. The channel machine has already
//! checked the contract version. Nothing here keeps or prints a message.
use observation::{Address, Details, InstanceKey, Process, Reading, Report, Resources};
use serde_json::Value;

/// The topic of an instance, or `None` if the server refuses such names.
pub fn topic((project, name): &InstanceKey) -> Option<String> {
    let accepted = |name: &str| {
        (1..=255).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_graphic() && b != b'/')
    };
    (accepted(project) && accepted(name) && !name.contains(':'))
        .then(|| format!("instance:{project}:{name}"))
}

/// Read the join reply (`None`) or a push. A missing or mistyped field gives
/// `None`: it is a contract this client does not support.
pub fn report(push: Option<&str>, data: &Value) -> Option<Report> {
    match push {
        None if data["pending"] == true => Some(Report::Pending),
        None if data.get("unavailable").is_some() => reason(&data["unavailable"]),
        Some("unavailable") => reason(&data["reason"]),
        _ => Some(Report::Reading(reading(&data["snapshot"])?)),
    }
}

fn reason(reason: &Value) -> Option<Report> {
    Some(match reason.as_str()? {
        "not_running" => Report::NotRunning,
        "not_found" => Report::NotListed,
        "no_shell" => Report::NoShell,
        "agent_unavailable" => Report::AgentSilent,
        "incus_closed" => Report::Closed,
        "snapshot_too_large" => Report::TooLarge,
        // The server can add reasons. All of them mean that it does not read.
        _ => Report::Unavailable,
    })
}

fn reading(data: &Value) -> Option<Reading> {
    let resources = &data["resources"];
    Some(Reading::new(
        each(&data["processes"], process)?,
        data["process_count"].as_u64()?,
        each(&data["addresses"], address)?,
        Resources {
            cpus: optional(resources, "cpus", Value::as_u64)?,
            cpu_percent: optional(resources, "cpu_percent", Value::as_f64)?,
            memory_total: optional(resources, "memory_total", Value::as_u64)?,
            memory_available: optional(resources, "memory_available", Value::as_u64)?,
        },
    ))
}

fn process(value: &Value) -> Option<Process> {
    Some(Process {
        pid: value["pid"].as_u64()?,
        parent: value["ppid"].as_u64()?,
        name: text(&value["name"])?,
        state: text(&value["state"])?,
        started_at: optional(value, "started_at", Value::as_i64)?,
        cpu_seconds: value["cpu_s"].as_f64()?,
        memory: value["rss"].as_u64()?,
        details: Details::new(each(&value["args"], text)?, optional(value, "cwd", text)?),
    })
}

fn address(value: &Value) -> Option<Address> {
    Some(Address {
        address: text(&value["address"])?,
        // Only an IPv6 address has one.
        interface: match value.get("interface") {
            None => None,
            Some(interface) => Some(text(interface)?),
        },
    })
}

fn each<T>(value: &Value, read: fn(&Value) -> Option<T>) -> Option<Vec<T>> {
    value.as_array()?.iter().map(read).collect()
}

fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

/// The server always sends these fields, `null` when it does not know them.
fn optional<T>(value: &Value, field: &str, read: fn(&Value) -> Option<T>) -> Option<Option<T>> {
    match value.get(field)? {
        Value::Null => Some(None),
        value => Some(Some(read(value)?)),
    }
}
