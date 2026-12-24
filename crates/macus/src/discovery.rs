use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::Value;
use url::Url;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Missing,
    NotSetUp,
    Credential,
    Unsafe,
    Malformed,
    Unreadable,
}

#[derive(Clone, Eq, PartialEq)]
pub struct Endpoint {
    pub url: Url,
    pub fingerprint: String,
    pub token: String,
}

impl Endpoint {
    /// Host and port, as in a `Host` header.
    pub fn authority(&self) -> &str {
        &self.url[url::Position::BeforeHost..url::Position::AfterPort]
    }
}

impl std::fmt::Debug for Endpoint {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Endpoint")
            .field("url", &self.url)
            .field("fingerprint", &self.fingerprint)
            .field("token", &"redacted")
            .finish()
    }
}

const FLAG: &str = "--state-dir";
const MAX_METADATA: usize = 65_536;
const MAX_TOKEN: usize = 256;

pub fn select(
    args: &[String],
    settings: Option<&str>,
    env: &HashMap<String, String>,
    home: &Path,
) -> Result<PathBuf, Error> {
    if let Some(value) = argument(args)? {
        return checked(value);
    }
    if let Some(value) = settings {
        return checked(value);
    }
    let key = if env.contains_key("MACUS_STATE_DIR") {
        "MACUS_STATE_DIR"
    } else {
        "TIM_STATE_DIR"
    };
    if let Some(value) = env.get(key) {
        return checked(value);
    }
    if !home.is_absolute() {
        return Err(Error::Invalid);
    }
    Ok(home.join(".tama/incus-mac"))
}

fn argument(args: &[String]) -> Result<Option<&str>, Error> {
    let mut found: Option<&str> = None;
    let mut index = 0;
    while index < args.len() {
        let argument = &args[index];
        let mut value: Option<&str> = None;
        if argument == FLAG {
            let next = index + 1;
            if next >= args.len() {
                return Err(Error::Invalid);
            }
            value = Some(args[next].as_str());
            index = next;
        } else if let Some(rest) = argument
            .strip_prefix(FLAG)
            .and_then(|rest| rest.strip_prefix('='))
        {
            value = Some(rest);
        }
        if let Some(value) = value {
            if found.is_some() {
                return Err(Error::Invalid);
            }
            found = Some(value);
        }
        index += 1;
    }
    Ok(found)
}

fn checked(value: &str) -> Result<PathBuf, Error> {
    if !value.starts_with('/')
        || value.contains('\0')
        || value.contains('\n')
        || value.contains('\r')
    {
        return Err(Error::Invalid);
    }
    Ok(PathBuf::from(value))
}

pub fn discover(state: &Path) -> Result<Endpoint, Error> {
    if !state.is_absolute() {
        return Err(Error::Invalid);
    }
    let state_directory = state_dir(state)?;
    let server = private_dir(&state_directory, "server").map_err(|error| match error {
        Error::Missing => Error::NotSetUp,
        error => error,
    })?;
    let bytes = metadata(&server)?;
    let (url, fingerprint) = parse_metadata(&bytes).ok_or(Error::Malformed)?;
    let token = credential(&server).ok_or(Error::Credential)?;
    Ok(Endpoint {
        url,
        fingerprint,
        token,
    })
}

fn metadata(server: &File) -> Result<Vec<u8>, Error> {
    let file = private_file(server, "endpoint.json").map_err(|error| match error {
        Error::Missing => Error::NotSetUp,
        error => error,
    })?;
    read_limited(&file, MAX_METADATA)
}

/// The published document as it is on disk. Macus writes a new one each time
/// its server starts, so it also changes when the endpoint stays the same.
pub fn publication(state: &Path) -> Option<Vec<u8>> {
    metadata(&private_dir(&state_dir(state).ok()?, "server").ok()?).ok()
}

use rustix::fs::{Mode, OFlags, openat};
use rustix::process::getuid;
use std::os::unix::fs::MetadataExt;

pub fn component(parent: &File, name: &str, dir: bool) -> Result<File, Error> {
    if matches!(name, "" | "." | "..") || name.contains('/') {
        return Err(Error::Invalid);
    }
    let mut flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
    if dir {
        flags |= OFlags::DIRECTORY;
    }
    openat(parent, name, flags, Mode::empty())
        .map(File::from)
        .map_err(|err| match err {
            rustix::io::Errno::NOENT => Error::Missing,
            rustix::io::Errno::LOOP | rustix::io::Errno::NOTDIR => Error::Unsafe,
            _ => Error::Unreadable,
        })
}

pub fn system_alias(path: &Path) -> PathBuf {
    #[cfg(target_os = "macos")]
    for (prefix, dest) in [("/var", "/private/var"), ("/tmp", "/private/tmp")] {
        if let Ok(rest) = path.strip_prefix(prefix)
            && std::fs::read_link(prefix)
                .is_ok_and(|target| target == Path::new(&dest[1..]) || target == Path::new(dest))
        {
            return Path::new(dest).join(rest);
        }
    }
    path.to_owned()
}

/// Validate the opened descriptors from the filesystem root down. No
/// checked ancestor is resolved again when opening its child.
pub fn state_dir(state: &Path) -> Result<File, Error> {
    let state = system_alias(state);
    let mut parts = state
        .strip_prefix("/")
        .map_err(|_| Error::Invalid)?
        .iter()
        .peekable();
    if parts.peek().is_none() {
        return Err(Error::Unsafe);
    }
    let mut dir = File::open("/").map_err(|_| Error::Unreadable)?;
    let uid = getuid().as_raw();
    while let Some(part) = parts.next() {
        dir = component(&dir, part.to_str().ok_or(Error::Invalid)?, true)?;
        let meta = dir.metadata().map_err(|_| Error::Unreadable)?;
        let last = parts.peek().is_none();
        let root_parent = !last && meta.uid() == 0;
        let sticky = root_parent && meta.mode() & 0o1000 != 0;
        if (!root_parent && meta.uid() != uid) || (!sticky && meta.mode() & 0o022 != 0) {
            return Err(Error::Unsafe);
        }
    }
    Ok(dir)
}

fn private(parent: &File, name: &str, dir: bool) -> Result<File, Error> {
    let file = component(parent, name, dir)?;
    let m = file.metadata().map_err(|_| Error::Unreadable)?;
    let expected = if dir { 0o700 } else { 0o600 };
    if m.uid() != getuid().as_raw() || m.mode() & 0o777 != expected || (!dir && !m.is_file()) {
        return Err(Error::Unsafe);
    }
    Ok(file)
}

pub fn private_dir(parent: &File, name: &str) -> Result<File, Error> {
    private(parent, name, true)
}
/// Macus permits read bits on the log inside its owner-only directory.
pub fn log_file(parent: &File, name: &str) -> Result<File, Error> {
    let file = component(parent, name, false)?;
    let m = file.metadata().map_err(|_| Error::Unreadable)?;
    if m.uid() != getuid().as_raw() || m.mode() & 0o022 != 0 || !m.is_file() {
        return Err(Error::Unsafe);
    }
    Ok(file)
}

pub fn private_file(parent: &File, name: &str) -> Result<File, Error> {
    private(parent, name, false)
}
fn credential(server: &File) -> Option<String> {
    let file = private_file(server, "local-cli.token").ok()?;
    let bytes = read_limited(&file, MAX_TOKEN).ok()?;
    let text = std::str::from_utf8(&bytes).ok()?;
    parse_token(text)
}

fn parse_metadata(bytes: &[u8]) -> Option<(Url, String)> {
    let document: Value = serde_json::from_slice(bytes).ok()?;
    let object = document.as_object()?;
    if object.get("schema_version")?.as_u64()? != 1 {
        return None;
    }
    let fingerprint = object.get("certificate_fingerprint")?.as_str()?;
    if fingerprint.len() != 64 || !fingerprint.bytes().all(is_lower_hex) {
        return None;
    }
    let url = base_url(object.get("url")?.as_str()?)?;
    Some((url, fingerprint.to_owned()))
}

fn base_url(text: &str) -> Option<Url> {
    let host = text.strip_prefix("https://")?;
    let authority = host.strip_suffix('/').unwrap_or(host);
    if text.len() > 2048
        || authority.contains(['/', '\\', '@'])
        || text.chars().any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return None;
    }
    let url = Url::parse(text).ok()?;
    if url.scheme() != "https"
        || url.host_str().is_none_or(str::is_empty)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
        || url.port_or_known_default()? == 0
    {
        return None;
    }

    Some(url)
}

fn parse_token(text: &str) -> Option<String> {
    let trimmed = text.trim_matches(|ch| ch == '\n' || ch == '\r');
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() != 3 || parts[0] != "macus" {
        return None;
    }
    let id = parts[1];
    if id.len() != 16 || !id.bytes().all(is_lower_hex) {
        return None;
    }
    let secret = parts[2];
    if secret.len() != 43
        || !secret
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return None;
    }
    Some(format!("macus.{id}.{secret}"))
}

fn is_lower_hex(byte: u8) -> bool {
    byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
}

pub fn read_limited(file: &File, limit: usize) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Unreadable)?;
    if bytes.len() > limit {
        return Err(Error::Unsafe);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    // Synthetic fixtures below the temp area, laid out by hand as `macus start` would leave it,
    // mirroring the Swift `StateFixture`, `StateSelectionTests`, `EndpointDiscoveryTests` and
    // `GatewayClientTests` discovery cases. No server, socket or executable is involved.
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::TempDir;

    const URL: &str = "https://127.0.0.1:8443";

    fn fingerprint() -> String {
        "ab".repeat(32)
    }

    fn token() -> String {
        format!("macus.0123456789abcdef.{}", "s".repeat(43))
    }

    fn metadata() -> String {
        metadata_with(URL, &fingerprint())
    }

    fn metadata_with(url: &str, fingerprint: &str) -> String {
        format!(r#"{{"schema_version":1,"url":"{url}","certificate_fingerprint":"{fingerprint}"}}"#)
    }

    struct Fixture {
        root: TempDir,
        state: PathBuf,
    }

    impl Fixture {
        fn new(server: bool, endpoint: bool, credential: bool) -> Self {
            let root = TempDir::new().unwrap();
            let state = root.path().join("state");
            make_directory(&state);
            if server {
                make_directory(&state.join("server"));
            }
            if endpoint {
                write_private(&state.join("server/endpoint.json"), metadata().as_bytes());
            }
            if credential {
                write_private(
                    &state.join("server/local-cli.token"),
                    format!("{}\n", token()).as_bytes(),
                );
            }
            Self { root, state }
        }

        fn server(&self) -> PathBuf {
            self.state.join("server")
        }

        fn endpoint(&self) -> PathBuf {
            self.server().join("endpoint.json")
        }

        fn credential(&self) -> PathBuf {
            self.server().join("local-cli.token")
        }
    }

    fn make_directory(path: &Path) {
        std::fs::create_dir(path).unwrap();
        set_mode(path, 0o700);
    }

    fn write_private(path: &Path, contents: &[u8]) {
        std::fs::write(path, contents).unwrap();
        set_mode(path, 0o600);
    }

    fn set_mode(path: &Path, mode: u32) {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    fn snapshot(root: &Path) -> Vec<(PathBuf, u32, u64)> {
        fn walk(directory: &Path, entries: &mut Vec<(PathBuf, u32, u64)>) {
            let Ok(children) = std::fs::read_dir(directory) else {
                return;
            };
            for child in children.flatten() {
                let path = child.path();
                if let Ok(metadata) = std::fs::symlink_metadata(&path) {
                    entries.push((path.clone(), metadata.permissions().mode(), metadata.len()));
                    if metadata.is_dir() {
                        walk(&path, entries);
                    }
                }
            }
        }
        let mut entries = Vec::new();
        if let Ok(metadata) = std::fs::symlink_metadata(root) {
            entries.push((
                root.to_path_buf(),
                metadata.permissions().mode(),
                metadata.len(),
            ));
        }
        walk(root, &mut entries);
        entries.sort();
        entries
    }

    #[test]
    fn selection_follows_the_cli_order_and_names_without_inspecting() {
        let home = Path::new("/Users/owner");
        let env = HashMap::new();
        assert_eq!(
            select(&[], None, &env, home).unwrap(),
            Path::new("/Users/owner/.tama/incus-mac")
        );

        let mut env = HashMap::new();
        env.insert(
            "TIM_STATE_DIR".to_string(),
            "/private/tmp/legacy".to_string(),
        );
        env.insert(
            "MACUS_STATE_DIR".to_string(),
            "/private/tmp/current".to_string(),
        );
        assert_eq!(
            select(&[], None, &env, home).unwrap(),
            Path::new("/private/tmp/current")
        );
        env.remove("MACUS_STATE_DIR");
        assert_eq!(
            select(&[], None, &env, home).unwrap(),
            Path::new("/private/tmp/legacy")
        );
        env.insert("MACUS_STATE_DIR".to_string(), "relative".to_string());
        assert_eq!(select(&[], None, &env, home), Err(Error::Invalid));

        let env = HashMap::from([(
            "MACUS_STATE_DIR".to_string(),
            "/private/tmp/env".to_string(),
        )]);
        assert_eq!(
            select(&[], Some("/private/tmp/settings"), &env, home).unwrap(),
            Path::new("/private/tmp/settings")
        );
        let arguments = vec![
            "--state-dir".to_string(),
            "/private/tmp/argument".to_string(),
        ];
        assert_eq!(
            select(&arguments, Some("/private/tmp/settings"), &env, home).unwrap(),
            Path::new("/private/tmp/argument")
        );
        let arguments = vec!["--state-dir=/private/tmp/equals".to_string()];
        assert_eq!(
            select(&arguments, None, &env, home).unwrap(),
            Path::new("/private/tmp/equals")
        );
        // Arguments the platform adds at launch are left alone.
        let arguments = vec![
            "-psn_0_12345".to_string(),
            "-NSDocumentRevisionsDebugMode".to_string(),
            "YES".to_string(),
            "--state-dir".to_string(),
            "/private/tmp/argument".to_string(),
        ];
        assert_eq!(
            select(&arguments, None, &env, home).unwrap(),
            Path::new("/private/tmp/argument")
        );
        assert_eq!(
            select(&["-psn_0_12345".to_string()], None, &env, home).unwrap(),
            Path::new("/private/tmp/env")
        );
    }

    #[test]
    fn unusable_selections_are_refused_without_falling_back() {
        let home = Path::new("/Users/owner");
        let env = HashMap::from([(
            "MACUS_STATE_DIR".to_string(),
            "/private/tmp/env".to_string(),
        )]);
        for args in [
            vec!["--state-dir".to_string()],
            vec!["--state-dir".to_string(), "relative".to_string()],
            vec!["--state-dir=".to_string()],
            vec!["--state-dir".to_string(), "-psn_0_1".to_string()],
            vec!["--state-dir".to_string(), "/a\nb".to_string()],
            vec!["--state-dir".to_string(), "/a\0b".to_string()],
            vec![
                "--state-dir".to_string(),
                "/a".to_string(),
                "--state-dir".to_string(),
                "/b".to_string(),
            ],
            vec![
                "--state-dir=/a".to_string(),
                "--state-dir".to_string(),
                "/a".to_string(),
            ],
        ] {
            assert_eq!(
                select(&args, Some("/private/tmp/settings"), &env, home),
                Err(Error::Invalid),
                "{args:?}"
            );
        }
        assert_eq!(
            select(&[], Some("relative"), &env, home),
            Err(Error::Invalid)
        );
        assert_eq!(select(&[], Some(""), &env, home), Err(Error::Invalid));
    }

    #[test]
    fn absent_state_and_late_publication_are_named_and_nothing_is_created() {
        assert_eq!(discover(Path::new("relative")), Err(Error::Invalid));
        let root = TempDir::new().unwrap();
        let missing = root.path().join("state");
        assert_eq!(discover(&missing), Err(Error::Missing));
        assert!(!missing.exists());

        let bare = Fixture::new(false, false, false);
        assert_eq!(discover(&bare.state), Err(Error::NotSetUp));
        assert!(!bare.server().exists());

        let unpublished = Fixture::new(true, false, false);
        assert_eq!(discover(&unpublished.state), Err(Error::NotSetUp));
        assert!(!unpublished.endpoint().exists());

        // A late publication is found on the next read; discovery itself never waits or creates.
        write_private(&unpublished.endpoint(), metadata().as_bytes());
        write_private(&unpublished.credential(), token().as_bytes());
        let found = discover(&unpublished.state).unwrap();
        assert_eq!(found.url.scheme(), "https");
        assert_eq!(found.url.host_str(), Some("127.0.0.1"));
        assert_eq!(found.url.port(), Some(8443));
        assert_eq!(found.fingerprint, fingerprint());
        assert_eq!(found.token, token());
    }

    #[test]
    fn a_published_endpoint_is_found_and_never_shown_in_debug() {
        let fixture = Fixture::new(true, true, true);
        let before = snapshot(&fixture.state);
        let found = discover(&fixture.state).unwrap();
        assert_eq!(discover(&fixture.state).unwrap(), found);
        assert_eq!(snapshot(&fixture.state), before);
        assert_eq!(found.url.scheme(), "https");
        assert_eq!(found.url.host_str(), Some("127.0.0.1"));
        assert_eq!(found.url.port(), Some(8443));
        assert!(found.url.username().is_empty());
        assert_eq!(found.fingerprint, fingerprint());
        assert_eq!(found.token, token());
        let debug = format!("{found:?}");
        assert!(!debug.contains("macus."), "{debug}");
        assert!(!debug.contains(&"s".repeat(43)), "{debug}");
        assert!(debug.contains("redacted"), "{debug}");
    }

    #[test]
    fn unsafe_ownership_is_refused_before_anything_is_read() {
        let open = Fixture::new(true, true, true);
        set_mode(&open.state, 0o777);
        assert_eq!(discover(&open.state), Err(Error::Unsafe));
        set_mode(&open.state, 0o700);

        let loose = Fixture::new(true, true, true);
        set_mode(&loose.server(), 0o755);
        assert_eq!(discover(&loose.state), Err(Error::Unsafe));

        let readable = Fixture::new(true, true, true);
        set_mode(&readable.endpoint(), 0o644);
        assert_eq!(discover(&readable.state), Err(Error::Unsafe));

        let exposed_credential = Fixture::new(true, true, true);
        set_mode(&exposed_credential.credential(), 0o644);
        assert_eq!(discover(&exposed_credential.state), Err(Error::Credential));

        // A link is never followed, even to a well-formed endpoint.
        let linked = Fixture::new(true, true, true);
        let real = linked.server().join("elsewhere.json");
        std::fs::rename(linked.endpoint(), &real).unwrap();
        std::os::unix::fs::symlink(&real, linked.endpoint()).unwrap();
        assert_eq!(discover(&linked.state), Err(Error::Unsafe));

        // A linked state directory is refused too.
        let root = TempDir::new().unwrap();
        let real = root.path().join("real");
        make_directory(&real);
        let link = root.path().join("state");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert_eq!(discover(&link), Err(Error::Unsafe));
    }

    #[test]
    fn an_ancestor_other_users_can_write_is_refused() {
        let root = TempDir::new().unwrap();
        let loose = root.path().join("loose");
        make_directory(&loose);
        set_mode(&loose, 0o777);
        let state = loose.join("state");
        make_directory(&state);
        assert_eq!(discover(&state), Err(Error::Unsafe));
        set_mode(&loose, 0o700);
    }

    #[test]
    fn malformed_endpoint_metadata_is_reported_as_such() {
        let fingerprint = fingerprint();
        for metadata in [
            "not json".to_owned(),
            "{}".to_owned(),
            metadata_with(URL, &"AB".repeat(32)),
            metadata_with(URL, &(fingerprint.clone() + "0")),
            metadata_with("http://127.0.0.1:8443", &fingerprint),
            metadata_with("https://127.0.0.1:8443/path", &fingerprint),
            metadata_with("https://u@127.0.0.1:8443", &fingerprint),
            metadata_with("https://127.0.0.1:8443?x=1", &fingerprint),
            metadata_with("https://127.0.0.1:8443#fragment", &fingerprint),
            metadata_with("not a url", &fingerprint),
            format!(
                r#"{{"schema_version":2,"url":"{URL}","certificate_fingerprint":"{fingerprint}"}}"#
            ),
            format!(r#"{{"schema_version":1,"certificate_fingerprint":"{fingerprint}"}}"#),
        ] {
            let fixture = Fixture::new(true, true, true);
            write_private(&fixture.endpoint(), metadata.as_bytes());
            assert_eq!(
                discover(&fixture.state),
                Err(Error::Malformed),
                "{metadata}"
            );
        }
    }

    #[test]
    fn a_published_endpoint_without_a_usable_credential_says_so() {
        let missing = Fixture::new(true, true, false);
        assert_eq!(discover(&missing.state), Err(Error::Credential));

        for malformed in [
            "not a token".to_owned(),
            format!("macus.0123456789abcde.{}", "s".repeat(43)),
            format!("MACUS.0123456789abcdef.{}", "s".repeat(43)),
            format!("macus.0123456789ABCDEF.{}", "s".repeat(43)),
            format!("macus.0123456789abcdef.{}", "s".repeat(42)),
            format!("macus.0123456789abcdef.{}", "s".repeat(44)),
            format!("macus.0123456789abcdef.{}.extra", "s".repeat(43)),
        ] {
            let fixture = Fixture::new(true, true, true);
            write_private(&fixture.credential(), format!("{malformed}\n").as_bytes());
            assert_eq!(
                discover(&fixture.state),
                Err(Error::Credential),
                "{malformed}"
            );
        }
    }

    #[test]
    fn oversized_endpoint_metadata_is_refused() {
        let fixture = Fixture::new(true, true, true);
        write_private(&fixture.endpoint(), &vec![b'x'; MAX_METADATA + 1]);
        assert_eq!(discover(&fixture.state), Err(Error::Unsafe));
    }

    #[test]
    fn helpers_open_only_private_components_and_report_missing() {
        let fixture = Fixture::new(true, true, true);
        let state = state_dir(&fixture.state).unwrap();
        let server = private_dir(&state, "server").unwrap();
        private_file(&server, "endpoint.json").unwrap();
        private_file(&server, "local-cli.token").unwrap();

        assert_eq!(
            state_dir(&fixture.root.path().join("absent")).unwrap_err(),
            Error::Missing
        );
        assert_eq!(private_dir(&state, "logs").unwrap_err(), Error::Missing);
        assert_eq!(private_dir(&state, "absent").unwrap_err(), Error::Missing);
        assert_eq!(
            private_file(&server, "absent.json").unwrap_err(),
            Error::Missing
        );

        // A directory where a file is required and a file where a directory is required.
        assert_eq!(private_file(&state, "server").unwrap_err(), Error::Unsafe);
        assert_eq!(
            private_dir(&server, "endpoint.json").unwrap_err(),
            Error::Unsafe
        );

        // Names that are not one component are invalid.
        assert_eq!(private_dir(&state, "a/b").unwrap_err(), Error::Invalid);
        assert_eq!(
            private_file(&state, "../escape").unwrap_err(),
            Error::Invalid
        );
        assert_eq!(private_file(&state, "").unwrap_err(), Error::Invalid);

        // A state directory that is not one, or is writable by others.
        let loose_file = fixture.root.path().join("file");
        std::fs::write(&loose_file, b"x").unwrap();
        assert_eq!(state_dir(&loose_file).unwrap_err(), Error::Unsafe);
        let loose = fixture.root.path().join("loose");
        make_directory(&loose);
        set_mode(&loose, 0o777);
        assert_eq!(state_dir(&loose).unwrap_err(), Error::Unsafe);
    }
}
