use super::*;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, path::Path};

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn record(path: &str) -> serde_json::Map<String, serde_json::Value> {
    let text = std::fs::read_to_string(Path::new(ASSETS).join(path)).expect(path);
    let json: serde_json::Value = serde_json::from_str(&text).expect(path);
    json.as_object().expect(path).clone()
}

fn check_digests(dir: &Path, files: &serde_json::Map<String, serde_json::Value>) {
    for (name, entry) in files {
        let bytes = std::fs::read(dir.join(name)).unwrap_or_else(|_| panic!("{name} is missing"));
        assert_eq!(
            entry["sha256"].as_str(),
            Some(hex(&bytes).as_str()),
            "{name} differs from its recorded source"
        );
    }
}

#[test]
fn committed_files_match_their_records() {
    let design = record("design.json");
    assert_eq!(design["repository"], "upmaru/design");
    let tag = design["tag"].as_str().unwrap();
    assert!(tag.starts_with('v'), "design.json must name a version tag");
    assert!(design["commit"].as_str().is_some_and(|c| c.len() >= 40));
    let files = design["files"].as_object().unwrap();
    let names: BTreeSet<_> = files.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        BTreeSet::from([
            "mark.svg",
            "pictures/source/orb-awake.svg",
            "pictures/source/orb-rest.svg",
            "pictures/source/orb-think.svg",
            "tokens.json",
            "upmaru.json"
        ])
    );
    check_digests(Path::new(ASSETS), files);

    let fonts = record("fonts/fonts.json");
    check_digests(&Path::new(ASSETS).join("fonts"), &fonts);
    // Every font file and license text on disk is recorded, and every
    // embedded font is one of them, byte for byte.
    let on_disk: BTreeSet<_> = std::fs::read_dir(Path::new(ASSETS).join("fonts"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| name != "fonts.json")
        .collect();
    assert_eq!(on_disk, fonts.keys().cloned().collect());
    for font in &BUNDLED {
        assert_eq!(
            fonts[font.path.strip_prefix("fonts/").unwrap()]["sha256"].as_str(),
            Some(hex(font.bytes).as_str()),
            "{} is not the recorded file",
            font.path
        );
    }
    for license in ["HostGrotesk-OFL.txt", "JetBrainsMono-OFL.txt"] {
        assert!(
            fonts.contains_key(license),
            "{license} must ship with the fonts"
        );
    }
}

fn family(face: &ttf_parser::Face) -> Option<String> {
    let names = face.names();
    // A typographic family groups weights that name their own legacy family.
    [
        ttf_parser::name_id::TYPOGRAPHIC_FAMILY,
        ttf_parser::name_id::FAMILY,
    ]
    .into_iter()
    .find_map(|id| {
        names
            .into_iter()
            .find(|n| n.name_id == id && n.is_unicode())
            .and_then(|n| n.to_string())
    })
}

#[test]
fn each_file_belongs_to_its_family_and_weight() {
    for font in &BUNDLED {
        let face = ttf_parser::Face::parse(font.bytes, 0)
            .unwrap_or_else(|e| panic!("{} cannot be read: {e}", font.path));
        assert_eq!(
            family(&face).as_deref(),
            Some(font.family),
            "{} is not in the {} family",
            font.path,
            font.family
        );
        assert_eq!(
            face.weight().to_number(),
            font.weight,
            "{} has the wrong weight",
            font.path
        );
        assert!(!face.is_italic(), "{} is italic", font.path);
        assert_eq!(
            face.is_monospaced(),
            font.family == RECORDS,
            "{} has the wrong spacing",
            font.path
        );
    }
}
