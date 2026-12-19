use super::*;
use futures_lite::future::block_on;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    process::Command,
};
use tempfile::{TempDir, tempdir};

struct Bundle {
    _root: TempDir,
    app: PathBuf,
    dir: PathBuf,
}
impl Bundle {
    fn new() -> Self {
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

    fn configure(&self, mode: &str, response: &str) {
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
            Request::Setup,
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
            Request::Setup,
            include_str!("../../tests/fixtures/setup.json"),
            Outcome::Setup { installed: false },
        ),
        (
            Request::SetupWithoutClient,
            include_str!("../../tests/fixtures/skipped.json"),
            Outcome::SetupWithoutClient,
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
    ] {
        b.configure(
            "reply",
            &body.replace("/Users/example", home.to_str().unwrap()),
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
    let op = start(Request::Setup, &state).unwrap();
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
    expected.push_str("start --json --progress plain\n");
    assert_eq!(fs::read_to_string(calls).unwrap(), expected);
}

fn wait_until(mut done: impl FnMut() -> bool, seconds: u64) {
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
    b.configure("inherit", include_str!("../../tests/fixtures/setup.json"));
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
