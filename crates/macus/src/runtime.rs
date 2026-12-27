use observation::{Health, PROTOCOL, Snapshot};
use serde_json::Value;

/// The daemon can be ready while an upgrade closes Incus. Never carry
/// forward the previous resource reading for that phase. The last value says
/// whether a page should tell the owner about it, although Macus is ready.
pub fn snapshot(value: &Value, target: &str, access: bool) -> Option<(Snapshot, String, bool)> {
    let status = &value["status"];
    let state = status["state"].as_str()?;
    let health = match state {
        "ready" if status["ready"] == true => Health::Ready,
        "ready" | "starting" | "stopping" | "booting" => Health::Starting,
        "stopped" | "absent" | "not_running" => Health::Stopped,
        "failed" | "error" => Health::Failed,
        _ => return None,
    };
    let phase = status["phase"].as_str().unwrap_or(state);
    if phase.len() > 64
        || !phase
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_- ".contains(&b))
    {
        return None;
    }
    let upgrade = status["operation"] == "upgrade";
    let operation = if upgrade { "Upgrade" } else { "Runtime" };
    let incus = &value["incus"];
    let closed = status["incus_access"] != "open" || incus["state"] == "closed";
    let resources = if closed {
        "Instance access closed · Resources unavailable"
    } else if incus["state"] == "reading" {
        "Reading resources"
    } else if incus["state"] == "open" && !incus["resources"]["value"].is_null() {
        "Instance access open · Resources available"
    } else {
        "Resources unavailable"
    };
    Some((
        Snapshot {
            principal: "macus-local-cli".into(),
            target: target.to_owned(),
            protocol: PROTOCOL,
            health,
            access_history: access,
        },
        format!("{operation} · {} · {resources}", phase.replace('_', " ")),
        upgrade || closed,
    ))
}

#[test]
fn upgrade_closes_access_even_if_an_old_resource_value_is_present() {
    let frame = serde_json::json!({"status":{"state":"ready","ready":true,"operation":"upgrade","phase":"reading_inventory","incus_access":"closed"},"incus":{"state":"open","resources":{"value":12}}});
    let (status, detail, restricted) = snapshot(&frame, "https://localhost", false).unwrap();
    assert_eq!(status.health, Health::Ready);
    assert!(restricted);
    assert!(detail.contains("Upgrade · reading inventory"));
    assert!(detail.contains("Instance access closed · Resources unavailable"));
}
