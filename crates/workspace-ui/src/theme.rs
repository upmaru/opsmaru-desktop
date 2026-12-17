//! The two renderers share the same colors as GPUI Component.
use gpui_kit::{
    App, Global,
    component::{Theme, ThemeMode},
    px, rgb,
};

pub const TITLE: f32 = 29.;
pub const HEADING: f32 = 18.;
pub const CONTROL: f32 = 14.;
pub const RECORD: f32 = 13.;
pub const SIDEBAR: f32 = 224.;
pub const GUTTER: f32 = 22.;
pub const GAP: f32 = 12.;
pub const CARD_RADIUS: f32 = 11.;
pub const CONTROL_RADIUS: f32 = 7.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    pub text: u32,
    pub fill: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub canvas: u32,
    pub sidebar: u32,
    pub surface: u32,
    pub text: u32,
    pub secondary: u32,
    pub divider: u32,
    pub action: u32,
    pub selection: u32,
    pub focus: u32,
    pub on_action: u32,
    pub current: Pair,
    pub stale: Pair,
    pub denied: Pair,
}

impl Global for Palette {}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Material {
    Solid,
    Frosted,
}

impl Global for Material {}

impl Material {
    pub(crate) fn for_platform(
        blur: bool,
        reduce_transparency: bool,
        increase_contrast: bool,
    ) -> Self {
        if blur && !reduce_transparency && !increase_contrast {
            Self::Frosted
        } else {
            Self::Solid
        }
    }

    pub(crate) fn at_launch() -> Self {
        #[cfg(target_os = "macos")]
        {
            let workspace = objc2_app_kit::NSWorkspace::sharedWorkspace();
            Self::for_platform(
                true,
                workspace.accessibilityDisplayShouldReduceTransparency(),
                workspace.accessibilityDisplayShouldIncreaseContrast(),
            )
        }
        #[cfg(not(target_os = "macos"))]
        Self::for_platform(false, false, false)
    }
}

pub(crate) struct Sidebar {
    pub fill: gpui_kit::Rgba,
    pub label: u32,
    pub focus: u32,
}

pub(crate) fn sidebar(cx: &App) -> Sidebar {
    let material = cx
        .try_global::<Material>()
        .copied()
        .unwrap_or(Material::Solid);
    palette(cx).sidebar_style(material)
}

const LIGHT: Palette = Palette {
    canvas: 0xf5f7fa,
    sidebar: 0xedf1f6,
    surface: 0xffffff,
    text: 0x18283b,
    secondary: 0x536578,
    divider: 0xd9e1eb,
    action: 0x225ac8,
    selection: 0xdbe8ff,
    focus: 0x4e84ff,
    on_action: 0xffffff,
    current: Pair {
        text: 0x08745a,
        fill: 0xe0f5ed,
    },
    stale: Pair {
        text: 0x8a4a04,
        fill: 0xfff0d6,
    },
    denied: Pair {
        text: 0xae3045,
        fill: 0xfde9ec,
    },
};
const DARK: Palette = Palette {
    canvas: 0x191f29,
    sidebar: 0x151b25,
    surface: 0x232c39,
    text: 0xf0f4fb,
    secondary: 0xafbed1,
    divider: 0x394558,
    action: 0x98c0ff,
    selection: 0x213d65,
    focus: 0x82b3ff,
    on_action: 0x102643,
    current: Pair {
        text: 0x70dfb7,
        fill: 0x143f38,
    },
    stale: Pair {
        text: 0xffd28a,
        fill: 0x49341a,
    },
    denied: Pair {
        text: 0xffadb7,
        fill: 0x532734,
    },
};

pub fn palette(cx: &App) -> Palette {
    *cx.global::<Palette>()
}

fn luminance(rgb: u32) -> f64 {
    let channel = |shift: u32| {
        let c = f64::from((rgb >> shift) & 255) / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
}

fn contrast(a: u32, b: u32) -> f64 {
    ratio(luminance(a), luminance(b))
}

fn ratio(a: f64, b: f64) -> f64 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

impl Palette {
    fn sidebar_style(self, material: Material) -> Sidebar {
        let mut fill = rgb(self.sidebar);
        // Only these tints have been qualified over arbitrary backdrops.
        if material == Material::Frosted && matches!(self, LIGHT | DARK) {
            fill.a = if self == LIGHT { 0.78 } else { 0.89 };
            Sidebar {
                fill,
                label: self.text,
                focus: self.action,
            }
        } else {
            Sidebar {
                fill,
                label: self.secondary,
                focus: self.focus,
            }
        }
    }

    // A selected light row needs a stronger edge than the usual focus ring.
    pub fn selected_focus(self) -> u32 {
        if contrast(self.focus, self.selection) >= 3. {
            self.focus
        } else {
            self.action
        }
    }

    fn readable(self) -> bool {
        let surfaces = [self.surface, self.canvas, self.sidebar];
        // Default, hover, pressed and selected controls reuse these backgrounds.
        surfaces.into_iter().chain([self.selection]).all(|bg| {
            [self.text, self.secondary, self.action]
                .into_iter()
                .all(|fg| contrast(fg, bg) >= 4.5)
        }) && surfaces
            .into_iter()
            .all(|bg| contrast(self.focus, bg) >= 3.)
            && contrast(self.selected_focus(), self.selection) >= 3.
            && contrast(self.on_action, self.action) >= 4.5
            && [self.current, self.stale, self.denied]
                .into_iter()
                .all(|pair| {
                    contrast(pair.text, pair.fill) >= 4.5
                        && contrast(pair.text, self.canvas) >= 4.5
                        && contrast(pair.text, self.surface) >= 4.5
                })
    }
}

fn resolve(mode: ThemeMode, candidate: Option<Palette>) -> Palette {
    candidate
        .filter(|p| p.readable())
        .unwrap_or(if mode.is_dark() { DARK } else { LIGHT })
}

pub(crate) fn apply(cx: &mut App, mode: ThemeMode, candidate: Option<Palette>) {
    let p = resolve(mode, candidate);
    if cx.try_global::<Palette>() == Some(&p) && Theme::global(cx).mode == mode {
        return;
    }
    cx.set_global(p);
    // Changing mode reloads the registered defaults. Apply our colors afterwards
    // through update so Base and Component also get the new background tokens.
    Theme::change(mode, None, cx);
    let sidebar = sidebar(cx);
    Theme::update(cx, |theme| {
        theme.radius = px(CONTROL_RADIUS);
        theme.radius_lg = px(CARD_RADIUS);
        theme.font_size = px(CONTROL);
        theme.mono_font_size = px(RECORD);
        theme.focus_ring = true;
        let c = &mut theme.colors;
        c.background = rgb(p.canvas).into();
        c.foreground = rgb(p.text).into();
        c.sidebar = rgb(p.sidebar).into();
        c.sidebar_foreground = c.foreground;
        c.muted = c.sidebar;
        c.muted_foreground = rgb(p.secondary).into();
        c.description_list_label_foreground = c.muted_foreground;
        c.border = rgb(p.divider).into();
        c.input = c.muted_foreground;
        c.primary = rgb(p.action).into();
        c.primary_foreground = rgb(p.on_action).into();
        c.selection = rgb(p.selection).into();
        c.ring = rgb(if sidebar.fill.a < 1. {
            sidebar.focus
        } else {
            p.selected_focus()
        })
        .into();
        c.button = rgb(p.surface).into();
        c.button_foreground = c.foreground;
        c.table_head = c.sidebar;
        c.table_head_foreground = c.foreground;
        c.table_even = c.button;
        c.table_hover = c.sidebar;
        c.table_active = c.selection;
        c.table_active_border = rgb(p.selected_focus()).into();
        c.table_row_border = c.border;
        c.button_hover = c.sidebar;
        c.button_active = c.selection;
        c.group_box = c.button;
        c.group_box_foreground = c.foreground;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_respects_accessibility_and_platform_support() {
        assert_eq!(
            Material::for_platform(true, false, false),
            Material::Frosted
        );
        for (blur, reduce, increase) in [
            (false, false, false),
            (true, true, false),
            (true, false, true),
        ] {
            let material = Material::for_platform(blur, reduce, increase);
            assert_eq!(material, Material::Solid);
            for p in [LIGHT, DARK] {
                assert_eq!(p.sidebar_style(material).fill, rgb(p.sidebar));
            }
        }
        let custom = Palette {
            sidebar: 0xf0f2f6,
            ..LIGHT
        };
        assert_eq!(custom.sidebar_style(Material::Frosted).fill.a, 1.);
    }

    #[test]
    fn glass_labels_and_focus_survive_extreme_backdrops() {
        for p in [LIGHT, DARK] {
            let bar = p.sidebar_style(Material::Frosted);
            let alpha = f64::from(bar.fill.a);
            assert!(alpha > 0. && alpha < 1.);
            for backdrop in [0., 1.] {
                // Bound both sRGB and linear compositing at black and white.
                let channel = |v: f32| {
                    (255. * (alpha * f64::from(v) + (1. - alpha) * backdrop)).round() as u32
                };
                let srgb =
                    (channel(bar.fill.r) << 16) | (channel(bar.fill.g) << 8) | channel(bar.fill.b);
                let linear = alpha * luminance(p.sidebar) + (1. - alpha) * backdrop;
                for bg in [luminance(srgb), linear] {
                    assert!(ratio(luminance(bar.label), bg) >= 4.5);
                    assert!(ratio(luminance(bar.focus), bg) >= 3.);
                    assert!(ratio(luminance(p.action), bg) >= 3.);
                    assert!(ratio(luminance(p.text), bg) >= 4.5);
                }
            }
        }
    }

    #[test]
    fn built_in_pairs_and_platform_fallback() {
        for (mode, p) in [(ThemeMode::Light, LIGHT), (ThemeMode::Dark, DARK)] {
            assert!(p.readable());
            assert_eq!(resolve(mode, None), p);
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
                    action: p.selection,
                    ..p
                },
                Palette {
                    on_action: p.action,
                    ..p
                },
                Palette {
                    focus: p.surface,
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
                assert_eq!(resolve(mode, Some(invalid)), p);
            }
            let valid = Palette {
                divider: 0x777777,
                ..p
            };
            assert_eq!(resolve(mode, Some(valid)), valid);
        }
        assert_eq!(LIGHT.selected_focus(), LIGHT.action);
        assert_eq!(DARK.selected_focus(), DARK.focus);
    }
}
