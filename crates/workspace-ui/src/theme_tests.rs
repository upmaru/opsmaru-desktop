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
fn roles(p: Palette) -> [(&'static str, u32); 20] {
    [
        ("page", p.canvas),
        ("panel", p.sidebar),
        ("raised", p.surface),
        ("ink", p.text),
        ("muted", p.secondary),
        ("line", p.divider),
        ("control", p.control),
        ("link", p.link),
        ("action", p.action),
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
            assert_eq!(hex_translucent(colors.sidebar_accent), p.open_page);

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
            assert_eq!(
                hex_translucent(colors.sidebar_accent),
                p.open_page,
                "{name} in upmaru.json"
            );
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
