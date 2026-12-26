use super::*;
use observation::setup::{Run, Stage, StepState};
use std::{
    fs::{self, Permissions},
    os::unix::fs::{PermissionsExt, symlink},
    process::{Child, Command},
};
use tempfile::{TempDir, tempdir};

const RUNNING: &str = include_str!("../tests/fixtures/progress-running.jsonl");
const READY: &str = include_str!("../tests/fixtures/progress-ready.jsonl");
const FAILED: &str = include_str!("../tests/fixtures/progress-failed.jsonl");
const INTERRUPTED: &str = include_str!("../tests/fixtures/progress-interrupted.jsonl");

struct Home {
    dir: TempDir,
    setup: Setup,
}

impl Home {
    fn new() -> Self {
        let dir = tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        fs::create_dir_all(home.join(DEFAULT_STATE).join("setup")).unwrap();
        fs::create_dir(home.join(DEFAULT_STATE).join("server")).unwrap();
        Self {
            dir,
            setup: Setup { home },
        }
    }

    fn file(&self) -> PathBuf {
        self.setup.state().join("setup/progress.jsonl")
    }

    fn write(&self, text: &str) {
        fs::write(self.file(), text).unwrap();
    }

    fn publish(&self) {
        fs::write(self.setup.state().join("server/endpoint.json"), "{}").unwrap();
    }

    fn run(&self) -> Option<Run> {
        self.setup.read().run
    }
}

fn process() -> Child {
    Command::new("/bin/sleep").arg("60").spawn().unwrap()
}

fn started(pid: u32) -> i64 {
    let output = Command::new("/bin/ps")
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .env("TZ", "UTC")
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let time = jiff::civil::DateTime::strptime("%a %b %d %H:%M:%S %Y", text).unwrap();
    let time = jiff::tz::TimeZone::UTC.to_timestamp(time).unwrap();
    time.as_second()
}

/// The recorded run with this process as its writer.
fn by(text: &str, pid: u32, started: i64) -> String {
    let time = jiff::Timestamp::from_second(started).unwrap().to_string();
    text.replace("4242", &pid.to_string())
        .replace("2026-01-01T09:00:00Z", &time)
}

#[test]
fn a_mac_without_state_has_nothing_and_stays_so() {
    let dir = tempdir().unwrap();
    let setup = Setup {
        home: dir.path().into(),
    };
    assert_eq!(setup.read(), Standing::default());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn only_the_default_state_is_set_up() {
    let default = account_home().unwrap().join(DEFAULT_STATE);
    assert!(Setup::of(Some(&default)).is_some_and(|setup| setup.state() == default));
    assert!(Setup::of(Some(&default.join("other"))).is_none());
    assert!(Setup::of(Some(Path::new("/private/tmp/state"))).is_none());
    assert!(Setup::of(None).is_none());
}

#[test]
fn an_endpoint_does_not_hide_a_run() {
    let home = Home::new();
    home.write(FAILED);
    assert!(!home.setup.read().published);
    home.publish();
    let standing = home.setup.read();
    assert!(standing.published);
    assert_eq!(standing.run.unwrap().failed(), Some(Stage::FirstBoot));
}

#[test]
fn whatever_is_at_the_endpoint_counts() {
    let home = Home::new();
    symlink("nowhere", home.setup.state().join("server/endpoint.json")).unwrap();
    assert!(home.setup.read().published);
}

#[test]
fn reads_the_end_of_a_run() {
    let home = Home::new();
    home.write(READY);
    assert_eq!(home.run().unwrap().progress, Progress::Ready);
    home.write(INTERRUPTED);
    let run = home.run().unwrap();
    assert!(matches!(run.progress, Progress::Interrupted(Some(_))));
}

/// The same process ID counts only with the same start time.
#[test]
fn a_run_goes_on_only_with_its_own_process() {
    let home = Home::new();
    let mut child = process();
    let started = started(child.id());
    home.write(&by(RUNNING, child.id(), started));
    assert_eq!(home.run().unwrap().progress, Progress::Going);

    for other in [started - 1, started + 1, 0] {
        home.write(&by(RUNNING, child.id(), other));
        let run = home.run().unwrap();
        assert_eq!(run.progress, Progress::Interrupted(None), "{other}");
        assert_eq!(run.active(), Some(Stage::Download));
    }

    home.write(&by(RUNNING, child.id(), started));
    child.kill().unwrap();
    // It ended, even before its parent asks for the exit status.
    wait(|| home.run().unwrap().progress == Progress::Interrupted(None));
    child.wait().unwrap();
    assert_eq!(home.run().unwrap().progress, Progress::Interrupted(None));
}

fn wait(mut done: impl FnMut() -> bool) {
    for _ in 0..500 {
        if done() {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out");
}

#[test]
fn a_file_that_others_can_change_does_not_count() {
    let home = Home::new();
    home.write(FAILED);
    assert!(home.run().is_some());
    for (mode, counts) in [(0o600, true), (0o644, true), (0o620, false), (0o602, false)] {
        fs::set_permissions(home.file(), Permissions::from_mode(mode)).unwrap();
        assert_eq!(home.run().is_some(), counts, "{mode:o}");
    }
    fs::remove_file(home.file()).unwrap();
    // A folder, and a pipe that would block.
    fs::create_dir(home.file()).unwrap();
    assert_eq!(home.run(), None);
    fs::remove_dir(home.file()).unwrap();
    let made = Command::new("/usr/bin/mkfifo").arg(home.file()).status();
    assert!(made.unwrap().success());
    assert_eq!(home.run(), None);
}

/// Whoever can change a folder can put an old file back.
#[test]
fn a_folder_that_others_can_change_does_not_count() {
    let home = Home::new();
    home.write(FAILED);
    for folder in [".tama", ".tama/incus-mac", ".tama/incus-mac/setup"] {
        let folder = home.setup.home.join(folder);
        for (mode, counts) in [(0o775, false), (0o757, false), (0o755, true), (0o700, true)] {
            fs::set_permissions(&folder, Permissions::from_mode(mode)).unwrap();
            assert_eq!(home.run().is_some(), counts, "{folder:?} {mode:o}");
        }
    }
}

#[test]
fn no_link_leads_to_a_run() {
    let home = Home::new();
    let elsewhere = home.dir.path().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    fs::write(elsewhere.join("progress.jsonl"), FAILED).unwrap();
    symlink(elsewhere.join("progress.jsonl"), home.file()).unwrap();
    assert_eq!(home.run(), None);
    fs::remove_dir_all(home.setup.state().join("setup")).unwrap();
    symlink(&elsewhere, home.setup.state().join("setup")).unwrap();
    assert!(home.file().exists());
    assert_eq!(home.run(), None);
    // The home folder itself can be one.
    let alias = home.dir.path().join("alias");
    symlink(&home.setup.home, &alias).unwrap();
    fs::remove_file(home.setup.state().join("setup")).unwrap();
    fs::create_dir(home.setup.state().join("setup")).unwrap();
    home.write(FAILED);
    assert!(Setup { home: alias }.read().run.is_some());
}

#[test]
fn a_file_over_the_limit_does_not_count() {
    let home = Home::new();
    let fill = |size: usize| {
        let line = "x".repeat(size - FAILED.len() - 1);
        format!("{FAILED}{line}\n")
    };
    home.write(&fill(LIMIT as usize));
    assert!(home.run().is_some());
    home.write(&fill(LIMIT as usize + 1));
    assert_eq!(home.run(), None);
}

#[test]
fn follows_each_change() {
    let home = Home::new();
    let mut child = process();
    let own = by(RUNNING, child.id(), started(child.id()));
    let changes = home.setup.follow();
    let next = || changes.recv_blocking().unwrap();
    assert_eq!(next(), Standing::default());

    home.write(&own);
    let run = next().run.unwrap();
    assert_eq!(run.step(Stage::Download).state, StepState::Active);
    // Nothing changed, so nothing is sent.
    thread::sleep(POLL * 5);
    assert!(changes.is_empty());

    home.publish();
    assert!(next().published);
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(next().run.unwrap().progress, Progress::Interrupted(None));
    // Another setup replaces the file.
    home.write(READY);
    let ready = next().run.unwrap();
    assert_ne!(ready.id, run.id);
    assert_eq!(ready.progress, Progress::Ready);
}

#[test]
fn stops_when_nobody_listens() {
    let (sender, changes) = bounded(1);
    let thread = thread::spawn(move || watch(&sender, Standing::default));
    assert_eq!(changes.recv_blocking(), Ok(Standing::default()));
    // Nothing changes any more, so only the closed channel can end it.
    assert!(!thread.is_finished());
    drop(changes);
    wait(|| thread.is_finished());
}
