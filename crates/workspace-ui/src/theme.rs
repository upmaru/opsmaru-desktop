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
/// At both sides of a page of Macus, where its title starts too.
pub const PAGE: f32 = 20.;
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
    /// `hover`: a row or button under the pointer.
    pub hover: u32,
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
    /// `action-hover`: a primary button under the pointer or pressed.
    pub action_hover: u32,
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
pub enum Material {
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

pub(crate) fn material(cx: &App) -> Material {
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
    hover: 0xe8ebf3,
    text: 0x0f1630,
    secondary: 0x4c5673,
    divider: 0xdce1eb,
    control: 0x7c879f,
    link: 0x2450d3,
    action: 0x0f1630,
    action_hover: 0x263052,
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
    hover: 0x222d43,
    text: 0xf3f6fc,
    secondary: 0xa9b4ca,
    divider: 0x2a354d,
    control: 0x66769a,
    link: 0x8fc8ff,
    action: 0xf3f6fc,
    action_hover: 0xd3dbea,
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
    (handle.is_focused(window) && window.last_input_was_keyboard()).then(|| ring(cx))
}

/// The ring itself, for a control that keeps its focus handle to itself.
pub(crate) fn ring(cx: &App) -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded(px(CONTROL_RADIUS))
        .border_2()
        .border_color(rgb(palette(cx).focus))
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

pub(crate) fn contrast(a: u32, b: u32) -> f64 {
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

    /// Every text and indicator pair the workspace draws.
    fn pairs(self) -> Vec<Check> {
        let mut pairs = vec![];
        let mut need = |what, fg, on, bg, min| {
            pairs.push(Check {
                what,
                fg,
                on,
                bg,
                min,
            })
        };
        let statuses = [
            ("ok", self.current),
            ("live", self.live),
            ("warn", self.stale),
            ("danger", self.denied),
        ];
        let surfaces = [
            ("page", self.canvas),
            ("panel", self.sidebar),
            ("raised", self.surface),
        ];
        // Pressed controls reuse these backgrounds too.
        let rows = [("hover", self.hover), ("selected", self.selection)];
        for (on, bg) in surfaces.into_iter().chain(rows) {
            need("ink", self.text, on, bg, TEXT);
            need("muted", self.secondary, on, bg, TEXT);
            need("focus", self.focus, on, bg, INDICATOR);
        }
        for (on, bg) in surfaces {
            need("link", self.link, on, bg, TEXT);
            need("action", self.action, on, bg, INDICATOR);
            for (what, pair) in statuses {
                need(what, pair.text, on, bg, TEXT);
            }
        }
        for (on, bg) in rows {
            // A row shows a status as an icon, never as text.
            for (what, pair) in statuses {
                need(what, pair.text, on, bg, INDICATOR);
            }
        }
        // The fill and icon of a selected button show it without its border.
        for (on, bg) in surfaces.into_iter().chain([rows[0]]) {
            need("control", self.control, on, bg, INDICATOR);
        }
        let field = self.field();
        need("ink", self.text, "text field", field, TEXT);
        need("muted", self.secondary, "text field", field, TEXT);
        let bar = self.sidebar_style(Material::Solid);
        for (what, on, label, fill) in [
            ("label", "nav-selected", self.text, bar.open),
            ("muted", "half of nav-selected", bar.label, bar.hover),
        ] {
            let bg = over(fill, self.sidebar);
            need(what, label, on, bg, TEXT);
            need("focus", self.focus, on, bg, INDICATOR);
        }
        need("on-action", self.on_action, "action", self.action, TEXT);
        need(
            "on-action",
            self.on_action,
            "action-hover",
            self.action_hover,
            TEXT,
        );
        for (what, pair) in statuses {
            need(what, pair.text, "its tint", pair.fill, TEXT);
        }
        pairs
    }

    /// Kit fills a text field on the page with 30% of its border if the theme
    /// is dark.
    fn field(self) -> u32 {
        if luminance(self.text) > luminance(self.canvas) {
            mix(self.canvas, self.control, 0.3)
        } else {
            self.canvas
        }
    }

    /// Every pair below its threshold, named.
    fn failures(self) -> Vec<String> {
        let failed = self.pairs().into_iter().filter(|pair| !pair.passes());
        failed.map(|pair| pair.to_string()).collect()
    }

    /// Moves each color that may move toward the text, in small steps, until
    /// its own pairs pass. None if any pair still fails.
    fn adjusted(mut self) -> Option<Self> {
        // `muted` is drawn on a text field, whose fill depends on `control`.
        type Slot = fn(&mut Palette) -> &mut u32;
        let movable: [(&str, bool, Slot); 8] = [
            ("control", false, |p| &mut p.control),
            ("muted", false, |p| &mut p.secondary),
            ("link", false, |p| &mut p.link),
            ("focus", false, |p| &mut p.focus),
            ("ok", true, |p| &mut p.current.text),
            ("live", true, |p| &mut p.live.text),
            ("warn", true, |p| &mut p.stale.text),
            ("danger", true, |p| &mut p.denied.text),
        ];
        for (what, status, slot) in movable {
            let own = *slot(&mut self);
            // A status that is mostly text color no longer says anything.
            let furthest = if status { STEPS / 2 } else { STEPS };
            let passing = (0..=furthest).find_map(|step| {
                let mut moved = self;
                let value = mix(own, self.text, step as f32 / STEPS as f32);
                *slot(&mut moved) = value;
                let mut pairs = moved.pairs().into_iter().filter(|pair| pair.what == what);
                (pairs.all(|pair| pair.passes()) && (!status || same_hue(own, value)))
                    .then_some(value)
            });
            *slot(&mut self) = passing?;
        }
        self.pairs().iter().all(Check::passes).then_some(self)
    }
}

/// One color drawn on another, and the contrast it needs.
#[derive(Clone, Copy)]
struct Check {
    what: &'static str,
    fg: u32,
    on: &'static str,
    bg: u32,
    min: f64,
}

impl Check {
    fn passes(&self) -> bool {
        contrast(self.fg, self.bg) >= self.min
    }
}

impl std::fmt::Display for Check {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let Self {
            what,
            fg,
            on,
            bg,
            min,
        } = self;
        let got = contrast(*fg, *bg);
        write!(f, "{what} {fg:06x} on {on} {bg:06x}: {got:.2} < {min}")
    }
}

/// How many steps lead from a color to the text color.
const STEPS: u32 = 20;

/// `share` of `top` in `below`, mixed in sRGB.
fn mix(below: u32, top: u32, share: f32) -> u32 {
    over(
        Rgba {
            a: share,
            ..rgb(top)
        },
        below,
    )
}

/// Whether two colors are within 20 degrees on the color wheel.
fn same_hue(a: u32, b: u32) -> bool {
    let turn = (Hsla::from(rgb(a)).h - Hsla::from(rgb(b)).h).abs();
    turn.min(1. - turn) <= 20. / 360.
}

/// What a desktop theme says about colors, as far as it could be read. The
/// default says nothing, so the built-in themes follow the system.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DesktopTheme {
    pub mode: Option<ThemeMode>,
    pub background: Option<u32>,
    pub text: Option<u32>,
    pub accent: Option<u32>,
}

impl Global for DesktopTheme {}

/// The contrast a desktop theme needs between its text and its background.
const DESKTOP_TEXT: f64 = 7.;

impl DesktopTheme {
    /// The theme's own mode, or the one its background suggests. A background
    /// brighter than medium gray is light, as for Omarchy's own apps.
    pub(crate) fn mode(&self) -> Option<ThemeMode> {
        let bright = |rgb: u32| (rgb >> 16) + (rgb >> 8 & 255) + (rgb & 255) > 382;
        self.mode.or(self.background.map(|background| {
            if bright(background) {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            }
        }))
    }

    /// The colors to show, or why the built-in theme has to replace them all.
    pub fn palette(&self) -> Result<Palette, &'static str> {
        let (Some(background), Some(text), Some(accent), Some(mode)) =
            (self.background, self.text, self.accent, self.mode())
        else {
            return Err("a color is missing or is not a color");
        };
        if contrast(text, background) < DESKTOP_TEXT {
            return Err("its text is too faint");
        }
        let built_in = upmaru(mode);
        let shade = |share| mix(background, text, share);
        let palette = Palette {
            canvas: background,
            sidebar: shade(0.04),
            surface: shade(0.07),
            hover: shade(0.1),
            text,
            secondary: shade(0.7),
            divider: shade(0.14),
            control: shade(0.45),
            link: accent,
            action: text,
            action_hover: shade(0.9),
            selection: mix(background, accent, 0.2),
            // As translucent as in the built-in theme.
            open_page: text << 8 | built_in.open_page & 0xff,
            focus: accent,
            on_action: background,
            // Themes give these names other colors, so a failure could look
            // healthy.
            current: built_in.current,
            live: built_in.live,
            stale: built_in.stale,
            denied: built_in.denied,
        };
        palette
            .adjusted()
            .ok_or("a color made from it is too faint")
    }
}

/// Hand over what the desktop theme says now. Windows whose appearance is
/// System change to it at once.
pub fn supply(cx: &mut App, theme: DesktopTheme) {
    if cx.try_global() != Some(&theme) {
        cx.set_global(theme);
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
/// The tests name the colors that are left out.
fn kit_slots<'a>(c: &'a mut ThemeColor, p: &Palette) -> Vec<(&'a mut Hsla, u32)> {
    macro_rules! slots {
        ($($value:expr => $($slot:ident)+;)+) => {
            vec![$($((&mut c.$slot, $value),)+)+]
        };
    }
    slots! {
        p.canvas => background accordion list list_even table tab_active title_bar
            title_bar_border switch_thumb;
        p.sidebar => muted secondary button_secondary sidebar group_box
            description_list_label list_head table_even table_head table_foot tab
            tab_bar tab_bar_segmented status_bar;
        p.surface => button popover slider_thumb;
        p.hover => accent button_hover secondary_hover button_secondary_hover
            list_hover table_hover skeleton;
        p.text => foreground accent_foreground button_foreground secondary_foreground
            button_secondary_foreground popover_foreground group_box_foreground
            sidebar_foreground sidebar_accent_foreground tab_active_foreground
            link_hover link_active;
        p.secondary => muted_foreground description_list_label_foreground
            table_head_foreground table_foot_foreground tab_foreground
            scrollbar_thumb_hover chart_5;
        p.divider => border window_border sidebar_border table_row_border
            status_bar_border chart_grid;
        p.control => input switch scrollbar_thumb;
        p.link => link list_highlight_foreground blue caret;
        p.action => primary button_primary sidebar_primary;
        p.action_hover => primary_hover primary_active button_primary_hover
            button_primary_active;
        p.on_action => primary_foreground button_primary_foreground
            sidebar_primary_foreground;
        p.selection => selection button_active secondary_active button_secondary_active
            list_active table_active blue_light;
        p.focus => ring list_active_border table_active_border drag_border;
        p.current.text => success success_hover success_active green chart_3 chart_bullish;
        p.current.fill => success_foreground green_light;
        p.live.text => info info_hover info_active cyan chart_1 progress_bar slider_bar;
        p.live.fill => info_foreground cyan_light;
        p.stale.text => warning warning_hover warning_active yellow chart_4;
        p.stale.fill => warning_foreground yellow_light;
        p.denied.text => danger danger_hover danger_active red chart_bearish;
        p.denied.fill => danger_foreground red_light;
    }
}

/// The translucent Kit colors, as `0xrrggbbaa`.
fn kit_tints<'a>(c: &'a mut ThemeColor, p: &Palette) -> [(&'a mut Hsla, u32); 3] {
    [
        (&mut c.sidebar_accent, p.open_page),
        (&mut c.drop_target, p.focus << 8 | 0x33),
        (&mut c.scrollbar, p.canvas << 8),
    ]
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
    let contrast = material(cx) == Material::Contrast;
    Theme::update(cx, |theme| {
        theme.focus_ring = true;
        let thumb = theme.colors.scrollbar_thumb_hover;
        for (slot, value) in kit_slots(&mut theme.colors, &p) {
            *slot = rgb(value).into();
        }
        for (slot, value) in kit_tints(&mut theme.colors, &p) {
            *slot = rgba(value).into();
        }
        if contrast {
            // Only text takes the stronger `muted`.
            theme.colors.scrollbar_thumb_hover = thumb;
        }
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
