//! Draws the image files of the scene. Run it through `scripts/artwork.py`.
//!
//! The shapes come from the isometric drawings of the public `upmaru/upmaru-web`
//! repository, the orb from the design files, and the colors from `tokens.json`.
//! GPUI's own SVG renderer turns them into pixels, so no other tool is needed.
#[path = "../src/scene/parts.rs"]
mod parts;

use gpui_kit::{DevicePixels, SvgRenderer, SvgSize, size};
use image::{ExtendedColorType, ImageEncoder, codecs::png};
use parts::{
    ACROSS, DOWN, Look, Part, Pose, RING, SETUP_RING, Shape, Sheet, agent_road, gate_road, project,
};
use std::{f32::consts::SQRT_2, fmt::Write as _, path::Path, sync::Arc};

type Rgb = [u8; 3];
type Point = [f32; 2];

fn hex(color: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2])
}

/// This much of `a`, and the rest of `b`, as CSS `color-mix` in sRGB does.
fn mix(a: Rgb, share: f32, b: Rgb) -> Rgb {
    std::array::from_fn(|i| {
        (f32::from(a[i]) * share + f32::from(b[i]) * (1. - share)).round() as u8
    })
}

/// The faces of a block, and its outline.
#[derive(Clone, Copy)]
struct Skin {
    top: Rgb,
    left: Rgb,
    right: Rgb,
    edge: Rgb,
}

struct Theme {
    tokens: serde_json::Value,
    dark: bool,
}

impl Theme {
    fn color(&self, name: &str) -> Rgb {
        let list = self.tokens["color"]["tokens"].as_array().unwrap();
        let token = list.iter().find(|t| t["name"] == name).expect(name);
        let value = token["value"][if self.dark { "dark" } else { "light" }].as_str();
        let value = u32::from_str_radix(&value.unwrap()[1..], 16).unwrap();
        [(value >> 16) as u8, (value >> 8) as u8, value as u8]
    }

    /// The color and strength of a shadow. The tokens have none for scenes.
    fn shadow(&self) -> (Rgb, f32) {
        match self.dark {
            false => ([0x1b, 0x2a, 0x57], 24. / 255.),
            true => ([0, 0, 0], 85. / 255.),
        }
    }

    fn plain(&self) -> Skin {
        Skin {
            top: self.color("scene-top"),
            left: self.color("scene-left"),
            right: self.color("scene-right"),
            edge: self.color("scene-edge"),
        }
    }

    fn core(&self) -> Skin {
        Skin {
            top: self.color("scene-core-top"),
            left: self.color("scene-core-left"),
            right: self.color("scene-core-right"),
            edge: self.color("scene-core-edge"),
        }
    }
}

fn trace(points: &[Point]) -> String {
    let each = points.iter().map(|[x, y]| format!("{x:.2} {y:.2}"));
    format!("M{}", each.collect::<Vec<_>>().join("L"))
}

fn face(points: &[Point], fill: Rgb, edge: Rgb, width: f32) -> String {
    format!(
        r#"<path d="{}Z" fill="{}" stroke="{}" stroke-width="{width}" stroke-linejoin="round"/>"#,
        trace(points),
        hex(fill),
        hex(edge)
    )
}

fn line(points: &[Point], color: Rgb, width: f32, extra: &str) -> String {
    format!(
        r#"<path d="{}" fill="none" stroke="{}" stroke-width="{width}" stroke-linejoin="round" stroke-linecap="round" {extra}/>"#,
        trace(points),
        hex(color)
    )
}

/// A block standing at `z` with half its width along each axis.
fn block([x, y]: Point, [across, deep]: Point, height: f32, z: f32, skin: Skin) -> String {
    let ([a, b], [c, d], top) = ([x - across, x + across], [y - deep, y + deep], z + height);
    let p = project;
    let left = [p(a, d, z), p(b, d, z), p(b, d, top), p(a, d, top)];
    let right = [p(b, c, z), p(b, d, z), p(b, d, top), p(b, c, top)];
    let lid = [p(a, c, top), p(b, c, top), p(b, d, top), p(a, d, top)];
    face(&left, skin.left, skin.edge, 0.8)
        + &face(&right, skin.right, skin.edge, 0.8)
        + &face(&lid, skin.top, skin.edge, 0.8)
}

/// A square on the ground with round corners.
fn rounded([x, y]: Point, half: f32, radius: f32) -> Vec<Point> {
    let corners = [
        (1., 1., 0.),
        (-1., 1., 90.),
        (-1., -1., 180.),
        (1., -1., 270.),
    ];
    let mut points = Vec::new();
    for (i, j, start) in corners {
        for step in 0..=8 {
            let angle = f32::to_radians(start + step as f32 * 11.25);
            points.push([
                x + i * (half - radius) + radius * angle.cos(),
                y + j * (half - radius) + radius * angle.sin(),
            ]);
        }
    }
    points
}

fn raised(points: &[Point], z: f32) -> Vec<Point> {
    points.iter().map(|&[x, y]| project(x, y, z)).collect()
}

/// A plinth with round corners, and its shadow.
fn plinth(theme: &Theme, half: f32, shadow: f32, height: f32) -> String {
    let skin = theme.plain();
    let (color, strength) = theme.shadow();
    let mut svg = format!(
        r#"<path d="{}Z" fill="{}" fill-opacity="{strength}" filter="url(#blur)"/>"#,
        trace(&raised(&rounded([14., 14.], shadow, 16.), 0.)),
        hex(color)
    );
    let outline = rounded([0., 0.], half, 16.);
    for (i, &p) in outline.iter().enumerate() {
        let q = outline[(i + 1) % outline.len()];
        let (nx, ny) = (q[1] - p[1], p[0] - q[0]);
        if nx + ny <= 0.001 {
            continue;
        }
        let fill = mix(skin.right, (nx / nx.hypot(ny)).clamp(0., 1.), skin.left);
        let side = [[p, q], [q, p]].concat();
        let side: Vec<_> = (side.iter().zip([0., 0., height, height]))
            .map(|(&[x, y], z)| project(x, y, z))
            .collect();
        svg += &face(&side, fill, fill, 0.7);
    }
    svg += &face(&raised(&outline, height), skin.top, skin.edge, 0.9);
    let inner = raised(&rounded([0., 0.], half - 9., 10.), height);
    let edge = hex(skin.edge);
    let _ = write!(
        svg,
        r#"<path d="{}Z" fill="none" stroke="{edge}" stroke-opacity=".35"/>"#,
        trace(&inner)
    );
    svg
}

/// Half the width of a plinth, and of the orb's.
const PLINTH: f32 = 42.;
const CORE: f32 = 66.;
/// The height of a plinth, which is where an instance stands.
const BASE: f32 = 8.;
/// Half the width of a container and its height.
const GLASS: [f32; 2] = [30., 62.];
/// The same of a virtual machine.
const HOUSING: [f32; 2] = [25., 60.];

/// The floor and the near walls of a container.
fn glass(theme: &Theme, tone: Rgb, strength: f32) -> String {
    let ([h, height], z) = (GLASS, BASE);
    let top = z + height;
    let edge = hex(mix(tone, 0.8, theme.color("scene-edge")));
    let p = project;
    let pane = |points: [Point; 4], opacity: f32| {
        format!(
            r#"<path d="{}Z" fill="{}" fill-opacity="{}" stroke="{edge}" stroke-width="1.4" stroke-linejoin="round"/>"#,
            trace(&points),
            hex(tone),
            opacity * strength
        )
    };
    let floor = [p(-h, -h, z), p(h, -h, z), p(h, h, z), p(-h, h, z)];
    let left = [p(-h, h, z), p(h, h, z), p(h, h, top), p(-h, h, top)];
    let right = [p(h, -h, z), p(h, h, z), p(h, h, top), p(h, -h, top)];
    let lid = [p(-h, -h, top), p(h, -h, top), p(h, h, top), p(-h, h, top)];
    pane(floor, 0.17) + &pane(left, 0.11) + &pane(right, 0.22) + &pane(lid, 0.09)
}

/// A closed housing with two seams and a light on each unit.
fn housing(theme: &Theme, edge: Rgb, light: Rgb, strength: f32) -> String {
    let [h, height] = HOUSING;
    let skin = Skin {
        edge,
        ..theme.plain()
    };
    let mut svg = block([0., 0.], [h, h], height, BASE, skin);
    let p = project;
    for z in [BASE + 15., BASE + 30.] {
        let seam = [p(-h, h, z), p(h, h, z), p(h, -h, z)];
        svg += &line(&seam, edge, 0.9, r#"stroke-opacity=".6""#);
    }
    for z in [BASE + 7.5, BASE + 22.5] {
        svg += &line(&[p(-h + 6., h, z), p(-h + 14., h, z)], light, 2.6, "");
    }
    format!(r#"<g opacity="{strength}">{svg}</g>"#)
}

/// The dashed outline of what is not there yet.
fn outline(theme: &Theme, half: f32, height: f32, z: f32, seams: &[f32]) -> String {
    let (h, tone) = (half, theme.color("live"));
    let ring =
        |z: f32| [[-h, -h], [h, -h], [h, h], [-h, h], [-h, -h]].map(|[x, y]| project(x, y, z));
    let dash = r#"stroke-dasharray="5 5""#;
    let mut svg = String::new();
    let _ = write!(
        svg,
        r#"<path d="{}Z" fill="{}"/>"#,
        trace(&ring(z)[..4]),
        hex(theme.color("live-tint"))
    );
    svg += &line(&ring(z), tone, 1.6, dash);
    svg += &line(&ring(z + height), tone, 1.6, dash);
    for [x, y] in [[-h, -h], [h, -h], [h, h], [-h, h]] {
        svg += &line(
            &[project(x, y, z), project(x, y, z + height)],
            tone,
            1.6,
            dash,
        );
    }
    for seam in seams {
        let front = [[-h, h], [h, h], [h, -h]].map(|[x, y]| project(x, y, z + seam));
        svg += &line(&front, tone, 1.6, dash);
    }
    svg
}

fn instance(theme: &Theme, shape: Shape, look: Look) -> String {
    let (running, live) = (theme.color("scene-glass"), theme.color("live"));
    let (warn, off) = (theme.color("warn"), theme.color("control"));
    match (shape, look) {
        (Shape::Container, Look::Working) => glass(theme, live, 1.),
        (Shape::Container, Look::Running) => glass(theme, running, 1.),
        (Shape::Container, Look::Unconfirmed) => glass(theme, warn, 1.),
        (Shape::Container, Look::Stopped) => glass(theme, off, 0.45),
        (Shape::Container, Look::Creating) => outline(theme, GLASS[0], GLASS[1], BASE, &[]),
        (Shape::Machine, Look::Creating) => {
            outline(theme, HOUSING[0], HOUSING[1], BASE, &[15., 30.])
        }
        (Shape::Machine, look) => {
            let edge = theme.color("scene-edge");
            let (edge, light, strength) = match look {
                Look::Working => (live, live, 1.),
                Look::Unconfirmed => (warn, warn, 1.),
                Look::Stopped => (edge, theme.color("scene-road"), 0.55),
                _ => (edge, theme.color("scene-wire"), 1.),
            };
            housing(theme, edge, light, strength)
        }
    }
}

const SCREEN: f32 = 27.;

fn laptop(theme: &Theme) -> String {
    let (w, z, skin) = (SCREEN, BASE, theme.plain());
    let (deep, height) = (w * 0.7, w * 1.3);
    let back = -deep * 0.62;
    let p = project;
    let [low, high] = [z + 10., z + height];
    let glass = [
        p(-w + 5., back + 3., low),
        p(w - 5., back + 3., low),
        p(w - 5., back + 3., high),
        p(-w + 5., back + 3., high),
    ];
    let code = theme.color("code");
    let mut svg = block([0., w * 0.35], [w, deep], 5., z, skin)
        + &block([0., back], [w, 3.], height, z + 5., skin)
        + &face(&glass, code, code, 0.8);
    // A prompt, which belongs to no product.
    let on = |x: f32, up: f32| p(x, back + 3., z + up);
    let prompt = [on(-9., 24.), on(-2., 18.), on(-9., 12.)];
    svg += &line(&prompt, [255; 3], 2.6, "");
    svg += &line(&[on(2., 11.5), on(10., 11.5)], [255; 3], 2.6, "");
    for row in 0..3 {
        let y = w * 0.02 + row as f32 * w * 0.24;
        let _ = write!(
            svg,
            r#"<path d="{}" stroke="{}" stroke-width="{}" stroke-opacity=".5" stroke-dasharray="{} {}"/>"#,
            trace(&[p(-w + 9., y, z + 5.), p(w - 9., y, z + 5.)]),
            hex(skin.edge),
            w * 0.1,
            w * 0.12,
            w * 0.1
        );
    }
    svg
}

fn road(theme: &Theme, points: &[Point]) -> String {
    let points = raised(points, 0.);
    line(&points, theme.color("scene-road"), 8., "") + &line(&points, theme.color("page"), 4., "")
}

/// Outside the ring there is no ground for a road.
fn way(theme: &Theme, points: &[Point]) -> String {
    let dash = r#"stroke-dasharray="2 7""#;
    line(&raised(points, 0.), theme.color("scene-road"), 2., dash)
}

struct Gate {
    base: [f32; 3],
    pillar: [f32; 4],
    lintel: [f32; 3],
}

const LARGE_GATE: Gate = Gate {
    base: [30., 28., RING[2] + 2.],
    pillar: [33., 6., 11., 64.],
    lintel: [39., 11., 10.],
};
const SMALL_GATE: Gate = Gate {
    base: [28., 20., SETUP_RING[2] + 2.],
    pillar: [30., 5., 9., 52.],
    lintel: [35., 9., 9.],
};

fn gate(theme: &Theme, gate: &Gate) -> String {
    let [across, deep, height] = gate.base;
    let [apart, thick, wide, tall] = gate.pillar;
    let mut svg = block([0., 0.], [across, deep], height, 0., theme.plain());
    for x in [-apart, apart] {
        svg += &block([x, 0.], [thick, wide], tall, height, theme.core());
    }
    let [across, deep, thick] = gate.lintel;
    svg + &block([0., 0.], [across, deep], thick, height + tall, theme.core())
}

struct RingArt {
    /// Half the width and height on screen of the outer edge, the inner edge,
    /// and the round ends of the near half.
    outer: Point,
    inner: Point,
    end: Point,
    height: f32,
}

impl RingArt {
    fn new([outer, inner, height]: [f32; 3]) -> Self {
        let ellipse = |r: f32| [r * ACROSS * SQRT_2, r * DOWN * SQRT_2];
        Self {
            outer: ellipse(outer),
            inner: ellipse(inner),
            end: ellipse((outer - inner) / 2.),
            height,
        }
    }

    fn defs(&self) -> String {
        let across = |name: &str, stops: &[(f32, &str)], r: f32| {
            let stops = stops
                .iter()
                .map(|(at, color)| format!(r#"<stop offset="{at}" stop-color="{color}"/>"#));
            format!(
                r#"<linearGradient id="{name}" gradientUnits="userSpaceOnUse" x1="{}" x2="{r}" y1="0" y2="0">{}</linearGradient>"#,
                -r,
                stops.collect::<String>()
            )
        };
        let blue = [(0., "#4e84ff"), (0.54, "#24bcff"), (1., "#00f0ff")];
        let orchid = [
            (0., "#5d66c0"),
            (0.2, "#8468d0"),
            (0.41, "#a76ae0"),
            (0.67, "#ce6cf0"),
            (1., "#ef6fff"),
        ];
        across("far", &blue, self.outer[0])
            + &across("near", &orchid, self.outer[0])
            + &across(
                "farWall",
                &[(0., "#2c55bd"), (1., "#0aa3bf")],
                self.inner[0],
            )
            + &across(
                "nearWall",
                &[(0., "#3d459a"), (0.5, "#7a3fb4"), (1., "#b545c6")],
                self.outer[0],
            )
    }

    fn shadow(&self, theme: &Theme) -> String {
        let ([x, y], (color, strength)) = (self.outer, theme.shadow());
        format!(
            r#"<ellipse cy="{}" rx="{}" ry="{}" fill="{}" fill-opacity="{strength}" filter="url(#soft)"/>"#,
            self.height + 16.,
            x * 1.02,
            y * 1.03,
            hex(color)
        )
    }

    fn back(&self, theme: &Theme) -> String {
        let ([ox, oy], [ix, iy], h) = (self.outer, self.inner, -self.height);
        format!(
            r#"<ellipse rx="{ix}" ry="{iy}" fill="{}"/>"#,
            hex(theme.color("scene-floor"))
        ) + &format!(
            r#"<path d="M{} {h}A{ix} {iy} 0 0 1 {ix} {h}V0A{ix} {iy} 0 0 0 {} 0Z" fill="url(#farWall)"/>"#,
            -ix, -ix
        ) + &format!(
            r#"<path d="M{} {h}A{ox} {oy} 0 0 1 {ox} {h}H{ix}A{ix} {iy} 0 0 0 {} {h}Z" fill="url(#far)"/>"#,
            -ox, -ix
        )
    }

    fn front(&self) -> String {
        let ([ox, oy], [ix, iy], h) = (self.outer, self.inner, -self.height);
        let [ex, ey] = [self.end[0], self.end[1] * 1.5];
        format!(
            r#"<path d="M{} {h}A{ox} {oy} 0 0 0 {ox} {h}V0A{ox} {oy} 0 0 1 {} 0Z" fill="url(#nearWall)"/>"#,
            -ox, -ox
        ) + &format!(
            r#"<g fill="url(#near)" stroke="url(#near)" stroke-width=".9"><path d="M{} {h}A{ox} {oy} 0 0 0 {ox} {h}H{ix}A{ix} {iy} 0 0 1 {} {h}Z"/>"#,
            -ox, -ix
        ) + &format!(
            r#"<path d="M{} {h}a{ex} {ey} 0 0 1 {} 0ZM{ix} {h}a{ex} {ey} 0 0 1 {} 0Z"/></g>"#,
            -ox,
            2. * ex,
            2. * ex
        )
    }

    fn grid(theme: &Theme, inner: f32, reach: i32) -> String {
        let mut d = String::new();
        for step in -reach..=reach {
            let g = step as f32 * 60.;
            let end = (inner * inner - g * g).sqrt() - 4.;
            for [a, b] in [[[g, -end], [g, end]], [[-end, g], [end, g]]] {
                d += &trace(&raised(&[a, b], 0.));
            }
        }
        let color = hex(theme.color("scene-grid"));
        format!(r#"<path d="{d}" fill="none" stroke="{color}"/>"#)
    }
}

/// A committed orb: its definitions and its drawing. Its own box has 297 units,
/// and is 184 wide in the scene.
fn orb(assets: &Path, pose: Pose) -> [String; 2] {
    let name = match pose {
        Pose::Rest => "rest",
        Pose::Awake => "awake",
        Pose::Think => "think",
    };
    let svg = std::fs::read_to_string(assets.join(format!("pictures/source/orb-{name}.svg")));
    let svg = svg.expect("orb");
    let (head, rest) = svg.split_once("<defs>").unwrap();
    assert!(head.contains(r#"viewBox="-34 -34 297 297""#), "{head}");
    let (defs, body) = rest.split_once("</defs>").unwrap();
    let body = body.trim_end().strip_suffix("</svg>").unwrap();
    let scale = 184. / 297.;
    let place = format!("scale({scale}) translate(-114.5 -114.5)");
    [
        defs.to_owned(),
        format!(r#"<g transform="{place}">{body}</g>"#),
    ]
}

fn draw(part: Part, theme: &Theme, assets: &Path) -> String {
    let large = RingArt::new(RING);
    let small = RingArt::new(SETUP_RING);
    let mut defs = String::from(
        r#"<filter id="blur" color-interpolation-filters="sRGB" x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="7"/></filter><filter id="soft" color-interpolation-filters="sRGB" x="-20%" y="-30%" width="140%" height="160%"><feGaussianBlur stdDeviation="22"/></filter>"#,
    );
    let body = match part {
        Part::RingShadow => large.shadow(theme),
        Part::RingBack => large.back(theme) + &RingArt::grid(theme, RING[1], 4),
        Part::RingFront => large.front(),
        Part::SetupShadow => small.shadow(theme),
        Part::SetupBack => small.back(theme),
        Part::SetupGrid => RingArt::grid(theme, SETUP_RING[1], 3),
        Part::SetupFront => small.front(),
        Part::GateRoad => road(theme, &gate_road()),
        Part::SlotRoad(slot) => road(theme, &slot.road()),
        Part::AgentRoad(agent) => way(theme, &agent_road(agent)),
        Part::Plinth => plinth(theme, PLINTH, PLINTH - 2., BASE),
        Part::CorePlinth => plinth(theme, CORE, CORE - 4., 12.),
        Part::SetupCore => plinth(theme, 60., 56., 12.),
        Part::SetupPlinth => plinth(theme, 34., 32., BASE),
        Part::SetupOutline => outline(theme, 24., 48., 0., &[]),
        Part::Gate => gate(theme, &LARGE_GATE),
        Part::SetupGate => gate(theme, &SMALL_GATE),
        Part::Instance(shape, look) => instance(theme, shape, look),
        Part::Laptop => laptop(theme),
        Part::Orb(pose) => {
            let [orb_defs, body] = orb(assets, pose);
            defs = orb_defs;
            body
        }
    };
    let [x, y, w, h] = part.area();
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {w} {h}" width="{w}" height="{h}" fill="none"><defs>{defs}{}</defs>{body}</svg>"#,
        match part {
            Part::SetupBack | Part::SetupFront | Part::SetupShadow => small.defs(),
            _ => large.defs(),
        }
    )
}

/// Gray, and part of the way to the page. Every drawing keeps its own
/// transparency, so together they look like one faded picture.
fn fade(pixel: &mut [u8; 4], page: Rgb) {
    let [r, g, b] = [0, 1, 2].map(|i| f32::from(pixel[i]));
    let gray = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    for (value, page) in pixel.iter_mut().zip(page) {
        let muted = gray * 0.9 + f32::from(*value) * 0.1;
        *value = (muted * 0.55 + f32::from(page) * 0.45).round() as u8;
    }
}

/// Clear pixels beside a drawing take its color. Otherwise black would mix into
/// the edges of a drawing that is shown at another size.
fn bleed(pixels: &mut [[u8; 4]], width: usize) {
    for _ in 0..2 {
        let before = pixels.to_vec();
        for (i, pixel) in pixels.iter_mut().enumerate() {
            if before[i] != [0; 4] {
                continue;
            }
            let (x, y) = (i % width, i / width);
            let near = (y.saturating_sub(1)..=y + 1)
                .flat_map(|y| (x.saturating_sub(1)..=(x + 1).min(width - 1)).map(move |x| (x, y)))
                .filter_map(|(x, y)| before.get(y * width + x))
                .filter(|p| **p != [0; 4]);
            let (mut sum, mut count) = ([0u32; 3], 0);
            for p in near {
                (0..3).for_each(|c| sum[c] += u32::from(p[c]));
                count += 1;
            }
            if count > 0 {
                let [r, g, b] = sum.map(|c| (c / count) as u8);
                *pixel = [r, g, b, 0];
            }
        }
    }
}

fn sheet(sheet: Sheet, theme: &Theme, assets: &Path) -> (Vec<[u8; 4]>, [u32; 2]) {
    let renderer = SvgRenderer::new(Arc::new(()));
    let (places, [width, height]) = sheet.layout();
    let mut out = vec![[0; 4]; (width * height) as usize];
    for (part, [left, top]) in places {
        let [w, h] = part.pixels();
        let svg = renderer.parse_svg(draw(part, theme, assets).as_bytes());
        let exact = SvgSize::ExactSize(size(DevicePixels(w as i32), DevicePixels(h as i32)));
        let image = renderer.render_parsed(&svg.expect("SVG"), exact).unwrap();
        let (pixels, _) = image.as_bytes(0).unwrap().as_chunks::<4>();
        assert_eq!(pixels.len(), (w * h) as usize);
        let mut drawn = 0;
        for (i, &[b, g, r, a]) in pixels.iter().enumerate() {
            let (x, y) = (i as u32 % w, i as u32 / w);
            if a == 0 {
                continue;
            }
            drawn += 1;
            let edge = x == 0 || y == 0 || x == w - 1 || y == h - 1;
            // The orb's glow ends at its box.
            assert!(!edge || a < 4, "{part:?} is cut off at {x}, {y}: {a}");
            let mut pixel = [r, g, b, a];
            if sheet == Sheet::Past {
                fade(&mut pixel, theme.color("page"));
            }
            out[((top + y) * width + left + x) as usize] = pixel;
        }
        assert!(drawn > 0, "{part:?} is empty");
    }
    bleed(&mut out, width as usize);
    (out, [width, height])
}

fn main() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let out = std::env::args().nth(1).expect("the folder to write to");
    let tokens: serde_json::Value =
        serde_json::from_slice(&std::fs::read(assets.join("tokens.json")).unwrap()).unwrap();
    std::thread::scope(|scope| {
        for (kind, dark) in Sheet::ALL.iter().flat_map(|s| [(*s, false), (*s, true)]) {
            if kind == Sheet::Orb && dark {
                continue;
            }
            let theme = Theme {
                tokens: tokens.clone(),
                dark,
            };
            let (assets, out) = (&assets, Path::new(&out));
            scope.spawn(move || {
                let (pixels, [width, height]) = sheet(kind, &theme, assets);
                let path = out.join(kind.file(dark));
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
                let (best, adaptive) = (png::CompressionType::Best, png::FilterType::Adaptive);
                png::PngEncoder::new_with_quality(file, best, adaptive)
                    .write_image(
                        pixels.as_flattened(),
                        width,
                        height,
                        ExtendedColorType::Rgba8,
                    )
                    .unwrap();
            });
        }
    });
}
