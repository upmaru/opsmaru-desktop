//! Location and registration of the running Macus copy, as presentation data.
//! The product supplies both facts and the inspection request. This crate
//! never probes the host, starts a helper or offers a runtime action.
use super::*;
use gpui_kit::{
    Task,
    component::{
        Icon, IconName, Sizable, alert::Alert, button::Button, description_list::DescriptionList,
        live_region::LiveRegion,
    },
};
use std::{future::Future, pin::Pin, rc::Rc};

/// Where the running copy is. Only the two Applications folders are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Location {
    System,
    Account,
    NotBundled,
    Translocated,
    ReadOnlyVolume,
    MountedVolume,
    OutsideApplications,
    Uncertain,
}

/// Why ownership of the default state cannot be established.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unavailable {
    /// The window observes another state, which cannot be inspected.
    NonDefault,
    /// The bundled helper does not support inspection.
    Incompatible,
    /// The reply was inconsistent, unsafe or contradicted this copy.
    Inconsistent,
    /// The check did not complete.
    Failed,
}

/// One inspection result. Paths are display text from the product adapter:
/// never run, link or log them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Registration {
    None,
    Current,
    Homebrew(String),
    Other(String),
    MissingBundle(String),
    Unavailable(Unavailable),
}

pub type Reply = Pin<Box<dyn Future<Output = Registration>>>;

/// Starts one read-only inspection of the selection it is bound to. Dropping
/// the reply must cancel the work.
pub type Inspect = Rc<dyn Fn() -> Reply>;

/// Product-supplied facts for the running copy. `inspect` is `None` unless
/// the observer's own selection is the default state.
#[derive(Clone)]
pub struct Installation {
    pub location: Location,
    pub inspect: Option<Inspect>,
}

impl Location {
    pub(crate) fn stable(self) -> bool {
        matches!(self, Self::System | Self::Account)
    }

    fn describe(self) -> (&'static str, &'static str) {
        const MOVE: &str = "Move Macus to the Applications folder and reopen it.";
        match self {
            Self::System => (
                "In Applications",
                "This copy is installed in /Applications.",
            ),
            Self::Account => (
                "In your Applications folder",
                "This copy is installed in the Applications folder of your home folder.",
            ),
            Self::NotBundled => ("Not running as the Macus app", MOVE),
            Self::Translocated => ("Running from a temporary copy", MOVE),
            Self::ReadOnlyVolume => ("On a read-only volume", MOVE),
            Self::MountedVolume => ("On a separately mounted volume", MOVE),
            Self::OutsideApplications => ("Outside Applications", MOVE),
            Self::Uncertain => ("Location not confirmed", MOVE),
        }
    }

    /// Shown at the top of the overview. Stable copies need no warning.
    pub(crate) fn warning(self) -> Option<&'static str> {
        Some(match self {
            Self::System | Self::Account => return None,
            Self::NotBundled => {
                "Macus is not running as an installed app. Move Macus to the Applications folder and reopen it."
            }
            Self::Translocated => {
                "macOS opened Macus from a temporary copy. Move Macus to the Applications folder and reopen it."
            }
            Self::ReadOnlyVolume => {
                "Macus is running from a read-only volume, such as a disk image. Move Macus to the Applications folder and reopen it."
            }
            Self::MountedVolume => {
                "Macus is on another volume mounted inside Applications, which can disappear. Move Macus to the Applications folder and reopen it."
            }
            Self::OutsideApplications => {
                "Macus is running from outside the Applications folder, for example from Downloads. Move Macus to the Applications folder and reopen it."
            }
            Self::Uncertain => {
                "macOS could not confirm where Macus is running from. Move Macus to the Applications folder and reopen it."
            }
        })
    }
}

impl Registration {
    fn describe(&self) -> (&'static str, &'static str) {
        match self {
            Self::None => (
                "No registered services",
                "No copy of Macus has set up its background services in the default folder.",
            ),
            Self::Current => (
                "Registered by this copy",
                "This copy set up the background services of Macus. That does not show whether Macus is running.",
            ),
            Self::Homebrew(_) => (
                "Registered by Homebrew",
                "Homebrew's Macus registered the services. Manage or remove them with Homebrew's Macus.",
            ),
            Self::Other(_) => (
                "Registered by another installation",
                "Another copy of Macus registered the services. Remove them from that copy.",
            ),
            Self::MissingBundle(_) => (
                "Registered by a missing copy",
                "A copy of Macus that was moved or deleted registered the services. Recovery is not available here.",
            ),
            Self::Unavailable(Unavailable::NonDefault) => (
                "Cannot be checked",
                "Only the default state can be checked. Ownership of this selection cannot be established.",
            ),
            Self::Unavailable(Unavailable::Incompatible) => (
                "Check unavailable",
                "The bundled helper cannot check registrations. Ownership cannot be established.",
            ),
            Self::Unavailable(Unavailable::Inconsistent) => (
                "Ownership unknown",
                "The helper's reply could not be trusted. Ownership cannot be established. Try again.",
            ),
            Self::Unavailable(Unavailable::Failed) => (
                "Check failed",
                "The check did not complete. Ownership cannot be established. Try again.",
            ),
        }
    }

    fn executable(&self) -> Option<&str> {
        match self {
            Self::Homebrew(path) | Self::Other(path) | Self::MissingBundle(path) => Some(path),
            _ => None,
        }
    }
}

/// Location, selection and registration are tracked separately. A result
/// belongs to one request of one selection.
#[derive(Default)]
pub(crate) struct Check {
    location: Option<Location>,
    inspect: Option<Inspect>,
    result: Option<Registration>,
    pending: Option<Task<()>>,
    token: u64,
}

/// What a page says about the running copy.
pub(super) struct Facts {
    pub(super) stable: bool,
    pub(super) place: &'static str,
    pub(super) guidance: &'static str,
    pub(super) state: &'static str,
    pub(super) explanation: &'static str,
    /// The one that registered the services, if it is not this copy.
    pub(super) executable: Option<String>,
    /// The owner can ask for a check.
    pub(super) offered: bool,
    pub(super) pending: bool,
}

impl Facts {
    /// For the live region.
    pub(super) fn words(&self) -> String {
        format!("Location: {}. Registration: {}.", self.place, self.state)
    }

    pub(super) fn button(&self) -> &'static str {
        match self.pending {
            true => "Checking installation",
            false => "Check installation",
        }
    }
}

impl Check {
    pub(super) fn location(&self) -> Option<Location> {
        self.location
    }

    /// None if the product said nothing about the copy.
    pub(super) fn facts(&self) -> Option<Facts> {
        let location = self.location?;
        let (place, guidance) = location.describe();
        let registration = self.registration();
        let (state, explanation) = match &registration {
            Some(r) => r.describe(),
            None if self.pending() => (
                "Checking",
                "Looking for the copy of Macus that set up its background services.",
            ),
            None => (
                "Not checked",
                "Find out which copy of Macus set up its background services on this Mac. The check only reads and changes nothing.",
            ),
        };
        let executable = registration.as_ref().and_then(Registration::executable);
        Some(Facts {
            stable: location.stable(),
            place,
            guidance,
            state,
            explanation,
            executable: executable.map(str::to_owned),
            offered: self.inspect.is_some(),
            pending: self.pending(),
        })
    }

    /// Clear the result and cancel work in flight. A reply already queued
    /// carries an old token and is ignored. A new context also forgets the
    /// request, which was bound to the previous selection.
    pub(crate) fn reset(&mut self, context: bool) {
        self.token += 1;
        self.result = None;
        self.pending = None;
        if context {
            self.inspect = None;
        }
    }

    pub(crate) fn pending(&self) -> bool {
        self.pending.is_some()
    }

    fn registration(&self) -> Option<Registration> {
        match (&self.inspect, &self.result) {
            (_, Some(result)) => Some(result.clone()),
            (None, None) => Some(Registration::Unavailable(Unavailable::NonDefault)),
            (Some(_), None) => None,
        }
    }

    /// Whether later work could consider ordinary runtime actions. This
    /// change offers none, and later actions must check again.
    #[cfg(test)]
    pub(crate) fn eligible(&self) -> bool {
        self.location.is_some_and(Location::stable)
            && self.inspect.is_some()
            && matches!(
                self.result,
                Some(Registration::None | Registration::Current)
            )
    }
}

impl Workspace {
    /// Supply the running copy's facts. Starts nothing: only the owner's
    /// explicit request runs an inspection.
    pub fn present(&mut self, installation: Installation, cx: &mut Context<Self>) {
        self.check.reset(true);
        self.check.location = Some(installation.location);
        self.check.inspect = installation.inspect;
        cx.notify();
    }

    pub(crate) fn request_check(&mut self, cx: &mut Context<Self>) {
        let check = &mut self.check;
        // Duplicate requests cannot overlap, even before the button repaints.
        if check.pending.is_some() {
            return;
        }
        let Some(inspect) = check.inspect.clone() else {
            return;
        };
        check.reset(false);
        let token = check.token;
        let reply = inspect();
        check.pending = Some(cx.spawn(async move |this, cx| {
            let registration = reply.await;
            let _ = this.update(cx, |this, cx| this.finish_check(token, registration, cx));
        }));
        cx.notify();
    }

    pub(crate) fn finish_check(
        &mut self,
        token: u64,
        registration: Registration,
        cx: &mut Context<Self>,
    ) {
        let check = &mut self.check;
        if token != check.token || check.inspect.is_none() {
            return;
        }
        if let Some(task) = check.pending.take() {
            // This runs inside the task. Let it finish rather than cancel it.
            task.detach();
        }
        check.result = Some(registration);
        cx.notify();
    }

    pub(super) fn location_warning(&self) -> Option<impl IntoElement + use<>> {
        let message = self.check.location?.warning()?;
        Some(
            div()
                .id("location-warning")
                .debug_selector(|| "location-warning".into())
                .role(Role::Group)
                .aria_label(message)
                .flex_shrink_0()
                .child(Alert::warning("location-alert", message).small()),
        )
    }

    pub(super) fn installation_section(
        &self,
        p: Palette,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let shown = self.check.facts()?;
        let label = shown.button();
        let installation::Facts {
            stable,
            place,
            guidance,
            state,
            explanation,
            executable,
            offered,
            pending,
        } = shown;
        let mut facts = DescriptionList::horizontal()
            .columns(1)
            .bordered(false)
            .label_width(px(150.))
            .item("Location", panel::fact("Location", place), 1)
            .item("Registration", panel::fact("Registration", state), 1);
        if let Some(path) = executable {
            facts = facts.item(
                "Registered executable",
                panel::fact("Registered executable", &path),
                1,
            );
        }
        let (tone, icon) = if stable {
            (p.current.text, IconName::CircleCheck)
        } else {
            (p.stale.text, IconName::TriangleAlert)
        };
        let button = offered.then(|| {
            div().debug_selector(|| "check-installation".into()).child(
                Button::new("check-installation")
                    .label(label)
                    .small()
                    .outline()
                    .loading(pending)
                    .track_focus(&self.check_focus)
                    .on_click(cx.listener(|this, _, _, cx| this.request_check(cx))),
            )
        });
        Some(
            div()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .gap(px(theme::GAP))
                .child(panel::section("App installation"))
                .child(
                    panel::group("app-installation", p).child(
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap_2()
                            .child(
                                LiveRegion::new("installation-status", self.check_voice.said())
                                    .absolute()
                                    .size_0()
                                    .overflow_hidden(),
                            )
                            // A long path wraps in the card's width.
                            .child(div().w_full().child(facts))
                            .child(
                                div()
                                    .id("location-guidance")
                                    .role(Role::Group)
                                    .aria_label(guidance)
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_color(rgb(p.secondary))
                                    .child(Icon::new(icon).small().text_color(rgb(tone)))
                                    .child(guidance),
                            )
                            .child(
                                div()
                                    .id("registration-guidance")
                                    .role(Role::Group)
                                    .aria_label(explanation)
                                    .text_color(rgb(p.secondary))
                                    .child(explanation),
                            )
                            .children(button),
                    ),
                ),
        )
    }
}

#[cfg(test)]
#[path = "installation_tests.rs"]
mod tests;
