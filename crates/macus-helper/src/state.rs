//! What the files of the default state say about setup. This opens no socket,
//! runs nothing and writes nothing.
use crate::{
    Record,
    runner::{DEFAULT_STATE, account_home},
};
use async_channel::{Receiver, bounded};
use observation::setup::{Progress, Standing};
use rustix::fs::{FileType, Mode, OFlags, Stat, fstat, openat};
use std::{
    fs::File,
    io::{self, Read},
    mem::MaybeUninit,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

/// Macus keeps the file below this size.
const LIMIT: u64 = 1024 * 1024;
const POLL: Duration = Duration::from_millis(if cfg!(test) { 20 } else { 1000 });

/// No component of the path may be a link.
pub(crate) const PLAIN: OFlags = OFlags::from_bits_retain(libc::O_NOFOLLOW_ANY as u32);

/// Setup of the default state, the only one that the app sets up.
#[derive(Clone)]
pub struct Setup {
    /// The account home. It can be reached through a link, unlike the state.
    pub(crate) home: PathBuf,
}

impl Setup {
    /// `None` unless `selected`, the state that the app observes, is the
    /// default one.
    pub fn of(selected: Option<&Path>) -> Option<Self> {
        let home = account_home().ok()?;
        (selected? == home.join(DEFAULT_STATE)).then_some(Self { home })
    }

    pub(crate) fn state(&self) -> PathBuf {
        self.home.join(DEFAULT_STATE)
    }

    /// How setup stands now. Safe to call at launch.
    pub fn read(&self) -> Standing {
        let mut record = self.record();
        // A run can write its result and end after the file was read. Only one
        // that is gone and still has no result ended without it.
        for _ in 0..3 {
            let Some(last) = &record else { break };
            if last.run.progress != Progress::Going || is_running(last) {
                break;
            }
            let next = self.record();
            if next == record {
                if let Some(gone) = &mut record {
                    gone.run.vanish();
                }
                break;
            }
            record = next;
        }
        Standing {
            run: record.map(|record| record.run),
            published: self.is_published(),
        }
    }

    /// How setup stands, now and after each change, until the receiver is
    /// dropped.
    pub fn follow(&self) -> Receiver<Standing> {
        let (sender, receiver) = bounded(1);
        let setup = self.clone();
        // Without a thread the channel closes, and the page stays as it is.
        let _ = thread::Builder::new()
            .name("macus-setup-follower".into())
            .spawn(move || {
                let mut last = None;
                while !sender.is_closed() {
                    let standing = setup.read();
                    if last.as_ref() != Some(&standing) {
                        let _ = sender.force_send(standing.clone());
                        last = Some(standing);
                    }
                    thread::sleep(POLL);
                }
            });
        receiver
    }

    /// Whatever is there counts, readable or not: someone set up a server.
    fn is_published(&self) -> bool {
        let file = self.state().join("server/endpoint.json");
        match file.symlink_metadata() {
            Ok(_) => true,
            Err(error) => error.kind() != io::ErrorKind::NotFound,
        }
    }

    pub(crate) fn record(&self) -> Option<Record> {
        let file = self.open("setup/progress.jsonl", OFlags::RDONLY).ok()?;
        let mut bytes = Vec::new();
        file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
        (bytes.len() as u64 <= LIMIT)
            .then(|| Record::decode(&bytes))
            .flatten()
    }

    /// A file of the state that only this user can change.
    pub(crate) fn open(&self, name: &str, access: OFlags) -> io::Result<File> {
        let home = File::open(&self.home)?;
        let path = Path::new(DEFAULT_STATE).join(name);
        let flags = access | PLAIN | OFlags::NONBLOCK | OFlags::CLOEXEC;
        let file = File::from(openat(home, path, flags, Mode::empty())?);
        if !is_private(&file, FileType::RegularFile)? {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(file)
    }
}

/// Whether it is of this kind and only this user can change it.
pub(crate) fn is_private(file: &File, kind: FileType) -> io::Result<bool> {
    let Stat {
        st_mode, st_uid, ..
    } = fstat(file)?;
    // SAFETY: geteuid has no preconditions.
    let user = unsafe { libc::geteuid() };
    Ok(FileType::from_raw_mode(st_mode) == kind && st_uid == user && st_mode & 0o022 == 0)
}

/// macOS uses process IDs again, so the start time must match as well. It tells
/// nothing about a process that ended, also before its parent collects it.
fn is_running(record: &Record) -> bool {
    let mut info = MaybeUninit::<libc::proc_bsdinfo>::zeroed();
    let size = size_of::<libc::proc_bsdinfo>() as i32;
    // SAFETY: the kernel writes at most `size` bytes to `info`, for which every
    // bit pattern is valid.
    let info = unsafe {
        let filled = libc::proc_pidinfo(
            record.pid,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        );
        if filled != size {
            return false;
        }
        info.assume_init()
    };
    info.pbi_start_tvsec == record.started_at
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
