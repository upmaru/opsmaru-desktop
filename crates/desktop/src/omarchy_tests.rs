//! Every theme here is invented and lies in a temporary directory.
use super::*;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

const SLATE: &str =
    "mode = \"dark\"\nbackground = \"#101418\"\nforeground = \"#e8ecf0\"\naccent = \"#90b8f0\"\n";
const PAPER: &str =
    "mode = \"light\"\nbackground = \"#fdfcfa\"\nforeground = \"#0c0a08\"\naccent = \"#1c4c9c\"\n";

fn slate() -> DesktopTheme {
    DesktopTheme {
        mode: Some(ThemeMode::Dark),
        background: Some(0x101418),
        text: Some(0xe8ecf0),
        accent: Some(0x90b8f0),
    }
}

fn paper() -> DesktopTheme {
    DesktopTheme {
        mode: Some(ThemeMode::Light),
        background: Some(0xfdfcfa),
        text: Some(0x0c0a08),
        accent: Some(0x1c4c9c),
    }
}

/// A home directory, removed with everything in it at the end of a test.
struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Home {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("opsmaru-omarchy-{}-{next}", std::process::id());
        let home = std::env::temp_dir().join(name);
        fs::create_dir(&home).unwrap();
        Self(home)
    }

    /// With Omarchy and this theme.
    fn with(content: &str) -> Self {
        let home = Self::new();
        fs::create_dir_all(home.current()).unwrap();
        home.set(content);
        home
    }

    fn current(&self) -> PathBuf {
        self.0.join(CURRENT)
    }

    fn colors(&self) -> PathBuf {
        self.current().join(THEME).join(COLORS)
    }

    fn stage(&self, content: &str) {
        let next = self.current().join("next-theme");
        fs::create_dir(&next).unwrap();
        fs::write(next.join(COLORS), content).unwrap();
        fs::write(next.join("foot.ini"), "").unwrap();
    }

    fn remove(&self) {
        let _ = fs::remove_dir_all(self.current().join(THEME));
    }

    fn finish(&self) {
        let current = self.current();
        fs::rename(current.join("next-theme"), current.join(THEME)).unwrap();
        fs::write(current.join(GENERATION), "1-2\n").unwrap();
        fs::write(current.join("theme.name"), "invented\n").unwrap();
    }

    /// The order of `omarchy-theme-set`.
    fn set(&self, content: &str) {
        self.stage(content);
        self.remove();
        self.finish();
    }

    fn follow(&self) -> Option<Followed> {
        let lines = Arc::new(Mutex::new(Vec::new()));
        let log = lines.clone();
        let (theme, changes) = follow(self.current(), move |line: &str| {
            log.lock().unwrap().push(line.to_owned())
        })?;
        Some(Followed {
            theme,
            changes,
            lines,
        })
    }
}

struct Followed {
    theme: DesktopTheme,
    changes: Receiver<DesktopTheme>,
    lines: Arc<Mutex<Vec<String>>>,
}

impl Followed {
    /// The next theme, if one arrives in time.
    fn within(&self, time: Duration) -> Option<DesktopTheme> {
        let end = Instant::now() + time;
        while Instant::now() < end {
            if let Ok(theme) = self.changes.try_recv() {
                return Some(theme);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }

    fn lines(&self) -> Vec<String> {
        std::mem::take(&mut self.lines.lock().unwrap())
    }
}

/// The limit for a change.
const SECOND: Duration = Duration::from_secs(1);
/// Long enough to see that nothing follows a change.
const STILL: Duration = Duration::from_millis(400);

#[test]
fn values_are_read_as_omarchy_accepts_them() {
    for content in [
        SLATE,
        // Bare, single quotes, comments, spaces and Windows line ends.
        "mode=dark\r\nbackground=#101418\r\nforeground=#E8ECF0\r\naccent=#90b8f0",
        "# a comment\n  mode = 'dark' # dark\n\"background\" = '#101418'\n\
         foreground\t=\t\"#e8ecf0\" # text\naccent = #90b8f0 # links",
        // An apostrophe in a comment after quotes does not matter.
        "mode = \"dark\"\nbackground = \"#101418\" # a user's\nforeground = \"#e8ecf0\"\n\
         accent = \"#90b8f0\"",
        // The last one counts, and tables do not matter.
        "background = \"#ffffff\"\naccent = nonsense\n[colors]\nmode = \"light\"\n\
         mode = \"dark\"\nbackground = \"#101418\"\nforeground = \"#e8ecf0\"\naccent = \"#90b8f0\"",
        // Other keys say nothing, even with a similar name.
        "mode = \"dark\"\nbackground = \"#101418\"\nforeground = \"#e8ecf0\"\naccent = \"#90b8f0\"\n\
         dark_background = \"#ff0000\"\nred = \"#00ff00\"\naccent_2 = \"#ff0000\"\nno value\n= \"#ff0000\"",
    ] {
        assert_eq!(parse(content), slate(), "{content}");
    }
}

#[test]
fn a_damaged_value_makes_the_theme_unusable() {
    for (from, to) in [
        ("\"#101418\"", "\"#10141\""),
        ("\"#101418\"", "\"#1014180\""),
        ("\"#101418\"", "\"101418\""),
        ("\"#101418\"", "\"#10141g\""),
        ("\"#101418\"", "\"#+10141\""),
        ("\"#101418\"", "\"\""),
        ("\"#101418\"", "\"rgb(16, 20, 24)\""),
        ("\"#101418\"", "\"#101418\"\nbackground = \"dark\""),
        // Omarchy reads `s own` here too.
        ("\"#101418\"", "#101418 # the user's own"),
        ("background", "bg"),
        ("background", "color0"),
        ("foreground", "fg"),
        ("accent", "color4"),
    ] {
        let content = SLATE.replace(from, to);
        assert_ne!(content, SLATE);
        let theme = parse(&content);
        assert!(theme.palette().is_err(), "{content}");
        // Its mode still selects the built-in theme.
        assert_eq!(theme.mode, Some(ThemeMode::Dark), "{content}");
    }
    // Without a usable mode, the background decides.
    for mode in ["", "mode = \"purple\"\n", "theme_type = \"light\"\n"] {
        let theme = parse(&SLATE.replace("mode = \"dark\"\n", mode));
        assert_eq!(
            theme,
            DesktopTheme {
                mode: None,
                ..slate()
            }
        );
        assert_eq!(theme.palette(), slate().palette());
    }
    assert_eq!(parse(""), DesktopTheme::default());
}

#[test]
fn only_a_small_regular_file_is_read() {
    let home = Home::with(SLATE);
    let path = home.colors();
    assert_eq!(read(&path), Ok(slate()));

    // Exactly 64 KiB is allowed, one byte more is not.
    let mut large = SLATE.to_owned();
    large.push_str(&"#".repeat(MAX_SIZE as usize - large.len()));
    fs::write(&path, &large).unwrap();
    assert_eq!(read(&path), Ok(slate()));
    fs::write(&path, large + "#").unwrap();
    assert_eq!(read(&path), Err(Unusable::TooLarge));

    let binary: Vec<u8> = (0..=255).cycle().take(4096).collect();
    fs::write(&path, binary).unwrap();
    assert!(read(&path).unwrap().palette().is_err());

    fs::remove_file(&path).unwrap();
    assert_eq!(read(&path), Err(Unusable::Missing));
    fs::create_dir(&path).unwrap();
    assert_eq!(read(&path), Err(Unusable::Unreadable));
    fs::remove_dir(&path).unwrap();
    // Opening this for reading would wait forever.
    let made = std::process::Command::new("mkfifo").arg(&path).status();
    assert!(made.unwrap().success());
    assert_eq!(read(&path), Err(Unusable::Unreadable));
}

#[test]
fn nothing_is_followed_without_omarchy() {
    let home = Home::new();
    assert!(home.follow().is_none());
    // The app looks again only at its next start.
    fs::create_dir_all(home.current()).unwrap();
    home.set(SLATE);
    assert_eq!(home.follow().unwrap().theme, slate());
}

#[test]
fn a_change_arrives_once_within_a_second() {
    let home = Home::with(SLATE);
    let followed = home.follow().unwrap();
    assert_eq!(followed.theme, slate());
    for (content, theme) in [(PAPER, paper()), (SLATE, slate())] {
        home.set(content);
        let set = Instant::now();
        assert_eq!(followed.within(SECOND), Some(theme));
        println!("shown after {:?}", set.elapsed());
        assert_eq!(followed.within(STILL), None);
    }
    // The same theme again, another wallpaper and new icons change nothing.
    home.set(SLATE);
    fs::write(home.current().join("background"), "").unwrap();
    fs::create_dir(home.current().join("icons")).unwrap();
    assert_eq!(followed.within(STILL), None);
    assert_eq!(followed.lines(), Vec::<String>::new());
}

#[test]
fn several_quick_changes_end_with_the_last() {
    let home = Home::with(SLATE);
    let followed = home.follow().unwrap();
    for _ in 0..5 {
        home.set(SLATE);
        std::thread::sleep(Duration::from_millis(10));
        home.set(PAPER);
        std::thread::sleep(Duration::from_millis(10));
    }
    // One of the others can appear if the computer is slow, but never an
    // empty theme.
    let mut last = followed.within(SECOND);
    while let Some(theme) = followed.within(STILL) {
        assert!([slate(), paper()].contains(&theme));
        last = Some(theme);
    }
    assert_eq!(last, Some(paper()));
    assert_eq!(followed.lines(), Vec::<String>::new());
}

#[test]
fn a_file_missing_for_a_moment_changes_nothing() {
    let home = Home::with(SLATE);
    let followed = home.follow().unwrap();
    home.stage(PAPER);
    home.remove();
    assert_eq!(followed.within(Duration::from_millis(1200)), None);
    home.finish();
    assert_eq!(followed.within(SECOND), Some(paper()));
    assert_eq!(followed.within(PATIENCE + STILL), None);
    assert_eq!(followed.lines(), Vec::<String>::new());
}

#[test]
fn a_removed_theme_gives_way_after_two_seconds_and_can_return() {
    let home = Home::with(SLATE);
    let followed = home.follow().unwrap();
    home.remove();
    let removed = Instant::now();
    let gone = followed.within(PATIENCE + SECOND);
    assert_eq!(gone, Some(DesktopTheme::default()));
    assert!(removed.elapsed() >= PATIENCE);
    assert_eq!(
        followed.lines(),
        ["Omarchy theme not used: its file is missing"]
    );
    home.set(PAPER);
    assert_eq!(followed.within(SECOND), Some(paper()));
}

#[test]
fn a_start_during_a_change_waits_for_the_file() {
    let home = Home::with(SLATE);
    home.stage(PAPER);
    home.remove();
    let followed = home.follow().unwrap();
    assert_eq!(followed.theme, DesktopTheme::default());
    home.finish();
    assert_eq!(followed.within(SECOND), Some(paper()));
    assert_eq!(followed.lines(), Vec::<String>::new());
}

#[test]
fn an_unusable_file_is_logged_once_without_path_or_content() {
    let home = Home::with(SLATE);
    let followed = home.follow().unwrap();
    let secret = "#abcde";
    let damaged = SLATE.replace("#e8ecf0", secret);
    let faint = SLATE.replace("#e8ecf0", "#303438");
    let large = SLATE.to_owned() + &"#".repeat(MAX_SIZE as usize);
    for (content, why) in [
        (damaged.as_str(), "a color is missing or is not a color"),
        (&faint, "its text is too faint"),
        (&large, "its file is too large"),
        ("\0\x01\x02", "a color is missing or is not a color"),
    ] {
        home.set(content);
        let theme = followed.within(SECOND).unwrap();
        assert!(theme.palette().is_err());
        assert_eq!(followed.within(STILL), None);
        assert_eq!(followed.lines(), [format!("Omarchy theme not used: {why}")]);
    }
    // A later valid theme needs no restart.
    home.set(PAPER);
    assert_eq!(followed.within(SECOND), Some(paper()));
    assert_eq!(followed.lines(), Vec::<String>::new());
}

#[test]
fn a_replaced_or_removed_state_directory_is_noticed() {
    let home = Home::with(SLATE);
    let followed = home.follow().unwrap();
    let current = home.current();
    // The new directory is there at once, before the next look, or later.
    for (i, wait) in [0, 50, 500].into_iter().enumerate() {
        fs::rename(&current, current.with_extension(i.to_string())).unwrap();
        std::thread::sleep(Duration::from_millis(wait));
        fs::create_dir(&current).unwrap();
        home.set(PAPER);
        let next = followed.within(PATIENCE + SECOND);
        assert_eq!(next, Some(paper()), "{wait}");
        // From now on it is the one watched.
        home.set(SLATE);
        assert_eq!(followed.within(SECOND), Some(slate()), "{wait}");
    }

    fs::remove_dir_all(&current).unwrap();
    let gone = followed.within(PATIENCE + SECOND);
    assert_eq!(gone, Some(DesktopTheme::default()));
    // Without Omarchy nothing is left to follow.
    let end = Instant::now() + SECOND;
    while !followed.changes.is_closed() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(followed.changes.is_closed());
}

#[test]
fn the_file_is_read_only_after_a_change() {
    let home = Home::with(SLATE);
    // Linux reports every time the file is opened.
    let opened = Arc::new(AtomicUsize::new(0));
    let count = opened.clone();
    let mut watcher = RecommendedWatcher::new(
        move |event: notify::Result<notify::Event>| {
            use notify::event::{AccessKind, EventKind};
            if matches!(event.unwrap().kind, EventKind::Access(AccessKind::Open(_))) {
                count.fetch_add(1, Ordering::SeqCst);
            }
        },
        Config::default().with_event_kinds(EventKindMask::ALL),
    )
    .unwrap();
    watcher
        .watch(&home.colors(), RecursiveMode::NonRecursive)
        .unwrap();
    let followed = home.follow().unwrap();
    std::thread::sleep(PATIENCE + SECOND);
    assert_eq!(opened.load(Ordering::SeqCst), 1);
    fs::write(home.current().join(GENERATION), "3-4\n").unwrap();
    assert_eq!(followed.within(SECOND), None);
    assert_eq!(opened.load(Ordering::SeqCst), 2);
}
