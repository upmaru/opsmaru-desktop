//! The one asset source for the launcher, design review and the headless
//! renderer. Kit's `Assets` embeds only its default component icons, and an
//! icon outside that set draws nothing. The few extra icons the views use are
//! embedded here, from the Lucide files bundled with `gpui-kit-assets`, along
//! with the product mark. The themes and fonts are served too, so a candidate
//! holds every design file under its path.
use crate::{
    fonts::BUNDLED,
    scene::FILES,
    theme::{THEME_FILE, THEMES},
};
use gpui_kit::{
    AssetSource, Result, SharedString,
    assets::{Assets as Kit, IconName},
};
use std::borrow::Cow;

macro_rules! extra {
    ($($icon:ident),* $(,)?) => {
        gpui_kit::assets::icon_assets!(Extra, [$($icon),*]);

        /// Icons served in addition to Kit's `Assets`. Each is recorded in
        /// `assets/icons.json`.
        pub const EXTRA: &[IconName] = &[$(IconName::$icon),*];
    };
}

extra!(
    // One instance on the map
    Box,
    // Access history
    RotateCcwClock,
    // This Mac / this Linux device
    Laptop,
    Monitor,
    // Stale connection
    ClockAlert,
    // Now
    Activity,
    // A step of setup that has not begun
    Circle,
    // Now, and tiles
    LayoutGrid,
    // Instances as a list
    List,
    Terminal,
    // Neither working nor failed
    CircleDashed,
    // Requests of agents
    Boxes,
    FingerprintPattern,
    FolderGit2,
    Hand,
    Lock,
    ShieldCheck,
    UsersRound,
);

/// The Upmaru mark, by its path in `assets`. Drawn by `mark.rs`.
pub const MARK: &str = "mark.svg";
const MARK_SVG: &[u8] = include_bytes!("../assets/mark.svg");

/// The committed design files, by their path in `assets`.
fn files() -> impl Iterator<Item = (&'static str, &'static [u8])> {
    [(MARK, MARK_SVG), (THEME_FILE, THEMES.as_bytes())]
        .into_iter()
        .chain(BUNDLED.iter().map(|font| (font.path, font.bytes)))
        .chain(FILES.iter().copied())
}

/// Serves the committed design files and the extra icons, then everything in
/// Kit's `Assets`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Source;

impl AssetSource for Source {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = files().find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        match Extra.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => Kit.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = Kit.list(path)?;
        paths.extend(Extra.list(path)?);
        paths.extend(
            files()
                .filter(|(name, _)| name.starts_with(path))
                .map(|(name, _)| name.into()),
        );
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

#[cfg(test)]
#[path = "assets_tests.rs"]
mod tests;
