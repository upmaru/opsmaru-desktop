//! Version 1 of the owner protocol, as one line of JSON at a time. The rules
//! are in the owner contract that `tests/owner-v1/source.json` pins.
use crate::{Failure, Status};
use observation::Health;
use serde_json::{Map, Value};

pub(crate) const VERSION: u16 = 1;
/// Including the line feed.
pub(crate) const MAX_LINE: usize = 4_096;
/// The only request, and all that this client ever sends.
pub(crate) const WATCH: &[u8] = b"{\"type\":\"watch\"}\n";

/// The version in a greeting. Its other fields count only in a version this
/// client knows, because another one may not have them.
pub(crate) fn hello(line: &[u8]) -> Result<u16, Failure> {
    let hello = message(line, "hello")?;
    let version = hello
        .get("protocol")
        .and_then(Value::as_u64)
        .and_then(|v| u16::try_from(v).ok())
        .filter(|v| *v > 0)
        .ok_or(Failure::Malformed)?;
    if version != VERSION {
        return Ok(version);
    }
    let service = text(&hello, "service_version")?;
    let printable = service.bytes().all(|b| (b' '..=b'~').contains(&b));
    let capabilities = hello
        .get("capabilities")
        .and_then(Value::as_array)
        .ok_or(Failure::Malformed)?;
    if !(1..=64).contains(&service.len())
        || !printable
        || !capabilities.iter().all(Value::is_string)
        || !capabilities.iter().any(|c| c == "status")
    {
        return Err(Failure::Malformed);
    }
    Ok(version)
}

pub(crate) fn status(line: &[u8]) -> Result<Status, Failure> {
    let status = message(line, "status")?;
    let target = text(&status, "target")?;
    let allowed = |b: u8| b.is_ascii_alphanumeric() || b"._:-".contains(&b);
    if !(1..=128).contains(&target.len()) || !target.bytes().all(allowed) {
        return Err(Failure::Malformed);
    }
    let health = match text(&status, "health")? {
        "starting" => Health::Starting,
        "ready" => Health::Ready,
        "failed" => Health::Failed,
        _ => return Err(Failure::Malformed),
    };
    Ok(Status {
        target: target.into(),
        health,
    })
}

/// The object on this line, if it has the expected type. The service can send
/// an error in place of any message.
fn message(line: &[u8], expected: &str) -> Result<Map<String, Value>, Failure> {
    let Ok(Value::Object(message)) = serde_json::from_slice(line) else {
        return Err(Failure::Malformed);
    };
    match text(&message, "type")? {
        "error" if text(&message, "code")? == "refused" => Err(Failure::Refused),
        // `bad_request` too. The one request this client has is a valid one.
        kind if kind != expected => Err(Failure::Malformed),
        _ => Ok(message),
    }
}

fn text<'a>(message: &'a Map<String, Value>, field: &str) -> Result<&'a str, Failure> {
    message
        .get(field)
        .and_then(Value::as_str)
        .ok_or(Failure::Malformed)
}
