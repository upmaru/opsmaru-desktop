use crate::{AgentRequest, Failure, Outcome, Request, Token, agents, protocol};
use async_channel::{Receiver, Sender, bounded};
use observation::pairing::Agent;
use std::{
    env,
    ffi::{CStr, CString, OsStr, OsString},
    fs::{File, OpenOptions},
    io::{self, Read},
    os::{
        fd::AsRawFd,
        unix::{
            ffi::{OsStrExt, OsStringExt},
            fs::OpenOptionsExt,
        },
    },
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const LIMIT: usize = 1024 * 1024;
const GRACE: Duration = Duration::from_secs(5);
static BUSY: AtomicBool = AtomicBool::new(false);

/// Service work excludes other service work while this exists.
pub(crate) struct Claim(());

impl Claim {
    pub(crate) fn take() -> Result<Self> {
        if BUSY.swap(true, Ordering::AcqRel) {
            return Err(Error::Busy);
        }
        Ok(Self(()))
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Error {
    Refused,
    Busy,
    Spawn,
    Io,
    Deadline,
    Limit(Stream),
    Cancelled,
    Helper(Failure),
}

type Result<T> = std::result::Result<T, Error>;

/// What one child is started for, with the state it may target.
enum Job {
    Fixed(Request, Option<PathBuf>),
    Token(Token, PathBuf),
    Agent(AgentRequest, PathBuf),
}

impl Job {
    fn timeout(&self) -> Duration {
        match self {
            Self::Fixed(request, _) => request.timeout(),
            Self::Token(token, _) => token.timeout(),
            Self::Agent(request, _) => request.timeout(),
        }
    }

    /// Macus replaces an agent's token in steps. Once begun, it must finish
    /// even if nobody waits for the answer.
    fn finishes(&self) -> bool {
        matches!(self, Self::Agent(request, _) if request.changes())
    }

    /// Tokens touch no service, and revoking one must not fail because an
    /// inspection is running. Diagnostics must not fail because of one either.
    fn exclusive(&self) -> bool {
        matches!(self, Self::Fixed(request, _) if *request != Request::Status)
    }
}

/// Each handle owns its result and progress channel. A later request cannot
/// observe events from an earlier one, even for the same selection.
pub struct Operation {
    cancel: Arc<AtomicBool>,
    progress: Receiver<usize>,
    result: Receiver<Result<Outcome>>,
}

impl Operation {
    /// Call a mutation only after product eligibility and owner confirmation.
    /// `Inspect` reads only, but still needs an explicit owner request: never
    /// start it on launch, observation or reconnection. Selection is checked
    /// against the account home, never forwarded to the child.
    pub fn start(request: Request, selected: &Path) -> Result<Self> {
        Self::begin(request, Some(selected.to_owned()))
    }

    /// Issue or revoke the app's own enrollment token for `state`, the one
    /// being observed. Issue only when the owner asks to connect. Like every
    /// request it needs the helper packaged with this app. It does not need
    /// the app to be in Applications, because it changes no service.
    pub fn token(token: Token, state: &Path) -> Result<Self> {
        let app = env::current_exe().map_err(|_| Error::Refused)?;
        Self::spawn(Job::Token(token, state.to_owned()), app)
    }

    /// Read or change what the owner's agents may do with `state`, the one
    /// being observed. Call it only when the owner asks. An `Add` or `Remove`
    /// that was started goes on to its end, also if this handle is cancelled
    /// or dropped. Only its answer is then lost.
    pub fn agent(request: AgentRequest, state: &Path) -> Result<Self> {
        let app = env::current_exe().map_err(|_| Error::Refused)?;
        Self::spawn(Job::Agent(request, state.to_owned()), app)
    }

    fn begin(request: Request, selected: Option<PathBuf>) -> Result<Self> {
        let app = env::current_exe().map_err(|_| Error::Refused)?;
        Self::dispatch(request, selected, app)
    }

    fn dispatch(request: Request, selected: Option<PathBuf>, app: PathBuf) -> Result<Self> {
        Self::spawn(Job::Fixed(request, selected), app)
    }

    fn spawn(job: Job, app: PathBuf) -> Result<Self> {
        let claim = job.exclusive().then(Claim::take).transpose()?;
        let (send, result) = bounded(1);
        let (updates, progress) = bounded(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let stopped = if job.finishes() {
            Arc::default()
        } else {
            cancel.clone()
        };
        let deadline = Instant::now() + job.timeout();
        thread::Builder::new()
            .name("macus-helper".into())
            .spawn(move || {
                let outcome = run(&app, job, &stopped, &updates, deadline);
                drop(claim);
                let _ = send.try_send(outcome);
            })
            .map_err(|_| Error::Spawn)?;
        Ok(Self {
            cancel,
            progress,
            result,
        })
    }

    /// Only coalesced line counts cross the boundary. Progress is never a result.
    pub fn progress_lines(&self) -> Option<usize> {
        if self.cancel.load(Ordering::Acquire) || !self.result.is_empty() {
            return None;
        }
        self.progress.try_recv().ok()
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Release);
    }

    pub async fn finish(self) -> Result<Outcome> {
        let value = self.result.recv().await.map_err(|_| Error::Io)?;
        if self.cancel.load(Ordering::Acquire) {
            Err(Error::Cancelled)
        } else {
            value
        }
    }
}

impl Drop for Operation {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// Synchronous only for the explicit pre-UI check.
pub fn check() -> Result<bool> {
    let operation = Operation::begin(Request::Capabilities, None)?;
    match operation.result.recv_blocking().map_err(|_| Error::Io)?? {
        Outcome::Capabilities { supported } => Ok(supported),
        _ => Err(Error::Helper(Failure::Protocol)),
    }
}

fn run(
    app: &Path,
    job: Job,
    cancel: &AtomicBool,
    progress: &Sender<usize>,
    deadline: Instant,
) -> Result<Outcome> {
    let home = account_home()?;
    let allowed = match &job {
        Job::Fixed(_, selected) => selected
            .as_ref()
            .is_none_or(|path| path == &home.join(DEFAULT_STATE)),
        Job::Token(token, state) => token.is_valid(state),
        Job::Agent(_, state) => protocol::plain(state),
    };
    if !allowed {
        return Err(Error::Refused);
    }
    let helper = Helper::resolve(app)?;
    check_budget(cancel, deadline)?;
    match job {
        Job::Fixed(request, _) => helper.execute(request, &home, cancel, progress, deadline),
        Job::Token(token, state) => {
            let done = helper.launch(token.args(&state), &home, cancel, progress, deadline)?;
            token
                .decode(&state, done.exit, &done.stdout, &done.stderr)
                .map_err(Error::Helper)
        }
        Job::Agent(request, state) => {
            let standard = home.join(DEFAULT_STATE);
            let done = helper.launch(request.args(&state), &home, cancel, progress, deadline)?;
            request
                .decode(&state, &standard, done.exit, &done.stdout, &done.stderr)
                .map_err(Error::Helper)
        }
    }
}

/// The command that connects `agent` to `state`, for the owner to paste. It
/// names the helper of this app by its full path, so give it out only while
/// the app is where it can stay. This runs nothing.
pub fn agent_command(agent: Agent, state: &Path) -> Result<String> {
    let app = env::current_exe().map_err(|_| Error::Refused)?;
    command_of(&app, agent, state)
}

fn command_of(app: &Path, agent: Agent, state: &Path) -> Result<String> {
    let helper = Helper::resolve(app)?;
    let standard = default_state()?;
    agents::command(agent, &helper.path, state, &standard).ok_or(Error::Refused)
}

pub(crate) const DEFAULT_STATE: &str = ".tama/incus-mac";

/// The only state a service request accepts: `~/.tama/incus-mac` in the account home
/// from the password database. Compare the observer's own selection with it
/// before offering an inspection. Reads no files and starts nothing.
pub fn default_state() -> Result<PathBuf> {
    Ok(account_home()?.join(DEFAULT_STATE))
}

pub(crate) fn account_home() -> Result<PathBuf> {
    let mut buffer = vec![0; 16 * 1024];
    let mut entry = std::mem::MaybeUninit::uninit();
    let mut result = std::ptr::null_mut();
    // SAFETY: getpwuid_r fills entry and points pw_dir into the live buffer.
    unsafe {
        if libc::getpwuid_r(
            libc::geteuid(),
            entry.as_mut_ptr(),
            buffer.as_mut_ptr(),
            buffer.len(),
            &mut result,
        ) != 0
            || result.is_null()
            || (*result).pw_dir.is_null()
        {
            return Err(Error::Refused);
        }
        let home = PathBuf::from(OsStr::from_bytes(
            CStr::from_ptr((*result).pw_dir).to_bytes(),
        ));
        if !home.is_absolute() {
            return Err(Error::Refused);
        }
        Ok(home)
    }
}

pub(crate) struct Helper {
    path: PathBuf,
    file: File,
}

struct Finished {
    exit: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

unsafe extern "C" {
    fn macus_spawn(
        path: *const libc::c_char,
        file: i32,
        argv: *const *const libc::c_char,
        env: *const *const libc::c_char,
        out: i32,
        err: i32,
        detached: i32,
    ) -> i32;
}

fn strings(values: impl IntoIterator<Item = OsString>) -> Result<Vec<CString>> {
    values
        .into_iter()
        .map(|v| CString::new(v.into_vec()).map_err(|_| Error::Refused))
        .collect()
}

fn pointers(values: &[CString]) -> Vec<*const libc::c_char> {
    values
        .iter()
        .map(|s| s.as_ptr())
        .chain([std::ptr::null()])
        .collect()
}

impl Helper {
    pub(crate) fn resolve(app: &Path) -> Result<Self> {
        let contents = app.parent().and_then(Path::parent).ok_or(Error::Refused)?;
        let bundle = contents.parent().ok_or(Error::Refused)?;
        if !cfg!(target_arch = "aarch64")
            || !app.is_absolute()
            || !app.ends_with("Contents/MacOS/Macus")
            || bundle.extension() != Some(OsStr::new("app"))
            || app.canonicalize().as_deref().ok() != Some(app)
        {
            return Err(Error::Refused);
        }
        let path = contents.join("Helpers/macus");
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK)
            .open(&path)
            .map_err(|_| Error::Refused)?;
        Ok(Self { path, file })
    }

    fn execute(
        &self,
        request: Request,
        home: &Path,
        cancel: &AtomicBool,
        progress: &Sender<usize>,
        deadline: Instant,
    ) -> Result<Outcome> {
        let args = request.args().iter().map(OsString::from).collect();
        let done = self.launch(args, home, cancel, progress, deadline)?;
        protocol::decode(
            request,
            &home.join(DEFAULT_STATE),
            &self.path,
            done.exit,
            &done.stdout,
            &done.stderr,
        )
        .map_err(Error::Helper)
    }

    fn launch(
        &self,
        args: Vec<OsString>,
        home: &Path,
        cancel: &AtomicBool,
        progress: &Sender<usize>,
        deadline: Instant,
    ) -> Result<Finished> {
        let (stdout, out) = io::pipe().map_err(|_| Error::Io)?;
        let (stderr, err) = io::pipe().map_err(|_| Error::Io)?;
        let mut streams = [
            Capture::new(stdout, Stream::Stdout)?,
            Capture::new(stderr, Stream::Stderr)?,
        ];
        check_budget(cancel, deadline)?;
        let mut child = self.suspended(args, home, out.as_raw_fd(), err.as_raw_fd(), false)?;
        drop((out, err));
        // Recheck after image validation. A cancelled mutation should never
        // begin executing merely because launch was slow.
        if let Err(error) = check_budget(cancel, deadline) {
            child.kill_and_reap();
            return Err(error);
        }
        child.resume()?;
        child.collect(&mut streams, cancel, progress, deadline)?;
        let exit = child
            .status
            .and_then(|s| libc::WIFEXITED(s).then(|| libc::WEXITSTATUS(s)));
        let [stdout, stderr] = streams.map(|stream| stream.bytes);
        Ok(Finished {
            exit,
            stdout,
            stderr,
        })
    }

    /// Run the helper in a session of its own with `log` as its output. The
    /// caller must not drop the child while it runs.
    pub(crate) fn detach(&self, args: Vec<OsString>, home: &Path, log: &File) -> Result<Child> {
        let mut child = self.suspended(args, home, log.as_raw_fd(), log.as_raw_fd(), true)?;
        child.resume()?;
        Ok(child)
    }

    /// Start the helper, verify its image and leave it suspended.
    fn suspended(
        &self,
        args: Vec<OsString>,
        home: &Path,
        out: i32,
        err: i32,
        detached: bool,
    ) -> Result<Child> {
        let args = strings(std::iter::once(self.path.clone().into_os_string()).chain(args))?;
        let mut home_var = OsString::from("HOME=");
        home_var.push(home);
        let mut path = OsString::from("PATH=");
        path.push(env::var_os("PATH").unwrap_or_else(|| "/usr/bin:/bin:/usr/sbin:/sbin".into()));
        let vars = strings([
            home_var,
            path,
            "LANG=en_US.UTF-8".into(),
            "NO_COLOR=1".into(),
        ])?;
        // SAFETY: all descriptors and NUL-terminated argument/environment
        // storage outlive the synchronous call. The program is never an input.
        let pid = unsafe {
            macus_spawn(
                args[0].as_ptr(),
                self.file.as_raw_fd(),
                pointers(&args).as_ptr(),
                pointers(&vars).as_ptr(),
                out,
                err,
                detached.into(),
            )
        };
        match pid {
            -2 => Err(Error::Refused),
            ..=0 => Err(Error::Spawn),
            _ => Ok(Child { pid, status: None }),
        }
    }
}

fn check_budget(cancel: &AtomicBool, deadline: Instant) -> Result<()> {
    if cancel.load(Ordering::Acquire) {
        return Err(Error::Cancelled);
    }
    if Instant::now() >= deadline {
        return Err(Error::Deadline);
    }
    Ok(())
}

struct Capture {
    reader: io::PipeReader,
    stream: Stream,
    bytes: Vec<u8>,
    eof: bool,
    lines: usize,
}

impl Capture {
    fn new(reader: io::PipeReader, stream: Stream) -> Result<Self> {
        // SAFETY: only the parent's private read end is made nonblocking.
        if unsafe { libc::fcntl(reader.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) } < 0 {
            return Err(Error::Io);
        }
        Ok(Self {
            reader,
            stream,
            bytes: Vec::new(),
            eof: false,
            lines: 0,
        })
    }

    // Take at most one chunk per turn so neither stream can starve the other.
    fn read(&mut self, progress: &Sender<usize>) -> Result<bool> {
        if self.eof {
            return Ok(false);
        }
        let mut chunk = [0; 8192];
        match self.reader.read(&mut chunk) {
            Ok(0) => {
                self.eof = true;
                Ok(false)
            }
            Ok(n) => {
                if self.bytes.len() + n > LIMIT {
                    return Err(Error::Limit(self.stream));
                }
                self.bytes.extend_from_slice(&chunk[..n]);
                if self.stream == Stream::Stderr {
                    let lines = chunk[..n].iter().filter(|&&c| c == b'\n').count();
                    if lines > 0 {
                        self.lines += lines;
                        let _ = progress.force_send(self.lines);
                    }
                }
                Ok(true)
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                Ok(false)
            }
            Err(_) => Err(Error::Io),
        }
    }
}

/// Dropping it ends the process if it still runs.
pub(crate) struct Child {
    pid: i32,
    status: Option<i32>,
}

impl Child {
    pub(crate) fn pid(&self) -> i32 {
        self.pid
    }

    /// Let our verified, suspended child run.
    fn resume(&mut self) -> Result<()> {
        // SAFETY: the unreaped child retains its pid.
        if unsafe { libc::kill(self.pid, libc::SIGCONT) } != 0 {
            self.kill_and_reap();
            return Err(Error::Spawn);
        }
        Ok(())
    }

    pub(crate) fn wait(&mut self, options: i32) -> Result<bool> {
        if self.status.is_some() {
            return Ok(true);
        }
        let mut status = 0;
        loop {
            // SAFETY: wait only on our own unreaped child, with writable status storage.
            let p = unsafe { libc::waitpid(self.pid, &mut status, options) };
            if p == self.pid {
                self.status = Some(status);
                return Ok(true);
            }
            if p == 0 {
                return Ok(false);
            }
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::Interrupted {
                if e.raw_os_error() == Some(libc::ECHILD) {
                    self.pid = 0;
                }
                return Err(Error::Io);
            }
        }
    }

    fn kill_and_reap(&mut self) {
        if self.status.is_none() && self.pid > 0 {
            // SAFETY: the unreaped child retains its pid.
            unsafe {
                libc::kill(self.pid, libc::SIGKILL);
            }
            let _ = self.wait(0);
        }
    }

    fn collect(
        &mut self,
        streams: &mut [Capture; 2],
        cancel: &AtomicBool,
        progress: &Sender<usize>,
        deadline: Instant,
    ) -> Result<()> {
        let mut drain_deadline = None;
        loop {
            check_budget(cancel, drain_deadline.unwrap_or(deadline))?;
            let read = streams[0].read(progress)? | streams[1].read(progress)?;
            if self.wait(libc::WNOHANG)? {
                if streams.iter().all(|s| s.eof) {
                    return Ok(());
                }
                drain_deadline.get_or_insert_with(|| deadline.min(Instant::now() + GRACE));
            }
            if !read {
                thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        if self.status.is_some() || self.pid <= 0 {
            return;
        }
        // SAFETY: an unreaped child retains its pid. Never signal a group or a service.
        unsafe {
            libc::kill(self.pid, libc::SIGTERM);
        }
        let end = Instant::now() + GRACE;
        while Instant::now() < end {
            if !matches!(self.wait(libc::WNOHANG), Ok(false)) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        self.kill_and_reap();
    }
}

#[cfg(test)]
pub(crate) mod tests;
