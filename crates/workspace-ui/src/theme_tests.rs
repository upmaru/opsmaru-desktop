use super::*;
use gpui_kit::{Rgba, TestAppContext, px};

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
const MODES: [(ThemeMode, &str, Palette); 2] = [
    (ThemeMode::Light, "light", LIGHT),
    (ThemeMode::Dark, "dark", DARK),
];

fn json(file: &str) -> serde_json::Value {
    let text = std::fs::read_to_string(format!("{ASSETS}/{file}")).expect(file);
    serde_json::from_str(&text).expect(file)
}

fn parse(hex: &str) -> u32 {
    let digits = hex.strip_prefix('#').expect(hex);
    assert_eq!(digits.len(), 6, "{hex} is not an opaque color");
    u32::from_str_radix(digits, 16).expect(hex)
}

/// A color written with its alpha, as `0xrrggbbaa`.
fn parse_translucent(hex: &str) -> u32 {
    let digits = hex.strip_prefix('#').expect(hex);
    assert_eq!(digits.len(), 8, "{hex} has no alpha");
    u32::from_str_radix(digits, 16).expect(hex)
}

/// `0xrrggbbaa` of a Kit color.
fn hex_translucent(color: Hsla) -> u32 {
    (hex(color.alpha(1.)) << 8) | (color.a * 255.).round() as u32
}

/// The opaque sRGB value of a Kit color.
fn hex(color: Hsla) -> u32 {
    let c = Rgba::from(color);
    assert!((c.a - 1.).abs() < 1e-3, "{color:?} is translucent");
    let channel = |v: f32| (v * 255.).round() as u32;
    (channel(c.r) << 16) | (channel(c.g) << 8) | channel(c.b)
}

/// Each palette role and the token it takes.
fn roles(p: Palette) -> [(&'static str, u32); 22] {
    [
        ("page", p.canvas),
        ("panel", p.sidebar),
        ("raised", p.surface),
        ("hover", p.hover),
        ("ink", p.text),
        ("muted", p.secondary),
        ("line", p.divider),
        ("control", p.control),
        ("link", p.link),
        ("action", p.action),
        ("action-hover", p.action_hover),
        ("selected", p.selection),
        ("focus", p.focus),
        ("on-action", p.on_action),
        ("ok", p.current.text),
        ("ok-tint", p.current.fill),
        ("live", p.live.text),
        ("live-tint", p.live.fill),
        ("warn", p.stale.text),
        ("warn-tint", p.stale.fill),
        ("danger", p.denied.text),
        ("danger-tint", p.denied.fill),
    ]
}

fn token<'a>(tokens: &'a serde_json::Value, group: &str, name: &str) -> &'a serde_json::Value {
    tokens[group]["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == name)
        .unwrap_or_else(|| panic!("tokens.json has no {group} token {name}"))
}

#[test]
fn palette_and_glass_take_their_values_from_the_tokens() {
    let tokens = json("tokens.json");
    for (_, mode, p) in MODES {
        for (name, value) in roles(p) {
            let expected = parse(
                token(&tokens, "color", name)["value"][mode]
                    .as_str()
                    .unwrap(),
            );
            assert_eq!(value, expected, "{mode} {name}");
        }
        let expected = token(&tokens, "color", "nav-selected")["value"][mode]
            .as_str()
            .unwrap();
        assert_eq!(p.open_page, parse_translucent(expected), "{mode}");
        for material in [Material::Solid, Material::Frosted, Material::Contrast] {
            let bar = p.sidebar_style(material);
            assert_eq!(bar.open, rgba(p.open_page), "{mode} {material:?}");
            let half = Rgba {
                a: bar.open.a / 2.,
                ..bar.open
            };
            assert_eq!(bar.hover, half, "{mode} {material:?}");
        }
        let glass = token(&tokens, "glass", "glass")["value"][mode]
            .as_str()
            .and_then(|v| v.strip_suffix('%'))
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap();
        let tint = p.sidebar_style(Material::Frosted).fill;
        assert_eq!(tint.a, glass / 100., "{mode} glass");
        assert_eq!(Rgba { a: 1., ..tint }, rgb(p.sidebar), "glass tints panel");
    }
}

#[test]
fn sizes_take_their_values_from_the_tokens() {
    let tokens = json("tokens.json");
    let pixels = |value: &serde_json::Value| -> f32 {
        value
            .as_str()
            .and_then(|v| v.strip_suffix("px"))
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(|| panic!("{value} is not a pixel size"))
    };
    for (group, name, size) in [
        ("spacing", "space-4", GUTTER),
        ("spacing", "space-3", GAP),
        ("spacing", "control-app", ROW),
        ("radius", "radius-lg", CARD_RADIUS),
        ("radius", "radius-md", CONTROL_RADIUS),
    ] {
        assert_eq!(
            size,
            pixels(&token(&tokens, group, name)["value"]),
            "{name}"
        );
    }
    let styles: Vec<_> = tokens["type"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["styles"].as_array().unwrap())
        .collect();
    for (name, size, weight) in [
        ("app-title", TITLE, Some(600)),
        ("app-heading", HEADING, Some(600)),
        ("app-body", CONTROL, None),
        ("code-app", RECORD, None),
        ("app-small", SMALL, None),
    ] {
        let style = styles
            .iter()
            .find(|s| s["name"] == name)
            .unwrap_or_else(|| panic!("tokens.json has no type style {name}"));
        assert_eq!(size, pixels(&style["fontSize"]), "{name}");
        if let Some(weight) = weight {
            assert_eq!(style["fontWeight"], weight, "{name}");
        }
    }
}

#[test]
fn the_theme_file_names_the_bundled_fonts_and_both_themes() {
    let file = json("upmaru.json");
    let themes = file["themes"].as_array().unwrap();
    let names: Vec<_> = themes.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, [LIGHT_THEME, DARK_THEME]);
    for theme in themes {
        assert_eq!(theme["font.family"], crate::fonts::INTERFACE);
        assert_eq!(theme["mono_font.family"], crate::fonts::RECORDS);
    }
    assert_eq!(
        THEMES,
        std::fs::read_to_string(format!("{ASSETS}/upmaru.json")).unwrap()
    );
}

#[gpui_kit::test]
fn kit_loads_the_theme_file_and_views_match_it(cx: &mut TestAppContext) {
    cx.update(crate::initialize);
    for (mode, name, p) in MODES {
        cx.update(|cx| {
            apply(cx, mode, None);
            assert_eq!(palette(cx), p);
            let theme = Theme::global(cx);
            assert_eq!(theme.mode, mode);
            assert_eq!(
                theme.theme_name().as_ref(),
                if mode.is_dark() {
                    DARK_THEME
                } else {
                    LIGHT_THEME
                }
            );
            assert_eq!(theme.font_family.as_ref(), crate::fonts::INTERFACE);
            assert_eq!(theme.mono_font_family.as_ref(), crate::fonts::RECORDS);
            let mut colors = theme.colors;
            for (slot, value) in kit_slots(&mut colors, &p) {
                assert_eq!(hex(*slot), value, "{name} applied: {slot:?}");
            }
            for (slot, value) in kit_tints(&mut colors, &p) {
                assert_eq!(hex_translucent(*slot), value, "{name} applied: {slot:?}");
            }

            // `refine` writes the palette over Kit's colors, so check the
            // theme file on its own too: reload it without refining.
            Theme::change(mode, None, cx);
            // Nothing repeats the file's sizes, so they must equal the views'.
            let theme = Theme::global(cx);
            for (what, kit, view) in [
                ("radius", theme.radius, CONTROL_RADIUS),
                ("radius.lg", theme.radius_lg, CARD_RADIUS),
                ("font.size", theme.font_size, CONTROL),
                ("mono_font.size", theme.mono_font_size, RECORD),
            ] {
                assert_eq!(kit, px(view), "{name} {what} in upmaru.json");
            }
            let mut colors = theme.colors;
            // Kit caps these two at 20% of the file's color. `refine` makes
            // the selected row solid, as the views draw it.
            for active in [&mut colors.list_active, &mut colors.table_active] {
                assert!((active.a - 0.2).abs() < 1e-3, "{name}: {active:?}");
                assert_eq!(hex(active.alpha(1.)), p.selection, "{name}");
                active.a = 1.;
            }
            for (slot, value) in kit_slots(&mut colors, &p) {
                assert_eq!(hex(*slot), value, "{name} in upmaru.json: {slot:?}");
            }
            for (slot, value) in kit_tints(&mut colors, &p) {
                assert_eq!(
                    hex_translucent(*slot),
                    value,
                    "{name} in upmaru.json: {slot:?}"
                );
            }
            refine(cx);
        });
    }
}

#[gpui_kit::test]
fn sizes_and_increased_contrast_survive_registration(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Material::Contrast));
    cx.update(crate::initialize);
    cx.run_until_parked();
    cx.update(|cx| {
        let theme = Theme::global(cx);
        assert_eq!(theme.radius, px(CONTROL_RADIUS));
        assert_eq!(theme.radius_lg, px(CARD_RADIUS));
        assert_eq!(hex(theme.border), LIGHT.control);
        assert_eq!(hex(theme.muted_foreground), LIGHT.text);
        let bar = sidebar(cx);
        assert_eq!(bar.fill, rgb(LIGHT.sidebar));
        assert_eq!(bar.label, LIGHT.text);
    });
    for (mode, _, p) in MODES {
        cx.update(|cx| {
            apply(cx, mode, None);
            let shown = palette(cx);
            assert_eq!(shown, p.increased());
            assert_eq!((shown.divider, shown.secondary), (p.control, p.text));
            let theme = Theme::global(cx);
            assert_eq!(hex(theme.border), p.control);
            assert_eq!(hex(theme.table_row_border), p.control);
            assert_eq!(hex(theme.muted_foreground), p.text);
            assert_eq!(hex(theme.table_head_foreground), p.text);
            assert_eq!(hex(theme.scrollbar_thumb_hover), p.secondary);
        });
    }
}

#[test]
fn every_text_and_indicator_pair_meets_its_threshold() {
    for (_, mode, p) in MODES {
        for palette in [p, p.increased()] {
            assert_eq!(palette.failures(), Vec::<String>::new(), "{mode}");
        }
    }
    // The checks name the pair that fails.
    let faint = Palette {
        focus: LIGHT.selection,
        ..LIGHT
    };
    let failures = faint.failures();
    assert!(
        failures
            .iter()
            .any(|f| f.starts_with("focus dfe8ff on page ffffff")),
        "{failures:?}"
    );
}

#[test]
fn sidebar_respects_accessibility_and_platform_support() {
    assert_eq!(
        Material::for_platform(true, false, false),
        Material::Frosted
    );
    for (blur, reduce, increase, expected) in [
        (false, false, false, Material::Solid),
        (true, true, false, Material::Solid),
        (true, false, true, Material::Contrast),
        (true, true, true, Material::Contrast),
        (false, false, true, Material::Contrast),
    ] {
        let material = Material::for_platform(blur, reduce, increase);
        assert_eq!(material, expected);
        for (_, _, p) in MODES {
            let style = p.sidebar_style(material);
            assert_eq!(style.fill, rgb(p.sidebar));
            assert_eq!(style.label, p.secondary);
        }
    }
    let custom = Palette {
        sidebar: 0xf0f2f6,
        ..LIGHT
    };
    assert_eq!(custom.sidebar_style(Material::Frosted).fill.a, 1.);
}

#[test]
fn frosted_sidebar_stays_readable_over_black_and_white() {
    for (_, mode, p) in MODES {
        let bar = p.sidebar_style(Material::Frosted);
        assert_eq!(bar.label, p.text, "labels on glass use ink");
        let alpha = f64::from(bar.fill.a);
        assert!(alpha > 0. && alpha < 1.);
        for backdrop in [0., 1.] {
            // Bound both sRGB and linear compositing at black and white.
            let channel =
                |v: f32| (255. * (alpha * f64::from(v) + (1. - alpha) * backdrop)).round() as u32;
            let srgb =
                (channel(bar.fill.r) << 16) | (channel(bar.fill.g) << 8) | channel(bar.fill.b);
            let linear = alpha * luminance(p.sidebar) + (1. - alpha) * backdrop;
            for bg in [luminance(srgb), linear] {
                let on = |fg: u32| ratio(luminance(fg), bg);
                assert!(on(bar.label) >= TEXT, "{mode} label over {backdrop}");
                assert!(on(p.focus) >= INDICATOR, "{mode} focus over {backdrop}");
                for pair in [p.current, p.live, p.stale, p.denied] {
                    // The status icon beside the local device.
                    assert!(
                        on(pair.text) >= INDICATOR,
                        "{mode} {pair:?} over {backdrop}"
                    );
                }
            }
        }
    }
}

/// The lowest contrast of `fg` on `fill`, drawn over the sidebar's tint.
fn on_page_fill(bar: &Sidebar, fill: Rgba, fg: u32) -> f64 {
    // GPUI draws the fill over the tint in sRGB. When the tint is glass, the
    // compositor then puts both over the backdrop. Bound sRGB and linear
    // blending at black and white, as the test above does.
    let (top, tint) = (f64::from(fill.a), f64::from(bar.fill.a));
    let alpha = top + tint * (1. - top);
    let layer = |t: f32, b: f32| (top * f64::from(t) + tint * (1. - top) * f64::from(b)) / alpha;
    let layer = [
        layer(fill.r, bar.fill.r),
        layer(fill.g, bar.fill.g),
        layer(fill.b, bar.fill.b),
    ];
    let pack = |[r, g, b]: [f64; 3]| {
        let c = |v: f64| (255. * v).round() as u32;
        (c(r) << 16) | (c(g) << 8) | c(b)
    };
    let mut lowest = f64::MAX;
    for backdrop in [0., 1.] {
        let srgb = luminance(pack(layer.map(|c| alpha * c + (1. - alpha) * backdrop)));
        let linear = alpha * luminance(pack(layer)) + (1. - alpha) * backdrop;
        for bg in [srgb, linear] {
            lowest = lowest.min(ratio(luminance(fg), bg));
        }
    }
    lowest
}

#[test]
fn open_page_label_and_ring_stand_out_on_every_sidebar() {
    for (_, mode, p) in MODES {
        for material in [Material::Solid, Material::Frosted] {
            let bar = p.sidebar_style(material);
            let none = Rgba { a: 0., ..bar.open };
            for (what, fill, label) in [
                ("open", bar.open, p.text),
                ("hovered", bar.hover, bar.label),
                ("other", none, bar.label),
            ] {
                let label = on_page_fill(&bar, fill, label);
                let ring = on_page_fill(&bar, fill, p.focus);
                assert!(label >= TEXT, "{mode} {material:?} {what} label {label:.2}");
                assert!(
                    ring >= INDICATOR,
                    "{mode} {material:?} {what} ring {ring:.2}"
                );
            }
        }
    }
}

/// Each check on the open page's fill rejects a palette by itself.
#[test]
fn a_supplied_open_page_needs_a_readable_label_and_ring() {
    for (mode, name, p) in MODES {
        // Ink labels everywhere, with a ring that stands out more than ink.
        let strong = Palette {
            secondary: p.text,
            focus: if mode.is_dark() { 0xffffff } else { 0x000000 },
            ..p
        };
        assert_eq!(strong.failures(), Vec::<String>::new(), "{name}");
        // Opaque grays: the first is too close to ink, the second to `focus`.
        let (label, ring) = if mode.is_dark() {
            (0x757575ff, 0x6a6a6aff)
        } else {
            (0x7a7a7aff, 0xa0a0a0ff)
        };
        for (candidate, wrong) in [
            (
                Palette {
                    open_page: label,
                    ..strong
                },
                "label",
            ),
            (
                Palette {
                    open_page: ring,
                    focus: p.focus,
                    ..strong
                },
                "focus",
            ),
        ] {
            let failed = candidate.failures();
            assert_eq!(failed.len(), 1, "{name}: {failed:?}");
            let expected = failed[0].starts_with(wrong) && failed[0].contains("on nav-selected");
            assert!(expected, "{name}: {failed:?}");
            assert_eq!(resolve(mode, Some(candidate), Material::Solid), p);
        }
    }
}

#[test]
fn invalid_palettes_fall_back_as_a_unit() {
    for (mode, name, p) in MODES {
        assert_eq!(resolve(mode, None, Material::Solid), p);
        for invalid in [
            Palette {
                text: p.canvas,
                ..p
            },
            Palette {
                secondary: p.sidebar,
                ..p
            },
            Palette {
                link: p.surface,
                ..p
            },
            Palette {
                control: p.canvas,
                ..p
            },
            Palette {
                on_action: p.action,
                ..p
            },
            Palette {
                focus: p.selection,
                ..p
            },
            Palette {
                // Ink on opaque ink.
                open_page: (p.text << 8) | 0xff,
                ..p
            },
            Palette {
                live: Pair {
                    text: p.live.fill,
                    ..p.live
                },
                ..p
            },
            Palette {
                denied: Pair {
                    text: p.denied.fill,
                    ..p.denied
                },
                ..p
            },
        ] {
            assert!(!invalid.failures().is_empty(), "{name} {invalid:?}");
            assert_eq!(resolve(mode, Some(invalid), Material::Solid), p);
            assert_eq!(
                resolve(mode, Some(invalid), Material::Contrast),
                p.increased()
            );
        }
        let valid = Palette {
            divider: 0x777777,
            open_page: (p.text << 8) | 0x08,
            ..p
        };
        assert_eq!(resolve(mode, Some(valid), Material::Solid), valid);
    }
}

#[gpui_kit::test]
fn supplied_palettes_drive_views_and_controls_together(cx: &mut TestAppContext) {
    cx.update(crate::initialize);
    for (mode, name, p) in MODES {
        cx.update(|cx| {
            let valid = Palette {
                divider: 0x777777,
                open_page: (p.text << 8) | 0x08,
                ..p
            };
            apply(cx, mode, Some(valid));
            assert_eq!(palette(cx), valid);
            assert_eq!(hex(Theme::global(cx).border), 0x777777, "{name}");
            assert_eq!(hex(Theme::global(cx).table_row_border), 0x777777, "{name}");
            let accent = Theme::global(cx).sidebar_accent;
            assert_eq!(hex_translucent(accent), valid.open_page, "{name}");
            assert_eq!(sidebar(cx).open, rgba(valid.open_page), "{name}");

            let invalid = Palette {
                link: p.surface,
                divider: 0x777777,
                ..p
            };
            apply(cx, mode, Some(invalid));
            assert_eq!(palette(cx), p);
            let mut colors = Theme::global(cx).colors;
            for (slot, value) in kit_slots(&mut colors, &p) {
                assert_eq!(hex(*slot), value, "{name}: {slot:?}");
            }
            assert_eq!(hex_translucent(colors.sidebar_accent), p.open_page);
        });
    }
}

#[gpui_kit::test]
fn refinements_survive_kit_reloading_the_registry(cx: &mut TestAppContext) {
    // Kit observes its registry once `init` has settled, and reloads the
    // active theme when the Upmaru themes are registered.
    cx.update(gpui_kit::init);
    cx.run_until_parked();
    cx.update(|cx| cx.set_global(Material::Contrast));
    cx.update(|cx| apply(cx, ThemeMode::Dark, None));
    cx.run_until_parked();
    cx.update(|cx| {
        let theme = Theme::global(cx);
        assert_eq!(theme.theme_name().as_ref(), DARK_THEME);
        assert_eq!(theme.radius, px(CONTROL_RADIUS));
        assert_eq!(hex(theme.border), DARK.control);
        assert_eq!(hex(theme.muted_foreground), DARK.text);
    });
}

// Invented desktop themes. None is copied from a real one.
const SLATE: DesktopTheme = DesktopTheme {
    mode: Some(ThemeMode::Dark),
    background: Some(0x101418),
    text: Some(0xe8ecf0),
    accent: Some(0x90b8f0),
};
const PAPER: DesktopTheme = DesktopTheme {
    mode: Some(ThemeMode::Light),
    background: Some(0xfdfcfa),
    text: Some(0x0c0a08),
    accent: Some(0x1c4c9c),
};

#[test]
fn a_desktop_theme_gives_every_surface_and_no_status() {
    let slate = Palette {
        canvas: 0x101418,
        sidebar: 0x191d21,
        surface: 0x1f2327,
        hover: 0x262a2e,
        text: 0xe8ecf0,
        secondary: 0xa7abaf,
        divider: 0x2e3236,
        control: 0x717579,
        link: 0x90b8f0,
        action: 0xe8ecf0,
        action_hover: 0xd2d6da,
        selection: 0x2a3543,
        open_page: 0xe8ecf01c,
        focus: 0x90b8f0,
        on_action: 0x101418,
        current: DARK.current,
        live: DARK.live,
        stale: DARK.stale,
        denied: DARK.denied,
    };
    let paper = Palette {
        canvas: 0xfdfcfa,
        sidebar: 0xf3f2f0,
        surface: 0xecebe9,
        hover: 0xe5e4e2,
        text: 0x0c0a08,
        secondary: 0x545351,
        divider: 0xdbdad8,
        // 45% gives 918f8d, too faint on `hover`. Two steps make it 3:1.
        control: 0x848280,
        link: 0x1c4c9c,
        action: 0x0c0a08,
        action_hover: 0x242220,
        selection: 0xd0d9e7,
        open_page: 0x0c0a0814,
        focus: 0x1c4c9c,
        on_action: 0xfdfcfa,
        current: LIGHT.current,
        live: LIGHT.live,
        stale: LIGHT.stale,
        denied: LIGHT.denied,
    };
    for (theme, expected) in [(SLATE, slate), (PAPER, paper)] {
        assert_eq!(theme.palette(), Ok(expected));
        assert_eq!(expected.failures(), Vec::<String>::new());
    }
}

#[test]
fn a_missing_mode_comes_from_the_background() {
    for theme in [SLATE, PAPER] {
        let unnamed = DesktopTheme {
            mode: None,
            ..theme
        };
        assert_eq!(unnamed.mode(), theme.mode);
        assert_eq!(unnamed.palette(), theme.palette());
    }
    for (background, mode) in [(0x7f7f80, ThemeMode::Dark), (0x808080, ThemeMode::Light)] {
        let theme = DesktopTheme {
            background: Some(background),
            ..Default::default()
        };
        assert_eq!(theme.mode(), Some(mode));
    }
    assert_eq!(DesktopTheme::default().mode(), None);
}

/// The colors that may move, by name, and whether each is a status.
fn movable(p: Palette) -> [(&'static str, u32, bool); 8] {
    [
        ("muted", p.secondary, false),
        ("control", p.control, false),
        ("link", p.link, false),
        ("focus", p.focus, false),
        ("ok", p.current.text, true),
        ("live", p.live.text, true),
        ("warn", p.stale.text, true),
        ("danger", p.denied.text, true),
    ]
}

#[test]
fn only_faint_colors_move_and_only_toward_the_text() {
    let theme = |mode, background, text, accent| DesktopTheme {
        mode: Some(mode),
        background: Some(background),
        text: Some(text),
        accent: Some(accent),
    };
    let (light, dark) = (ThemeMode::Light, ThemeMode::Dark);
    for (theme, expected) in [
        (SLATE, vec![]),
        (PAPER, vec!["control"]),
        (
            theme(dark, 0x101418, 0x9ca4ac, 0x90b8f0),
            vec!["muted", "control"],
        ),
        (theme(dark, 0x101418, 0xe8ecf0, 0x6488c0), vec!["link"]),
        (
            theme(dark, 0x101418, 0xe8ecf0, 0x344868),
            vec!["link", "focus"],
        ),
        (
            theme(light, 0xc8c8c8, 0x000000, 0x000060),
            vec!["muted", "control", "ok", "live", "warn", "danger"],
        ),
        (
            theme(dark, 0x484848, 0xffffff, 0xf0f0ff),
            vec!["muted", "control", "ok", "live", "warn", "danger"],
        ),
    ] {
        let (background, text) = (theme.background.unwrap(), theme.text.unwrap());
        let accent = theme.accent.unwrap();
        let before = Palette {
            secondary: mix(background, text, 0.7),
            control: mix(background, text, 0.45),
            link: accent,
            focus: accent,
            ..upmaru(theme.mode.unwrap())
        };
        let p = theme.palette().unwrap();
        println!("{theme:x?}");
        let mut moved = vec![];
        for ((what, own, status), (_, value, _)) in movable(before).into_iter().zip(movable(p)) {
            if own == value {
                continue;
            }
            moved.push(what);
            assert!(contrast(value, background) > contrast(own, background));
            let step = (0..=STEPS).find(|i| mix(own, text, *i as f32 / STEPS as f32) == value);
            let step = step.unwrap_or_else(|| panic!("{what} left the line to the text"));
            println!("  {what} {own:06x} -> {value:06x}, step {step}");
            if status {
                assert!(step <= STEPS / 2 && same_hue(own, value), "{what}");
            }
        }
        assert_eq!(moved, expected, "{theme:x?}");
        assert_eq!(p.failures(), Vec::<String>::new());
        // Nothing else may move.
        assert_eq!((p.canvas, p.text), (background, text));
        assert_eq!((p.action, p.on_action), (text, background));
    }
}

const FAINT: &str = "its text is too faint";
const DERIVED: &str = "a color made from it is too faint";
const MISSING: &str = "a color is missing or is not a color";

#[test]
fn a_theme_that_cannot_be_read_well_is_refused() {
    // Black on white has 21:1. These two are on either side of 7:1.
    let gray = |text, accent| DesktopTheme {
        mode: None,
        background: Some(0xffffff),
        text: Some(text),
        accent: Some(accent),
    };
    assert!(contrast(0x595959, 0xffffff) > 7. && contrast(0x5a5a5a, 0xffffff) < 7.);
    assert!(gray(0x595959, 0xe0e0ff).palette().is_ok());
    for (theme, why) in [
        (gray(0x5a5a5a, 0xe0e0ff), FAINT),
        // A black accent makes selected rows too dark for this text, and the
        // text itself never moves.
        (gray(0x595959, 0x000000), DERIVED),
        // The status tints of the other mode do not fit.
        (
            DesktopTheme {
                mode: Some(ThemeMode::Dark),
                ..PAPER
            },
            DERIVED,
        ),
        // The way to this text leads through other hues.
        (
            DesktopTheme {
                mode: Some(ThemeMode::Light),
                background: Some(0xb8b8c8),
                text: Some(0x100060),
                accent: Some(0x100060),
            },
            DERIVED,
        ),
        (DesktopTheme::default(), MISSING),
        (
            DesktopTheme {
                background: None,
                ..SLATE
            },
            MISSING,
        ),
        (
            DesktopTheme {
                text: None,
                ..SLATE
            },
            MISSING,
        ),
        (
            DesktopTheme {
                accent: None,
                ..SLATE
            },
            MISSING,
        ),
    ] {
        assert_eq!(theme.palette(), Err(why), "{theme:x?}");
    }
}

/// Every Kit color by its name, whether or not a view draws it.
fn kit_colors(cx: &App) -> std::collections::BTreeMap<String, serde_json::Value> {
    let colors = serde_json::to_value(Theme::global(cx).colors).unwrap();
    colors.as_object().unwrap().clone().into_iter().collect()
}

/// The Kit colors that a desktop theme leaves alone. The first two rows are
/// status colors, which stay Upmaru's. The workspace draws none of the others:
/// colored buttons, the approval color and the shade behind a dialog.
const KEPT: &str = "
    danger danger_active danger_foreground danger_hover red red_light chart_bearish
    info info_active info_foreground info_hover cyan cyan_light chart_1 progress_bar slider_bar
    success success_active success_foreground success_hover green green_light chart_3 chart_bullish
    warning warning_active warning_foreground warning_hover yellow yellow_light chart_4
    button_danger button_danger_active button_danger_foreground button_danger_hover
    button_info button_info_active button_info_foreground button_info_hover
    button_success button_success_active button_success_foreground button_success_hover
    button_warning button_warning_active button_warning_foreground button_warning_hover
    chart_2 magenta magenta_light
    overlay";

#[gpui_kit::test]
fn every_kit_color_changes_with_the_desktop_theme_and_back(cx: &mut TestAppContext) {
    cx.update(crate::initialize);
    cx.run_until_parked();
    let kept: std::collections::BTreeSet<_> = KEPT.split_whitespace().collect();
    for (theme, (mode, name, p)) in [(PAPER, MODES[0]), (SLATE, MODES[1])] {
        cx.update(|cx| {
            apply(cx, mode, None);
            let built_in = (Theme::global(cx).colors, Theme::global(cx).tokens);
            let before = kit_colors(cx);

            apply(cx, mode, theme.palette().ok());
            assert_eq!(palette(cx), theme.palette().unwrap());
            let after = kit_colors(cx);
            let same: std::collections::BTreeSet<_> = before
                .iter()
                .filter(|(slot, color)| after[*slot] == **color)
                .map(|(slot, _)| slot.as_str())
                .collect();
            assert_eq!(same, kept, "{name}");
            // Kit draws some colors from a second copy.
            let shown = Theme::global(cx);
            assert_eq!(shown.tokens.button_hover.color, shown.button_hover);
            assert_eq!(shown.tokens.table_active.color, shown.table_active);

            // A refused theme leaves nothing behind, in views or controls.
            let refused = DesktopTheme {
                text: theme.background,
                ..theme
            };
            apply(cx, mode, refused.palette().ok());
            assert_eq!(palette(cx), p);
            let shown = (Theme::global(cx).colors, Theme::global(cx).tokens);
            assert!(shown == built_in, "{name}");
        });
    }
}

#[gpui_kit::test]
fn the_text_field_is_checked_with_the_fill_kit_draws(cx: &mut TestAppContext) {
    cx.update(crate::initialize);
    for (mode, candidate) in [
        (ThemeMode::Light, None),
        (ThemeMode::Dark, None),
        (ThemeMode::Light, PAPER.palette().ok()),
        (ThemeMode::Dark, SLATE.palette().ok()),
    ] {
        cx.update(|cx| {
            apply(cx, mode, candidate);
            let p = palette(cx);
            let kit = over(Theme::global(cx).input_background().into(), p.canvas);
            for shift in [16, 8, 0] {
                let channel = |rgb: u32| (rgb >> shift & 255) as i32;
                let off = (channel(kit) - channel(p.field())).abs();
                assert!(off <= 1, "{kit:06x} {:06x}", p.field());
            }
        });
    }
}
