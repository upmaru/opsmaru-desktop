//! What is normal for an agent in one project: how large one container may be,
//! from which images, and how much all containers of the project may use
//! together. The product decides what a request needs, and the card shows it.
use super::words;
use std::time::SystemTime;

pub const GIB: u64 = 1 << 30;
/// The largest number that a field takes.
const MOST: u64 = 9999;
/// The largest number of images in a normal.
const MOST_IMAGES: usize = 64;

/// The largest container that is normal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub cpus: u64,
    /// In bytes.
    pub memory: u64,
    /// In bytes.
    pub disk: u64,
}

/// All containers of a project together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub containers: u64,
    pub cpus: u64,
    /// In bytes.
    pub memory: u64,
    /// In bytes.
    pub disk: u64,
}

impl Totals {
    /// With one more container of this size.
    pub fn with(self, size: Limits) -> Self {
        Self {
            containers: self.containers.saturating_add(1),
            cpus: self.cpus.saturating_add(size.cpus),
            memory: self.memory.saturating_add(size.memory),
            disk: self.disk.saturating_add(size.disk),
        }
    }

    pub(super) fn get(&self, field: Field) -> u64 {
        match field {
            Field::Containers => self.containers,
            Field::Cpus => self.cpus,
            Field::Memory => self.memory,
            Field::Disk => self.disk,
        }
    }

    fn set(&mut self, field: Field, value: u64) {
        *match field {
            Field::Containers => &mut self.containers,
            Field::Cpus => &mut self.cpus,
            Field::Memory => &mut self.memory,
            Field::Disk => &mut self.disk,
        } = value;
    }
}

/// The image that an agent asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// Such as Debian.
    pub system: String,
    /// Such as Debian 12.
    pub release: String,
    /// The day it was made.
    pub made: SystemTime,
    /// Its fingerprint, which tells two images of the same release apart.
    pub digest: String,
}

impl Image {
    pub(super) fn fingerprint(&self) -> &str {
        self.digest.strip_prefix("sha256:").unwrap_or(&self.digest)
    }

    /// Nothing of it would be missing on the card.
    fn shows(&self) -> bool {
        words::shows_all(&self.release)
            && words::shows_all(self.fingerprint())
            && jiff::Timestamp::try_from(self.made).is_ok()
    }
}

/// What the owner approved for one agent in one project, or would approve. The
/// card shows all of it, so whoever reads it from the product has to leave out
/// a suggestion that has more than this.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Normal {
    pub each: Limits,
    /// Every image that is normal. Another one asks again.
    pub images: Vec<Image>,
    pub totals: Totals,
}

/// The four totals, in the order of their fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Field {
    Containers,
    Cpus,
    Memory,
    Disk,
}

impl Field {
    pub(super) const ALL: [Self; 4] = [Self::Containers, Self::Cpus, Self::Memory, Self::Disk];

    /// What the field counts in.
    fn unit(self) -> u64 {
        match self {
            Self::Containers | Self::Cpus => 1,
            Self::Memory | Self::Disk => GIB,
        }
    }

    /// The number that stands in the field. Rounded up, so that what is in the
    /// project still fits.
    pub(super) fn shown(self, value: u64) -> u64 {
        value.div_ceil(self.unit())
    }
}

/// Why a field cannot be used as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Problem {
    Empty,
    NotWhole,
    /// Less than the project has with the container that waits.
    Below(u64),
    Above(u64),
}

/// The normal that the second step shows. The answer is made from the same
/// values, with the totals as typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Proposal {
    offered: Normal,
    /// What the project has with the container that waits.
    needed: Totals,
}

impl Proposal {
    /// What the product suggests, with totals in whole numbers. None if it is
    /// not the smallest normal that covers the one before and this container, or
    /// if the card could not show all of it. Only its totals may be larger. The
    /// card never corrects a suggestion, because nobody suggested that.
    pub(super) fn new(
        suggested: &Normal,
        before: Option<&Normal>,
        image: &Image,
        wants: Limits,
        now: Totals,
    ) -> Option<Self> {
        let most = |of: fn(&Limits) -> u64| before.map_or(0, |b| of(&b.each)).max(of(&wants));
        let each = Limits {
            cpus: most(|limits| limits.cpus),
            memory: most(|limits| limits.memory),
            disk: most(|limits| limits.disk),
        };
        let images = &suggested.images;
        let old = before.map_or(&[][..], |before| &before.images);
        let covers = images.contains(image) && old.iter().all(|old| images.contains(old));
        let fits = images.len() <= MOST_IMAGES && images.iter().all(Image::shows);
        if suggested.each != each || !covers || !fits {
            return None;
        }
        for (i, new) in images.iter().enumerate() {
            let twice = |other: &Image| other.fingerprint() == new.fingerprint();
            if (new != image && !old.contains(new)) || images[..i].iter().any(twice) {
                return None;
            }
        }
        // The first card can cap a count for display. An approval needs
        // the exact minimum that fits the project and this container.
        let needed = Totals {
            containers: now.containers.checked_add(1)?,
            cpus: now.cpus.checked_add(wants.cpus)?,
            memory: now.memory.checked_add(wants.memory)?,
            disk: now.disk.checked_add(wants.disk)?,
        };
        let mut offered = suggested.clone();
        for field in Field::ALL {
            let total = suggested.totals.get(field);
            let least = before.map_or(0, |before| before.totals.get(field));
            if total < least.max(needed.get(field)) {
                return None;
            }
            let whole = field.shown(total).checked_mul(field.unit())?;
            offered.totals.set(field, whole);
        }
        Some(Self { offered, needed })
    }

    /// Everything that the second step shows before anybody types.
    pub(super) fn offered(&self) -> &Normal {
        &self.offered
    }

    /// The number in a field, or why it has none.
    pub(super) fn read(&self, field: Field, text: &str) -> Result<u64, Problem> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Problem::Empty);
        }
        if !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(Problem::NotWhole);
        }
        let least = field.shown(self.needed.get(field));
        // What the product suggests always fits.
        let most = MOST.max(field.shown(self.offered.totals.get(field)));
        let value = text.parse::<u64>().map_err(|_| Problem::Above(most))?;
        match value {
            _ if value < least => Err(Problem::Below(least)),
            _ if value > most => Err(Problem::Above(most)),
            _ => Ok(value.saturating_mul(field.unit())),
        }
    }

    /// The totals from all four fields, or the first that cannot be used.
    pub(super) fn totals(&self, texts: [&str; 4]) -> Result<Totals, (Field, Problem)> {
        let mut totals = Totals::default();
        for (field, text) in Field::ALL.into_iter().zip(texts) {
            let value = self.read(field, text).map_err(|why| (field, why))?;
            totals.set(field, value);
        }
        Ok(totals)
    }

    /// How many containers of the largest size fit in a project that is empty.
    pub(super) fn room(&self, totals: Totals) -> u64 {
        let each = self.offered.each;
        let fits = |total: u64, each: u64| total.checked_div(each).unwrap_or(u64::MAX);
        totals
            .containers
            .min(fits(totals.cpus, each.cpus))
            .min(fits(totals.memory, each.memory))
            .min(fits(totals.disk, each.disk))
    }

    /// The answer: what was shown, with these totals.
    pub(super) fn normal(&self, totals: Totals) -> Normal {
        Normal {
            totals,
            ..self.offered.clone()
        }
    }
}
