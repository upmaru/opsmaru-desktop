use super::*;
use serde_json::json;
use std::{
    fs,
    io::Write,
    os::unix::fs::{PermissionsExt, symlink},
    path::PathBuf,
};
fn record(seq: u64) -> Value {
    json!({"v":1,"id":format!("0123456789abcdef-{seq}"),"time":"2026-01-01T00:00:00Z","protocol":"incus","method":"GET","path":"/1.0","status":200})
}
fn setup() -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let logs = root.path().join("logs");
    fs::create_dir(&logs).unwrap();
    fs::set_permissions(&logs, fs::Permissions::from_mode(0o700)).unwrap();
    (root, logs.join(FILE))
}
fn append(path: &Path, range: std::ops::RangeInclusive<u64>) {
    let mut f = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .unwrap();
    for n in range {
        writeln!(f, "{}", record(n)).unwrap();
    }
}
#[test]
fn file_fills_a_burst_larger_than_the_join_ring() {
    let (root, file) = setup();
    append(&file, 1..=1);
    let mut history = History::default();
    history.follow(root.path()).unwrap();
    history.live((107..=306).map(record).collect());
    assert!(!history.is_live());
    append(&file, 2..=306);
    history.follow(root.path()).unwrap();
    assert!(history.is_live());
    assert_eq!(history.rows().count(), 306);
    assert!(
        history
            .rows()
            .enumerate()
            .all(|(n, r)| r.pos.unwrap().seq == n as u64 + 1 && !r.text.contains("gap"))
    );
    history.disconnected();
    assert!(!history.is_live());
    history.live(vec![record(306), record(307)]);
    assert!(history.is_live());
    assert_eq!(history.rows().count(), 307);
}

#[test]
fn initial_bound_rotation_partial_lines_and_legacy_identity() {
    let (root, file) = setup();
    let mut history = History::default();
    append(&file, 1..=5050);
    fs::rename(&file, file.with_extension("log.0")).unwrap();
    append(&file, 5051..=5100);
    history.follow(root.path()).unwrap();
    assert_eq!(history.rows().count(), 5000);
    assert_eq!(history.rows().next().unwrap().pos.unwrap().seq, 101);
    let mut legacy = record(5101);
    legacy.as_object_mut().unwrap().remove("id");
    let mut writer = fs::OpenOptions::new().append(true).open(&file).unwrap();
    write!(writer, "{legacy}").unwrap();
    history.follow(root.path()).unwrap();
    assert_eq!(history.rows().count(), 5000);
    writeln!(writer).unwrap();
    fs::rename(&file, file.with_extension("log.0")).unwrap();
    append(&file, 5102..=5102);
    history.follow(root.path()).unwrap();
    history.follow(root.path()).unwrap();
    assert_eq!(history.rows().count(), 5002);
    assert_eq!(history.rows().filter(|r| r.pos.is_none()).count(), 1);
}

#[test]
fn loss_order_redaction_and_boot_identity() {
    let mut history = History::default();
    let mut dropped = record(10);
    dropped["dropped_before"] = json!(7);
    dropped["authorization"] = json!("ignored-field");
    let mut restarted = record(1);
    restarted["id"] = json!("0000000000000001-1");
    history.live(vec![record(1), dropped, record(2), restarted, record(10)]);
    let rows = history.rows().collect::<Vec<_>>();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[2].pos.unwrap().seq, 10);
    assert!(rows[2].text.contains("Sequence gap: 7") && rows[2].text.contains("7 dropped"));
    assert!(!rows[2].text.contains("ignored-field"));
    assert_eq!(rows[3].pos.unwrap().boot, 1);
}

#[test]
fn missing_logs_are_empty_and_unsafe_files_are_refused() {
    let (root, file) = setup();
    let mut h = History::default();
    h.follow(root.path()).unwrap();
    assert_eq!(h.rows().count(), 0);
    append(&file, 1..=2);
    let archive = file.with_extension("log.0");
    symlink(&file, &archive).unwrap();
    assert_eq!(h.follow(root.path()), Err(Error::Unsafe));
    assert_eq!(h.rows().count(), 0);
    fs::set_permissions(file.parent().unwrap(), fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(h.follow(root.path()), Err(Error::Unsafe));
}

#[test]
fn retained_rows_are_bounded() {
    let mut h = History::default();
    for i in 1..=50_005 {
        h.live(vec![record(i)]);
    }
    assert_eq!(h.rows().count(), 50_000);
    assert_eq!(h.rows().next().unwrap().pos.unwrap().seq, 6);
    assert_eq!(h.ids.len(), CAP);
}

#[test]
fn unchanged_notifications_keep_the_published_rows_until_a_real_change() {
    use std::sync::Arc;

    let (root, file) = setup();
    append(&file, 1..=1);
    let (tx, _) = async_channel::bounded(1);
    let mut driver = crate::Driver::new(root.path().to_owned(), tx);
    driver.interest.window = true;
    driver.interest.history = true;
    driver.apply(observation::Event::Offline);
    driver.update_history(None);
    let saved = driver.access.clone().unwrap();
    assert_eq!(saved.rows.len(), 1);

    driver.joined = true;
    driver.update_history(Some(vec![record(1)]));
    let live = driver.access.as_ref().unwrap();
    assert_eq!(live.label, "Live history");
    assert!(Arc::ptr_eq(&saved.rows, &live.rows));

    append(&file, 2..=2);
    driver.update_history(None);
    assert!(Arc::ptr_eq(
        &saved.rows,
        &driver.access.as_ref().unwrap().rows
    ));
    driver.update_history(Some(vec![record(2)]));
    let updated = driver.access.as_ref().unwrap();
    assert!(!Arc::ptr_eq(&saved.rows, &updated.rows));
    assert_eq!(updated.rows.len(), 2);

    // A cached result cannot bypass the ownership check.
    fs::set_permissions(&file, fs::Permissions::from_mode(0o666)).unwrap();
    driver.update_history(None);
    assert!(driver.access.as_ref().unwrap().rows.is_empty());
}
