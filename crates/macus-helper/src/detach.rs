//! Starts setup as a process of its own. It goes on when the app ends, so the
//! app keeps no pipe to it and never sends it a signal. From then on, only its
//! progress file tells how it stands.
use crate::{
    Error,
    runner::{Child, Claim, DEFAULT_STATE, Helper},
    state::{PLAIN, Setup, is_private},
};
use async_channel::{Receiver, bounded};
use observation::{Message, redact, setup::Progress};
use rustix::{
    fs::{FileType, Mode, OFlags, fchmod, mkdirat, openat},
    io::Errno,
};
use std::{
    env,
    ffi::OsString,
    fs::File,
    io::{Read, Seek, SeekFrom},
    mem::ManuallyDrop,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

/// The helper writes the header before anything else.
const HEADER: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 30 });

/// The log, and where the output of one run starts in it.
type Part = (File, u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Begun {
    /// Setup runs, and the progress file has it. It can be the setup of
    /// another window or a terminal that was there first.
    Going,
    /// It ended before it could write its progress, for this reason.
    Refused(Option<Message>),
}

/// A setup that is about to run. Dropping this does not stop it.
pub struct Start(Receiver<Result<Begun, Error>>);

impl Start {
    pub async fn finish(self) -> Result<Begun, Error> {
        self.0.recv().await.map_err(|_| Error::Io)?
    }
}

impl Setup {
    /// Set up the default state. Call this only when the owner asks for it,
    /// once for each time, and right after the location, the installation and
    /// the plan were checked. It never runs twice at the same time.
    pub fn start(&self) -> Result<Start, Error> {
        self.start_from(env::current_exe().map_err(|_| Error::Refused)?)
    }

    pub(crate) fn start_from(&self, app: PathBuf) -> Result<Start, Error> {
        let claim = Claim::take()?;
        let (sender, receiver) = bounded(1);
        let setup = self.clone();
        thread::Builder::new()
            .name("macus-setup".into())
            .spawn(move || {
                let earlier = setup.record().map(|record| record.run.id);
                // Dropping a child ends it.
                let (mut child, log) = match setup.launch(&app) {
                    Ok((child, log)) => (ManuallyDrop::new(child), log),
                    Err(error) => {
                        drop(claim);
                        let _ = sender.try_send(Err(error));
                        return;
                    }
                };
                let begun = setup.wait_for_header(&mut child, earlier, log);
                drop(claim);
                let _ = sender.try_send(begun);
                // Only collects its exit status.
                let _ = child.wait(0);
            })
            .map_err(|_| Error::Spawn)?;
        Ok(Start(receiver))
    }

    /// Run the helper.
    fn launch(&self, app: &Path) -> Result<(Child, Part), Error> {
        let helper = Helper::resolve(app)?;
        let log = self.log().map_err(|_| Error::Io)?;
        // The log keeps the output of earlier runs.
        let start = log.metadata().map_err(|_| Error::Io)?.len();
        let mut args = ["start", "--without-client", "--progress", "json"]
            .map(OsString::from)
            .to_vec();
        args.push("--progress-file".into());
        args.push(self.state().join("setup/progress.jsonl").into());
        let child = helper.detach(args, &self.home, &log)?;
        Ok((child, (log, start)))
    }

    /// Make the folders that are missing, and open the log. Macus refuses a
    /// state behind a link, and so does this.
    fn log(&self) -> std::io::Result<File> {
        let mut folder = File::open(&self.home)?;
        for name in DEFAULT_STATE.split('/').chain(["setup"]) {
            match mkdirat(&folder, name, Mode::RWXU) {
                Ok(()) | Err(Errno::EXIST) => {}
                Err(error) => return Err(error.into()),
            }
            let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
            folder = openat(&folder, name, flags, Mode::empty())?.into();
            if !is_private(&folder, FileType::Directory)? {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
        }
        let private = Mode::RUSR | Mode::WUSR;
        let flags = OFlags::RDWR | OFlags::CREATE | OFlags::APPEND | OFlags::CLOEXEC | PLAIN;
        let log = File::from(openat(&folder, "start.log", flags, private)?);
        if !is_private(&log, FileType::RegularFile)? {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        fchmod(&log, private)?;
        Ok(log)
    }

    fn wait_for_header(
        &self,
        child: &mut Child,
        earlier: Option<String>,
        log: Part,
    ) -> Result<Begun, Error> {
        let deadline = Instant::now() + HEADER;
        let pid = child.pid();
        let wrote = || {
            self.record()
                .is_some_and(|record| record.pid == pid && Some(record.run.id) != earlier)
        };
        loop {
            // In this order: it can write the header and end in between.
            let ended = child.wait(libc::WNOHANG)?;
            if wrote() {
                return Ok(Begun::Going);
            }
            if ended {
                break;
            }
            if Instant::now() >= deadline {
                return Err(Error::Deadline);
            }
            thread::sleep(Duration::from_millis(20));
        }
        let going = |run: &observation::setup::Run| run.progress == Progress::Going;
        if self.read().run.as_ref().is_some_and(going) {
            return Ok(Begun::Going);
        }
        Ok(Begun::Refused(self.reason(log)))
    }

    /// The error that the helper wrote: a line with "Macus failed (code)" and
    /// one with the message.
    fn reason(&self, (mut log, start): Part) -> Option<Message> {
        let mut bytes = Vec::new();
        // The helper shared this position while it ran.
        log.seek(SeekFrom::Start(start)).ok()?;
        log.take(64 * 1024).read_to_end(&mut bytes).ok()?;
        let text = String::from_utf8_lossy(&bytes);
        let (_, after) = text.rsplit_once("Macus failed (")?;
        let message = after.lines().skip(1).find(|line| !line.trim().is_empty())?;
        Message::new(&redact(&[self.shorten(message)])[0])
    }

    /// The home folder names the user.
    pub(crate) fn shorten(&self, line: &str) -> String {
        match self.home.to_str() {
            Some(home) if home.len() > 1 => line.replace(home, "~"),
            _ => line.to_owned(),
        }
    }
}

#[cfg(test)]
#[path = "detach_tests.rs"]
mod tests;
