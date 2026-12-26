//! Which drawing goes where. No pixels and no text layout.
use super::{
    Kind, State,
    parts::{AGENTS, Look, Part, Pose, RING, SETUP_RING, Shape, Sheet, Slot, project},
    view::Step,
};

/// A drawing with its origin on screen, in units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placed {
    pub sheet: Sheet,
    pub part: Part,
    pub at: [f32; 2],
    /// Next to the size it was drawn for.
    pub size: f32,
}

/// From back to front.
#[derive(Debug, Default)]
pub(super) struct Plan(pub Vec<Placed>);

/// The middle of the gate, on the ring.
const GATE: [f32; 2] = [0., (RING[0] + RING[1]) / 2.];
const SETUP_GATE: [f32; 2] = [0., (SETUP_RING[0] + SETUP_RING[1]) / 2.];
/// The places in the ring of setup.
const SPOTS: [[f32; 2]; 3] = [[-120., -20.], [10., -130.], [130., 0.]];
/// The orb's middle above the ground.
const ORB: f32 = -42.;
/// The orb of setup is larger, and stands higher.
const SETUP_ORB: [f32; 2] = [-61.4, 196.6 / 184.];

impl Plan {
    fn put(&mut self, sheet: Sheet, part: Part, at: [f32; 2]) {
        self.0.push(Placed {
            sheet,
            part,
            at,
            size: 1.,
        });
    }

    /// An instance in its place.
    fn object(&mut self, kind: Kind, state: State, past: bool, at: [f32; 2]) {
        let sheet = if past { Sheet::Past } else { Sheet::Parts };
        self.put(sheet, Part::Plinth, at);
        let shape = match kind {
            Kind::Container => Shape::Container,
            Kind::Machine => Shape::Machine,
            Kind::Other => return,
        };
        let look = match state {
            State::Other => return,
            State::Stopped => Look::Stopped,
            State::Creating => Look::Creating,
            State::Running => Look::Running,
            // These differ by their color, which gray has not.
            State::Working | State::Unconfirmed if past => Look::Running,
            State::Working => Look::Working,
            State::Unconfirmed => Look::Unconfirmed,
        };
        self.put(sheet, Part::Instance(shape, look), at);
    }

    /// The ring with these instances inside and so many agents at the gate.
    pub fn scene(taken: &[(Slot, Kind, State)], agents: usize, pose: Pose, past: bool) -> Self {
        let mut plan = Self::default();
        let [ring, parts, orb] = match past {
            true => [Sheet::Past; 3],
            false => [Sheet::Ring, Sheet::Parts, Sheet::Orb],
        };
        let agents = agents.min(AGENTS.len());
        plan.put(ring, Part::RingShadow, [0.; 2]);
        for i in 0..agents {
            plan.put(parts, Part::AgentRoad(i), [0.; 2]);
        }
        plan.put(ring, Part::RingBack, [0.; 2]);
        plan.put(parts, Part::GateRoad, [0.; 2]);
        for (slot, ..) in taken {
            plan.put(parts, Part::SlotRoad(*slot), [0.; 2]);
        }
        let stand = |plan: &mut Self, front: bool| {
            for (slot, kind, state) in taken {
                if (*slot == Slot::FrontRight) == front {
                    let [x, y] = slot.at();
                    plan.object(*kind, *state, past, project(x, y, 0.));
                }
            }
        };
        stand(&mut plan, false);
        plan.put(parts, Part::CorePlinth, [0.; 2]);
        let pose = if past { Pose::Rest } else { pose };
        plan.put(orb, Part::Orb(pose), [0., ORB]);
        stand(&mut plan, true);
        plan.put(ring, Part::RingFront, [0.; 2]);
        plan.put(parts, Part::Gate, project(GATE[0], GATE[1], 0.));
        for [x, y] in &AGENTS[..agents] {
            let at = project(*x, *y, 0.);
            plan.put(parts, Part::Plinth, at);
            plan.put(parts, Part::Laptop, at);
        }
        plan
    }

    pub fn setup(step: Step) -> Self {
        let mut plan = Self::default();
        let mut put = |part, [x, y]: [f32; 2]| plan.put(Sheet::Setup, part, project(x, y, 0.));
        put(Part::SetupShadow, [0.; 2]);
        put(Part::SetupBack, [0.; 2]);
        if step != Step::Welcome {
            put(Part::SetupGrid, [0.; 2]);
        }
        for spot in SPOTS {
            match step {
                Step::Welcome => {}
                Step::SettingUp => put(Part::SetupOutline, spot),
                Step::Ready => put(Part::SetupPlinth, spot),
            }
        }
        put(Part::SetupCore, [0.; 2]);
        let pose = match step {
            Step::Welcome => Pose::Rest,
            Step::SettingUp => Pose::Think,
            Step::Ready => Pose::Awake,
        };
        plan.0.push(Placed {
            sheet: Sheet::Orb,
            part: Part::Orb(pose),
            at: [0., SETUP_ORB[0]],
            size: SETUP_ORB[1],
        });
        plan.put(Sheet::Setup, Part::SetupFront, [0.; 2]);
        if step == Step::Ready {
            let [x, y] = SETUP_GATE;
            plan.put(Sheet::Setup, Part::SetupGate, project(x, y, 0.));
        }
        plan
    }

    pub fn tile(kind: Kind, state: State, past: bool) -> Self {
        let mut plan = Self::default();
        plan.object(kind, state, past, [0.; 2]);
        plan
    }

    /// The files it needs.
    pub fn sheets(&self) -> Vec<Sheet> {
        let needs = |sheet: &Sheet| self.0.iter().any(|placed| placed.sheet == *sheet);
        Sheet::ALL.into_iter().filter(needs).collect()
    }
}
