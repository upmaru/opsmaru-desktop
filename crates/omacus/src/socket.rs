//! The owner socket of the installed Omacus service. Everything here follows
//! the owner contract that `tests/owner-v1/source.json` pins. The path and the
//! account are fixed: no argument, setting or variable selects another service.
use crate::{Client, Connection, Failure, Service, Status, Trust, observe, protocol};
use notify::{Config, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher};
use observation::{Event, Observation, Product, Update};
use std::{
    fs, io,
    os::unix::fs::{FileTypeExt, MetadataExt},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    net::UnixStream,
    sync::mpsc,
    time::{Instant, timeout_at},
};

const DIRECTORY: &str = "/run/omacus";
const SOCKET: &str = "owner.sock";
const ACCOUNT: &str = "omacus";
const ACCOUNTS: &str = "/etc/passwd";
const INSTALLATION: &str = "Default";
/// The service repeats its status every 10 seconds, so this means it is gone.
const SILENCE: Duration = Duration::from_secs(30);

/// Observe the installed service on a thread of its own. The observation is
/// what to show until the first update arrives.
pub fn start() -> (Client, Observation, async_channel::Receiver<Update>) {
    let trust = Trust {
        peer: ServiceAccount,
        protocols: protocol::VERSION..=protocol::VERSION,
    };
    let (client, updates, run) = observe(INSTALLATION.into(), Socket::installed(), trust);
    let mut initial = Observation::new(Product::Omacus, INSTALLATION);
    let generation = initial.begin();
    match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => {
            std::thread::spawn(move || runtime.block_on(run));
        }
        Err(_) => {
            initial.apply(&generation, Event::Offline);
        }
    }
    (client, initial, updates)
}

/// The peer has the user ID of the service's account.
#[derive(Debug, PartialEq)]
pub(crate) struct ServiceAccount;

pub(crate) struct Socket {
    pub(crate) directory: PathBuf,
    pub(crate) accounts: PathBuf,
    /// The user ID of this client.
    pub(crate) own: u32,
    watch: Option<Watch>,
    /// What the last `connect` found.
    found: Vec<Entry>,
}

impl Socket {
    fn installed() -> Self {
        let own = rustix::process::geteuid().as_raw();
        Self::new(DIRECTORY.into(), ACCOUNTS.into(), own)
    }

    /// Only tests choose these.
    pub(crate) fn new(directory: PathBuf, accounts: PathBuf, own: u32) -> Self {
        Self {
            directory,
            accounts,
            own,
            watch: None,
            found: Vec::new(),
        }
    }

    pub(crate) fn watch(&mut self) -> Result<(), Failure> {
        self.watch = None;
        self.watch = Some(Watch::new(&self.directory).map_err(|_| Failure::Closed)?);
        Ok(())
    }

    pub(crate) fn look(&mut self) {
        self.found = look(&self.directory);
    }
}

impl Service for Socket {
    type Peer = ServiceAccount;
    type Connection = Open;

    async fn connect(&mut self) -> Result<Open, Failure> {
        // Watch before looking, so that no change is missed in between. A
        // service that cannot be watched is tried again later instead.
        self.watch()?;
        self.look();
        let accounts = fs::read(&self.accounts).map_err(|_| Failure::Closed)?;
        let service = account(&accounts, ACCOUNT).ok_or(Failure::Missing)?;
        check(&self.found, service, self.own)?;
        match UnixStream::connect(self.directory.join(SOCKET)).await {
            Ok(stream) => Ok(Open::new(stream, service, self.own)),
            Err(e) => Err(match e.kind() {
                io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound => Failure::Stopped,
                io::ErrorKind::PermissionDenied => Failure::Untrusted,
                _ => Failure::Closed,
            }),
        }
    }

    async fn changed(&mut self) {
        let Some(watch) = &mut self.watch else {
            return std::future::pending().await;
        };
        while watch.events.recv().await.is_some() {
            // Another directory can be in place that is not watched, even if
            // `connect` has already looked into it.
            if watch.outdated.load(Ordering::Acquire) {
                return;
            }
            // One rename of the socket raises several events, and some arrive
            // only after `connect` has seen its result.
            if look(&self.directory) != self.found {
                return;
            }
        }
        std::future::pending().await
    }
}

/// The user ID of a local account, in the format of passwd(5).
fn account(accounts: &[u8], name: &str) -> Option<u32> {
    accounts.split(|b| *b == b'\n').find_map(|line| {
        let mut fields = line.split(|b| *b == b':');
        if fields.next()? != name.as_bytes() {
            return None;
        }
        str::from_utf8(fields.nth(1)?).ok()?.parse().ok()
    })
}

/// One path as it is, without following a symbolic link.
#[derive(Debug, PartialEq)]
enum Entry {
    Absent,
    Unreadable,
    Found(Stamp),
}

#[derive(Debug, PartialEq)]
struct Stamp {
    kind: Kind,
    mode: u32,
    uid: u32,
    file: (u64, u64),
    /// When a socket last changed. A directory also changes with files that
    /// do not matter here.
    changed: Option<(i64, i64)>,
}

#[derive(Debug, PartialEq)]
enum Kind {
    Directory,
    Socket,
    Other,
}

/// The socket, its directory, then every directory above.
fn look(directory: &Path) -> Vec<Entry> {
    let socket = directory.join(SOCKET);
    socket.ancestors().map(entry).collect()
}

fn entry(path: &Path) -> Entry {
    let meta = match path.symlink_metadata() {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Entry::Absent,
        Err(_) => return Entry::Unreadable,
    };
    let kind = match meta.file_type() {
        kind if kind.is_dir() => Kind::Directory,
        kind if kind.is_socket() => Kind::Socket,
        _ => Kind::Other,
    };
    Entry::Found(Stamp {
        changed: (kind == Kind::Socket).then(|| (meta.ctime(), meta.ctime_nsec())),
        kind,
        mode: meta.mode(),
        uid: meta.uid(),
        file: (meta.dev(), meta.ino()),
    })
}

/// Find a broken or replaced installation before connecting to it. The peer
/// check is what proves the identity.
fn check(found: &[Entry], service: u32, own: u32) -> Result<(), Failure> {
    let [socket, directory, above @ ..] = found else {
        return Err(Failure::Untrusted);
    };
    if [socket, directory].contains(&&Entry::Absent) {
        return Err(Failure::Stopped);
    }
    let closed = |s: &Stamp| s.mode & 0o022 == 0;
    // Others cannot replace what they do not own in a sticky directory.
    let sticky = |s: &Stamp| s.mode & 0o1000 != 0;
    let safe = identifies(service, own)
        && matches!(socket, Entry::Found(s) if s.kind == Kind::Socket && s.uid == service)
        && matches!(directory, Entry::Found(s)
            if s.kind == Kind::Directory && s.uid == service && closed(s))
        && above.iter().all(|entry| {
            matches!(entry, Entry::Found(s)
                if s.kind == Kind::Directory
                    && [0, service].contains(&s.uid)
                    && (closed(s) || sticky(s)))
        });
    if safe {
        Ok(())
    } else {
        Err(Failure::Untrusted)
    }
}

/// Root can be anyone, and this user can run anything. Neither identifies the
/// service, even if the account list says so.
fn identifies(service: u32, own: u32) -> bool {
    service != 0 && service != own
}

/// Reports changes to the socket, its directory and the directories above.
struct Watch {
    _watcher: RecommendedWatcher,
    events: mpsc::Receiver<()>,
    /// A directory itself has changed since it was watched.
    outdated: Arc<AtomicBool>,
}

impl Watch {
    fn new(directory: &Path) -> notify::Result<Self> {
        loop {
            let watched = watchable(directory);
            let (tx, events) = mpsc::channel(1);
            let (root, socket) = (directory.to_owned(), directory.join(SOCKET));
            let outdated = Arc::new(AtomicBool::new(false));
            let flag = outdated.clone();
            let mut watcher = RecommendedWatcher::new(
                move |event: notify::Result<notify::Event>| {
                    // An error, or no path, means that events were lost.
                    let paths = event.map(|event| event.paths).unwrap_or_default();
                    if paths.is_empty() || paths.iter().any(|path| root.starts_with(path)) {
                        flag.store(true, Ordering::Release);
                    } else if !paths.contains(&socket) {
                        return;
                    }
                    // A full channel already holds an unseen change.
                    let _ = tx.try_send(());
                },
                Config::default()
                    .with_follow_symlinks(false)
                    .with_event_kinds(EventKindMask::CORE),
            )?;
            for path in &watched {
                watcher.watch(path, RecursiveMode::NonRecursive)?;
            }
            // A directory created before its parent was watched raised no event.
            if watchable(directory) == watched {
                return Ok(Self {
                    _watcher: watcher,
                    events,
                    outdated,
                });
            }
        }
    }
}

/// The closest existing parent, and the directory once it exists.
fn watchable(directory: &Path) -> Vec<PathBuf> {
    let real = |path: &Path| path.symlink_metadata().is_ok_and(|m| m.is_dir());
    let parent = directory.ancestors().skip(1).find(|path| real(path));
    parent
        .into_iter()
        .chain(Some(directory).filter(|path| real(path)))
        .map(Path::to_owned)
        .collect()
}

/// One connection to the service. It sends nothing but `watch`.
pub(crate) struct Open {
    stream: UnixStream,
    service: u32,
    own: u32,
    /// Received bytes that are not used yet, at most one full line.
    buffer: Box<[u8; protocol::MAX_LINE]>,
    filled: usize,
    /// How much of `watch` has been sent.
    asked: usize,
    /// When the last message arrived.
    heard: Instant,
}

impl Open {
    pub(crate) fn new(stream: UnixStream, service: u32, own: u32) -> Self {
        Self {
            stream,
            service,
            own,
            buffer: Box::new([0; protocol::MAX_LINE]),
            filled: 0,
            asked: 0,
            heard: Instant::now(),
        }
    }

    /// The next message. Received bytes stay in the buffer if this is dropped.
    async fn message<T>(
        &mut self,
        read: impl Fn(&[u8]) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let end = loop {
            let received = &self.buffer[..self.filled];
            if let Some(end) = received.iter().position(|b| *b == b'\n') {
                break end;
            }
            if self.filled == self.buffer.len() {
                return Err(Failure::Malformed);
            }
            self.stream.readable().await.map_err(|_| Failure::Closed)?;
            match self.stream.try_read(&mut self.buffer[self.filled..]) {
                Ok(0) => return Err(Failure::Closed),
                Ok(n) => self.filled += n,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(_) => return Err(Failure::Closed),
            }
        };
        let message = read(&self.buffer[..end]);
        self.buffer.copy_within(end + 1..self.filled, 0);
        self.filled -= end + 1;
        self.heard = Instant::now();
        message
    }

    async fn watch(&mut self) -> Result<(), Failure> {
        while self.asked < protocol::WATCH.len() {
            // Nothing may follow the greeting before the request.
            if self.filled > 0 {
                return Err(Failure::Malformed);
            }
            self.stream.writable().await.map_err(|_| Failure::Closed)?;
            match self.stream.try_write(&protocol::WATCH[self.asked..]) {
                Ok(n) => self.asked += n,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(_) => return Err(Failure::Closed),
            }
        }
        Ok(())
    }
}

impl Connection for Open {
    type Peer = ServiceAccount;

    fn peer(&self) -> Option<ServiceAccount> {
        // SO_PEERCRED: the account that called `listen()`.
        let uid = self.stream.peer_cred().ok()?.uid();
        (uid == self.service && identifies(uid, self.own)).then_some(ServiceAccount)
    }

    async fn protocol(&mut self) -> Result<u16, Failure> {
        self.message(protocol::hello).await
    }

    async fn status(&mut self) -> Result<Status, Failure> {
        self.watch().await?;
        timeout_at(self.heard + SILENCE, self.message(protocol::status))
            .await
            .unwrap_or(Err(Failure::Closed))
    }
}
