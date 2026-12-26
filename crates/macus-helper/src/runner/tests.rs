use super::*;
use crate::{Executable, Installation};
use futures_lite::future::block_on;
use observation::setup::Plan;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    process::Command,
};
use tempfile::{TempDir, tempdir};

// Dispatched operations share the process-wide busy flag.
pub(crate) static DISPATCH: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) struct Bundle {
    _root: TempDir,
    pub(crate) app: PathBuf,
    pub(crate) dir: PathBuf,
}
impl Bundle {
    pub(crate) fn new() -> Self {
        let root = tempdir().unwrap();
        let contents = root
            .path()
            .canonicalize()
            .unwrap()
            .join("Local test.app/Contents");
        let app = contents.join("MacOS/Macus");
        let dir = contents.join("Helpers");
        fs::create_dir_all(app.parent().unwrap()).unwrap();
        fs::write(&app, []).unwrap();
        fs::create_dir(&dir).unwrap();
        let helper = dir.join("macus");
        assert!(
            Command::new("/usr/bin/cc")
                .args(["tests/child.c", "-o"])
                .arg(&helper)
                .status()
                .unwrap()
                .success()
        );
        fs::set_permissions(helper, fs::Permissions::from_mode(0o755)).unwrap();
        Self {
            _root: root,
            app,
            dir,
        }
    }

    pub(crate) fn configure(&self, mode: &str, response: &str) {
        fs::write(self.dir.join("mode"), mode).unwrap();
        fs::write(self.dir.join("response"), response).unwrap();
    }

    fn execute(
        &self,
        helper: &Helper,
        deadline: Instant,
        progress: &Sender<usize>,
    ) -> Result<Outcome> {
        helper.execute(
            Request::Remove,
            Path::new("/Users/example"),
            &AtomicBool::new(false),
            progress,
            deadline,
        )
    }
}

#[test]
fn restored_path_cannot_hide_a_substituted_launch_image() {
    let b = Bundle::new();
    let contents = b.dir.parent().unwrap();
    let substitute = contents.join("Substitute");
    fs::create_dir(&substitute).unwrap();
    let helper = b.dir.join("macus");
    fs::copy(&helper, substitute.join("macus")).unwrap();

    let test = contents.join("launch-swap");
    assert!(
        Command::new("/usr/bin/cc")
            .args(["tests/launch_swap.c", "-o"])
            .arg(&test)
            .status()
            .unwrap()
            .success()
    );
    let status = Command::new(test)
        .current_dir(contents)
        .arg(helper)
        .status()
        .unwrap();
    assert!(!b.dir.join("calls").exists() && !substitute.join("calls").exists());
    assert!(status.success(), "launch swap check failed: {status}");
}

#[test]
fn only_the_original_native_image_can_run() {
    let b = Bundle::new();
    let path = b.dir.join("macus");
    let original = Helper::resolve(&b.app).unwrap();
    // Parent traversal followed by the expected leaf still fails.
    assert!(Helper::resolve(&b.dir.join("../../Contents/MacOS/Macus")).is_err());
    let execute = |helper: &Helper| {
        b.execute(
            helper,
            Instant::now() + Duration::from_secs(10),
            &bounded(1).0,
        )
    };
    let other = b.dir.join("other");
    fs::rename(&path, &other).unwrap();
    assert!(Helper::resolve(&b.app).is_err());
    fs::copy(&other, &path).unwrap();
    assert_eq!(execute(&original), Err(Error::Refused));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(
        execute(&Helper::resolve(&b.app).unwrap()),
        Err(Error::Refused)
    );
    fs::remove_file(&path).unwrap();
    symlink(&other, &path).unwrap();
    assert!(Helper::resolve(&b.app).is_err());
    assert!(Helper::resolve(&b.dir.join("../MacOS/Macus")).is_err());
    assert!(Helper::resolve(Path::new("Macus.app/Contents/MacOS/Macus")).is_err());
    fs::remove_file(&path).unwrap();
    fs::rename(&other, &path).unwrap();
    let redirected = b.dir.with_file_name("Elsewhere");
    fs::rename(&b.dir, &redirected).unwrap();
    symlink(&redirected, &b.dir).unwrap();
    assert!(Helper::resolve(&b.app).is_err());
    assert!(!b.dir.join("calls").exists());
}

#[test]
fn fixed_operations_reject_redirection_and_cancel_only_the_owned_child() {
    let _serial = DISPATCH.lock().unwrap_or_else(|e| e.into_inner());
    let b = Bundle::new();
    let home = account_home().unwrap();
    let state = home.join(".tama/incus-mac");
    let start = |request, selection: &Path| {
        Operation::dispatch(request, Some(selection.into()), b.app.clone())
    };
    assert_eq!(
        block_on(
            start(Request::Remove, Path::new("/other"))
                .unwrap()
                .finish()
        ),
        Err(Error::Refused)
    );
    let calls = b.dir.join("calls");
    assert!(!calls.exists());
    let mut expected = String::new();
    for (request, body, outcome) in [
        (
            Request::Capabilities,
            include_str!("../../tests/fixtures/capabilities.json"),
            Outcome::Capabilities { supported: true },
        ),
        (
            Request::Remove,
            include_str!("../../tests/fixtures/removed.json"),
            Outcome::Removed { removed: true },
        ),
        (
            Request::Recover,
            include_str!("../../tests/fixtures/removed.json"),
            Outcome::Removed { removed: true },
        ),
        (
            Request::Plan,
            include_str!("../../tests/fixtures/plan-fresh.json"),
            Outcome::Plan(Plan {
                folder: state.to_str().unwrap().into(),
                existing: false,
                download: Some(1_000_000_000),
                processors: 4,
                memory_mib: 4096,
                disk_gib: 32,
                skipped: vec![],
            }),
        ),
    ] {
        b.configure(
            "reply",
            &body
                .replace("\\/", "/")
                .replace("/Users/example", home.to_str().unwrap()),
        );
        let op = start(request, &state).unwrap();
        assert_eq!(block_on(op.finish()), Ok(outcome));
        expected.push_str(&request.args().join(" "));
        expected.push('\n');
    }
    let late = start(Request::Recover, &state).unwrap();
    wait_until(|| !late.result.is_empty(), 10);
    late.cancel();
    assert_eq!(block_on(late.finish()), Err(Error::Cancelled));
    expected.push_str("services remove --stale --json\n");
    b.configure("stall", "");
    let op = start(Request::Remove, &state).unwrap();
    wait_until(|| op.progress_lines() == Some(1), 10);
    assert!(matches!(start(Request::Remove, &state), Err(Error::Busy)));
    let pid: i32 = fs::read_to_string(b.dir.join("pid"))
        .unwrap()
        .parse()
        .unwrap();
    let now = Instant::now();
    op.cancel();
    assert!(op.progress_lines().is_none());
    assert_eq!(block_on(op.finish()), Err(Error::Cancelled));
    assert!(now.elapsed() < GRACE + Duration::from_secs(3));
    // SAFETY: waitpid with WNOHANG only queries our recorded fixture child.
    assert_eq!(
        unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) },
        -1
    );
    assert_eq!(
        io::Error::last_os_error().raw_os_error(),
        Some(libc::ECHILD)
    );
    expected.push_str("services remove --json\n");
    assert_eq!(fs::read_to_string(calls).unwrap(), expected);
}

pub(crate) fn wait_until(mut done: impl FnMut() -> bool, seconds: u64) {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    while !done() {
        assert!(Instant::now() < deadline, "fixture timed out");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn independent_limits_and_a_slow_progress_reader() {
    let b = Bundle::new();
    let helper = Helper::resolve(&b.app).unwrap();
    for (mode, error) in [
        ("full", Error::Helper(Failure::Protocol)), // exact limits, blank stdout
        ("stdout", Error::Limit(Stream::Stdout)),
        ("stderr", Error::Limit(Stream::Stderr)),
        ("signal", Error::Helper(Failure::Protocol)),
    ] {
        let (send, updates) = bounded(1);
        b.configure(mode, "");
        assert_eq!(
            b.execute(&helper, Instant::now() + Duration::from_secs(10), &send),
            Err(error)
        );
        if mode == "full" {
            assert_eq!(updates.try_recv(), Ok(1024));
        }
    }
}

#[test]
fn deadline_and_inherited_pipes_do_not_kill_independent_work() {
    let b = Bundle::new();
    let helper = Helper::resolve(&b.app).unwrap();
    b.configure("inherit", include_str!("../../tests/fixtures/removed.json"));
    let now = Instant::now();
    assert_eq!(b.execute(&helper, now, &bounded(1).0), Err(Error::Deadline));
    assert!(!b.dir.join("calls").exists());
    assert_eq!(
        b.execute(&helper, now + Duration::from_secs(30), &bounded(1).0),
        Err(Error::Deadline)
    );
    assert!(now.elapsed() < GRACE + Duration::from_secs(4));
    fs::write(b.dir.join("release"), []).unwrap();
    wait_until(|| b.dir.join("survived").exists(), 4);
}

/// An inspection reply for this account, naming `executable` if given.
fn inspection(fixture: &str, home: &Path, executable: Option<&Path>) -> String {
    let mut body: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(fixture).unwrap();
    body.insert(
        "state_directory".into(),
        home.join(".tama/incus-mac").to_str().unwrap().into(),
    );
    if let Some(path) = executable {
        body.insert("executable".into(), path.to_str().unwrap().into());
    }
    serde_json::to_string(&body).unwrap()
}

const NONE: &str = include_str!("../../tests/fixtures/inspect-none.json");
const CURRENT: &str = include_str!("../../tests/fixtures/inspect-current.json");
const FORMULA: &str = include_str!("../../tests/fixtures/inspect-homebrew.json");
const MISSING: &str = include_str!("../../tests/fixtures/inspect-missing.json");

#[test]
fn inspection_reads_only_the_default_state_through_the_bundled_helper() {
    let _serial = DISPATCH.lock().unwrap_or_else(|e| e.into_inner());
    let b = Bundle::new();
    let home = account_home().unwrap();
    let state = home.join(".tama/incus-mac");
    let helper = b.dir.join("macus");
    let calls = b.dir.join("calls");
    let start = |selection: &Path| {
        Operation::dispatch(Request::Inspect, Some(selection.into()), b.app.clone())
    };
    // Other selections never start the helper, even when they would name the
    // default state after normalization.
    b.configure("reply", &inspection(NONE, &home, None));
    for other in [
        home.join(".tama/incus-mac-2"),
        home.join(".tama/incus-mac/../incus-mac"),
        home.join(".tama"),
        PathBuf::from("/Users/example/.tama/incus-mac"),
        PathBuf::from(".tama/incus-mac"),
    ] {
        let op = start(&other).unwrap();
        assert_eq!(block_on(op.finish()), Err(Error::Refused), "{other:?}");
    }
    assert!(!calls.exists());

    let moved = Path::new("/Users/example/Old/Macus.app/Contents/Helpers/macus");
    for (reply, expected) in [
        (inspection(NONE, &home, None), Ok(Installation::None)),
        (
            inspection(CURRENT, &home, Some(&helper)),
            Ok(Installation::Current),
        ),
        // A reply naming a different copy as this one is not trusted.
        (
            inspection(CURRENT, &home, None),
            Err(Error::Helper(Failure::Protocol)),
        ),
        (
            inspection(FORMULA, &home, None),
            Ok(Installation::Homebrew(
                Executable::new("/opt/homebrew/opt/macus/bin/macus").unwrap(),
            )),
        ),
        (
            inspection(MISSING, &home, Some(moved)),
            Ok(Installation::MissingBundle(
                Executable::new(moved.to_str().unwrap()).unwrap(),
            )),
        ),
        // The helper's own claim about another state is never accepted.
        (
            inspection(NONE, Path::new("/Users/example"), None),
            Err(Error::Helper(Failure::Protocol)),
        ),
    ] {
        b.configure("reply", &reply);
        let op = start(&state).unwrap();
        assert_eq!(
            block_on(op.finish()),
            expected.map(Outcome::Installation),
            "{reply}"
        );
    }
    assert_eq!(
        fs::read_to_string(&calls).unwrap(),
        "services inspect --json\n".repeat(6)
    );

    // Requests cannot overlap, cancellation reaps the child and a late reply
    // after cancellation is ignored.
    fs::remove_file(&calls).unwrap();
    b.configure("stall", "");
    let op = start(&state).unwrap();
    wait_until(
        || b.dir.join("pid").exists() && op.progress_lines().is_some(),
        10,
    );
    assert!(matches!(start(&state), Err(Error::Busy)));
    let pid: i32 = fs::read_to_string(b.dir.join("pid"))
        .unwrap()
        .parse()
        .unwrap();
    op.cancel();
    assert_eq!(block_on(op.finish()), Err(Error::Cancelled));
    // SAFETY: waitpid with WNOHANG only queries our recorded fixture child.
    assert_eq!(
        unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) },
        -1
    );
    b.configure("reply", &inspection(NONE, &home, None));
    let late = start(&state).unwrap();
    wait_until(|| !late.result.is_empty(), 10);
    late.cancel();
    assert_eq!(block_on(late.finish()), Err(Error::Cancelled));
    assert_eq!(
        fs::read_to_string(&calls).unwrap(),
        "services inspect --json\n".repeat(2)
    );
}

#[test]
fn inspection_deadline_stops_the_helper() {
    let b = Bundle::new();
    let helper = Helper::resolve(&b.app).unwrap();
    let inspect = |deadline| {
        helper.execute(
            Request::Inspect,
            Path::new("/Users/example"),
            &AtomicBool::new(false),
            &bounded(1).0,
            deadline,
        )
    };
    b.configure("stall", "");
    assert_eq!(inspect(Instant::now()), Err(Error::Deadline));
    assert!(!b.dir.join("calls").exists());
    let now = Instant::now();
    assert_eq!(
        inspect(now + Duration::from_millis(500)),
        Err(Error::Deadline)
    );
    assert!(now.elapsed() < GRACE + Duration::from_secs(3));
    assert_eq!(
        fs::read_to_string(b.dir.join("calls")).unwrap(),
        "services inspect --json\n"
    );
}

const BUNDLE: &str = "MACUS_HELPER_TEST_APP";

/// PATH is process-wide, so the inspection runs in a child test process with
/// a recording decoy first on PATH.
#[test]
fn hostile_path_cannot_select_another_helper() {
    let b = Bundle::new();
    let home = account_home().unwrap();
    let decoy = b.dir.parent().unwrap().join("Decoy");
    fs::create_dir(&decoy).unwrap();
    fs::copy(b.dir.join("macus"), decoy.join("macus")).unwrap();
    fs::write(decoy.join("mode"), "reply").unwrap();
    fs::write(
        decoy.join("response"),
        inspection(CURRENT, &home, Some(&decoy.join("macus"))),
    )
    .unwrap();
    b.configure("reply", &inspection(NONE, &home, None));
    let status = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "runner::tests::inspect_with_inherited_path",
            "--ignored",
            "--quiet",
        ])
        .env("PATH", format!("{}:/usr/bin:/bin", decoy.display()))
        .env(BUNDLE, &b.app)
        .stdout(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
    assert!(!decoy.join("calls").exists());
    assert_eq!(
        fs::read_to_string(b.dir.join("calls")).unwrap(),
        "services inspect --json\n"
    );
}

#[test]
#[ignore = "run by hostile_path_cannot_select_another_helper"]
fn inspect_with_inherited_path() {
    let Some(app) = env::var_os(BUNDLE) else {
        return;
    };
    let state = account_home().unwrap().join(".tama/incus-mac");
    let op = Operation::dispatch(Request::Inspect, Some(state), app.into()).unwrap();
    assert_eq!(
        block_on(op.finish()),
        Ok(Outcome::Installation(Installation::None))
    );
}

/// Unlike service work, the app's own token follows the observed state.
#[test]
fn tokens_use_the_observed_state_beside_service_work() {
    let _serial = DISPATCH.lock().unwrap_or_else(|e| e.into_inner());
    let b = Bundle::new();
    let state = b.dir.parent().unwrap().join("other state");
    let calls = b.dir.join("calls");
    let output = b.dir.join("enrollment.token");
    let fingerprint = "c".repeat(64);
    let id = "0123456789abcdef";
    let issue = Token::Issue {
        fingerprint: fingerprint.clone(),
        output: output.clone(),
    };
    let revoke = Token::Revoke { id: id.into() };
    let start = |token: &Token| {
        Operation::spawn(Job::Token(token.clone(), state.clone()), b.app.clone()).unwrap()
    };
    let paths = |body: &str| {
        let mut body: serde_json::Value = serde_json::from_str(body).unwrap();
        for at in ["/state_directory", "/trust_token/state_directory"] {
            if let Some(value) = body.pointer_mut(at) {
                *value = state.to_str().unwrap().into();
            }
        }
        if let Some(value) = body.pointer_mut("/trust_token/output") {
            *value = output.to_str().unwrap().into();
        }
        body.to_string()
    };

    // Nothing runs for a value the helper would have to interpret.
    let malformed = start(&Token::Revoke {
        id: "--help".into(),
    });
    assert_eq!(block_on(malformed.finish()), Err(Error::Refused));
    assert!(!calls.exists());

    b.configure(
        "reply",
        &paths(include_str!("../../tests/fixtures/token-issued.json")),
    );
    let issued = block_on(start(&issue).finish());
    assert_eq!(issued, Ok(Outcome::Issued { id: id.into() }));
    b.configure(
        "reply",
        &paths(include_str!("../../tests/fixtures/token-revoked.json")),
    );
    assert_eq!(block_on(start(&revoke).finish()), Ok(Outcome::Revoked));
    let prefix = format!("--state-dir {} server trust token", state.display());
    let expected = format!(
        "{prefix} issue --name Macus.app --client-fingerprint {fingerprint} --expires-in 5m --output {} --json\n{prefix} revoke {id} --json\n",
        output.display()
    );
    assert_eq!(fs::read_to_string(&calls).unwrap(), expected);

    // Service work for that state is still refused before a child starts.
    fs::remove_file(&calls).unwrap();
    for request in [
        Request::Status,
        Request::Plan,
        Request::Remove,
        Request::Inspect,
    ] {
        let op = Operation::dispatch(request, Some(state.clone()), b.app.clone()).unwrap();
        assert_eq!(block_on(op.finish()), Err(Error::Refused));
    }
    assert!(!calls.exists());

    // A running inspection does not keep a token from being revoked, and
    // cancelling a request stops its own child.
    b.configure("stall", "");
    let default = account_home().unwrap().join(DEFAULT_STATE);
    let inspection = Operation::dispatch(Request::Inspect, Some(default), b.app.clone()).unwrap();
    wait_until(|| inspection.progress_lines().is_some(), 10);
    fs::remove_file(b.dir.join("pid")).unwrap();
    let op = start(&revoke);
    wait_until(|| b.dir.join("pid").exists(), 10);
    wait_until(|| op.progress_lines().is_some(), 10);
    let pid = fs::read_to_string(b.dir.join("pid")).unwrap();
    op.cancel();
    assert_eq!(block_on(op.finish()), Err(Error::Cancelled));
    // SAFETY: waitpid with WNOHANG only queries our recorded fixture child.
    assert_eq!(
        unsafe { libc::waitpid(pid.parse().unwrap(), std::ptr::null_mut(), libc::WNOHANG) },
        -1
    );
    inspection.cancel();
    assert_eq!(block_on(inspection.finish()), Err(Error::Cancelled));
}

/// This test binary is not in a bundle, so no request may start a child.
#[test]
fn a_token_needs_the_packaged_helper() {
    let token = Token::Revoke {
        id: "0123456789abcdef".into(),
    };
    let op = Operation::token(token, Path::new("/private/tmp/example")).unwrap();
    assert_eq!(block_on(op.finish()), Err(Error::Refused));
}

/// Replies about agents, for the state that the test uses.
fn about(state: &Path, body: &str) -> String {
    let body = body.replace("\\/", "/");
    let body = body.replace("/Users/example/.tama/incus-mac", state.to_str().unwrap());
    let mut body: serde_json::Value = serde_json::from_str(&body).unwrap();
    if let Some(bridge) = body.pointer_mut("/client/bridge") {
        let words = bridge.as_array_mut().unwrap();
        words.splice(
            2..2,
            ["--state-dir", state.to_str().unwrap()].map(Into::into),
        );
    }
    body.to_string()
}

#[test]
fn agents_get_access_to_the_observed_state_beside_service_work() {
    use observation::pairing::Access;
    let _serial = DISPATCH.lock().unwrap_or_else(|e| e.into_inner());
    let b = Bundle::new();
    let state = b.dir.parent().unwrap().join("other state");
    let calls = b.dir.join("calls");
    let agent = Agent::Codex;
    let add = AgentRequest::Add {
        agent,
        access: Access::Changes,
    };
    let start = |request, state: &Path| {
        Operation::spawn(Job::Agent(request, state.into()), b.app.clone()).unwrap()
    };

    // A state that the helper could read as another one starts nothing.
    for other in ["relative", "/a/../b", "/a\nb"] {
        let op = start(add, Path::new(other));
        assert_eq!(block_on(op.finish()), Err(Error::Refused), "{other:?}");
    }
    assert!(!calls.exists());

    // Service work of this app does not hold up the owner.
    b.configure("stall", "");
    let default = account_home().unwrap().join(DEFAULT_STATE);
    let inspection = Operation::dispatch(Request::Inspect, Some(default), b.app.clone()).unwrap();
    wait_until(|| inspection.progress_lines().is_some(), 10);
    fs::remove_file(&calls).unwrap();
    let codex = include_str!("../../tests/fixtures/agent-added-codex.json");
    b.configure("reply", &about(&state, codex));
    let added = block_on(start(add, &state).finish());
    assert!(
        matches!(added, Ok(Outcome::Added { agent: Agent::Codex, grant })
            if grant.access == Access::Changes),
        "{added:?}"
    );
    let listed = include_str!("../../tests/fixtures/agents-listed.json");
    b.configure("reply", &about(&state, listed));
    let listed = block_on(start(AgentRequest::List, &state).finish());
    assert!(matches!(listed, Ok(Outcome::Agents(_))), "{listed:?}");
    b.configure("reply", r#"{"removed":"codex"}"#);
    let removed = block_on(start(AgentRequest::Remove { agent }, &state).finish());
    assert_eq!(removed, Ok(Outcome::Withdrawn { agent }));
    let prefix = format!("--state-dir {} mcp client", state.display());
    assert_eq!(
        fs::read_to_string(&calls).unwrap(),
        format!(
            "{prefix} add codex --allow-changes --json\n{prefix} list --json\n{prefix} remove codex --json\n"
        )
    );
    inspection.cancel();
    assert_eq!(block_on(inspection.finish()), Err(Error::Cancelled));
}

/// Stopping Macus halfway can leave two tokens that work.
#[test]
fn a_change_for_an_agent_reaches_its_end_without_a_reader() {
    use observation::pairing::Access;
    let agent = Agent::ClaudeCode;
    let access = Access::LookOnly;
    let state = Path::new("/private/tmp/example");
    for request in [
        AgentRequest::Add { agent, access },
        AgentRequest::Remove { agent },
    ] {
        for dropped in [true, false] {
            let b = Bundle::new();
            b.configure("change", "{}");
            let op = Operation::spawn(Job::Agent(request, state.into()), b.app.clone()).unwrap();
            wait_until(|| b.dir.join("begun").exists(), 10);
            let waiting = if dropped {
                drop(op);
                None
            } else {
                op.cancel();
                Some(op)
            };
            // A stopped helper would be gone before this.
            thread::sleep(Duration::from_millis(300));
            fs::write(b.dir.join("release"), []).unwrap();
            wait_until(|| b.dir.join("finished").exists(), 10);
            if let Some(op) = waiting {
                assert_eq!(block_on(op.finish()), Err(Error::Cancelled));
            }
        }
    }
    // Reading changes nothing, so it stops.
    let b = Bundle::new();
    b.configure("change", "{}");
    let op = Operation::spawn(Job::Agent(AgentRequest::List, state.into()), b.app.clone()).unwrap();
    wait_until(|| b.dir.join("begun").exists(), 10);
    op.cancel();
    assert_eq!(block_on(op.finish()), Err(Error::Cancelled));
    fs::write(b.dir.join("release"), []).unwrap();
    thread::sleep(Duration::from_millis(300));
    assert!(!b.dir.join("finished").exists());
}

#[test]
fn the_command_names_the_helper_of_this_app() {
    let b = Bundle::new();
    let state = default_state().unwrap();
    let command = command_of(&b.app, Agent::Other, &state).unwrap();
    let helper = b.dir.join("macus");
    let file = state.join("clients/other.token");
    // The folder of this app has a space in its name.
    let expected = format!("'{}' mcp --token-file {}", helper.display(), file.display());
    assert_eq!(command, expected);
    assert!(!b.dir.join("calls").exists());
    fs::remove_file(helper).unwrap();
    assert_eq!(
        command_of(&b.app, Agent::Other, &state),
        Err(Error::Refused)
    );
}

/// This test binary is not in a bundle, so it has no helper for an agent.
#[test]
fn agents_need_the_packaged_helper() {
    let state = Path::new("/private/tmp/example");
    let op = Operation::agent(AgentRequest::List, state).unwrap();
    assert_eq!(block_on(op.finish()), Err(Error::Refused));
    assert_eq!(agent_command(Agent::Codex, state), Err(Error::Refused));
}
