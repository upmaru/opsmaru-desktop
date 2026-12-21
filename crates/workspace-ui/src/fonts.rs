//! Bundled interface and record fonts. They are registered before the first
//! window, so text never depends on what the machine has installed.
use gpui_kit::App;
use std::borrow::Cow;

/// Interface text, embedded in weights 400, 500 and 600.
pub const INTERFACE: &str = "Host Grotesk";
/// Record values and paths, embedded in weight 400.
pub const RECORDS: &str = "JetBrains Mono";

macro_rules! bundled {
    ($file:literal, $family:expr, $weight:literal) => {
        Bundled {
            file: $file,
            family: $family,
            weight: $weight,
            bytes: include_bytes!(concat!("../assets/fonts/", $file)),
        }
    };
}

/// One embedded font file.
pub struct Bundled {
    /// Its name in `assets/fonts`.
    pub file: &'static str,
    /// The family it must resolve under.
    pub family: &'static str,
    /// Its CSS weight.
    pub weight: u16,
    /// The full, unmodified file.
    pub bytes: &'static [u8],
}

/// The files recorded in `assets/fonts/fonts.json`.
pub const BUNDLED: [Bundled; 4] = [
    bundled!("HostGrotesk-Regular.ttf", INTERFACE, 400),
    bundled!("HostGrotesk-Medium.ttf", INTERFACE, 500),
    bundled!("HostGrotesk-SemiBold.ttf", INTERFACE, 600),
    bundled!("JetBrainsMono-Regular.ttf", RECORDS, 400),
];

fn data() -> Vec<Cow<'static, [u8]>> {
    BUNDLED
        .iter()
        .map(|font| Cow::Borrowed(font.bytes))
        .collect()
}

/// Adds the bundled fonts to the app's text system. Call before the first
/// window opens. Characters these fonts lack still come from platform fonts.
pub fn register(cx: &App) {
    cx.text_system()
        .add_fonts(data())
        .expect("The workspace-ui tests check the bundled fonts");
}

#[cfg(test)]
#[path = "fonts_tests.rs"]
mod tests;
