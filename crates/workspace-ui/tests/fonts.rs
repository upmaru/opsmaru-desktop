//! Resolves the bundled fonts through the platform's real text system, as the
//! launcher and the headless renderer do. The default test platform does not
//! shape text, and macOS creates the real one only on the main thread, so
//! this test has its own `main`.
use gpui_kit::{
    Font, FontFeatures, FontId, FontRun, FontWeight, GlyphId, PlatformTextSystem,
    RenderGlyphParams, font, px,
};
use std::{borrow::Cow, collections::BTreeSet, sync::Arc};
use workspace_ui::fonts::{BUNDLED, Bundled, INTERFACE, RECORDS};

fn platform() -> Arc<dyn PlatformTextSystem> {
    let text = gpui_kit::platform::current_platform(true).text_system();
    let installed = text.all_font_names();
    for name in [INTERFACE, RECORDS] {
        let state = if installed.iter().any(|n| n == name) {
            "installed; the checks compare with the bundled bytes"
        } else {
            "not installed"
        };
        println!("{name}: {state}");
    }
    text.add_fonts(BUNDLED.iter().map(|f| Cow::Borrowed(f.bytes)).collect())
        .expect("Bundled fonts register");
    text
}

fn face(text: &dyn PlatformTextSystem, family: &'static str, weight: u16) -> FontId {
    let mut request: Font = font(family);
    request.weight = FontWeight(weight as f32);
    text.font_id(&request)
        .unwrap_or_else(|e| panic!("{family} {weight} does not resolve: {e}"))
}

fn parse(bundled: &Bundled) -> ttf_parser::Face<'static> {
    ttf_parser::Face::parse(bundled.bytes, 0).unwrap()
}

/// Compares advance widths, in font units, from the platform and the file.
fn same_advances(text: &dyn PlatformTextSystem, id: FontId, bundled: &Bundled, sample: &str) {
    let file = parse(bundled);
    assert_eq!(
        text.font_metrics(id).units_per_em,
        file.units_per_em() as u32
    );
    for ch in sample.chars() {
        let glyph = text
            .glyph_for_char(id, ch)
            .unwrap_or_else(|| panic!("{} has no {ch:?}", bundled.file));
        let resolved = text.advance(id, glyph).unwrap().width;
        let expected = file
            .glyph_hor_advance(file.glyph_index(ch).unwrap())
            .unwrap();
        assert!(
            (resolved - expected as f32).abs() < 0.5,
            "{} {} resolved to another face: {ch:?} is {resolved}, not {expected}",
            bundled.family,
            bundled.weight
        );
    }
}

/// Coverage of one rasterized glyph at 32 px, summed over its alpha mask.
fn ink(text: &dyn PlatformTextSystem, font_id: FontId, glyph_id: GlyphId) -> u64 {
    let params = RenderGlyphParams {
        font_id,
        glyph_id,
        font_size: px(32.),
        subpixel_variant: Default::default(),
        scale_factor: 1.,
        is_emoji: false,
        subpixel_rendering: false,
        dilation: 0,
    };
    let bounds = text.glyph_raster_bounds(&params).unwrap();
    if bounds.size.width.0 <= 0 || bounds.size.height.0 <= 0 {
        return 0;
    }
    let (_, pixels) = text.rasterize_glyph(&params, bounds).unwrap();
    pixels.iter().map(|&p| p as u64).sum()
}

fn each_weight_resolves_to_its_own_bundled_face(text: &dyn PlatformTextSystem) {
    let mut ids = BTreeSet::new();
    let mut weights = Vec::new();
    for bundled in &BUNDLED {
        let id = face(text, bundled.family, bundled.weight);
        // The weights of Host Grotesk share advance widths, which still tell
        // the family apart from a platform font.
        same_advances(text, id, bundled, "Wamg0");
        ids.insert(id.0);
        if bundled.family == INTERFACE {
            let coverage: u64 = "Wam"
                .chars()
                .map(|c| ink(text, id, text.glyph_for_char(id, c).unwrap()))
                .sum();
            weights.push((bundled.weight, coverage));
        }
    }
    // A family that lost a weight resolves it to a neighbour's face.
    assert_eq!(ids.len(), BUNDLED.len(), "Weights share a face");
    assert!(
        weights.windows(2).all(|w| w[0].1 < w[1].1),
        "Heavier weights must draw more ink: {weights:?}"
    );
}

fn records_are_monospaced(text: &dyn PlatformTextSystem) {
    let id = face(text, RECORDS, 400);
    same_advances(text, id, &BUNDLED[3], "il.W0/");
    let time = "2026-11-23T10:15:02.412Z";
    let layout = text.layout_line(
        time,
        px(13.),
        &[FontRun {
            len: time.len(),
            font_id: id,
        }],
    );
    assert!(layout.runs.iter().all(|r| r.font_id == id));
    let x: Vec<_> = layout
        .runs
        .iter()
        .flat_map(|r| r.glyphs.iter())
        .map(|g| g.position.x / px(1.))
        .collect();
    assert_eq!(x.len(), time.len());
    let steps: BTreeSet<_> = x
        .windows(2)
        .map(|w| ((w[1] - w[0]) * 100.).round() as i32)
        .collect();
    assert_eq!(steps.len(), 1, "Record glyphs advance unevenly: {steps:?}");
}

/// Glyphs of a record value, shaped as the history table draws it.
fn record_glyphs(text: &dyn PlatformTextSystem, features: FontFeatures, value: &str) -> Vec<u32> {
    let mut request: Font = font(RECORDS);
    request.features = features;
    let id = text.font_id(&request).unwrap();
    let layout = text.layout_line(
        value,
        px(13.),
        &[FontRun {
            len: value.len(),
            font_id: id,
        }],
    );
    layout
        .runs
        .iter()
        .flat_map(|r| r.glyphs.iter())
        .filter(|g| !value[g.index..].starts_with(' '))
        .map(|g| g.id.0)
        .collect()
}

fn records_show_operators_without_ligatures(text: &dyn PlatformTextSystem) {
    let value = "-> != => /1.0/instances";
    let id = face(text, RECORDS, 400);
    let plain: Vec<_> = value
        .chars()
        .filter(|c| *c != ' ')
        .map(|c| text.glyph_for_char(id, c).unwrap().0)
        .collect();
    // The font joins these by default, so the comparison below means something.
    assert_ne!(record_glyphs(text, FontFeatures::default(), value), plain);
    assert_eq!(
        record_glyphs(text, FontFeatures::disable_ligatures(), value),
        plain,
        "Records must show each character as written"
    );
}

fn other_scripts_fall_back_to_platform_fonts(text: &dyn PlatformTextSystem) {
    let interface = face(text, INTERFACE, 600);
    let mut fonts = Vec::new();
    for name in ["สมชาย ใจดี", "山田 太郎", "ワークスペース"] {
        let layout = text.layout_line(
            name,
            px(14.),
            &[FontRun {
                len: name.len(),
                font_id: interface,
            }],
        );
        let mut drawn = 0;
        for run in &layout.runs {
            for glyph in run.glyphs.iter() {
                let ch = name[glyph.index..].chars().next().unwrap();
                if ch == ' ' {
                    continue;
                }
                // Glyph 0 is the missing-character box.
                assert_ne!(glyph.id.0, 0, "{ch:?} in {name} has no glyph");
                assert_ne!(
                    run.font_id, interface,
                    "{ch:?} in {name} came from {INTERFACE}"
                );
                assert!(
                    ink(text, run.font_id, glyph.id) > 0,
                    "{ch:?} in {name} draws nothing"
                );
                fonts.push(run.font_id.0);
                drawn += 1;
            }
        }
        assert!(drawn > 0, "{name} produced no glyphs");
        assert!(layout.width > px(0.), "{name} has no width");
    }
    // Thai and Japanese come from different platform fonts, not from one
    // catch-all font that draws every character as a box.
    let distinct: BTreeSet<_> = fonts.into_iter().collect();
    assert!(distinct.len() > 1, "One font drew every script");
}

type Check = fn(&dyn PlatformTextSystem);

fn main() {
    let text = platform();
    let checks: [(&str, Check); 4] = [
        (
            "each_weight_resolves_to_its_own_bundled_face",
            each_weight_resolves_to_its_own_bundled_face,
        ),
        ("records_are_monospaced", records_are_monospaced),
        (
            "records_show_operators_without_ligatures",
            records_show_operators_without_ligatures,
        ),
        (
            "other_scripts_fall_back_to_platform_fonts",
            other_scripts_fall_back_to_platform_fonts,
        ),
    ];
    for (name, check) in checks {
        check(&*text);
        println!("{name} ... ok");
    }
}
