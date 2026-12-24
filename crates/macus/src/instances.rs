//! The `instances` topic's messages, as `MacusWeb.InstancesChannel` sends
//! them. The channel machine has already checked the contract version.
use observation::{Instance, InstanceKey, Outdated};
use serde_json::Value;

/// What one message does to the list.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Every instance. Replaces the list.
    Complete(Vec<Instance>),
    Upsert(Vec<Instance>),
    Remove(Vec<InstanceKey>),
    /// The server has no first list yet.
    Pending,
    /// The list held so far is not current.
    Outdated(Outdated),
    /// The topic was lost. It can be joined again on this connection.
    Lost,
}

/// Read the join reply (`None`) or a push. A missing or mistyped field gives
/// `None`: it is a contract this client does not support.
pub fn change(push: Option<&str>, data: &Value) -> Option<Change> {
    match push {
        None if data["pending"] == true => Some(Change::Pending),
        None if data.get("unavailable").is_some() => {
            Some(Change::Outdated(outdated(&data["unavailable"])?))
        }
        None => Some(Change::Complete(each(data, instance)?)),
        Some("unavailable") => Some(Change::Outdated(outdated(&data["reason"])?)),
        Some("remove") => Some(Change::Remove(each(data, key)?)),
        Some(_) => {
            let instances = each(data, instance)?;
            match data.get("complete") {
                None | Some(Value::Bool(false)) => Some(Change::Upsert(instances)),
                Some(Value::Bool(true)) => Some(Change::Complete(instances)),
                Some(_) => None,
            }
        }
    }
}

fn outdated(reason: &Value) -> Option<Outdated> {
    // The server can add reasons. All of them mean the list is not current.
    Some(match reason.as_str()? {
        "incus_closed" => Outdated::Closed,
        _ => Outdated::Unavailable,
    })
}

fn each<T>(data: &Value, read: fn(&Value) -> Option<T>) -> Option<Vec<T>> {
    data["instances"].as_array()?.iter().map(read).collect()
}

fn key(value: &Value) -> Option<InstanceKey> {
    let text = |field: &str| value[field].as_str().filter(|s| !s.is_empty());
    Some((text("project")?.to_owned(), text("name")?.to_owned()))
}

/// The server always sends these fields, as text or `null`.
fn optional(value: &Value, field: &str) -> Option<Option<String>> {
    match value.get(field)? {
        Value::Null => Some(None),
        value => Some(Some(value.as_str()?.to_owned())),
    }
}

fn instance(value: &Value) -> Option<Instance> {
    let (project, name) = key(value)?;
    Some(Instance {
        project,
        name,
        kind: value["type"].as_str()?.to_owned(),
        // `null` when Incus gave the server no status.
        status: optional(value, "status")?.unwrap_or_default(),
        image: optional(value, "image")?,
    })
}
