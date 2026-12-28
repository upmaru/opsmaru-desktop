//! The drawings of the approved design: the ring with its instances and
//! agents, the ring of setup, and the small picture of one instance.
//!
//! A drawing shows what it is given and nothing else. It never moves by itself,
//! and a page gives every fact in it as text too. Now shows the ring.
mod images;
mod parts;
mod plan;
mod view;

use gpui_kit::SharedString;
#[cfg(test)]
pub(crate) use images::Damaged;
pub(crate) use images::FILES;
use observation::InstanceKey;
pub use parts::Pose;
use parts::Slot;
pub use view::{Item, Scene, Setup, Spots, Step, TILE, Tile};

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
        let runs = |i: &Instance| matches!(i.state, State::Running | State::Working);
        let all = instances.iter();
        self.follow(all.map(|i| (i.key.0.as_str(), i.key.1.as_str(), runs(i))));
    }

    /// The same from the project and the name of each, and whether it runs. A
    /// list can have thousands, and only five are kept.
    pub(crate) fn follow<'a>(
        &mut self,
        all: impl Iterator<Item = (&'a str, &'a str, bool)> + Clone,
    ) {
        for place in &mut self.0 {
            place.take_if(|key| !all.clone().any(|(p, n, _)| key.0 == p && key.1 == n));
        }
        for first in [true, false] {
            for (project, name, _) in all.clone().filter(|(.., runs)| *runs == first) {
                if self.has(project, name) {
                    continue;
                }
                let Some(free) = self.0.iter_mut().find(|place| place.is_none()) else {
                    return;
                };
                *free = Some((project.into(), name.into()));
            }
        }
    }

    pub(crate) fn has(&self, project: &str, name: &str) -> bool {
        let mut taken = self.0.iter().flatten();
        taken.any(|key| key.0 == project && key.1 == name)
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
