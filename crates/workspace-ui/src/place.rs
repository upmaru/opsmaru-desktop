//! Where the owner can go in the window of Macus. An instance is inside its
//! project, and the form for a new one on the page of `default`.
//! [`crate::ready::Ready`] lies over the place that is open.
use observation::{Instance, Page};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Now,
    Map,
    History,
    /// The project with this name.
    Project(String),
    /// Its project, with this instance selected and its details beside the
    /// others. Once it shows, the place is that project.
    Details(Arc<Instance>),
    /// This instance, on the page of its project.
    Instance(Arc<Instance>),
    /// The form for a new instance.
    NewInstance,
}

impl Place {
    /// What adapters know of it.
    pub(super) fn page(&self) -> Page {
        match self {
            Self::Now => Page::Now,
            Self::Map => Page::Map,
            Self::History => Page::History,
            Self::Project(_) | Self::Details(_) | Self::Instance(_) | Self::NewInstance => {
                Page::Instances
            }
        }
    }
}
