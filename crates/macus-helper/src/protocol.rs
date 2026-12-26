//! Fixed requests and typed facts for the bundled Macus CLI. No helper-provided
//! command, path or credential escapes the decoder. Neither does its diagnostic
//! text, except the reason why setup cannot work, which is display text.
use crate::plan;
use observation::{Message, setup::Plan};
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};
use std::{
    ffi::OsString,
    fmt,
    path::{Component, Path, PathBuf},
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Capabilities,
    Setup,
    SetupWithoutClient,
    Remove,
    Recover,
    /// Read-only: which installation registered the default state's services.
    Inspect,
    /// Read-only: what setup would do for the default state.
    Plan,
}

impl Request {
    pub fn args(self) -> &'static [&'static str] {
        match self {
            Self::Capabilities => &["capabilities", "--json"],
            Self::Setup => &["start", "--json", "--progress", "plain"],
            Self::SetupWithoutClient => {
                &["start", "--without-client", "--json", "--progress", "plain"]
            }
            Self::Remove => &["services", "remove", "--json"],
            Self::Recover => &["services", "remove", "--stale", "--json"],
            Self::Inspect => &["services", "inspect", "--json"],
            Self::Plan => &["start", "--plan", "--json", "--without-client"],
        }
    }

    pub fn timeout(self) -> Duration {
        Duration::from_secs(match self {
            Self::Capabilities => 10,
            // Leave room for the helper to report its own 10-second timeout.
            Self::Inspect | Self::Plan => 15,
            Self::Setup | Self::SetupWithoutClient => 1800,
            Self::Remove | Self::Recover => 650,
        })
    }
}

/// The name of the token, and of the trust entry it creates.
const TOKEN_NAME: &str = "Macus.app";

/// Requests for the app's own enrollment token. Unlike [`Request`], they
/// target the state the app is observing, which need not be the default. They
/// change no service and never reach launchd.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    /// Write a token that only the certificate with this SHA-256 can redeem
    /// to a new file. The helper never prints it.
    Issue {
        fingerprint: String,
        output: PathBuf,
    },
    /// Withdraw a token that was not redeemed.
    Revoke { id: String },
}

impl Token {
    pub fn args(&self, state: &Path) -> Vec<OsString> {
        let mut args = vec!["--state-dir".into(), state.into()];
        args.extend(["server", "trust", "token"].map(OsString::from));
        match self {
            Self::Issue {
                fingerprint,
                output,
            } => {
                args.extend(["issue", "--name", TOKEN_NAME].map(OsString::from));
                args.extend(["--client-fingerprint", fingerprint].map(OsString::from));
                args.extend(["--expires-in", "5m", "--output"].map(OsString::from));
                args.push(output.into());
            }
            Self::Revoke { id } => args.extend(["revoke", id].map(OsString::from)),
        }
        args.push("--json".into());
        args
    }

    pub fn timeout(&self) -> Duration {
        Duration::from_secs(15)
    }

    /// Check every value before a child can receive it as an argument.
    pub(crate) fn is_valid(&self, state: &Path) -> bool {
        plain(state)
            && match self {
                Self::Issue {
                    fingerprint,
                    output,
                } => hex(fingerprint, 64) && plain(output),
                Self::Revoke { id } => hex(id, 16),
            }
    }

    /// Accept only a reply about exactly this request.
    pub fn decode(
        &self,
        state: &Path,
        exit: Option<i32>,
        stdout: &[u8],
        stderr: &[u8],
    ) -> Result<Outcome, Failure> {
        let body = reply(false, exit, stdout, stderr)?;
        let token = &body["trust_token"];
        let same =
            |value: &Value, path: &Path| value.as_str().is_some_and(|v| Path::new(v) == path);
        let id = token["id"].as_str().filter(|id| hex(id, 16));
        let id = id.ok_or(Failure::Protocol)?;
        let consistent = token["scope"] == "incus"
            && token["name"] == TOKEN_NAME
            && token.get("redeemed_at") == Some(&Value::Null)
            && !includes(&body, HOST)
            && !includes(&body, SETUP)
            && !includes(&body, INSPECTION)
            && !includes(&body, &["removed", "error"]);
        let matching = match self {
            Self::Issue {
                fingerprint,
                output,
            } => {
                token["client_fingerprint"] == *fingerprint
                    && token.get("revoked_at") == Some(&Value::Null)
                    && same(&token["output"], output)
                    && same(&token["state_directory"], state)
                    && body.get("already_revoked").is_none()
            }
            Self::Revoke { id: revoked } => {
                id == revoked
                    && token["revoked_at"].is_string()
                    && body["already_revoked"].is_boolean()
                    && same(&body["state_directory"], state)
            }
        };
        if !consistent || !matching {
            return Err(Failure::Protocol);
        }
        Ok(match self {
            Self::Issue { .. } => Outcome::Issued { id: id.to_owned() },
            Self::Revoke { .. } => Outcome::Revoked,
        })
    }
}

fn hex(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// An absolute path that means the same to the helper as to this app.
fn plain(path: &Path) -> bool {
    path.is_absolute()
        && path
            .to_str()
            .is_some_and(|text| !text.chars().any(char::is_control))
        && path
            .components()
            .all(|part| matches!(part, Component::RootDir | Component::Normal(_)))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Capabilities {
        supported: bool,
    },
    Setup {
        installed: bool,
    },
    SetupWithoutClient,
    Removed {
        removed: bool,
    },
    Installation(Installation),
    Plan(Plan),
    /// Setup cannot work here, for the reason that the helper gives.
    Impossible(Option<Message>),
    /// The token is in the requested file. The ID can revoke it.
    Issued {
        id: String,
    },
    Revoked,
}

/// A snapshot of the installation that registered the default state's
/// services. It never authorizes a change: removal and startup check again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Installation {
    /// Neither job nor saved registration exists.
    None,
    /// This app's bundled helper registered the services.
    Current,
    /// A Homebrew formula's `macus` registered them.
    Homebrew(Executable),
    /// Another existing copy or source install registered them.
    Other(Executable),
    /// A copy of the app that has since been moved or deleted registered them.
    MissingBundle(Executable),
}

/// The registered executable path, for display only. It came from the
/// helper's output: never run, link, log or compose a command from it.
#[derive(Clone, PartialEq, Eq)]
pub struct Executable(String);

impl Executable {
    const LIMIT: usize = 1024;

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn new(path: &str) -> Result<Self, Failure> {
        let parts = path.split('/').skip(1);
        let safe = path.len() <= Self::LIMIT
            && path.starts_with('/')
            && path.ends_with("/macus")
            && parts.clone().all(|p| !matches!(p, "" | "." | ".."))
            && !path.chars().any(|c| c.is_control() || invisible(c));
        safe.then(|| Self(path.to_owned())).ok_or(Failure::Protocol)
    }
}

// Keep the path out of logs and panic messages.
impl fmt::Debug for Executable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Executable(..)")
    }
}

/// Characters that display as nothing or reorder text, so a displayed path
/// could look like another one: the Unicode format category (Cf), line and
/// paragraph separators, and the other default-ignorable code points.
fn invisible(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{034F}' | '\u{0600}'..='\u{0605}' | '\u{061C}' | '\u{06DD}'
        | '\u{070F}' | '\u{0890}'..='\u{0891}' | '\u{08E2}' | '\u{115F}'..='\u{1160}'
        | '\u{17B4}'..='\u{17B5}' | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}'
        | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{3164}'
        | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFFB}'
        | '\u{110BD}' | '\u{110CD}' | '\u{13430}'..='\u{1343F}'
        | '\u{1BCA0}'..='\u{1BCA3}' | '\u{1D173}'..='\u{1D17A}'
        | '\u{E0000}'..='\u{E0FFF}')
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Protocol,
    Conflict,
    InvalidConfiguration,
    NotFound,
    Unavailable,
    Timeout,
    Io,
    InvalidRequest,
    Interrupted,
}

/// `helper` is the bundled executable that produced the reply. Inspection
/// checks the reported identity against it.
pub fn decode(
    request: Request,
    expected_state: &Path,
    helper: &Path,
    exit: Option<i32>,
    stdout: &[u8],
    stderr: &[u8],
) -> Result<Outcome, Failure> {
    let progress = matches!(request, Request::Setup | Request::SetupWithoutClient);
    let body = match reply(progress, exit, stdout, stderr) {
        // The owner needs to know why. Only the reason is passed on.
        Err(failure) if request == Request::Plan && !UNFIT.contains(&failure) => {
            let error = stderr.split(|b| *b == b'\n').rfind(|line| !line.is_empty());
            let error = object(error.unwrap_or_default())?;
            let message = error["error"]["message"].as_str().and_then(Message::new);
            return Ok(Outcome::Impossible(message));
        }
        body => body?,
    };
    let host = includes(&body, HOST);
    let setup = includes(&body, SETUP);
    let removal = body.get("removed").is_some();
    let inspection = includes(&body, INSPECTION);
    if includes(&body, &["error", "trust_token"])
        || (request != Request::Plan && includes(&body, PLAN))
    {
        return Err(Failure::Protocol);
    }
    if request == Request::Capabilities {
        if setup
            || removal
            || inspection
            || body.get("state_directory").is_some()
            || body["platform"] != "darwin"
            || body["architecture"] != "arm64"
            || body["virtualization"] != "apple-vz"
            || !body["nested_virtualization"].is_boolean()
            || !body["virtiofs"].is_boolean()
        {
            return Err(Failure::Protocol);
        }
        return Ok(Outcome::Capabilities {
            supported: body["supported"].as_bool().ok_or(Failure::Protocol)?,
        });
    }

    let state = body["state_directory"].as_str().ok_or(Failure::Protocol)?;
    if host || !expected_state.is_absolute() || expected_state.to_str() != Some(state) {
        return Err(Failure::Protocol);
    }
    match request {
        Request::Remove | Request::Recover if !setup && !inspection => Ok(Outcome::Removed {
            removed: body["removed"].as_bool().ok_or(Failure::Protocol)?,
        }),
        Request::Setup | Request::SetupWithoutClient if !removal && !inspection => {
            setup_result(request, &body, state)
        }
        Request::Inspect => installation(&body, helper).map(Outcome::Installation),
        Request::Plan if !setup && !removal && !inspection => {
            plan::decode(&body, state).map(Outcome::Plan)
        }
        _ => Err(Failure::Protocol),
    }
}

/// The only object a finished helper may answer with, or its failure.
fn reply(
    progress: bool,
    exit: Option<i32>,
    stdout: &[u8],
    stderr: &[u8],
) -> Result<Value, Failure> {
    let diagnostics = std::str::from_utf8(stderr).map_err(|_| Failure::Protocol)?;
    if exit != Some(0) {
        if !stdout.is_empty() {
            return Err(Failure::Protocol);
        }
        let mut lines = diagnostics.lines();
        let terminal = lines.next_back().ok_or(Failure::Protocol)?;
        check_progress(progress, lines)?;
        let body = object(terminal.as_bytes())?;
        return Err(error_code(exit, &body));
    }
    check_progress(progress, diagnostics.lines())?;
    object(stdout)
}

// Recognize mixed replies without rejecting additive fields from a newer helper.
const HOST: &[&str] = &[
    "platform",
    "architecture",
    "virtualization",
    "supported",
    "virtiofs",
    "nested_virtualization",
];
const SETUP: &[&str] = &[
    "ready",
    "connected",
    "installed",
    "remote",
    "incus",
    "client_setup",
    "next_commands",
];

const INSPECTION: &[&str] = &["installation", "executable"];
const PLAN: &[&str] = &["plan", "appliance", "stages"];

/// Failures that say something about the helper or the request, and nothing
/// about this Mac.
const UNFIT: &[Failure] = &[
    Failure::Protocol,
    Failure::InvalidRequest,
    Failure::Interrupted,
];

fn includes(body: &Value, keys: &[&str]) -> bool {
    keys.iter().any(|key| body.get(key).is_some())
}

fn check_progress(progress: bool, mut lines: std::str::Lines<'_>) -> Result<(), Failure> {
    // Plain setup progress may precede the final error line. Another JSON
    // envelope, even on the other stream, makes the result ambiguous.
    if lines.any(|line| !progress || line.trim_start().starts_with('{')) {
        return Err(Failure::Protocol);
    }
    Ok(())
}

fn error_code(exit: Option<i32>, body: &Value) -> Failure {
    let detail = &body["error"];
    if includes(body, HOST)
        || includes(body, SETUP)
        || includes(body, INSPECTION)
        || includes(body, PLAN)
        || includes(body, &["state_directory", "removed", "trust_token"])
        || !detail["message"].is_string()
    {
        return Failure::Protocol;
    }
    match (exit, detail["code"].as_str()) {
        (Some(1), Some("conflict")) => Failure::Conflict,
        (Some(1), Some("invalid_configuration")) => Failure::InvalidConfiguration,
        (Some(1), Some("not_found")) => Failure::NotFound,
        (Some(1), Some("unavailable")) => Failure::Unavailable,
        (Some(1), Some("timeout")) => Failure::Timeout,
        (Some(1), Some("io")) => Failure::Io,
        (Some(1 | 2), Some("invalid_request")) => Failure::InvalidRequest,
        (Some(130), Some("interrupted")) => Failure::Interrupted,
        _ => Failure::Protocol,
    }
}

fn setup_result(request: Request, body: &Value, state: &str) -> Result<Outcome, Failure> {
    let installed = body["installed"].as_bool().ok_or(Failure::Protocol)?;
    let commands = body["next_commands"].as_array().ok_or(Failure::Protocol)?;
    if body["ready"] != true
        || commands.is_empty()
        || !commands
            .iter()
            .all(|c| c.as_str().is_some_and(|s| !s.trim().is_empty()))
    {
        return Err(Failure::Protocol);
    }
    match request {
        Request::Setup
            if body["connected"] == true
                && body["remote"] == "macus"
                && body["incus"]
                    .as_str()
                    .is_some_and(|s| Path::new(s).is_absolute())
                && body.get("client_setup").is_none() =>
        {
            Ok(Outcome::Setup { installed })
        }
        Request::SetupWithoutClient
            if body["connected"] == false
                && !installed
                && body["client_setup"] == "skipped"
                && body.get("remote").is_none()
                && body.get("incus").is_none()
                && commands.iter().any(|c| {
                    // Match the product's state argument, including POSIX quoting
                    // for homes with spaces. Never interpret a shell expression.
                    let quoted = state.replace('\'', "'\"'\"'");
                    c == &format!("macus --state-dir {state} client setup")
                        || c == &format!("macus --state-dir '{quoted}' client setup")
                }) =>
        {
            Ok(Outcome::SetupWithoutClient)
        }
        _ => Err(Failure::Protocol),
    }
}

// Unlike the other replies, an inspection accepts no additional fields: its
// facts decide which installation an owner is sent to.
fn installation(body: &Value, helper: &Path) -> Result<Installation, Failure> {
    let fields = body.as_object().ok_or(Failure::Protocol)?;
    if fields.keys().any(|key| {
        !matches!(
            key.as_str(),
            "installation" | "executable" | "state_directory"
        )
    }) {
        return Err(Failure::Protocol);
    }
    let helper = helper.to_str().ok_or(Failure::Protocol)?;
    let executable = match body.get("executable") {
        None => None,
        Some(path) => Some(Executable::new(path.as_str().ok_or(Failure::Protocol)?)?),
    };
    // Mirror the helper's own classification so a reply cannot claim a kind
    // its path contradicts.
    let with = |test: fn(&str, &str) -> bool| {
        executable
            .as_ref()
            .is_some_and(|path| test(path.as_str(), helper))
    };
    let current = with(|path, helper| path == helper);
    let formula = with(|path, _| homebrew(path));
    let app = with(|path, _| path.ends_with(".app/Contents/Helpers/macus"));
    match (body["installation"].as_str(), executable) {
        (Some("none"), None) => Ok(Installation::None),
        (Some("current"), Some(_)) if current => Ok(Installation::Current),
        (Some("homebrew"), Some(path)) if !current && formula => Ok(Installation::Homebrew(path)),
        (Some("other"), Some(path)) if !current && !formula => Ok(Installation::Other(path)),
        (Some("missing_bundle"), Some(path)) if !current && app => {
            Ok(Installation::MissingBundle(path))
        }
        _ => Err(Failure::Protocol),
    }
}

fn homebrew(path: &str) -> bool {
    let parts = path.split('/').collect::<Vec<_>>();
    path.ends_with("/opt/macus/bin/macus")
        || (parts.len() >= 6
            && parts[parts.len() - 5..parts.len() - 3] == ["Cellar", "macus"]
            && path.ends_with("/bin/macus"))
}

// serde_json::Value normally keeps the last occurrence of a key. Reject
// duplicates at every depth, including inside the error object and extensions.
pub(crate) fn object(bytes: &[u8]) -> Result<Value, Failure> {
    let Unique(value) = serde_json::from_slice(bytes).map_err(|_| Failure::Protocol)?;
    value.is_object().then_some(value).ok_or(Failure::Protocol)
}

struct Unique(Value);

impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        decoder.deserialize_any(UniqueVisitor)
    }
}

struct UniqueVisitor;

impl<'de> Visitor<'de> for UniqueVisitor {
    type Value = Unique;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON with unique keys")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Unique, A::Error> {
        let mut object = Map::new();
        while let Some((key, Unique(value))) = map.next_entry()? {
            if object.insert(key, value).is_some() {
                return Err(de::Error::custom("duplicate key"));
            }
        }
        Ok(Unique(Value::Object(object)))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Unique, A::Error> {
        let mut items = Vec::new();
        while let Some(Unique(value)) = seq.next_element()? {
            items.push(value);
        }
        Ok(Unique(Value::Array(items)))
    }
    fn visit_unit<E>(self) -> Result<Unique, E> {
        Ok(Unique(Value::Null))
    }
    fn visit_bool<E>(self, value: bool) -> Result<Unique, E> {
        Ok(Unique(value.into()))
    }
    fn visit_str<E>(self, value: &str) -> Result<Unique, E> {
        Ok(Unique(value.into()))
    }
    fn visit_i64<E>(self, value: i64) -> Result<Unique, E> {
        Ok(Unique(value.into()))
    }
    fn visit_u64<E>(self, value: u64) -> Result<Unique, E> {
        Ok(Unique(value.into()))
    }
    fn visit_f64<E>(self, value: f64) -> Result<Unique, E> {
        Ok(Unique(value.into()))
    }
}

#[cfg(test)]
mod tests;
