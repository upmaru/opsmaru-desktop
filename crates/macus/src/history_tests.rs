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
            .all(|(n, r)| r.pos.unwrap().seq == n as u64 + 1
                && !r.request.fields().search_text().contains("gap"))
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
    let text = rows[2].request.fields().search_text();
    assert!(text.contains("Sequence gap: 7") && text.contains("7 dropped"));
    assert!(!text.contains("ignored-field"));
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
    let account = crate::identity::tests::Account::new();
    let tokens = crate::enrollment::tests::unused();
    let (acted, _) = async_channel::bounded(1);
    let (made, _creations) = async_channel::bounded(1);
    let state = root.path().to_owned();
    let mut driver = crate::Driver::new(state, tx, (acted, made), account.store, tokens);
    driver.interest.window = true;
    driver.interest.page = observation::Page::History;
    driver.apply(observation::Event::Offline);
    driver.update_history(None);
    let saved = driver.access.clone().unwrap();
    assert_eq!(saved.rows.len(), 1);

    driver.joined = true;
    driver.update_history(Some(vec![record(1)]));
    let live = driver.access.as_ref().unwrap();
    assert_eq!(live.source, observation::AccessSource::Live);
    assert!(saved.context.same_reader(&live.context));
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
    let unsafe_access = driver.access.as_ref().unwrap();
    assert_eq!(unsafe_access.source, observation::AccessSource::Unsafe);
    assert!(unsafe_access.rows.is_empty());
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    driver.update_history(None);
    assert!(
        !saved
            .context
            .same_reader(&driver.access.as_ref().unwrap().context)
    );
}

#[test]
fn structured_fields_preserve_legacy_search_and_loss_without_parsing_display_text() {
    let value = json!({"v":1, "path":"/one   two · Sequence gap: literal", "method":"GET",
        "admitted_as":"local owner", "outcome":"not found", "dropped_before":3, "headers":"secret"});
    let row = Row::parse(&value, Some("legacy".into())).unwrap().request;
    let row = row.fields();
    assert_eq!(row.id, "legacy");
    assert_eq!(
        row.path.as_deref(),
        Some("/one   two · Sequence gap: literal")
    );
    assert!(row.time.is_none() && row.status.is_none() && row.protocol.is_none());
    assert_eq!(
        row.search_text(),
        "—   —   GET   /one   two · Sequence gap: literal   —   local owner   not found · 3 dropped before"
    );
    assert!(Row::parse(&value, None).is_none());

    let mut h = History::default();
    let mut third = record(3);
    third["outcome"] = json!("ok · Sequence gap: literal");
    h.live(vec![record(1), third]);
    let original = h.published_rows();
    assert_eq!(original[1].fields().sequence_gap, Some(1));
    let cached = original[1].normalized_search_text();
    assert!(cached.ends_with("sequence gap: 1"));
    h.live(vec![record(2), record(3)]);
    let current = h.published_rows();
    assert_eq!(current.len(), 3);
    assert!(Arc::ptr_eq(&original[0], &current[0]));
    assert!(std::ptr::eq(cached, original[1].normalized_search_text()));
    assert!(
        current[2]
            .normalized_search_text()
            .ends_with("sequence gap: literal")
    );
    assert_eq!(current[2].fields().id, original[1].fields().id);
    assert_eq!(current[2].fields().sequence_gap, None);
    assert_eq!(original[1].fields().sequence_gap, Some(1));
    assert_eq!(
        current[2].fields().search_text(),
        "2026-01-01T00:00:00Z   incus   GET   /1.0   200   ok · Sequence gap: literal"
    );
}
