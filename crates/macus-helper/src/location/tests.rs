use super::*;
use Refusal::*;

const HOME: &str = "/Users/owner";

/// Synthetic file system: links rewrite path prefixes, mounts are matched by
/// the longest prefix and `/` is a writable data volume.
#[derive(Default)]
struct Fake {
    links: Vec<(&'static str, &'static str)>,
    missing: Vec<&'static str>,
    mounts: Vec<(&'static str, u64, bool)>,
    translocated: Option<&'static str>,
    no_translocation_probe: bool,
    no_volume: Vec<&'static str>,
}

fn under(path: &Path, prefix: &str) -> bool {
    path.starts_with(prefix)
}

impl Probe for Fake {
    fn canonical(&self, path: &Path) -> Option<PathBuf> {
        if self.missing.iter().any(|m| under(path, m)) {
            return None;
        }
        for (from, to) in &self.links {
            if let Ok(rest) = path.strip_prefix(from) {
                return self.canonical(&Path::new(to).join(rest));
            }
        }
        Some(path.to_owned())
    }

    fn translocated(&self, bundle: &Path) -> Option<bool> {
        (!self.no_translocation_probe).then(|| self.translocated.is_some_and(|t| under(bundle, t)))
    }

    fn volume(&self, path: &Path) -> Option<Volume> {
        if self.no_volume.iter().any(|m| under(path, m)) {
            return None;
        }
        let (_, device, read_only) = self
            .mounts
            .iter()
            .filter(|(point, ..)| under(path, point))
            .max_by_key(|(point, ..)| point.len())
            .copied()
            .unwrap_or(("/", 1, false));
        Some(Volume { device, read_only })
    }
}

fn exe(bundle: &str) -> PathBuf {
    Path::new(bundle).join("Contents/MacOS/Macus")
}

fn check(bundle: &str, fake: &Fake) -> Location {
    classify(&exe(bundle), Some(Path::new(HOME)), fake)
}

#[test]
fn accepts_both_applications_folders_and_plain_subfolders() {
    let fake = Fake::default();
    for (bundle, folder) in [
        ("/Applications/Macus.app", Folder::System),
        ("/Applications/Tools/Macus Beta.app", Folder::System),
        ("/Users/owner/Applications/Macus.app", Folder::Account),
        ("/Users/owner/Applications/Work/Macus.app", Folder::Account),
        ("/Applications/Macus.APP", Folder::System),
        ("/Applications/Apps/Macus.App", Folder::System),
    ] {
        assert_eq!(check(bundle, &fake), Location::Stable(folder), "{bundle}");
        assert!(check(bundle, &fake).is_stable());
    }
}

#[test]
fn refuses_lookalikes_temporary_folders_and_other_accounts() {
    let fake = Fake::default();
    for bundle in [
        "/Users/owner/Downloads/Macus.app",
        "/Users/owner/Desktop/Macus.app",
        "/Applications2/Macus.app",
        "/ApplicationsMacus.app",
        "/Users/owner/Applications Old/Macus.app",
        "/Users/owner/Downloads/Applications/Macus.app",
        "/Users/other/Applications/Macus.app",
        "/private/tmp/Applications/Macus.app",
        "/Volumes/Macus/Macus.app",
        "/System/Volumes/Data/Applications/Macus.app",
        // Nested in another bundle rather than in the folder itself.
        "/Applications/Other.app/Contents/Resources/Macus.app",
        "/Applications/Other.app/Macus.app",
        "/Applications/Other.APP/Contents/Resources/Macus.app",
        "/Users/owner/Applications/Other.App/Macus.app",
    ] {
        assert_eq!(
            check(bundle, &fake),
            Location::Refused(OutsideApplications),
            "{bundle}"
        );
    }
}

#[test]
fn requires_the_physical_bundle_shape() {
    let fake = Fake::default();
    for executable in [
        "/Applications/Macus.app/Contents/MacOS/Other",
        "/Applications/Macus/Contents/MacOS/Macus",
        "/Applications/Contents/MacOS/Macus",
        "/usr/local/bin/opsmaru-desktop",
        "Macus.app/Contents/MacOS/Macus",
        "/Applications/Macus.app/Contents/Helpers/macus",
    ] {
        let location = classify(Path::new(executable), Some(Path::new(HOME)), &fake);
        assert_eq!(location, Location::Refused(NotBundled), "{executable}");
    }
    // A traversal is resolved first, so it cannot reach a lookalike's parent.
    let traversal = Fake {
        links: vec![(
            "/Applications/Macus.app/Contents/MacOS/..",
            "/Applications/Macus.app/Contents",
        )],
        ..Fake::default()
    };
    let location = classify(
        Path::new("/Applications/Macus.app/Contents/MacOS/../MacOS/Macus"),
        Some(Path::new(HOME)),
        &traversal,
    );
    assert_eq!(location, Location::Stable(Folder::System));
}

#[test]
fn links_and_redirected_roots_resolve_to_their_targets() {
    // A link in Applications to a copy in Downloads is that copy.
    let linked_app = Fake {
        links: vec![(
            "/Applications/Macus.app",
            "/Users/owner/Downloads/Macus.app",
        )],
        ..Fake::default()
    };
    assert_eq!(
        check("/Applications/Macus.app", &linked_app),
        Location::Refused(OutsideApplications)
    );
    // A redirected account folder or home is not the account's folder.
    for redirect in [
        ("/Users/owner/Applications", "/Volumes/External/Apps"),
        ("/Users/owner", "/Volumes/External/owner"),
        ("/Applications", "/Volumes/External/Applications"),
    ] {
        let fake = Fake {
            links: vec![redirect],
            ..Fake::default()
        };
        for bundle in [
            "/Users/owner/Applications/Macus.app",
            "/Applications/Macus.app",
        ] {
            if Path::new(bundle).starts_with(redirect.0) {
                assert_eq!(
                    check(bundle, &fake),
                    Location::Refused(OutsideApplications),
                    "{bundle} via {redirect:?}"
                );
            }
        }
    }
    // The other folder keeps working when one is redirected.
    let fake = Fake {
        links: vec![("/Users/owner/Applications", "/Volumes/External/Apps")],
        ..Fake::default()
    };
    assert_eq!(
        check("/Applications/Macus.app", &fake),
        Location::Stable(Folder::System)
    );
}

#[test]
fn refuses_translocated_read_only_and_mounted_copies() {
    let translocation = "/private/var/folders/xy/T/AppTranslocation/0A1B/d";
    let fake = Fake {
        translocated: Some(translocation),
        mounts: vec![
            (translocation, 9, true),
            ("/Volumes/Macus", 7, true),
            ("/Volumes/Writable", 8, false),
            ("/Applications/Mounted", 5, false),
            ("/Users/owner/Applications/Image", 6, true),
        ],
        ..Fake::default()
    };
    for (bundle, refusal) in [
        (&format!("{translocation}/Macus.app")[..], Translocated),
        ("/Volumes/Macus/Macus.app", ReadOnlyVolume),
        ("/Volumes/Writable/Macus.app", OutsideApplications),
        ("/Applications/Mounted/Macus.app", MountedVolume),
        ("/Users/owner/Applications/Image/Macus.app", ReadOnlyVolume),
    ] {
        assert_eq!(check(bundle, &fake), Location::Refused(refusal), "{bundle}");
    }
    // A translocated path is refused for that reason even if it looks stable.
    let disguised = Fake {
        translocated: Some("/Applications/Macus.app"),
        ..Fake::default()
    };
    assert_eq!(
        check("/Applications/Macus.app", &disguised),
        Location::Refused(Translocated)
    );
    // A read-only Applications volume refuses the copy as read-only.
    let read_only = Fake {
        mounts: vec![("/", 1, true)],
        ..Fake::default()
    };
    assert_eq!(
        check("/Applications/Macus.app", &read_only),
        Location::Refused(ReadOnlyVolume)
    );
}

#[test]
fn unavailable_probes_leave_the_location_uncertain() {
    let cases = [
        Fake {
            missing: vec!["/Applications/Macus.app"],
            ..Fake::default()
        },
        Fake {
            no_translocation_probe: true,
            ..Fake::default()
        },
        Fake {
            no_volume: vec!["/Applications/Macus.app"],
            ..Fake::default()
        },
        Fake {
            no_volume: vec!["/Applications"],
            ..Fake::default()
        },
    ];
    for fake in &cases {
        assert_eq!(
            check("/Applications/Macus.app", fake),
            Location::Refused(Uncertain)
        );
    }
    // Without the account home, only `/Applications` can be confirmed.
    let fake = Fake::default();
    assert_eq!(
        classify(&exe("/Applications/Macus.app"), None, &fake),
        Location::Stable(Folder::System)
    );
    for home in [None, Some(Path::new("Users/owner"))] {
        let location = classify(&exe("/Users/owner/Applications/Macus.app"), home, &fake);
        let expected = if home.is_none() {
            Uncertain
        } else {
            OutsideApplications
        };
        assert_eq!(location, Location::Refused(expected));
    }
    // A missing account folder cannot hold the copy.
    let fake = Fake {
        missing: vec!["/Users/owner/Applications"],
        ..Fake::default()
    };
    assert_eq!(
        check("/Users/owner/Downloads/Macus.app", &fake),
        Location::Refused(OutsideApplications)
    );
}

#[cfg(target_os = "macos")]
mod native {
    use super::*;
    use std::{fs, process::Command};
    use tempfile::tempdir;

    fn bundle(parent: &Path) -> PathBuf {
        let executable = parent.join("Macus.app/Contents/MacOS/Macus");
        fs::create_dir_all(executable.parent().unwrap()).unwrap();
        fs::write(&executable, []).unwrap();
        executable
    }

    #[test]
    fn real_probes_classify_a_temporary_account_folder() {
        let root = tempdir().unwrap();
        let home = root.path().canonicalize().unwrap();
        let applications = home.join("Applications");
        let stable = bundle(&applications.join("Tools"));
        assert_eq!(
            classify(&stable, Some(&home), &System),
            Location::Stable(Folder::Account)
        );
        assert_eq!(System.translocated(stable.parent().unwrap()), Some(false));
        let downloads = bundle(&home.join("Downloads"));
        assert_eq!(
            classify(&downloads, Some(&home), &System),
            Location::Refused(OutsideApplications)
        );
        // A link from the folder to Downloads resolves to Downloads.
        std::os::unix::fs::symlink(
            downloads.ancestors().nth(3).unwrap(),
            applications.join("Linked.app"),
        )
        .unwrap();
        assert_eq!(
            classify(
                &applications.join("Linked.app/Contents/MacOS/Macus"),
                Some(&home),
                &System
            ),
            Location::Refused(OutsideApplications)
        );
        // The test binary is not in an app bundle.
        assert_eq!(Location::current(), Location::Refused(NotBundled));
        // The sealed system volume is read-only, and temporary storage is not.
        let system = System.volume(Path::new("/System")).unwrap();
        let temporary = System.volume(&home).unwrap();
        assert!(system.read_only && !temporary.read_only);
        assert_ne!(system.device, temporary.device);
        assert_eq!(System.volume(&home.join("absent")), None);
    }

    /// Mounts real disk images with `hdiutil`. Opt in with
    /// `cargo test -p macus-helper -- --ignored disk_images`.
    #[test]
    #[ignore]
    fn disk_images_are_refused() {
        let root = tempdir().unwrap();
        let home = root.path().canonicalize().unwrap();
        let applications = home.join("Applications");
        fs::create_dir(&applications).unwrap();
        let hdiutil = |args: &[&str]| {
            let status = Command::new("/usr/bin/hdiutil")
                .args(args)
                .arg("-quiet")
                .status()
                .unwrap();
            assert!(status.success(), "hdiutil {args:?}");
        };
        let source = home.join("source");
        bundle(&source);
        let mut mounted = Vec::new();
        for (name, format, mount) in [
            ("read-only", "UDZO", home.join("Volumes/Macus")),
            ("writable", "UDRW", home.join("Volumes/Writable")),
            ("nested", "UDRW", applications.join("Mounted")),
        ] {
            let image = home.join(format!("{name}.dmg"));
            hdiutil(&[
                "create",
                "-srcfolder",
                source.to_str().unwrap(),
                "-format",
                format,
                "-fs",
                "APFS",
                image.to_str().unwrap(),
            ]);
            fs::create_dir_all(&mount).unwrap();
            hdiutil(&[
                "attach",
                "-nobrowse",
                "-noautoopen",
                "-mountpoint",
                mount.to_str().unwrap(),
                image.to_str().unwrap(),
            ]);
            mounted.push(mount);
        }
        let results = mounted
            .iter()
            .map(|mount| {
                classify(
                    &mount.join("Macus.app/Contents/MacOS/Macus"),
                    Some(&home),
                    &System,
                )
            })
            .collect::<Vec<_>>();
        for mount in &mounted {
            hdiutil(&["detach", mount.to_str().unwrap()]);
        }
        assert_eq!(
            results,
            [
                Location::Refused(ReadOnlyVolume),
                Location::Refused(OutsideApplications),
                Location::Refused(MountedVolume),
            ]
        );
    }
}
