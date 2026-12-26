//! Invented desktop themes, to see the workspace in the colors of a desktop.
//! None is taken from a real theme, and nothing here reads one.
use gpui_kit::component::ThemeMode::{self, Dark, Light};
use workspace_ui::theme::DesktopTheme;

/// The name of each theme in the review and in the rendered files. The first
/// says nothing, so the built-in themes follow the system.
pub const THEMES: [(&str, DesktopTheme); 6] = [
    ("BuiltIn", NONE),
    ("DarkDesktop", theme(Dark, 0x1d1826, 0xece6f5, 0xf08fb8)),
    ("LightDesktop", theme(Light, 0xf6f1e7, 0x2a2118, 0x6a3fa8)),
    // Its secondary text and accent have to move toward the text.
    ("LowContrast", theme(Light, 0xe9ebe4, 0x454f49, 0x5f8a9a)),
    ("GrayOnly", theme(Dark, 0x181818, 0xd6d6d6, 0x9d9d9d)),
    // Its text is too faint, so the built-in dark theme replaces it.
    ("RejectedDesktop", theme(Dark, 0x2b2f36, 0x9aa0a8, 0x7f9fc0)),
];

const NONE: DesktopTheme = DesktopTheme {
    mode: None,
    background: None,
    text: None,
    accent: None,
};

const fn theme(mode: ThemeMode, background: u32, text: u32, accent: u32) -> DesktopTheme {
    DesktopTheme {
        mode: Some(mode),
        background: Some(background),
        text: Some(text),
        accent: Some(accent),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_theme_shows_what_its_name_says() {
        for (name, theme) in THEMES {
            let palette = theme.palette();
            match name {
                "BuiltIn" => assert_eq!(theme, DesktopTheme::default()),
                "RejectedDesktop" => assert_eq!(palette, Err("its text is too faint")),
                _ => {
                    let p = palette.expect(name);
                    assert_eq!(Some(p.canvas), theme.background, "{name}");
                    assert_eq!(Some(p.text), theme.text, "{name}");
                    // Only the theme with low contrast needs other colors than
                    // its own.
                    let own = Some(p.link) == theme.accent && Some(p.focus) == theme.accent;
                    assert_eq!(own, name != "LowContrast", "{name}");
                    let green = |rgb: u32| (rgb >> 8 & 255) as f32;
                    let moved =
                        (green(p.secondary) - green(p.canvas)) / (green(p.text) - green(p.canvas));
                    assert_eq!(moved > 0.85, name == "LowContrast", "{name}: {moved}");
                }
            }
        }
        let gray = THEMES
            .iter()
            .find(|(name, _)| *name == "GrayOnly")
            .unwrap()
            .1;
        for color in [gray.background, gray.text, gray.accent] {
            let [_, r, g, b] = color.unwrap().to_be_bytes();
            assert!(r == g && g == b);
        }
    }
}
