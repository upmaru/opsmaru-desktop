//! The drawings of the approved design: the ring with its instances and
//! agents, the ring of setup, and the small picture of one instance.
//!
//! A drawing shows what it is given and nothing else. It never moves by itself,
//! and a page gives every fact in it as text too. No page uses it yet.
mod images;
mod parts;
mod plan;
mod view;

use gpui_kit::SharedString;
pub(crate) use images::FILES;
use observation::InstanceKey;
pub use parts::Pose;
use parts::Slot;
pub use view::{Scene, Setup, Step, TILE, Tile};

/// What an instance is, by its type in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Container,
    Machine,
    /// A type without a drawing. Its place stays empty.
    Other,
}

impl Kind {
    /// From the type as Incus names it.
    pub fn of(kind: &str) -> Self {
        match kind {
            "container" => Self::Container,
            "virtual-machine" => Self::Machine,
            _ => Self::Other,
        }
    }
}

/// What an instance does. The page decides this from what it knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Running,
    /// Someone works in it. Nothing in a list says so.
    Working,
    Stopped,
    Creating,
    /// Its last action was sent and never confirmed.
    Unconfirmed,
    /// A status without a drawing. Its place stays empty.
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    pub key: InstanceKey,
    pub kind: Kind,
    pub state: State,
    /// The state in the page's own words, below the name.
    pub note: SharedString,
}

/// An agent that has access.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    pub name: SharedString,
    /// What it may do, below the name.
    pub note: SharedString,
}

/// The order in which the places are given, as in the approved design.
const ORDER: [Slot; Slot::ALL.len()] = [
    Slot::Left,
    Slot::BackLeft,
    Slot::BackRight,
    Slot::Right,
    Slot::FrontRight,
];

/// Which instance has which of the five places in the ring. A page keeps this
/// while it is open, so that nothing jumps when the list changes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places([Option<InstanceKey>; ORDER.len()]);

impl Places {
    /// Call it with each new list. An instance keeps its place until the list
    /// no longer has it. Running ones get a free place first, then the order
    /// of the list decides.
    pub fn update(&mut self, instances: &[Instance]) {
        for place in &mut self.0 {
            place.take_if(|key| !instances.iter().any(|i| i.key == *key));
        }
        let runs = |i: &&Instance| matches!(i.state, State::Running | State::Working);
        let (running, others): (Vec<_>, Vec<_>) = instances.iter().partition(runs);
        for instance in running.into_iter().chain(others) {
            if self.0.iter().flatten().any(|key| *key == instance.key) {
                continue;
            }
            let Some(free) = self.0.iter_mut().find(|place| place.is_none()) else {
                return;
            };
            *free = Some(instance.key.clone());
        }
    }

    /// The places that are taken, from back to front, each with its instance.
    fn taken<'a>(&self, instances: &'a [Instance]) -> Vec<(Slot, &'a Instance)> {
        let place = |slot| {
            let at = ORDER.iter().position(|other| *other == slot)?;
            let key = self.0[at].as_ref()?;
            Some((slot, instances.iter().find(|i| i.key == *key)?))
        };
        Slot::ALL.into_iter().filter_map(place).collect()
    }
}

#[cfg(test)]
#[path = "scene_tests.rs"]
mod tests;
