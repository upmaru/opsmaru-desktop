//! Reads the colors of the current Omarchy theme and follows its changes. It
//! only reads, and nothing outside this file knows the path. Omarchy's own apps
//! read the same file, but it is not a documented interface.
use gpui_kit::{
    base::async_util::{Receiver, Sender, unbounded},
    component::ThemeMode,
};
use notify::{Config, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::mpsc::{self, RecvTimeoutError},
    time::{Duration, Instant},
};
use workspace_ui::theme::DesktopTheme;

/// Below the home directory. Exists only if Omarchy is installed.
const CURRENT: &str = ".local/state/omarchy/current";
/// Omarchy deletes this directory for each change, then renames a new one into
/// its place. So its parent is watched.
const THEME: &str = "theme";
/// Written after the rename.
const GENERATION: &str = "theme.generation";
const COLORS: &str = "colors.toml";
const MAX_SIZE: u64 = 64 * 1024;
/// How long the directory has to be quiet before the file is read.
const QUIET: Duration = Duration::from_millis(100);
/// How long the file may be missing before the built-in theme replaces it.
const PATIENCE: Duration = Duration::from_secs(2);

/// The theme now, and each later one. None without Omarchy.
pub fn start() -> Option<(DesktopTheme, Receiver<DesktopTheme>)> {
    follow(std::env::home_dir()?.join(CURRENT), |line| {
        // Standard error can be closed. That must not end the app.
        let _ = writeln!(io::stderr(), "{line}");
    })
}

fn follow(
    current: PathBuf,
    log: impl FnMut(&str) + Send + 'static,
) -> Option<(DesktopTheme, Receiver<DesktopTheme>)> {
    if !current.is_dir() {
        return None;
    }
    let (themes, changes) = unbounded();
    let mut follower = Follower {
        current,
        watch: None,
        unwatched: false,
        themes,
        log,
        shown: (DesktopTheme::default(), None),
        missing: None,
    };
    // Watch before reading, so that no change is missed in between.
    if !follower.watch() {
        let why = Unusable::Unwatched.reason();
        follower.show(DesktopTheme::default(), Some(why));
        return None;
    }
    follower.look();
    let theme = follower.shown.0;
    // The caller gets this one directly.
    while changes.try_recv().is_ok() {}
    std::thread::spawn(move || follower.run());
    Some((theme, changes))
}

struct Follower<L> {
    current: PathBuf,
    watch: Option<Watch>,
    /// The watch may belong to a directory that is gone, and the present one
    /// has none yet.
    unwatched: bool,
    themes: Sender<DesktopTheme>,
    log: L,
    /// The last theme, and why it cannot be used.
    shown: (DesktopTheme, Option<&'static str>),
    /// The file or its directory is missing. When to give up on it.
    missing: Option<Instant>,
}

impl<L: FnMut(&str)> Follower<L> {
    /// Without a change or a missing file, this waits without a timer.
    fn run(mut self) {
        let mut quiet: Option<Instant> = None;
        while let Some(watch) = &self.watch {
            let change = match [quiet, self.missing].into_iter().flatten().min() {
                Some(next) => {
                    let left = next.saturating_duration_since(Instant::now());
                    watch.changes.recv_timeout(left)
                }
                None => watch
                    .changes
                    .recv()
                    .map_err(|_| RecvTimeoutError::Disconnected),
            };
            match change {
                Ok(Change::Theme) => quiet = Some(Instant::now() + QUIET),
                Ok(Change::Directory) => {
                    quiet = Some(Instant::now() + QUIET);
                    self.unwatched = true;
                }
                Err(RecvTimeoutError::Timeout) => {
                    quiet = None;
                    self.look();
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if self.themes.is_closed() {
                return;
            }
        }
    }

    /// Whether the directory is watched now.
    fn watch(&mut self) -> bool {
        match Watch::new(&self.current) {
            Ok(watch) => {
                self.watch = Some(watch);
                true
            }
            Err(_) => false,
        }
    }

    fn look(&mut self) {
        // Watch before reading here too.
        if self.unwatched {
            self.unwatched = !self.watch();
        }
        let reading = if self.unwatched {
            Err(Unusable::Unwatched)
        } else {
            read(&self.current.join(THEME).join(COLORS))
        };
        if matches!(reading, Err(Unusable::Missing | Unusable::Unwatched)) {
            let now = Instant::now();
            // A theme change removes the file for a moment.
            if now < *self.missing.get_or_insert(now + PATIENCE) {
                return;
            }
            if self.unwatched {
                self.watch = None;
            }
        }
        self.missing = None;
        match reading {
            Ok(theme) => self.show(theme, theme.palette().err()),
            Err(why) => self.show(DesktopTheme::default(), Some(why.reason())),
        }
    }

    fn show(&mut self, theme: DesktopTheme, unusable: Option<&'static str>) {
        if self.shown == (theme, unusable) {
            return;
        }
        self.shown = (theme, unusable);
        if let Some(why) = unusable {
            (self.log)(&format!("Omarchy theme not used: {why}"));
        }
        let _ = self.themes.try_send(theme);
    }
}

enum Change {
    /// The theme may be another one.
    Theme,
    /// The watched directory itself changed, or changes were lost.
    Directory,
}

struct Watch {
    _watcher: RecommendedWatcher,
    changes: mpsc::Receiver<Change>,
}

impl Watch {
    fn new(current: &Path) -> notify::Result<Self> {
        let (tx, changes) = mpsc::channel();
        let (root, own) = (
            current.to_owned(),
            [THEME, GENERATION].map(|name| current.join(name)),
        );
        let mut watcher = RecommendedWatcher::new(
            move |event: notify::Result<notify::Event>| {
                let paths = event.map(|event| event.paths).unwrap_or_default();
                // Omarchy keeps the wallpaper and icons there too.
                if paths.iter().any(|path| own.contains(path)) {
                    let _ = tx.send(Change::Theme);
                } else if paths.is_empty() || paths.contains(&root) {
                    let _ = tx.send(Change::Directory);
                }
            },
            Config::default().with_event_kinds(EventKindMask::CORE),
        )?;
        watcher.watch(current, RecursiveMode::NonRecursive)?;
        Ok(Self {
            _watcher: watcher,
            changes,
        })
    }
}

#[derive(Debug, PartialEq)]
enum Unusable {
    Missing,
    Unwatched,
    Unreadable,
    TooLarge,
}

impl Unusable {
    /// For the log, which must hold neither the path nor the content.
    fn reason(&self) -> &'static str {
        match self {
            Self::Missing => "its file is missing",
            Self::Unwatched => "its directory is missing or cannot be watched",
            Self::Unreadable => "its file cannot be read",
            Self::TooLarge => "its file is too large",
        }
    }
}

fn read(path: &Path) -> Result<DesktopTheme, Unusable> {
    let failed = |error: io::Error| match error.kind() {
        io::ErrorKind::NotFound => Unusable::Missing,
        _ => Unusable::Unreadable,
    };
    // Opening a pipe would wait for a writer.
    if !fs::metadata(path).map_err(failed)?.is_file() {
        return Err(Unusable::Unreadable);
    }
    let mut content = Vec::new();
    let file = fs::File::open(path).map_err(failed)?;
    file.take(MAX_SIZE + 1)
        .read_to_end(&mut content)
        .map_err(failed)?;
    if content.len() as u64 > MAX_SIZE {
        return Err(Unusable::TooLarge);
    }
    Ok(parse(&String::from_utf8_lossy(&content)))
}

/// Four keys: one on a line, values with or without quotes, and the last one
/// counts. Everything else is ignored. A value is quoted only if it starts with
/// a quote. Omarchy itself also takes one in a comment for its start.
fn parse(content: &str) -> DesktopTheme {
    let mut theme = DesktopTheme::default();
    for line in content.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let quote = |c| c == '"' || c == '\'';
        let value = value.trim();
        let value = match value.strip_prefix(quote) {
            Some(quoted) => quoted.split(quote).next(),
            // Then a comment may follow.
            None => value.split_whitespace().next(),
        }
        .unwrap_or_default();
        match key.trim().trim_matches(quote) {
            "background" => theme.background = color(value),
            "foreground" => theme.text = color(value),
            "accent" => theme.accent = color(value),
            "mode" => {
                theme.mode = match value {
                    "light" => Some(ThemeMode::Light),
                    "dark" => Some(ThemeMode::Dark),
                    _ => None,
                }
            }
            _ => {}
        }
    }
    theme
}

/// `#rrggbb`
fn color(value: &str) -> Option<u32> {
    let digits = value.strip_prefix('#')?;
    let valid = digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit());
    valid.then(|| u32::from_str_radix(digits, 16).ok())?
}

#[cfg(test)]
#[path = "omarchy_tests.rs"]
mod tests;
