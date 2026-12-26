use super::*;
use gpui_kit::{DevicePixels, SvgRenderer, SvgSize, size};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, path::Path, sync::Arc};

const CRATE: &str = env!("CARGO_MANIFEST_DIR");

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn load(path: &str) -> Cow<'static, [u8]> {
    Source
        .load(path)
        .unwrap_or_else(|e| panic!("{path} is not embedded: {e}"))
        .unwrap_or_else(|| panic!("{path} resolves to nothing"))
}

/// The `gpui-kit-assets` package pinned in `Cargo.lock`.
fn locked_package() -> (String, String) {
    let lock = std::fs::read_to_string(Path::new(CRATE).join("../../Cargo.lock")).unwrap();
    let entry = lock
        .split("[[package]]")
        .find(|p| p.contains("\nname = \"gpui-kit-assets\"\n"))
        .expect("gpui-kit-assets is locked");
    let field = |key: &str| {
        entry
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{key} = \"")))
            .and_then(|v| v.strip_suffix('"'))
            .unwrap_or_else(|| panic!("gpui-kit-assets has no {key}"))
            .to_owned()
    };
    (field("version"), field("checksum"))
}

#[test]
fn extra_icons_match_their_record() {
    let text = std::fs::read_to_string(Path::new(CRATE).join("assets/icons.json")).unwrap();
    let record: serde_json::Value = serde_json::from_str(&text).expect("icons.json");
    assert_eq!(record["crate"], "gpui-kit-assets");
    let (version, checksum) = locked_package();
    assert_eq!(
        (record["version"].as_str(), record["checksum"].as_str()),
        (Some(version.as_str()), Some(checksum.as_str())),
        "icons.json names another gpui-kit-assets than Cargo.lock"
    );

    let icons = record["icons"].as_object().unwrap();
    let recorded: BTreeSet<_> = icons.keys().map(String::as_str).collect();
    let paths: Vec<_> = EXTRA.iter().map(|icon| icon.path()).collect();
    let served: BTreeSet<_> = paths.iter().map(|p| p.as_ref()).collect();
    assert_eq!(
        recorded, served,
        "Every extra icon is recorded, and no other"
    );
    for (path, entry) in icons {
        assert_eq!(entry["source"], format!("assets/{path}"));
        assert_eq!(
            entry["sha256"].as_str(),
            Some(hex(&load(path)).as_str()),
            "{path} differs from its recorded source"
        );
        // Extras add to Kit's set. They never shadow one of its icons.
        assert!(Kit.load(path).is_err(), "{path} is already in Assets");
    }

    let license = &record["license"];
    let file = license["file"].as_str().unwrap();
    let bytes = std::fs::read(Path::new(CRATE).join("assets").join(file)).unwrap();
    assert_eq!(license["sha256"].as_str(), Some(hex(&bytes).as_str()));
    assert!(
        bytes.starts_with(b"ISC License"),
        "{file} is the Lucide text"
    );
}

/// `IconName::X` in the views of this crate and of design review.
fn icons_named_by_views() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for dir in [
        "src",
        "src/scene",
        "../design-review/src",
        "../design-review/examples",
    ] {
        for entry in std::fs::read_dir(Path::new(CRATE).join(dir)).unwrap() {
            let path = entry.unwrap().path();
            let file = path.file_name().unwrap().to_str().unwrap();
            // This module names icons generically, not as a view does.
            if !file.ends_with(".rs") || file.starts_with("assets") {
                continue;
            }
            let source = std::fs::read_to_string(&path).unwrap();
            for rest in source.split("IconName::").skip(1) {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect();
                if name.starts_with(|c: char| c.is_ascii_uppercase()) {
                    names.insert(name);
                }
            }
        }
    }
    names
}

/// Count of pixels a 16 px icon covers by at least half, through GPUI's
/// rasterizer for `svg()` elements.
fn visible_pixels(renderer: &SvgRenderer, path: &str) -> usize {
    let parsed = renderer
        .parse_svg(&load(path))
        .unwrap_or_else(|e| panic!("{path} cannot be read: {e}"));
    let image = renderer
        .render_parsed(
            &parsed,
            SvgSize::Size(size(DevicePixels(16), DevicePixels(16))),
        )
        .unwrap();
    image
        .as_bytes(0)
        .unwrap()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[3] >= 128)
        .count()
}

#[test]
fn every_icon_named_by_the_views_loads_and_draws() {
    let named = icons_named_by_views();
    assert!(named.len() >= 5, "The scan found too few icons: {named:?}");
    let mut icons: Vec<_> = named
        .iter()
        .map(|name| {
            *IconName::ALL
                .iter()
                .find(|icon| format!("{icon:?}") == *name)
                .unwrap_or_else(|| panic!("IconName::{name} is not a bundled icon"))
        })
        .collect();
    // The design names these for Access history, this device and Stale.
    icons.extend([
        IconName::RotateCcwClock,
        IconName::Laptop,
        IconName::Monitor,
        IconName::ClockAlert,
    ]);
    icons.extend(EXTRA);
    // Kit's control draws this: the filter's clear button.
    icons.push(IconName::Close);
    let renderer = SvgRenderer::new(Arc::new(Source));
    for icon in icons {
        let path = icon.path();
        assert!(
            visible_pixels(&renderer, &path) > 0,
            "{icon:?} ({path}) draws no visible pixels"
        );
    }
}

#[test]
fn listing_includes_kit_and_extra_icons() {
    let listed = Source.list("icons/").unwrap();
    for path in EXTRA
        .iter()
        .map(|i| i.path())
        .chain([IconName::Check.path()])
    {
        assert!(listed.contains(&path), "{path} is not listed");
    }
    let unique: BTreeSet<_> = listed.iter().collect();
    assert_eq!(unique.len(), listed.len());
}

#[test]
fn committed_design_files_are_served_by_path() {
    let record = |file: &str| -> serde_json::Value {
        let path = Path::new(CRATE).join("assets").join(file);
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).expect(file)
    };
    let (design, fonts) = (record("design.json"), record("fonts/fonts.json"));
    let listed = Source.list("").unwrap();
    let served = |path: &str, entry: &serde_json::Value| {
        let bytes = load(path);
        assert_eq!(
            entry["sha256"].as_str(),
            Some(hex(&bytes).as_str()),
            "{path} differs from its recorded source"
        );
        assert!(listed.contains(&path.to_owned().into()), "{path}");
        bytes.as_ptr()
    };
    served(MARK, &design["files"][MARK]);
    // The source, Kit's theme registry and the text system share one copy.
    let theme = served(THEME_FILE, &design["files"][THEME_FILE]);
    assert_eq!(theme, THEMES.as_ptr());
    for font in &BUNDLED {
        let name = font.path.strip_prefix("fonts/").unwrap();
        assert_eq!(served(font.path, &fonts[name]), font.bytes.as_ptr());
    }
    let pictures = record("pictures/pictures.json");
    let files = pictures["files"].as_object().unwrap();
    for (path, entry) in files {
        served(path, entry);
    }
    assert_eq!(Source.list("pictures/").unwrap().len(), files.len());
    assert!(!Source.list("icons/").unwrap().contains(&MARK.into()));
    assert_eq!(Source.list("fonts/").unwrap().len(), BUNDLED.len());
}
