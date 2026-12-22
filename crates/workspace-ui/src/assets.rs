//! The one asset source for the launcher, design review and the headless
//! renderer. Kit's `Assets` embeds only its default component icons, and an
//! icon outside that set draws nothing. The few extra icons the views use are
//! embedded here, from the Lucide files bundled with `gpui-kit-assets`.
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
    // Access history
    RotateCcwClock,
    // This Mac / this Linux device
    Laptop,
    Monitor,
    // Stale connection
    ClockAlert,
);

/// Serves the extra icons, then everything in Kit's `Assets`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Source;

impl AssetSource for Source {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match Extra.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => Kit.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = Kit.list(path)?;
        paths.extend(Extra.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

#[cfg(test)]
#[path = "assets_tests.rs"]
mod tests;
