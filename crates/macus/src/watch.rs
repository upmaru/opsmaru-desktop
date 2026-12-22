//! Watch before discovery to cover publication races. Watch the closest
//! existing parent when a directory does not exist yet. No polling fallback.
use notify::{Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};
use tokio::sync::mpsc;

/// A replacement directory can have exactly the same name. Inotify follows the
/// inode, so a path is identified by its device and inode as well.
type Directory = (PathBuf, u64, u64);

pub struct Changes {
    watcher: RecommendedWatcher,
    paths: Vec<Directory>,
    events: mpsc::Receiver<()>,
}

impl Changes {
    pub fn new(state: &Path) -> notify::Result<Self> {
        let (tx, events) = mpsc::channel(1);
        let root = state.to_owned();
        let watcher = RecommendedWatcher::new(
            move |event: notify::Result<notify::Event>| {
                let relevant = match event {
                    Ok(e) if matches!(e.kind, EventKind::Access(_)) => false,
                    Ok(e) => {
                        e.paths.is_empty()
                            || e.paths.iter().any(|path| {
                                root.starts_with(path)
                                    || path.strip_prefix(&root).is_ok_and(|relative| {
                                        matches!(
                                            relative.to_str(),
                                            Some(
                                                "server"
                                                    | "server/endpoint.json"
                                                    | "server/local-cli.token"
                                                    | "logs"
                                            )
                                        ) || relative.starts_with("logs")
                                            && relative.file_name().is_some_and(|n| {
                                                n.to_string_lossy()
                                                    .starts_with("gateway-access.log")
                                            })
                                    })
                            })
                    }
                    Err(_) => true,
                };
                if relevant {
                    let _ = tx.try_send(());
                }
            },
            Config::default().with_follow_symlinks(false),
        )?;
        let mut changes = Self {
            watcher,
            paths: Vec::new(),
            events,
        };
        changes.arm(state)?;
        Ok(changes)
    }

    pub fn arm(&mut self, state: &Path) -> notify::Result<()> {
        self.settle(|| directories(state))
    }

    /// A directory created after a scan but before its parent is watched
    /// raises no event, so its files would never be observed. Scan again after
    /// installing watches, until a scan finds exactly what is being watched.
    fn settle(&mut self, mut scan: impl FnMut() -> Vec<Directory>) -> notify::Result<()> {
        loop {
            let paths = scan();
            if paths == self.paths {
                return Ok(());
            }
            for (path, _, _) in self.paths.drain(..) {
                let _ = self.watcher.unwatch(&path);
            }
            for (path, _, _) in &paths {
                self.watcher.watch(path, RecursiveMode::NonRecursive)?;
            }
            self.paths = paths;
        }
    }

    pub async fn changed(&mut self) {
        self.events.recv().await;
    }
}

/// The directories to watch: the closest existing parent, then the state
/// directory and the children that hold the publication and the logs.
fn directories(state: &Path) -> Vec<Directory> {
    let mut paths = Vec::new();
    if let Some(parent) = state.ancestors().skip(1).find(|p| p.is_dir()) {
        paths.push(parent.to_owned());
    }
    for path in [state.to_owned(), state.join("server"), state.join("logs")] {
        if path.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            paths.push(path);
        }
    }
    paths
        .into_iter()
        .filter_map(|p| {
            let meta = p.symlink_metadata().ok()?;
            Some((p, meta.dev(), meta.ino()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::Duration};
    use tokio::time::timeout;

    #[tokio::test]
    async fn a_directory_created_while_arming_is_still_watched() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().canonicalize().unwrap().join("selected");
        let server = state.join("server");
        let mut changes = Changes::new(&state).unwrap();
        fs::create_dir(&state).unwrap();

        // The first scan sees only the state directory. Its child appears
        // before the state directory is watched, so no event reports it.
        let mut scans = 0;
        changes
            .settle(|| {
                let found = directories(&state);
                scans += 1;
                if scans == 1 {
                    fs::create_dir(&server).unwrap();
                }
                found
            })
            .unwrap();
        assert!(changes.paths.iter().any(|(path, _, _)| *path == server));

        // Discard what the setup reported, then publish into that directory.
        while timeout(Duration::from_millis(500), changes.changed())
            .await
            .is_ok()
        {}
        fs::write(server.join("endpoint.json"), "{}").unwrap();
        timeout(Duration::from_secs(5), changes.changed())
            .await
            .expect("publication was not observed");
    }
}
