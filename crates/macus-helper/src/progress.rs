//! The progress file of one setup, version 1. Macus describes it in
//! `docs/setup-progress.md`. Whatever this app does not know is ignored.
use crate::{plan, protocol::object};
use observation::{
    Message,
    setup::{Event, Phase, Progress, Run, StepState},
};
use serde_json::Value;
use std::time::{Duration, SystemTime};

/// What a progress file says, with the process that writes it. Whether that
/// process still runs is for the reader to find out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub run: Run,
    pub pid: i32,
    /// When the process started, in whole seconds since 1970.
    pub started_at: u64,
}

impl Record {
    /// `None` without a complete header of a version that this app knows.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut lines = bytes.split_inclusive(|b| *b == b'\n');
        let mut record = Self::header(complete(lines.next()?)?)?;
        for line in lines.filter_map(complete) {
            let Ok(line) = object(line) else { continue };
            if let Some(progress) = result(&line) {
                record.run.progress = progress;
                break;
            }
            if let Some(event) = event(&line) {
                record.run.record(event);
            }
        }
        Some(record)
    }

    fn header(line: &[u8]) -> Option<Self> {
        let header = object(line).ok()?;
        if header["setup"].as_u64()? != plan::VERSION {
            return None;
        }
        let id = header["run_id"].as_str().filter(|id| is_uuid(id))?;
        let pid = header["pid"].as_i64()?.try_into().ok()?;
        let started: jiff::Timestamp = header["started_at"].as_str()?.parse().ok()?;
        let started_at = started.as_second().try_into().ok()?;
        let started = SystemTime::UNIX_EPOCH + Duration::from_secs(started_at);
        (pid > 0).then(|| Self {
            run: Run::new(id.to_owned(), started),
            pid,
            started_at,
        })
    }
}

/// The last line can be half written.
fn complete(line: &[u8]) -> Option<&[u8]> {
    line.strip_suffix(b"\n")
}

fn is_uuid(id: &str) -> bool {
    id.len() == 36
        && id.char_indices().all(|(at, c)| match at {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        })
}

fn result(line: &Value) -> Option<Progress> {
    let message = || line["message"].as_str().and_then(Message::new);
    Some(match line["result"].as_str()? {
        "ready" => Progress::Ready,
        "interrupted" => Progress::Interrupted(message()),
        // Whatever else ends a run did not make it ready.
        _ => Progress::Failed(message()),
    })
}

fn event(line: &Value) -> Option<Event> {
    let detail = line["detail"].as_str();
    let state = match line["state"].as_str()? {
        "pending" => StepState::Pending,
        "active" => StepState::Active,
        "complete" if detail == Some("cached") => StepState::AlreadyDone,
        "complete" => StepState::Done,
        "skipped" => StepState::AlreadyDone,
        "failed" => StepState::Failed,
        _ => return None,
    };
    let bytes = line["completed_bytes"].as_u64();
    Some(Event {
        stage: plan::stage(line["stage"].as_str()?)?,
        state,
        elapsed: line["elapsed_seconds"].as_u64()?,
        bytes: bytes.zip(line["total_bytes"].as_u64()),
        phase: detail.and_then(phase),
    })
}

fn phase(detail: &str) -> Option<Phase> {
    Some(match detail {
        "image" => Phase::Image,
        "packages" => Phase::Packages,
        "storage" => Phase::Storage,
        "kernel_transition" => Phase::Restart,
        "incus" => Phase::Incus,
        "incus_recovery" => Phase::Recovery,
        _ => return None,
    })
}

#[cfg(test)]
#[path = "progress_tests.rs"]
mod tests;
