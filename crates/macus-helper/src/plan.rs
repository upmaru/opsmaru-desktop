//! The start plan, version 1. Macus describes it in `docs/setup-progress.md`.
//! Additional fields and stages are ignored. A change that breaks a reader
//! gets a new version, which is refused here.
use crate::Failure;
use observation::setup::{Plan, Stage};
use serde_json::Value;

pub(crate) const VERSION: u64 = 1;

/// The stage with Macus's name for it. `None` for one that this app does not
/// show: `client_setup`, which it leaves out, and any that it does not know.
pub(crate) fn stage(name: &str) -> Option<Stage> {
    Some(match name {
        "preflight" => Stage::Checks,
        "acquisition" => Stage::Download,
        "verification" => Stage::Verification,
        "preparation" => Stage::Preparation,
        "service_activation" => Stage::Services,
        "runtime_creation" => Stage::Machine,
        "provisioning" => Stage::FirstBoot,
        "readiness" => Stage::Readiness,
        _ => return None,
    })
}

/// `folder` is the state directory of the reply, which the caller has checked.
pub(crate) fn decode(body: &Value, folder: &str) -> Result<Plan, Failure> {
    read(body, folder).ok_or(Failure::Protocol)
}

fn read(body: &Value, folder: &str) -> Option<Plan> {
    if body["plan"].as_u64()? != VERSION {
        return None;
    }
    let existing = match body["runtime"].as_str()? {
        "absent" => false,
        "existing" => true,
        _ => return None,
    };
    let appliance = &body["appliance"];
    let cached = appliance["cached"].as_bool()?;
    let bytes = appliance["download_bytes"].as_u64()?;
    let download = match appliance["download_required"].as_bool()? {
        true if bytes > 0 && !cached && !existing => Some(bytes),
        false if bytes == 0 && (cached || existing) => None,
        _ => return None,
    };
    let mut stages = Vec::new();
    let mut skipped = Vec::new();
    for entry in body["stages"].as_array()? {
        let skip = entry["skip"].as_bool()?;
        let Some(stage) = stage(entry["stage"].as_str()?) else {
            continue;
        };
        stages.push(stage);
        if skip {
            skipped.push(stage);
        }
    }
    let configuration = &body["configuration"];
    let positive = |name: &str| configuration[name].as_u64().filter(|n| *n > 0);
    let plan = Plan {
        folder: folder.to_owned(),
        existing,
        download,
        processors: positive("cpu_count")?.try_into().ok()?,
        memory_mib: positive("memory_mib")?,
        disk_gib: positive("data_disk_gib")?,
        skipped,
    };
    (stages == Stage::ALL).then_some(plan)
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
