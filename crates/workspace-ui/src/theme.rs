//! The Upmaru theme file drives GPUI Kit. Views also read a small semantic
//! palette, because Kit has no slot for status tints. Its values come from
//! `tokens.json`, and the tests check that they match the theme file.
use gpui_kit::{
    App, Div, FocusHandle, Global, Hsla, Rgba, Window,
    component::{Theme, ThemeColor, ThemeMode, ThemeRegistry},
    div,
    prelude::*,
    px, rgb, rgba,
};

// Each size names the design token it takes. The sidebar's width and the
// header's height have none.
/// `app-title`: the page title.
pub const TITLE: f32 = 20.;
/// `app-heading`: group headings and readings.
pub const HEADING: f32 = 15.;
/// `app-body`: text and controls.
pub const CONTROL: f32 = 14.;
/// `code-app`: record values and paths.
pub const RECORD: f32 = 13.;
/// `app-small`: small labels. No text may be smaller.
pub const SMALL: f32 = 12.;
pub const SIDEBAR: f32 = 224.;
/// The one header, and the native window buttons centered in it.
pub const HEADER: f32 = 52.;
/// `control-app`: a sidebar row.
pub const ROW: f32 = 32.;
/// `space-4`: around a page.
pub const GUTTER: f32 = 16.;
/// `space-3`: between the parts of a page.
pub const GAP: f32 = 12.;
/// `radius-lg`
pub const CARD_RADIUS: f32 = 12.;
/// `radius-md`
pub const CONTROL_RADIUS: f32 = 8.;

/// The theme file, by its path in `assets`.
pub(crate) const THEME_FILE: &str = "upmaru.json";
/// Upmaru Light and Upmaru Dark, copied from `upmaru/design`. A static, so the
/// asset source shares this copy.
pub(crate) static THEMES: &str = include_str!("../assets/upmaru.json");
const LIGHT_THEME: &str = "Upmaru Light";
const DARK_THEME: &str = "Upmaru Dark";

/// The `glass` token: how much of `panel` the frosted sidebar keeps.
const LIGHT_GLASS: f32 = 0.78;
const DARK_GLASS: f32 = 0.89;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    pub text: u32,
    pub fill: u32,
}

/// Each role names the design token it takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// `page`
    pub canvas: u32,
    /// `panel`
    pub sidebar: u32,
    /// `raised`
    pub surface: u32,
    /// `ink`: text, and the text and icons of a selected item.
    pub text: u32,
    /// `muted`
    pub secondary: u32,
    /// `line`
    pub divider: u32,
    /// `control`: borders of inputs and outline buttons.
    pub control: u32,
    /// `link`: links and inline actions.
    pub link: u32,
    /// `action`: the ink fill of a primary button.
    pub action: u32,
    /// `selected`: a selected row or button. The open page has its own fill.
    pub selection: u32,
    /// `nav-selected`: the open page in the sidebar, as `0xrrggbbaa`. It is
    /// translucent, so it works on the frosted and the solid sidebar.
    pub open_page: u32,
    /// `focus`: the focus ring and the bar of a selected history row.
    pub focus: u32,
    /// `on-action`
    pub on_action: u32,
    /// `ok` and `ok-tint`
    pub current: Pair,
    /// `live` and `live-tint`: work in progress.
    pub live: Pair,
    /// `warn` and `warn-tint`
    pub stale: Pair,
    /// `danger` and `danger-tint`
    pub denied: Pair,
}

impl Global for Palette {}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Material {
    Solid,
    Frosted,
    /// Solid, with dividers drawn as `control` and secondary text as `ink`.
    Contrast,
}

impl Global for Material {}

impl Material {
    pub(crate) fn for_platform(
        blur: bool,
        reduce_transparency: bool,
        increase_contrast: bool,
    ) -> Self {
        if increase_contrast {
            Self::Contrast
        } else if blur && !reduce_transparency {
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
    pub fill: Rgba,
    pub label: u32,
    /// Behind the open page, over `fill`.
    pub open: Rgba,
    /// Behind a page under the pointer, over `fill`.
    pub hover: Rgba,
}

fn material(cx: &App) -> Material {
    cx.try_global::<Material>()
        .copied()
        .unwrap_or(Material::Solid)
}

pub(crate) fn sidebar(cx: &App) -> Sidebar {
    palette(cx).sidebar_style(material(cx))
}

const LIGHT: Palette = Palette {
    canvas: 0xffffff,
    sidebar: 0xf1f3f8,
    surface: 0xffffff,
    text: 0x0f1630,
    secondary: 0x4c5673,
    divider: 0xdce1eb,
    control: 0x7c879f,
    link: 0x2450d3,
    action: 0x0f1630,
    selection: 0xdfe8ff,
    open_page: 0x0f163014,
    focus: 0x2450d3,
    on_action: 0xffffff,
    current: Pair {
        text: 0x0d6b4c,
        fill: 0xe0f4ec,
    },
    live: Pair {
        text: 0x0a6690,
        fill: 0xe0f3fc,
    },
    stale: Pair {
        text: 0x875000,
        fill: 0xfdf0da,
    },
    denied: Pair {
        text: 0xb3261e,
        fill: 0xfdeae8,
    },
};
const DARK: Palette = Palette {
    canvas: 0x0e131f,
    sidebar: 0x161d2c,
    surface: 0x1c2538,
    text: 0xf3f6fc,
    secondary: 0xa9b4ca,
    divider: 0x2a354d,
    control: 0x66769a,
    link: 0x8fc8ff,
    action: 0xf3f6fc,
    selection: 0x20345c,
    open_page: 0xf3f6fc1c,
    focus: 0x7cc4ff,
    on_action: 0x0e131f,
    current: Pair {
        text: 0x6cd9ae,
        fill: 0x103a2e,
    },
    live: Pair {
        text: 0x5fd0ff,
        fill: 0x10314a,
    },
    stale: Pair {
        text: 0xf3bd68,
        fill: 0x3d2c10,
    },
    denied: Pair {
        text: 0xffa39b,
        fill: 0x451d1b,
    },
};

fn upmaru(mode: ThemeMode) -> Palette {
    if mode.is_dark() { DARK } else { LIGHT }
}

pub fn palette(cx: &App) -> Palette {
    *cx.global::<Palette>()
}

/// A solid ring just inside its parent, which must be `relative` and as large
/// as the focused control. Kit draws its own ring at half opacity and outside
/// the control, where a container can clip it. Like Kit's, this one shows for
/// keyboard focus only.
pub(crate) fn focus_ring(handle: &FocusHandle, window: &Window, cx: &App) -> Option<Div> {
    (handle.is_focused(window) && window.last_input_was_keyboard()).then(|| {
        div()
            .absolute()
            .inset_0()
            .rounded(px(CONTROL_RADIUS))
            .border_2()
            .border_color(rgb(palette(cx).focus))
    })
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

/// A translucent color drawn over an opaque one, blended in sRGB as GPUI does.
pub(crate) fn over(top: Rgba, below: u32) -> u32 {
    let below = rgb(below);
    let channel = |t: f32, b: f32| (255. * (top.a * t + (1. - top.a) * b)).round() as u32;
    (channel(top.r, below.r) << 16) | (channel(top.g, below.g) << 8) | channel(top.b, below.b)
}

fn ratio(a: f64, b: f64) -> f64 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Text needs 4.5:1. Focus, borders, fills and status icons need 3:1.
const TEXT: f64 = 4.5;
const INDICATOR: f64 = 3.;

impl Palette {
    fn sidebar_style(self, material: Material) -> Sidebar {
        let fill = rgb(self.sidebar);
        let open = rgba(self.open_page);
        let solid = Sidebar {
            fill,
            label: self.secondary,
            open,
            hover: Rgba {
                a: open.a / 2.,
                ..open
            },
        };
        match self.glass() {
            Some(alpha) if material == Material::Frosted => Sidebar {
                fill: Rgba { a: alpha, ..fill },
                // Over the worst backdrop only ink stays readable on glass.
                label: self.text,
                ..solid
            },
            _ => solid,
        }
    }

    /// Only the Upmaru tints have been qualified over arbitrary backdrops.
    fn glass(self) -> Option<f32> {
        match self {
            LIGHT => Some(LIGHT_GLASS),
            DARK => Some(DARK_GLASS),
            _ => None,
        }
    }

    fn increased(self) -> Self {
        Self {
            divider: self.control,
            secondary: self.text,
            ..self
        }
    }

    /// Every text and indicator pair below its threshold, named.
    fn failures(self) -> Vec<String> {
        let mut failed = vec![];
        let mut need = |what: &str, fg: u32, on: &str, bg: u32, min: f64| {
            let got = contrast(fg, bg);
            if got < min {
                failed.push(format!(
                    "{what} {fg:06x} on {on} {bg:06x}: {got:.2} < {min}"
                ));
            }
        };
        let surfaces = [
            ("page", self.canvas),
            ("panel", self.sidebar),
            ("raised", self.surface),
        ];
        let statuses = [
            ("ok", self.current),
            ("live", self.live),
            ("warn", self.stale),
            ("danger", self.denied),
        ];
        // Hovered, pressed and selected controls reuse these backgrounds.
        for (on, bg) in surfaces.into_iter().chain([("selected", self.selection)]) {
            need("ink", self.text, on, bg, TEXT);
            need("muted", self.secondary, on, bg, TEXT);
            need("focus", self.focus, on, bg, INDICATOR);
        }
        let bar = self.sidebar_style(Material::Solid);
        for (on, label, fill) in [
            ("nav-selected", self.text, bar.open),
            ("half of nav-selected", bar.label, bar.hover),
        ] {
            let bg = over(fill, self.sidebar);
            need("label", label, on, bg, TEXT);
            need("focus", self.focus, on, bg, INDICATOR);
        }
        for (on, bg) in surfaces {
            need("link", self.link, on, bg, TEXT);
            need("control", self.control, on, bg, INDICATOR);
            need("action", self.action, on, bg, INDICATOR);
            for (what, pair) in statuses {
                need(what, pair.text, on, bg, TEXT);
            }
        }
        need("on-action", self.on_action, "action", self.action, TEXT);
        for (what, pair) in statuses {
            need(what, pair.text, "its tint", pair.fill, TEXT);
        }
        failed
    }
}

/// A supplied palette is accepted or rejected as a unit. A rejected one falls
/// back to the Upmaru theme for that mode.
fn resolve(mode: ThemeMode, candidate: Option<Palette>, material: Material) -> Palette {
    let p = candidate
        .filter(|p| p.failures().is_empty())
        .unwrap_or_else(|| upmaru(mode));
    if material == Material::Contrast {
        p.increased()
    } else {
        p
    }
}

/// The Kit colors each palette role stands for. The theme file gives every
/// one of them the role's token, so writing the Upmaru palette changes nothing.
fn kit_slots<'a>(c: &'a mut ThemeColor, p: &Palette) -> Vec<(&'a mut Hsla, u32)> {
    let mut slots = vec![];
    let mut role = |value: u32, colors: Vec<&'a mut Hsla>| {
        slots.extend(colors.into_iter().map(|slot| (slot, value)));
    };
    role(
        p.canvas,
        vec![
            &mut c.background,
            &mut c.accordion,
            &mut c.list,
            &mut c.list_even,
            &mut c.table,
            &mut c.tab_active,
            &mut c.title_bar,
            &mut c.title_bar_border,
        ],
    );
    role(
        p.sidebar,
        vec![
            &mut c.muted,
            &mut c.secondary,
            &mut c.sidebar,
            &mut c.group_box,
            &mut c.description_list_label,
            &mut c.list_head,
            &mut c.table_even,
            &mut c.table_head,
            &mut c.table_foot,
            &mut c.tab,
            &mut c.tab_bar,
            &mut c.tab_bar_segmented,
            &mut c.status_bar,
        ],
    );
    role(p.surface, vec![&mut c.button, &mut c.popover]);
    role(
        p.text,
        vec![
            &mut c.foreground,
            &mut c.accent_foreground,
            &mut c.button_foreground,
            &mut c.secondary_foreground,
            &mut c.popover_foreground,
            &mut c.group_box_foreground,
            &mut c.sidebar_foreground,
            &mut c.sidebar_accent_foreground,
            &mut c.tab_active_foreground,
            &mut c.link_hover,
            &mut c.link_active,
        ],
    );
    role(
        p.secondary,
        vec![
            &mut c.muted_foreground,
            &mut c.description_list_label_foreground,
            &mut c.table_head_foreground,
            &mut c.table_foot_foreground,
            &mut c.tab_foreground,
        ],
    );
    role(
        p.divider,
        vec![
            &mut c.border,
            &mut c.window_border,
            &mut c.sidebar_border,
            &mut c.table_row_border,
            &mut c.status_bar_border,
            &mut c.chart_grid,
        ],
    );
    role(
        p.control,
        vec![&mut c.input, &mut c.switch, &mut c.scrollbar_thumb],
    );
    role(
        p.link,
        vec![&mut c.link, &mut c.list_highlight_foreground, &mut c.blue],
    );
    role(p.action, vec![&mut c.primary, &mut c.sidebar_primary]);
    role(
        p.on_action,
        vec![&mut c.primary_foreground, &mut c.sidebar_primary_foreground],
    );
    role(
        p.selection,
        vec![
            &mut c.selection,
            &mut c.button_active,
            &mut c.secondary_active,
            &mut c.list_active,
            &mut c.table_active,
        ],
    );
    role(
        p.focus,
        vec![
            &mut c.ring,
            &mut c.list_active_border,
            &mut c.table_active_border,
            &mut c.drag_border,
        ],
    );
    role(p.current.text, vec![&mut c.success, &mut c.green]);
    role(p.current.fill, vec![&mut c.green_light]);
    role(p.live.text, vec![&mut c.info, &mut c.cyan]);
    role(p.live.fill, vec![&mut c.cyan_light]);
    role(p.stale.text, vec![&mut c.warning, &mut c.yellow]);
    role(p.stale.fill, vec![&mut c.yellow_light]);
    role(p.denied.text, vec![&mut c.danger, &mut c.red]);
    role(p.denied.fill, vec![&mut c.red_light]);
    slots
}

/// Makes the Upmaru themes Kit's light and dark themes. Returns whether this
/// call registered them.
fn install(cx: &mut App) -> bool {
    let theme = Theme::global(cx);
    if theme.light_theme.name == LIGHT_THEME && theme.dark_theme.name == DARK_THEME {
        return false;
    }
    if !ThemeRegistry::global(cx).themes().contains_key(LIGHT_THEME) {
        ThemeRegistry::global_mut(cx)
            .load_themes_from_str(THEMES)
            .expect("assets/upmaru.json is a theme set; the workspace-ui tests load it");
    }
    let themes = ThemeRegistry::global(cx).themes();
    let light = themes[LIGHT_THEME].clone();
    let dark = themes[DARK_THEME].clone();
    let theme = Theme::global_mut(cx);
    theme.light_theme = light;
    theme.dark_theme = dark;
    true
}

/// A supplied or increased-contrast palette written over the theme file's
/// colors. Kit takes its radii and type sizes from the file.
fn refine(cx: &mut App) {
    let p = palette(cx);
    Theme::update(cx, |theme| {
        theme.focus_ring = true;
        for (slot, value) in kit_slots(&mut theme.colors, &p) {
            *slot = rgb(value).into();
        }
        // The one role that is translucent.
        theme.colors.sidebar_accent = rgba(p.open_page).into();
    });
}

pub(crate) fn apply(cx: &mut App, mode: ThemeMode, candidate: Option<Palette>) {
    let p = resolve(mode, candidate, material(cx));
    if cx.try_global::<Palette>() == Some(&p) && Theme::global(cx).mode == mode {
        return;
    }
    cx.set_global(p);
    let registered = install(cx);
    // Changing the mode loads the registered theme for it. Registering alone
    // has no effect.
    Theme::change(mode, None, cx);
    refine(cx);
    if registered {
        // When Kit observes the new registry it reloads the active theme,
        // which drops the refinements. Repeat them after that.
        cx.defer(refine);
    }
}

#[cfg(test)]
#[path = "theme_tests.rs"]
mod tests;
