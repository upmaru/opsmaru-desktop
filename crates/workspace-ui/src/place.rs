//! Where the owner can go in the window of Macus. An instance is inside its
//! project, and [`crate::ready::Ready`] lies over the place that is open.
use observation::Page;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Now,
    Map,
    History,
    /// The project with this name.
    Project(String),
}

impl Place {
    /// What adapters know of it.
    pub(super) fn page(&self) -> Page {
        match self {
            Self::Now => Page::Now,
            Self::Map => Page::Map,
            Self::History => Page::History,
            Self::Project(_) => Page::Instances,
        }
    }
}
