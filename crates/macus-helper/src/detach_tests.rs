use super::*;
use crate::runner::tests::{Bundle, DISPATCH, wait_until};
use futures_lite::future::block_on;
use observation::setup::{Stage, StepState};
use std::{
    fs::{self, Permissions},
    os::unix::fs::{PermissionsExt, symlink},
    process::Command,
};
use tempfile::{TempDir, tempdir};

const EVENTS: &str = r#"{"elapsed_seconds":0,"stage":"preflight","state":"complete"}
{"elapsed_seconds":0,"stage":"acquisition","state":"active"}
"#;
const READY: &str = r#"{"result":"ready","exit":0,"finished_at":"2026-01-01T09:00:00Z"}
"#;

struct Mac {
    _dir: TempDir,
    setup: Setup,
    bundle: Bundle,
}

impl Mac {
    fn new(mode: &str, response: &str) -> Self {
        let dir = tempdir().unwrap();
        let bundle = Bundle::new();
        bundle.configure(mode, response);
        fs::write(bundle.dir.join("events"), EVENTS).unwrap();
        fs::write(bundle.dir.join("result"), READY).unwrap();
        Self {
            setup: Setup {
                home: dir.path().canonicalize().unwrap(),
            },
            _dir: dir,
            bundle,
        }
    }

    fn start(&self) -> Result<Begun, Error> {
        block_on(self.setup.start_from(self.bundle.app.clone())?.finish())
    }

    fn release(&self) {
        fs::write(self.bundle.dir.join("release"), []).unwrap();
    }

    fn progress(&self) -> Option<Progress> {
        self.setup.read().run.map(|run| run.progress)
    }

    fn calls(&self) -> usize {
        let calls = fs::read_to_string(self.bundle.dir.join("calls"));
        calls.unwrap_or_default().lines().count()
    }

    fn mode(&self, name: &str) -> u32 {
        let path = self.setup.home.join(name);
        fs::symlink_metadata(path).unwrap().permissions().mode() & 0o777
    }

    fn log(&self) -> String {
        fs::read_to_string(self.setup.state().join("setup/start.log")).unwrap()
    }
}

#[test]
fn setup_runs_on_its_own_with_the_agreed_arguments() {
    let _serial = DISPATCH.lock().unwrap_or_else(|e| e.into_inner());
    let mac = Mac::new("setup", "");
    assert_eq!(mac.start(), Ok(Begun::Going));
    let run = mac.setup.read().run.unwrap();
    assert_eq!(run.progress, Progress::Going);
    assert_eq!(run.step(Stage::Checks).state, StepState::Done);

    let state = mac.setup.state();
    let calls = fs::read_to_string(mac.bundle.dir.join("calls")).unwrap();
    let expected = format!(
        "start --without-client --progress json --progress-file {}/setup/progress.jsonl\n",
        state.display()
    );
    assert_eq!(calls, expected);

    // It leads a session of its own. Both outputs are the log and nothing
    // else is open. The signals that end a session do what they usually do.
    let seen = fs::read_to_string(mac.bundle.dir.join("seen")).unwrap();
    let (process, environment) = seen.split_at(seen.find("HOME=").unwrap());
    assert_eq!(process, "leader 1\nhangup 1\npipe 1\nonly log 1\n");
    let names: Vec<_> = environment
        .lines()
        .map(|line| line.split('=').next().unwrap())
        .collect();
    assert_eq!(names, ["HOME", "PATH", "LANG", "NO_COLOR"]);
    let home = format!("HOME={}\n", mac.setup.home.display());
    assert!(environment.starts_with(&home));

    for folder in [".tama", ".tama/incus-mac", ".tama/incus-mac/setup"] {
        assert_eq!(mac.mode(folder), 0o700, "{folder}");
    }
    assert_eq!(mac.mode(".tama/incus-mac/setup/start.log"), 0o600);

    mac.release();
    wait_until(|| mac.progress() == Some(Progress::Ready), 10);
    wait_until(
        || mac.log().contains("out") && mac.log().contains("err"),
        10,
    );

    // Another run, such as after a failure, adds to the log.
    assert_eq!(mac.start(), Ok(Begun::Going));
    wait_until(|| mac.log().matches("err").count() == 2, 10);
    assert_eq!(mac.calls(), 2);
}

#[test]
fn a_second_start_waits_for_the_first() {
    let _serial = DISPATCH.lock().unwrap_or_else(|e| e.into_inner());
    let mac = Mac::new("silent", "");
    let first = mac.setup.start_from(mac.bundle.app.clone()).unwrap();
    let second = mac.setup.start_from(mac.bundle.app.clone());
    assert!(matches!(second, Err(Error::Busy)));
    // It says nothing, so how it stands is unknown. It is left alone.
    assert_eq!(block_on(first.finish()), Err(Error::Deadline));
    assert_eq!(mac.calls(), 1);
    mac.release();
}

#[test]
fn says_why_setup_did_not_begin() {
    let _serial = DISPATCH.lock().unwrap_or_else(|e| e.into_inner());
    let mac = Mac::new("refuse", "");
    let folder = mac.setup.state().join("setup");
    let error = |message: &str| {
        let home = mac.setup.home.display();
        format!(
            "Warning: old\n\n✖ Macus failed (conflict)\n  {message}\n\nNext steps\n  macus --state-dir {home}/x runtime status\n"
        )
    };
    let refused = |text: &str| {
        mac.bundle.configure("refuse", text);
        match mac.start() {
            Ok(Begun::Refused(message)) => message.map(|m| m.text().to_owned()),
            other => panic!("{other:?}"),
        }
    };
    let home = mac.setup.home.display().to_string();
    assert_eq!(
        refused(&error(&format!(
            "Setup in {home}/.tama is running. TOKEN=abc"
        )))
        .as_deref(),
        Some("Setup in ~/.tama is running. TOKEN=••••••")
    );
    // Only what this run wrote counts.
    assert_eq!(refused("Something else\n"), None);
    assert_eq!(refused(""), None);

    // An earlier result stays, and is not taken for this run's.
    fs::write(
        folder.join("progress.jsonl"),
        include_str!("../tests/fixtures/progress-failed.jsonl"),
    )
    .unwrap();
    assert_eq!(refused(&error("No.")).as_deref(), Some("No."));
}

/// Another window or a terminal was first. Its run is the one to follow.
#[test]
fn follows_the_setup_that_was_there_first() {
    let _serial = DISPATCH.lock().unwrap_or_else(|e| e.into_inner());
    let first = Mac::new("setup", "");
    assert_eq!(first.start(), Ok(Begun::Going));
    let id = first.setup.read().run.unwrap().id;
    let second = Bundle::new();
    second.configure("refuse", "Macus failed (conflict)\n  Another start runs.\n");
    let start = first.setup.start_from(second.app.clone()).unwrap();
    assert_eq!(block_on(start.finish()), Ok(Begun::Going));
    assert_eq!(first.setup.read().run.unwrap().id, id);
    first.release();
}

#[test]
fn refuses_links_and_folders_that_others_can_change() {
    let _serial = DISPATCH.lock().unwrap_or_else(|e| e.into_inner());
    let mac = Mac::new("setup", "");
    let home = &mac.setup.home;
    let elsewhere = home.join("elsewhere");
    let state = mac.setup.state();
    for link in [".tama", ".tama/incus-mac", ".tama/incus-mac/setup"] {
        fs::create_dir_all(&elsewhere).unwrap();
        let link = home.join(link);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        symlink(&elsewhere, &link).unwrap();
        assert_eq!(mac.start(), Err(Error::Io), "{link:?}");
        assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
        fs::remove_file(&link).unwrap();
    }
    let folder = state.join("setup");
    fs::create_dir(&folder).unwrap();
    symlink(elsewhere.join("log"), folder.join("start.log")).unwrap();
    assert_eq!(mac.start(), Err(Error::Io));
    assert!(!elsewhere.join("log").exists());
    fs::remove_file(folder.join("start.log")).unwrap();

    fs::set_permissions(&state, Permissions::from_mode(0o770)).unwrap();
    assert_eq!(mac.start(), Err(Error::Io));
    fs::set_permissions(&state, Permissions::from_mode(0o755)).unwrap();
    // The helper is checked first, so nothing is created without it.
    fs::remove_dir(&folder).unwrap();
    let helper = mac.bundle.dir.join("macus");
    fs::rename(&helper, helper.with_file_name("other")).unwrap();
    assert_eq!(mac.start(), Err(Error::Refused));
    assert!(!folder.exists());
    assert_eq!(mac.calls(), 0);
}

/// A file from before can even name the process ID that this run has now.
#[test]
fn only_a_new_header_of_this_run_counts() {
    let _serial = DISPATCH.lock().unwrap_or_else(|e| e.into_inner());
    let mac = Mac::new("silent", "");
    mac.release();
    let recorded = include_str!("../tests/fixtures/progress-running.jsonl");
    for (own, new, begun) in [
        (true, true, Begun::Going),
        (true, false, Begun::Refused(None)),
        (false, true, Begun::Refused(None)),
    ] {
        let (mut child, log) = mac.setup.launch(&mac.bundle.app).unwrap();
        let pid = if own { child.pid() } else { 1 };
        let text = recorded.replace("4242", &pid.to_string());
        fs::write(mac.setup.state().join("setup/progress.jsonl"), text).unwrap();
        let earlier = mac.setup.record().map(|record| record.run.id);
        assert!(earlier.is_some());
        let earlier = earlier.filter(|_| !new);
        let result = mac.setup.wait_for_header(&mut child, earlier, log);
        assert_eq!(result, Ok(begun), "own {own}, new {new}");
        child.wait(0).unwrap();
    }
}

const APP: &str = "MACUS_SETUP_TEST_APP";
const HOME: &str = "MACUS_SETUP_TEST_HOME";

/// The app is a process of its own here. It starts setup and ends at once.
#[test]
fn setup_goes_on_after_the_app_ended() {
    let mac = Mac::new("setup", "");
    let app = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "detach::tests::start_and_quit",
            "--ignored",
            "--quiet",
        ])
        .env(APP, &mac.bundle.app)
        .env(HOME, &mac.setup.home)
        .stdout(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(app.success());
    assert_eq!(mac.progress(), Some(Progress::Going));
    mac.release();
    wait_until(|| mac.progress() == Some(Progress::Ready), 10);
    assert_eq!(mac.calls(), 1);
}

#[test]
#[ignore = "run by setup_goes_on_after_the_app_ended"]
fn start_and_quit() {
    let (Some(app), Some(home)) = (env::var_os(APP), env::var_os(HOME)) else {
        return;
    };
    let setup = Setup { home: home.into() };
    let start = setup.start_from(app.into()).unwrap();
    assert_eq!(block_on(start.finish()), Ok(Begun::Going));
}
