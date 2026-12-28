//! The image files of the scene: decoded away from the main thread on first
//! use, and kept for the theme that shows.
use super::parts::{Part, Sheet};
use gpui_kit::{
    App, Asset, DevicePixels, Global, Image, ImageFormat, RenderImage, SvgRenderer, Window,
    component::Theme, size,
};
use std::{collections::HashMap, sync::Arc, sync::OnceLock};

macro_rules! files {
    ($($name:literal),* $(,)?) => {
        /// The embedded files, by their path in `assets`.
        pub(crate) const FILES: &[(&str, &[u8])] =
            &[$(($name, include_bytes!(concat!("../../assets/", $name)))),*];
    };
}

files!(
    "pictures/orb.png",
    "pictures/parts-dark.png",
    "pictures/parts-light.png",
    "pictures/past-dark.png",
    "pictures/past-light.png",
    "pictures/ring-dark.png",
    "pictures/ring-light.png",
    "pictures/setup-dark.png",
    "pictures/setup-light.png",
);

/// What a drawing needs, each file with its pixels.
pub(super) type Images = Vec<(Sheet, Arc<RenderImage>)>;

/// The pixels, or nothing if the file is damaged or has another size than the
/// drawings expect. The page then goes on without the picture.
pub(super) fn decode(
    sheet: Sheet,
    bytes: &[u8],
    renderer: SvgRenderer,
) -> Option<Arc<RenderImage>> {
    let image = Image::from_bytes(ImageFormat::Png, bytes.to_vec());
    let image = image.to_image_data(renderer).ok()?;
    let (_, [width, height]) = layout(sheet);
    let expected = size(DevicePixels(*width as i32), DevicePixels(*height as i32));
    (image.size(0) == expected).then_some(image)
}

enum Decoded {}

impl Asset for Decoded {
    /// The file, and whether it is the one of the dark theme.
    type Source = (Sheet, bool);
    type Output = Option<Arc<RenderImage>>;

    fn load(
        (sheet, dark): Self::Source,
        cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        let renderer = cx.svg_renderer();
        async move {
            let (_, bytes) = FILES.iter().find(|(name, _)| *name == sheet.file(dark))?;
            decode(sheet, bytes, renderer)
        }
    }
}

/// What is in memory, to let go of the other theme's files.
#[derive(Default)]
struct Held(HashMap<(Sheet, bool), Arc<RenderImage>>);

impl Global for Held {}

/// The files a drawing needs, once all of them are decoded. The view is drawn
/// again when that happens.
pub(super) fn load(sheets: &[Sheet], window: &mut Window, cx: &mut App) -> Option<Images> {
    #[cfg(test)]
    if cx.has_global::<Damaged>() {
        return None;
    }
    let dark = cx.global::<Theme>().mode.is_dark();
    for sheet in Sheet::ALL.into_iter().filter(|s| *s != Sheet::Orb) {
        if let Some(image) = cx.default_global::<Held>().0.remove(&(sheet, !dark)) {
            cx.remove_asset::<Decoded>(&(sheet, !dark));
            cx.drop_image(image, Some(window));
        }
    }
    // Ask for all of them before waiting for any.
    let images: Vec<_> = (sheets.iter())
        .map(|&sheet| {
            // The orb is the same in both themes.
            let key = (sheet, dark && sheet != Sheet::Orb);
            let image = window.use_asset::<Decoded>(&key, cx)??;
            cx.default_global::<Held>().0.insert(key, image.clone());
            Some((sheet, image))
        })
        .collect();
    images.into_iter().collect()
}

type Layout = (Vec<(Part, [u32; 2])>, [u32; 2]);

fn layout(sheet: Sheet) -> &'static Layout {
    static LAYOUTS: OnceLock<[Layout; 5]> = OnceLock::new();
    &LAYOUTS.get_or_init(|| Sheet::ALL.map(Sheet::layout))[sheet as usize]
}

/// Where a drawing is in its file, and the size of the file, in pixels.
pub(super) fn place(sheet: Sheet, part: Part) -> Option<([u32; 2], [u32; 2])> {
    let (places, size) = layout(sheet);
    let place = places.iter().find(|(p, _)| *p == part);
    place.map(|(_, at)| (*at, *size))
}

/// With this no file can be read.
#[cfg(test)]
pub(crate) struct Damaged;

#[cfg(test)]
impl Global for Damaged {}

#[cfg(test)]
pub(super) fn held(cx: &mut App) -> Vec<&'static str> {
    let held = &cx.default_global::<Held>().0;
    let mut held: Vec<_> = held.keys().map(|(sheet, dark)| sheet.file(*dark)).collect();
    held.sort();
    held
}
