use super::*;
use std::{fs, os::unix::fs::symlink, sync::OnceLock};
use tempfile::TempDir;

/// A synthetic home. The owner's own identity is never read.
pub(crate) struct Account {
    _temp: TempDir,
    pub store: Store,
}

impl Account {
    pub fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().canonicalize().unwrap();
        let store = Store::new(home);
        Self { _temp: temp, store }
    }

    /// One with an identity. All tests get the same, because creating one
    /// waits for the disk.
    pub fn ready() -> Self {
        static FILES: OnceLock<[(&str, Vec<u8>); 2]> = OnceLock::new();
        let files = FILES.get_or_init(|| {
            let first = Self::new();
            assert!(first.store.load_or_create().is_ok());
            [CERTIFICATE, KEY].map(|name| (name, fs::read(first.folder().join(name)).unwrap()))
        });
        let account = Self::new();
        let folder = account.folder();
        fs::create_dir_all(&folder).unwrap();
        for path in folder.ancestors().take(4) {
            set(path, 0o700);
        }
        for (name, bytes) in files {
            fs::write(folder.join(name), bytes).unwrap();
            set(&folder.join(name), 0o600);
        }
        assert!(account.store.load().is_ok());
        account
    }

    pub fn folder(&self) -> PathBuf {
        self.store.path()
    }
}

fn mode(path: &Path) -> u32 {
    fs::symlink_metadata(path).unwrap().mode() & 0o777
}

fn set(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// Everything below the home: path, mode, inode and contents.
fn contents(account: &Account) -> Vec<(PathBuf, u32, u64, Vec<u8>)> {
    let mut found = Vec::new();
    let mut pending = vec![account.store.home.clone()];
    while let Some(path) = pending.pop() {
        for entry in fs::read_dir(&path).unwrap().flatten() {
            let meta = fs::symlink_metadata(entry.path()).unwrap();
            if meta.is_dir() {
                pending.push(entry.path());
            }
            let bytes = fs::read(entry.path()).unwrap_or_default();
            found.push((entry.path(), meta.mode(), meta.ino(), bytes));
        }
    }
    found.sort();
    found
}

#[test]
fn one_private_identity_is_created_on_request_and_reused() {
    let account = Account::new();
    assert_eq!(account.store.load().err(), Some(Refusal::Missing));
    assert!(contents(&account).is_empty(), "reading creates nothing");

    let first = account.store.load_or_create().ok().unwrap();
    let folder = account.folder();
    assert_eq!(mode(&folder), 0o700);
    assert_eq!(mode(folder.parent().unwrap()), 0o700);
    for name in [KEY, CERTIFICATE] {
        assert_eq!(mode(&folder.join(name)), 0o600);
    }
    // Nothing else stays beside it.
    assert_eq!(fs::read_dir(folder.parent().unwrap()).unwrap().count(), 1);

    let (_, parsed) = X509Certificate::from_der(&first.certificate).unwrap();
    assert_eq!(parsed.subject().to_string(), "CN=Macus.app");
    assert_eq!(parsed.issuer(), parsed.subject());
    let curve = parsed.public_key().algorithm.parameters.as_ref().unwrap();
    assert_eq!(
        curve.as_oid().unwrap().to_id_string(),
        "1.2.840.10045.3.1.7"
    );
    let days = parsed.validity().time_to_expiration().unwrap().whole_days();
    assert!((3_640..=3_650).contains(&days), "{days}");
    assert_eq!(
        first.fingerprint(),
        hex::encode(Sha256::digest(&first.certificate))
    );

    let before = contents(&account);
    for again in [account.store.load(), account.store.load_or_create()] {
        assert_eq!(again.ok().unwrap().fingerprint(), first.fingerprint());
    }
    assert_eq!(contents(&account), before);
}

#[test]
fn copies_starting_together_share_one_identity() {
    let account = Account::new();
    let barrier = std::sync::Barrier::new(8);
    let found = std::thread::scope(|scope| {
        let start = || {
            barrier.wait();
            account.store.load_or_create().ok().unwrap().fingerprint()
        };
        let copies = [(); 8].map(|()| scope.spawn(start));
        copies.map(|copy| copy.join().unwrap())
    });
    assert!(found.iter().all(|one| *one == found[0]), "{found:?}");
    let parent = account.folder().parent().unwrap().to_owned();
    assert_eq!(fs::read_dir(parent).unwrap().count(), 1);
}

#[test]
fn an_interrupted_write_is_never_used() {
    let account = Account::new();
    let parent = account.store.parent(true).ok().unwrap();
    let partial = account.folder().with_file_name(".app-identity-0123");
    fs::create_dir(&partial).unwrap();
    fs::write(partial.join(KEY), "partial").unwrap();
    assert_eq!(account.store.load().err(), Some(Refusal::Missing));
    let identity = account.store.load_or_create().ok().unwrap();
    assert_eq!(fs::read(partial.join(KEY)).unwrap(), b"partial");

    // A second writer that lost the race leaves nothing and replaces nothing.
    create(&parent).unwrap();
    let kept = account.store.load().ok().unwrap();
    assert_eq!(kept.fingerprint(), identity.fingerprint());
    let beside = account.folder().parent().unwrap().to_owned();
    assert_eq!(fs::read_dir(beside).unwrap().count(), 2);
}

/// A certificate for `key`, as PEM, named and dated as given.
fn certificate(key: &KeyPair, name: &str, years: std::ops::Range<i32>) -> String {
    let mut params = CertificateParams::default();
    params.distinguished_name = DistinguishedName::new();
    params.distinguished_name.push(DnType::CommonName, name);
    params.not_before = rcgen::date_time_ymd(years.start, 1, 1);
    params.not_after = rcgen::date_time_ymd(years.end, 1, 1);
    pem("CERTIFICATE", params.self_signed(key).unwrap().der())
}

#[test]
fn an_unsafe_identity_is_refused_and_left_alone() {
    type Damage = fn(&Path);
    let cases: &[(&str, Damage)] = &[
        ("folder readable by others", |f| set(f, 0o750)),
        ("key readable by others", |f| set(&f.join(KEY), 0o640)),
        ("certificate readable by others", |f| {
            set(&f.join(CERTIFICATE), 0o644)
        }),
        ("parent writable by others", |f| {
            set(f.parent().unwrap(), 0o770)
        }),
        ("linked folder", |f| {
            let real = f.with_file_name("elsewhere");
            fs::rename(f, &real).unwrap();
            symlink(real, f).unwrap();
        }),
        ("linked parent", |f| {
            let parent = f.parent().unwrap();
            let real = parent.with_file_name("Elsewhere");
            fs::rename(parent, &real).unwrap();
            symlink(real, parent).unwrap();
        }),
        ("linked key", |f| {
            fs::rename(f.join(KEY), f.join("real")).unwrap();
            symlink(f.join("real"), f.join(KEY)).unwrap();
        }),
        ("folder is a file", |f| {
            fs::remove_dir_all(f).unwrap();
            fs::write(f, "").unwrap();
        }),
        ("missing key", |f| fs::remove_file(f.join(KEY)).unwrap()),
        ("empty folder", |f| {
            for name in [KEY, CERTIFICATE] {
                fs::remove_file(f.join(name)).unwrap();
            }
        }),
        ("not a key", |f| fs::write(f.join(KEY), "text").unwrap()),
        ("large file", |f| {
            fs::write(f.join(KEY), vec![b' '; MAX_FILE + 1]).unwrap()
        }),
        ("another key", |f| {
            let other = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
            fs::write(f.join(KEY), pem("PRIVATE KEY", &other.serialize_der())).unwrap();
        }),
        ("expired", |f| replace(f, NAME, 2020..2021)),
        ("not valid yet", |f| replace(f, NAME, 2090..2091)),
        ("another program's", |f| replace(f, "incus", 2020..2090)),
    ];
    for (name, damage) in cases {
        let account = Account::new();
        assert!(account.store.load_or_create().is_ok());
        damage(&account.folder());
        let before = contents(&account);
        assert_eq!(account.store.load().err(), Some(Refusal::Unsafe), "{name}");
        let created = account.store.load_or_create();
        assert_eq!(created.err(), Some(Refusal::Unsafe), "{name}");
        assert_eq!(contents(&account), before, "{name}");
    }
}

fn replace(folder: &Path, name: &str, years: std::ops::Range<i32>) {
    let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    fs::write(folder.join(CERTIFICATE), certificate(&key, name, years)).unwrap();
    fs::write(folder.join(KEY), pem("PRIVATE KEY", &key.serialize_der())).unwrap();
}

/// The cases above differ from a working identity only in what they name.
#[test]
fn a_replaced_identity_works_when_nothing_is_wrong_with_it() {
    let account = Account::new();
    assert!(account.store.load_or_create().is_ok());
    replace(&account.folder(), NAME, 2020..2090);
    assert!(account.store.load().is_ok());
}

#[test]
fn a_token_leaves_its_file_only_once() {
    let account = Account::new();
    assert_eq!(account.store.token_file().err(), Some(Refusal::Missing));
    assert!(account.store.load_or_create().is_ok());
    let write = |text: &str, mode| {
        let file = account.store.token_file().ok().unwrap();
        assert_eq!(file.path.parent(), Some(&*account.folder()));
        fs::write(&file.path, text).unwrap();
        set(&file.path, mode);
        file
    };
    let token = STANDARD.encode(r#"{"client_name":"Macus.app"}"#);
    let file = write(&format!("{token}\n"), 0o600);
    let path = file.path.clone();
    assert_eq!(file.take(), Some(token.clone()));
    assert!(!path.exists());

    let long = STANDARD.encode(vec![0; MAX_TOKEN]);
    for (text, mode) in [
        (token.as_str(), 0o644),
        ("", 0o600),
        ("not base64!", 0o600),
        ("\"}, \"x\": \"", 0o600),
        (long.as_str(), 0o600),
    ] {
        let file = write(text, mode);
        let path = file.path.clone();
        assert_eq!(file.take(), None);
        assert!(!path.exists());
    }

    // An unread file goes too. One from a crash goes with a later attempt.
    let unread = write(&token, 0o600);
    let path = unread.path.clone();
    drop(unread);
    assert!(!path.exists());
    let old = account.folder().join("enrollment-0123.token");
    let recent = account.folder().join("enrollment-4567.token");
    for file in [&old, &recent] {
        fs::write(file, &token).unwrap();
    }
    let then = SystemTime::now() - 2 * LEFTOVER;
    let file = File::options().write(true).open(&old).unwrap();
    file.set_modified(then).unwrap();
    drop(account.store.token_file());
    assert!(!old.exists() && recent.exists());
    assert!(account.store.load().is_ok());
}
