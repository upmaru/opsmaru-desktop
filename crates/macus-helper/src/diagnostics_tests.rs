use super::*;
use std::fs;
use tempfile::{TempDir, tempdir};

fn mac(log: Option<&str>) -> (TempDir, Setup) {
    let dir = tempdir().unwrap();
    let setup = Setup {
        home: dir.path().canonicalize().unwrap(),
    };
    fs::create_dir_all(setup.state().join("setup")).unwrap();
    if let Some(log) = log {
        fs::write(setup.state().join("setup/start.log"), log).unwrap();
    }
    (dir, setup)
}

fn status(error: &str) -> Status {
    Status {
        state: "failed".into(),
        error: Some(error.into()),
        server_ready: Some(true),
        runtime_ready: Some(false),
        upgrade_available: None,
        uptime: Some(72),
    }
}

#[test]
fn has_the_status_and_the_end_of_the_log() {
    let log: String = (1..=250).map(|n| format!("line {n}\n")).collect();
    let (_dir, setup) = mac(Some(&log));
    let text = setup.describe(Ok(status("No answer.")));
    let head = format!(
        "Macus {}\n\nRuntime status\nstate: failed\nlast_error: No answer.\nserver_ready: true\nruntime_ready: false\nuptime_seconds: 72\n\nEnd of the setup log\nline 51\n",
        env!("CARGO_PKG_VERSION")
    );
    assert!(text.starts_with(&head), "{text}");
    assert!(text.ends_with("line 249\nline 250\n"));
}

#[test]
fn holds_no_secret_and_not_the_name_of_the_home_folder() {
    let (_dir, setup) = mac(None);
    let home = setup.home.display();
    let log = format!(
        "Using {home}/.tama/incus-mac\n\
         MACUS_TOKEN=marker-one\n\
         curl -H 'Authorization: Bearer marker-two' https://user:marker-three@example.com\n\
         --password marker-four\n\
         {{\"secret\":\"marker-five\"}}\n\
         -----BEGIN PRIVATE KEY-----\n\
         marker-six\n\
         -----END PRIVATE KEY-----\n\
         \u{1b}[31mdone\u{202e}\n"
    );
    fs::write(setup.state().join("setup/start.log"), log).unwrap();
    let error = format!("Cannot read {home}/x with token=marker-seven");
    let text = setup.describe(Ok(status(&error)));
    assert!(!text.contains("marker"), "{text}");
    assert!(!text.contains(&home.to_string()));
    assert!(text.contains("Using ~/.tama/incus-mac\n"));
    assert!(text.contains("last_error: Cannot read ~/x with token=••••••\n"));
    assert!(text.ends_with("[31mdone\n"));
}

/// The error is cut to a length. That must not hide a secret from the rules, or
/// the home folder.
#[test]
fn half_a_secret_is_none_either() {
    let (_dir, setup) = mac(None);
    let home = setup.home.display().to_string();
    let name = home.rsplit('/').next().unwrap();
    for before in 230..310 {
        let before = "x".repeat(before);
        for secret in [
            "https://user:marker@example.com",
            "TOKEN=marker",
            "Bearer marker",
            &format!("{home}/file"),
        ] {
            let text = setup.describe(Ok(status(&format!("{before} {secret} after"))));
            assert!(!text.contains("mark"), "{text}");
            assert!(!text.contains(&name[..4]), "{text}");
        }
    }
    let text = setup.describe(Ok(status("Two\nlines\u{1b} of --password\nmarker")));
    assert!(!text.contains("marker") && text.contains("last_error: Two lines"));
}

#[test]
fn says_what_is_missing() {
    let (_dir, setup) = mac(None);
    let text = setup.describe(Err(Error::Helper(Failure::Timeout)));
    assert!(text.contains("Runtime status\nNot available: Helper(Timeout)\n"));
    assert!(text.ends_with("There is no log.\n"));
    let (_dir, setup) = mac(Some(""));
    assert!(
        setup
            .describe(Err(Error::Busy))
            .ends_with("The log is empty.\n")
    );
}

#[test]
fn a_huge_log_is_cut() {
    let long = "x".repeat(3000);
    let start = "early ".repeat(TAIL as usize / 6);
    let (_dir, setup) = mac(Some(&format!("{start}\n{long}\nend\n")));
    let text = setup.describe(Err(Error::Busy));
    let log = text.split_once("log\n").unwrap().1;
    // The first line lost its beginning, so it is left out.
    assert_eq!(log, format!("{}…\nend\n", "x".repeat(LINE)));
}

#[test]
fn a_key_that_began_before_the_cut_is_left_out() {
    let key = "marker-key\n".repeat(TAIL as usize / 11);
    let log = format!("-----BEGIN PRIVATE KEY-----\n{key}-----END PRIVATE KEY-----\nend\n");
    let (_dir, setup) = mac(Some(&log));
    let text = setup.describe(Err(Error::Busy));
    assert!(text.ends_with("setup log\nend\n"), "{}", &text[..200]);
}
