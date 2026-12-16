//! Watch before discovery to cover publication races. Watch the closest
//! existing parent when a directory does not exist yet. No polling fallback.
use notify::{Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};
use tokio::sync::mpsc;

pub struct Changes {
    watcher: RecommendedWatcher,
    paths: Vec<(PathBuf, u64, u64)>,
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
        let mut paths = Vec::new();
        if let Some(parent) = state.ancestors().skip(1).find(|p| p.is_dir()) {
            paths.push(parent.to_owned());
        }
        for path in [state.to_owned(), state.join("server"), state.join("logs")] {
            if path.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                paths.push(path);
            }
        }
        // A replacement directory can have exactly the same name. Inotify
        // follows the inode, so rearm on identity changes as well.
        let paths: Vec<_> = paths
            .into_iter()
            .filter_map(|p| {
                let meta = p.symlink_metadata().ok()?;
                Some((p, meta.dev(), meta.ino()))
            })
            .collect();
        if paths != self.paths {
            for (path, _, _) in self.paths.drain(..) {
                let _ = self.watcher.unwatch(&path);
            }
            for (path, _, _) in &paths {
                self.watcher.watch(path, RecursiveMode::NonRecursive)?;
            }
            self.paths = paths;
        }
        Ok(())
    }

    pub async fn changed(&mut self) {
        self.events.recv().await;
    }
}
