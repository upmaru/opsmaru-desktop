//! The drawings of the scene and where each lies in its image file. The scene
//! paints from these files, and `examples/artwork.rs` draws them. Both read
//! this module, so a file and its use cannot disagree.
//!
//! Units are the logical pixels of the scene at its full size. On the ground, x
//! runs down and to the right, y down and to the left, and z is up.

/// The ground is seen from above at an angle.
pub const ACROSS: f32 = 0.866;
pub const DOWN: f32 = 0.46;

/// Where a point in space is on screen, from the middle of the scene.
pub const fn project(x: f32, y: f32, z: f32) -> [f32; 2] {
    [(x - y) * ACROSS, (x + y) * DOWN - z]
}

/// The ground point drawn at a place on screen.
pub const fn ground(across: f32, down: f32) -> [f32; 2] {
    let (a, b) = (across / ACROSS, down / DOWN);
    [(a + b) / 2., (b - a) / 2.]
}

/// The ring: its outer and inner radius on the ground, and its height.
pub const RING: [f32; 3] = [320., 290., 18.];
pub const SETUP_RING: [f32; 3] = [230., 206., 14.];

/// Where an instance can stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    BackLeft,
    BackRight,
    Right,
    Left,
    FrontRight,
}

impl Slot {
    /// From back to front, so that nearer things cover those behind them.
    pub const ALL: [Self; 5] = [
        Self::BackLeft,
        Self::BackRight,
        Self::Right,
        Self::Left,
        Self::FrontRight,
    ];

    pub const fn at(self) -> [f32; 2] {
        match self {
            Self::BackLeft => [-175., -5.],
            Self::BackRight => [5., -185.],
            Self::Right => ground(285., -4.),
            Self::Left => ground(-285., 6.),
            Self::FrontRight => [178., 0.],
        }
    }

    /// The path to the middle.
    pub fn road(self) -> Vec<[f32; 2]> {
        let [x, y] = self.at();
        match self {
            Self::BackLeft => vec![[-70., 0.], [x + 36., 0.]],
            Self::BackRight => vec![[0., -70.], [0., y + 36.]],
            Self::Right => vec![[0., -92.], [x, -92.], [x, y + 38.]],
            Self::Left => vec![[0., 70.], [0., y], [x + 38., y]],
            Self::FrontRight => vec![[70., 0.], [x - 38., 0.]],
        }
    }
}

/// From the middle to the gate.
pub fn gate_road() -> Vec<[f32; 2]> {
    vec![[0., RING[1] - 10.], [0., 70.]]
}

/// Where the laptops of agents stand, outside the ring.
pub const AGENTS: [[f32; 2]; 3] = [[-80., 440.], [76., 440.], [232., 440.]];

/// From a laptop to the gate. It starts behind the laptop, and nothing of it
/// shows on the far side.
pub fn agent_road(agent: usize) -> Vec<[f32; 2]> {
    let [x, _] = AGENTS[agent];
    let start = if x > 0. { x - 40. } else { x };
    vec![[start, 386.], [0., 386.], [0., RING[0] + 4.]]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Container,
    Machine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Running,
    Working,
    Stopped,
    Creating,
    Unconfirmed,
}

impl Look {
    pub const ALL: [Self; 5] = [
        Self::Running,
        Self::Working,
        Self::Stopped,
        Self::Creating,
        Self::Unconfirmed,
    ];
}

/// How the orb looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pose {
    /// Macus is stopped or does not answer.
    #[default]
    Rest,
    /// Macus is ready.
    Awake,
    /// Macus starts, or setup runs.
    Think,
}

impl Pose {
    pub const ALL: [Self; 3] = [Self::Rest, Self::Awake, Self::Think];
}

/// One drawing. Its origin is the ground point it stands on, or the middle of
/// the scene for what never moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    RingShadow,
    /// The far wall, the floor and its grid.
    RingBack,
    RingFront,
    GateRoad,
    SlotRoad(Slot),
    AgentRoad(usize),
    Plinth,
    CorePlinth,
    Gate,
    Instance(Shape, Look),
    Laptop,
    Orb(Pose),
    SetupShadow,
    SetupBack,
    SetupGrid,
    SetupFront,
    SetupCore,
    SetupPlinth,
    SetupOutline,
    SetupGate,
}

/// `x`, `y`, `width` and `height` in units.
pub type Area = [i32; 4];

impl Part {
    /// What the drawing can touch, from its origin.
    pub fn area(self) -> Area {
        match self {
            Self::RingShadow => [-472, -252, 944, 576],
            Self::RingBack => [-396, -230, 792, 424],
            Self::RingFront => [-396, -36, 792, 248],
            Self::GateRoad => around(&gate_road()),
            Self::SlotRoad(slot) => around(&slot.road()),
            Self::AgentRoad(agent) => around(&agent_road(agent)),
            Self::Plinth => [-90, -48, 180, 122],
            Self::CorePlinth => [-126, -72, 252, 164],
            Self::Gate => [-54, -122, 108, 152],
            Self::Instance(..) => [-56, -102, 112, 124],
            Self::Laptop => [-52, -72, 94, 94],
            Self::Orb(_) => [-92, -92, 184, 184],
            Self::SetupShadow => [-364, -200, 728, 456],
            Self::SetupBack => [-286, -168, 572, 306],
            Self::SetupGrid => [-256, -138, 512, 276],
            Self::SetupFront => [-286, -30, 572, 184],
            Self::SetupCore => [-116, -68, 232, 154],
            Self::SetupPlinth => [-74, -44, 148, 110],
            Self::SetupOutline => [-46, -74, 92, 100],
            Self::SetupGate => [-46, -102, 92, 128],
        }
    }

    /// Pixels for each unit in the file. A shadow is a blur, and needs few.
    pub fn density(self) -> f32 {
        match self {
            Self::RingShadow | Self::SetupShadow => 0.5,
            _ => 2.,
        }
    }

    pub fn pixels(self) -> [u32; 2] {
        let [_, _, width, height] = self.area();
        [width, height].map(|v| (v as f32 * self.density()) as u32)
    }
}

/// Around a path, with half its width and even edges.
fn around(road: &[[f32; 2]]) -> Area {
    let points = road.iter().map(|&[x, y]| project(x, y, 0.));
    let [mut left, mut top, mut right, mut bottom] = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for [x, y] in points {
        (left, right) = (left.min(x), right.max(x));
        (top, bottom) = (top.min(y), bottom.max(y));
    }
    let [left, top] = [left, top].map(|v| (v - 6.).floor() as i32);
    let [right, bottom] = [right, bottom].map(|v| (v + 6.).ceil() as i32);
    [left, top, right - left, bottom - top]
}

/// The image files. Those with a theme exist once for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sheet {
    Ring,
    Parts,
    /// Everything a last known scene needs, in gray.
    Past,
    Setup,
    /// The orb is the same in both themes.
    Orb,
}

impl Sheet {
    #[allow(dead_code)] // The scene knows which it needs.
    pub const ALL: [Self; 5] = [Self::Ring, Self::Parts, Self::Past, Self::Setup, Self::Orb];

    /// The file, by its path in `assets`.
    pub fn file(self, dark: bool) -> &'static str {
        match (self, dark) {
            (Self::Ring, false) => "pictures/ring-light.png",
            (Self::Ring, true) => "pictures/ring-dark.png",
            (Self::Parts, false) => "pictures/parts-light.png",
            (Self::Parts, true) => "pictures/parts-dark.png",
            (Self::Past, false) => "pictures/past-light.png",
            (Self::Past, true) => "pictures/past-dark.png",
            (Self::Setup, false) => "pictures/setup-light.png",
            (Self::Setup, true) => "pictures/setup-dark.png",
            (Self::Orb, _) => "pictures/orb.png",
        }
    }

    fn parts(self) -> Vec<Part> {
        use Part::*;
        let common = |looks: &[Look]| {
            let mut parts = vec![Plinth, CorePlinth, Laptop, Gate, GateRoad];
            parts.extend(Slot::ALL.map(SlotRoad));
            parts.extend((0..AGENTS.len()).map(AgentRoad));
            for shape in [Shape::Container, Shape::Machine] {
                parts.extend(looks.iter().map(|look| Instance(shape, *look)));
            }
            parts
        };
        match self {
            Self::Ring => vec![RingShadow, RingBack, RingFront],
            Self::Parts => common(&Look::ALL),
            Self::Past => {
                let mut parts = common(&[Look::Running, Look::Stopped, Look::Creating]);
                parts.extend([RingShadow, RingBack, RingFront, Orb(Pose::Rest)]);
                parts
            }
            Self::Setup => vec![
                SetupShadow,
                SetupBack,
                SetupGrid,
                SetupFront,
                SetupCore,
                SetupPlinth,
                SetupOutline,
                SetupGate,
            ],
            Self::Orb => Pose::ALL.map(Orb).into(),
        }
    }

    /// Where each drawing starts in the file, and the size of the file. Rows of
    /// falling height, with a gap so that no drawing bleeds into its neighbor.
    pub fn layout(self) -> (Vec<(Part, [u32; 2])>, [u32; 2]) {
        const GAP: u32 = 2;
        let mut parts = self.parts();
        parts.sort_by_key(|part| std::cmp::Reverse(part.pixels()[1]));
        let widest = parts.iter().map(|part| part.pixels()[0]).max();
        let width = widest.unwrap_or(0).max(1200) + 2 * GAP;
        let [mut x, mut y, mut row] = [GAP, GAP, 0];
        let mut places = Vec::new();
        for part in parts {
            let [w, h] = part.pixels();
            if x + w + GAP > width {
                (x, y, row) = (GAP, y + row + GAP, 0);
            }
            places.push((part, [x, y]));
            x += w + GAP;
            row = row.max(h);
        }
        (places, [width, y + row + GAP])
    }
}
