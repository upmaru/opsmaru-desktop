//! Whether the running Macus app sits in a stable Applications folder. The
//! check is local and passive: it starts no helper and grants no permission by
//! itself. Ownership of the default state is a separate question.
use std::path::{Component, Path, PathBuf};

/// The Applications folder that holds a stable copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folder {
    /// `/Applications`
    System,
    /// `Applications` in the account home from the password database
    Account,
}

/// Why a copy is not in a stable location. Each reason asks the owner to move
/// Macus to an Applications folder and reopen it, except `Uncertain`, which
/// also reports that macOS could not confirm the location.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The executable is not `<name>.app/Contents/MacOS/Macus`.
    NotBundled,
    /// macOS runs this copy from a randomized, read-only translocation mount.
    Translocated,
    /// The copy is on a read-only volume, such as a mounted disk image.
    ReadOnlyVolume,
    /// The copy is inside an Applications folder but on another volume
    /// mounted there, which can disappear.
    MountedVolume,
    /// Downloads, a writable disk image, a lookalike folder or an
    /// Applications folder reached through a link.
    OutsideApplications,
    /// A platform probe failed, so the location cannot be confirmed.
    Uncertain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Location {
    Stable(Folder),
    Refused(Refusal),
}

impl Location {
    /// Only a stable copy can later be considered for runtime actions, and
    /// those must still check ownership again before they are offered.
    pub fn is_stable(self) -> bool {
        matches!(self, Self::Stable(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Volume {
    /// Id of the mounted file system containing the path.
    pub device: u64,
    pub read_only: bool,
}

/// Platform facts. Every method answers `None` when macOS cannot establish
/// the fact, which refuses the location as uncertain.
pub(crate) trait Probe {
    /// The physical path with every link resolved. `None` if it is missing.
    fn canonical(&self, path: &Path) -> Option<PathBuf>;
    fn translocated(&self, bundle: &Path) -> Option<bool>;
    fn volume(&self, path: &Path) -> Option<Volume>;
}

pub(crate) fn classify(executable: &Path, home: Option<&Path>, probe: &impl Probe) -> Location {
    use Refusal::*;
    let refuse = Location::Refused;
    let Some(executable) = probe.canonical(executable) else {
        return refuse(Uncertain);
    };
    let Some(bundle) = enclosing_bundle(&executable) else {
        return refuse(NotBundled);
    };
    match probe.translocated(bundle) {
        Some(false) => {}
        Some(true) => return refuse(Translocated),
        None => return refuse(Uncertain),
    }
    let Some(volume) = probe.volume(bundle) else {
        return refuse(Uncertain);
    };
    if volume.read_only {
        return refuse(ReadOnlyVolume);
    }

    let account = home
        .filter(|home| home.is_absolute())
        .map(|home| home.join("Applications"));
    let roots = [
        (Folder::System, Some(PathBuf::from("/Applications"))),
        (Folder::Account, account),
    ];
    for (folder, root) in roots {
        let Some(root) = root else { continue };
        // A linked or redirected folder resolves elsewhere and never matches,
        // because the bundle path is already physical. Compare components so
        // `/Applications2` or `Applications Old` cannot pass as a prefix.
        if probe.canonical(&root).as_deref() != Some(root.as_path()) || !inside(bundle, &root) {
            continue;
        }
        return match probe.volume(&root) {
            None => refuse(Uncertain),
            Some(folder_volume) if folder_volume.device != volume.device => refuse(MountedVolume),
            Some(_) => Location::Stable(folder),
        };
    }
    // Without the account home, an app outside `/Applications` could still be
    // in the account's folder.
    refuse(if home.is_some() {
        OutsideApplications
    } else {
        Uncertain
    })
}

fn enclosing_bundle(executable: &Path) -> Option<&Path> {
    if !executable.is_absolute() || !executable.ends_with("Contents/MacOS/Macus") {
        return None;
    }
    let bundle = executable.parent()?.parent()?.parent()?;
    is_app(bundle).then_some(bundle)
}

/// macOS treats the extension without regard to case.
fn is_app(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("app"))
}

/// Strictly below `root`, through plain folders only. A copy nested in another
/// app bundle belongs to that app, not the Applications folder.
fn inside(bundle: &Path, root: &Path) -> bool {
    let Ok(rest) = bundle.strip_prefix(root) else {
        return false;
    };
    let mut parts = rest.components().collect::<Vec<_>>();
    parts.pop().is_some()
        && parts.iter().all(|part| match part {
            Component::Normal(name) => !is_app(Path::new(name)),
            _ => false,
        })
}

#[cfg(target_os = "macos")]
mod native {
    use super::{Location, Probe, Refusal, Volume, classify};
    use std::{
        ffi::{CString, c_void},
        mem::MaybeUninit,
        os::unix::ffi::OsStrExt,
        path::{Path, PathBuf},
    };

    impl Location {
        /// Classify the running executable. Fast and local, so it can run on
        /// launch and while no gateway is connected.
        pub fn current() -> Self {
            let Ok(executable) = std::env::current_exe() else {
                return Self::Refused(Refusal::Uncertain);
            };
            let home = crate::runner::account_home().ok();
            classify(&executable, home.as_deref(), &System)
        }
    }

    pub(crate) struct System;

    type Check = unsafe extern "C" fn(*const c_void, *mut bool, *mut *const c_void) -> u8;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFURLCreateFromFileSystemRepresentation(
            allocator: *const c_void,
            buffer: *const u8,
            length: isize,
            directory: u8,
        ) -> *const c_void;
        fn CFRelease(value: *const c_void);
    }

    impl Probe for System {
        fn canonical(&self, path: &Path) -> Option<PathBuf> {
            path.canonicalize().ok()
        }

        // Security exports this check without a public header. Its absence or
        // an error leaves the location uncertain rather than guessing from a
        // path or mount name.
        fn translocated(&self, bundle: &Path) -> Option<bool> {
            let bytes = bundle.as_os_str().as_bytes();
            // SAFETY: dlopen and dlsym receive NUL-terminated literals. The
            // handle stays open for the process, so the pointer stays valid.
            let symbol = unsafe {
                let security = libc::dlopen(
                    c"/System/Library/Frameworks/Security.framework/Security".as_ptr(),
                    libc::RTLD_LAZY | libc::RTLD_LOCAL,
                );
                if security.is_null() {
                    return None;
                }
                libc::dlsym(security, c"SecTranslocateIsTranslocatedURL".as_ptr())
            };
            if symbol.is_null() {
                return None;
            }
            // SAFETY: the exported function has this C signature on every
            // supported macOS version.
            let check: Check = unsafe { std::mem::transmute(symbol) };
            let length = isize::try_from(bytes.len()).ok()?;
            // SAFETY: the buffer outlives the call. The created URL and any
            // returned error are owned here and released exactly once.
            unsafe {
                let url = CFURLCreateFromFileSystemRepresentation(
                    std::ptr::null(),
                    bytes.as_ptr(),
                    length,
                    1,
                );
                if url.is_null() {
                    return None;
                }
                let mut translocated = false;
                let mut error = std::ptr::null();
                let ok = check(url, &mut translocated, &mut error);
                CFRelease(url);
                if !error.is_null() {
                    CFRelease(error);
                }
                (ok != 0 && error.is_null()).then_some(translocated)
            }
        }

        // APFS volumes in one container share `st_dev`, so identify the file
        // system by its id instead.
        fn volume(&self, path: &Path) -> Option<Volume> {
            let name = CString::new(path.as_os_str().as_bytes()).ok()?;
            let mut info = MaybeUninit::<libc::statfs>::uninit();
            // SAFETY: statfs fills the provided storage on success only.
            let info = unsafe {
                if libc::statfs(name.as_ptr(), info.as_mut_ptr()) != 0 {
                    return None;
                }
                info.assume_init()
            };
            // SAFETY: fsid_t is two plain 32-bit integers.
            let [high, low]: [i32; 2] = unsafe { std::mem::transmute(info.f_fsid) };
            Some(Volume {
                device: (u64::from(high as u32) << 32) | u64::from(low as u32),
                read_only: info.f_flags & libc::MNT_RDONLY as u32 != 0,
            })
        }
    }
}

#[cfg(all(target_os = "macos", test))]
use native::System;

#[cfg(test)]
mod tests;
