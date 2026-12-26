//! The flat Upmaru mark, drawn beside the product name.
use crate::assets;
use gpui_kit::{
    App, AssetSource, DevicePixels, Global, ImageCacheError, IntoElement, RenderImage, SvgSize,
    Window, img, prelude::*, px, size,
};
use std::{collections::HashMap, sync::Arc};

pub(crate) const SIZE: f32 = 28.;

/// One image for each size in device pixels.
#[derive(Default)]
struct Images(HashMap<i32, Arc<RenderImage>>);

impl Global for Images {}

/// Decorative, so it has no role or label. The product name beside it is the
/// heading. `svg()` would paint the gradients in a single color.
pub(crate) fn mark() -> impl IntoElement {
    sized(SIZE)
}

/// The same with another height and width.
pub(crate) fn sized(side: f32) -> impl IntoElement {
    img(move |window: &mut Window, cx: &mut App| Some(image(side * window.scale_factor(), cx)))
        .debug_selector(|| "mark".into())
        .flex_shrink_0()
        .size(px(side))
}

/// GPUI rasterizes an embedded SVG at twice its own size, 458 px here, and
/// shrinks that without mipmaps, which leaves the thin arcs jagged. Rasterize
/// the size that is shown instead.
fn image(side: f32, cx: &mut App) -> Result<Arc<RenderImage>, ImageCacheError> {
    let side = side.round() as i32;
    if let Some(image) = cx.default_global::<Images>().0.get(&side) {
        return Ok(image.clone());
    }
    let bytes = assets::Source
        .load(assets::MARK)?
        .expect("the mark is embedded");
    let renderer = cx.svg_renderer();
    let side_px = DevicePixels(side);
    let image = renderer.render_parsed(
        &renderer.parse_svg(&bytes)?,
        SvgSize::ExactSize(size(side_px, side_px)),
    )?;
    cx.default_global::<Images>().0.insert(side, image.clone());
    Ok(image)
}

#[cfg(test)]
#[gpui_kit::test]
fn one_image_for_each_size(cx: &mut gpui_kit::TestAppContext) {
    cx.update(|cx| {
        for (scale, side) in [(1., 28), (1.25, 35), (2., 56)] {
            let first = image(SIZE * scale, cx).unwrap();
            assert_eq!(
                first.size(0),
                size(DevicePixels(side), DevicePixels(side)),
                "scale {scale}"
            );
            assert!(Arc::ptr_eq(&first, &image(SIZE * scale, cx).unwrap()));
        }
    });
}
