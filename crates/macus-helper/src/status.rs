//! The runtime status, for diagnostics.
use crate::Failure;
use serde_json::Value;

/// The part of `runtime status --json` that may be copied. Anything else that
/// it holds stays out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub(crate) state: String,
    /// As it came, so it can hold secrets. Diagnostics replace them.
    pub(crate) error: Option<String>,
    pub(crate) server_ready: Option<bool>,
    pub(crate) runtime_ready: Option<bool>,
    pub(crate) upgrade_available: Option<bool>,
    pub(crate) uptime: Option<u64>,
}

impl Status {
    pub(crate) fn decode(body: &Value) -> Result<Self, Failure> {
        let word = |text: &&str| {
            (1..=40).contains(&text.len())
                && text.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        };
        let state = body["state"].as_str().filter(word);
        if body["api_version"] != 1 {
            return Err(Failure::Protocol);
        }
        Ok(Self {
            state: state.ok_or(Failure::Protocol)?.to_owned(),
            error: body["last_error"].as_str().map(str::to_owned),
            server_ready: body["server_ready"].as_bool(),
            runtime_ready: body["runtime_ready"].as_bool(),
            upgrade_available: body["upgrade_available"].as_bool(),
            uptime: body["uptime_seconds"].as_u64(),
        })
    }
}
