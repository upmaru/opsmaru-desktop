//! Reads keyboard focus rings from rendered frames, for the workspace, sidebar
//! and design review tests.
use gpui_kit::{AnyWindowHandle, Bounds, HeadlessAppContext, Pixels, px};
use std::{collections::BTreeMap, ops::Range};

/// Device pixels per logical pixel in every measured frame.
pub const SCALE: f32 = 2.;

/// Whether GPUI can render here. Prints it when not.
pub fn available() -> bool {
    match gpui_kit::platform::current_headless_renderer() {
        Ok(Some(_)) => return true,
        Ok(None) => {}
        Err(error) => println!("headless renderer: {error:#}"),
    }
    println!("no headless renderer: ring pixels were not checked");
    false
}

/// A solid ring just inside a control. Lengths are logical pixels.
#[derive(Clone, Copy)]
pub struct Ring {
    pub width: f32,
    /// Corner radii, from the top left clockwise.
    pub radii: [f32; 4],
    /// The translucent band Kit adds outside. It is part of the indicator, so
    /// the color beside the ring is the one beyond it.
    pub band: f32,
}

pub struct Frame {
    width: usize,
    pixels: Vec<u32>,
}

impl Frame {
    /// Draws and captures the window as it is now.
    pub fn capture(app: &mut HeadlessAppContext, window: AnyWindowHandle) -> Self {
        app.run_until_parked();
        app.update_window(window, |_, w, cx| w.draw(cx).clear(cx))
            .unwrap();
        let image = app.capture_screenshot(window).expect("frame");
        Self {
            width: image.width() as usize,
            pixels: image
                .pixels()
                .map(|p| u32::from_be_bytes([0, p[0], p[1], p[2]]))
                .collect(),
        }
    }

    fn at(&self, x: usize, y: usize) -> u32 {
        self.pixels[y * self.width + x]
    }

    /// Every pixel of `area`.
    pub fn within(&self, area: Bounds<Pixels>) -> impl Iterator<Item = u32> + '_ {
        let [left, top, right, bottom] = edges(area);
        (top..bottom).flat_map(move |y| (left..right).map(move |x| self.at(x, y)))
    }

    /// Checks that a complete `ring` of `color` runs just inside `area`.
    /// Returns the lowest contrast with the colors beside it, or what is wrong.
    pub fn measure(&self, area: Bounds<Pixels>, ring: Ring, color: u32) -> Result<f64, String> {
        let [left, top, right, bottom] = edges(area);
        let device = |v: f32| (v * SCALE).round() as usize;
        let [tl, tr, br, bl] = ring.radii.map(device);
        let width = device(ring.width) as isize;
        let outside = -1 - device(ring.band) as isize;
        // A point some pixels in from an edge. A negative depth is outside.
        type Side<'a> = (
            &'a str,
            Range<usize>,
            &'a dyn Fn(usize, isize) -> [usize; 2],
        );
        let step = |edge: usize, by: isize| edge.checked_add_signed(by).unwrap();
        let sides: [Side; 4] = [
            ("top", left + tl..right - tr, &|i, d| [i, step(top, d)]),
            ("right", top + tr..bottom - br, &|i, d| {
                [step(right, -1 - d), i]
            }),
            ("bottom", left + bl..right - br, &|i, d| {
                [i, step(bottom, -1 - d)]
            }),
            ("left", top + tl..bottom - bl, &|i, d| [step(left, d), i]),
        ];
        let mut lowest = f64::MAX;
        for (name, along, point) in sides {
            for (depth, i) in (0..width).flat_map(|d| along.clone().map(move |i| (d, i))) {
                let [x, y] = point(i, depth);
                let seen = self.at(x, y);
                if seen != color {
                    return Err(format!("{name} edge is {seen:06x} at {x}, {y}"));
                }
            }
            // Clear of the two edges it meets. A round control has too little
            // that is straight, and meets them in a curve.
            let clear = along.start + width as usize..along.end - width as usize;
            let along = if clear.is_empty() { along } else { clear };
            for depth in [outside, width] {
                let mut beside = BTreeMap::<u32, usize>::new();
                for [x, y] in along.clone().map(|i| point(i, depth)) {
                    *beside.entry(self.at(x, y)).or_default() += 1;
                }
                // Leave out the edges of glyphs and icons that come close.
                beside.retain(|_, count| *count * 10 >= along.len());
                for other in beside.into_keys() {
                    let ratio = contrast(color, other);
                    if ratio < 3. {
                        return Err(format!("{name} edge has {ratio:.2} beside {other:06x}"));
                    }
                    lowest = lowest.min(ratio);
                }
            }
        }
        // The middle of the ring in each corner.
        for (name, radius, x, y, dx, dy) in [
            ("top left", tl, left, top, 1., 1.),
            ("top right", tr, right, top, -1., 1.),
            ("bottom right", br, right, bottom, -1., -1.),
            ("bottom left", bl, left, bottom, 1., -1.),
        ] {
            let (radius, half) = (radius as f64, width as f64 / 2.);
            let inset = if radius == 0. {
                half
            } else {
                radius - (radius - half) * std::f64::consts::FRAC_1_SQRT_2
            };
            let seen = self.at(
                (x as f64 + dx * inset) as usize,
                (y as f64 + dy * inset) as usize,
            );
            // A 1 px line is smoothed where it turns.
            if contrast(seen, color) > 1.3 {
                return Err(format!("{name} corner is {seen:06x}"));
            }
        }
        Ok(lowest)
    }
}

fn edges(area: Bounds<Pixels>) -> [usize; 4] {
    [area.left(), area.top(), area.right(), area.bottom()]
        .map(|v| (v / px(1.) * SCALE).round() as usize)
}

pub fn contrast(a: u32, b: u32) -> f64 {
    let luminance = |color: u32| {
        let channel = |shift: u32| {
            let c = f64::from((color >> shift) & 255) / 255.;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
