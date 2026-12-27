//! What Now says. The connection, the reason for its end and the health become
//! one situation with one set of words. Nothing here claims more than the
//! service has reported or this client has established.
use crate::{
    Workspace,
    panel::{Tone, group, section},
    theme::{self, Palette},
};
use gpui_kit::{
    Context, FontWeight, Role, Task,
    assets::IconName,
    component::{Sizable, alert::Alert},
    div,
    prelude::*,
    px, rgb,
};
use jiff::{ZonedDateTime, civil::Date, tz::TimeZone};
use observation::{Connection, Health, Observation, Page, Product, Reason, Snapshot, Stale};
use std::{
    borrow::Cow,
    rc::Rc,
    time::{Duration, SystemTime},
};

/// A page that Omacus lists after Now. A new one needs a change of its own,
/// with its empty, stale and denied states.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub(super) page: Page,
    /// Whether the verified service says that it supports the page's data.
    pub(super) supported: fn(&Snapshot) -> bool,
}

/// None yet. The service reports its status and nothing else.
const PLACES: &[Place] = &[];

/// A recheck that ends as it began within this time is not announced.
const RECHECK: Duration = Duration::from_secs(1);

/// What Now keeps besides the observation.
pub(super) struct Now {
    pub(super) places: &'static [Place],
    pub(super) clock: Rc<dyn Fn() -> ZonedDateTime>,
    /// The last announcement and what it was about.
    said: String,
    about: Option<(Situation, Option<Page>)>,
    recheck: Option<Task<()>>,
    /// The day for which a time of loss is worded, while one is shown.
    day: Option<(Date, Task<()>)>,
}

impl Default for Now {
    fn default() -> Self {
        Self {
            places: PLACES,
            clock: Rc::new(ZonedDateTime::now),
            said: String::new(),
            about: None,
            recheck: None,
            day: None,
        }
    }
}

impl Now {
    /// Now, then each place whose data the verified service supports and this
    /// build reads. The snapshot outlives a lost connection but not a denied
    /// or replaced service, and so does the place.
    pub(super) fn pages(&self, obs: &Observation, adapter: bool) -> Vec<Page> {
        let supported = |place: &&Place| adapter && obs.snapshot().is_some_and(place.supported);
        let places = self.places.iter().filter(supported).map(|place| place.page);
        [Page::Now].into_iter().chain(places).collect()
    }

    /// The text of the live region, which speaks whenever it changes.
    pub(super) fn said(&self) -> String {
        self.said.clone()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Situation {
    Ready,
    Starting,
    Failed,
    Connecting,
    /// The client ended the connection itself and looks again.
    Checking,
    /// The last status is retained since this time.
    Lost(SystemTime),
    NotRunning,
    NoResponse,
    NotSetUp,
    NotOwner,
    NotVerified,
    Version,
    Unreadable,
    /// This build has no adapter, or it could not start.
    Unchecked,
}

impl Situation {
    pub(super) fn of(obs: &Observation) -> Self {
        let ended = |reason| match reason {
            Reason::NotRunning => Self::NotRunning,
            Reason::NoResponse => Self::NoResponse,
            Reason::NotOwner => Self::NotOwner,
            Reason::NotVerified => Self::NotVerified,
            Reason::Version => Self::Version,
            Reason::Reply => Self::Unreadable,
        };
        let health = obs.snapshot().map(|s| s.health);
        match obs.connection() {
            // The Omacus contract has no stopped health.
            Connection::Live | Connection::Stale if health == Some(Health::Stopped) => {
                Self::Unreadable
            }
            Connection::Live => match health {
                Some(Health::Ready) => Self::Ready,
                Some(Health::Starting) => Self::Starting,
                Some(Health::Failed) => Self::Failed,
                Some(Health::Stopped) | None => Self::Unreadable,
            },
            Connection::Connecting => Self::Connecting,
            Connection::Stale => match obs.stale() {
                Some(Stale::Lost(at)) => Self::Lost(at),
                Some(Stale::Rechecking) | None => Self::Checking,
            },
            // Without a reason, say the one that claims least.
            Connection::Offline => obs.reason().map_or(Self::NoResponse, ended),
            Connection::Denied => obs.reason().map_or(Self::NotVerified, ended),
            Connection::Incompatible => obs.reason().map_or(Self::Unreadable, ended),
            // Nor can it report an outdated version.
            Connection::Outdated => Self::Unreadable,
            Connection::Missing => Self::NotSetUp,
            Connection::Unsupported => Self::Unchecked,
        }
    }

    /// Names Omacus, so that it also works when announced alone.
    pub(super) fn heading(self) -> &'static str {
        match self {
            Self::Ready => "Omacus is ready",
            Self::Starting => "Omacus is starting",
            Self::Failed => "Omacus can't reach ExOS",
            Self::Connecting => "Connecting to Omacus",
            Self::Checking => "Checking Omacus again",
            Self::Lost(_) => "Omacus isn't answering",
            Self::NotRunning => "Omacus isn't running",
            Self::NoResponse => "Omacus isn't responding",
            Self::NotSetUp => "Omacus isn't set up",
            Self::NotOwner => "No access to Omacus",
            Self::NotVerified => "Omacus can't be verified",
            Self::Version => "Omacus and this app don't match",
            Self::Unreadable => "Omacus sent an unreadable reply",
            Self::Unchecked => "This build can't connect to Omacus",
        }
    }

    /// `now` gives the time zone, and the day on which a time needs no date.
    pub(super) fn sentence(self, now: &ZonedDateTime) -> Cow<'static, str> {
        match self {
            Self::Ready => "The service can reach ExOS.",
            Self::Starting => "The service is running but hasn't finished checking ExOS.",
            Self::Failed => {
                "The service is running but can't serve requests. Its log has the reason."
            }
            Self::Connecting => "Nothing has been verified yet.",
            Self::Checking => "This is the last known status.",
            Self::Lost(at) => {
                return format!(
                    "The connection was lost{}. This is the last known status, and the app keeps trying.",
                    when(at, now)
                )
                .into();
            }
            Self::NotRunning => {
                "Nothing is listening on this computer. This app keeps checking."
            }
            Self::NoResponse => "The service didn't answer in time. This app keeps trying.",
            Self::NotSetUp => {
                "This computer has no Omacus service. Set it up first, then this app connects."
            }
            Self::NotOwner => "This account isn't its owner.",
            Self::NotVerified => {
                "Another program may be answering in its place. Nothing was read from it."
            }
            Self::Version => "They use different versions of the connection. Update both.",
            Self::Unreadable => "Nothing from it is shown. Check for updates.",
            Self::Unchecked => "Nothing on this computer has been checked.",
        }
        .into()
    }

    /// The state of this computer in the sidebar.
    pub(super) fn word(self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::Starting => "Starting",
            Self::Failed => "Failed",
            Self::Connecting | Self::Checking => "Connecting",
            Self::Lost(_) => "Not answering",
            Self::NotRunning | Self::NoResponse => "Offline",
            Self::NotSetUp => "Not set up",
            Self::NotOwner => "No access",
            Self::NotVerified => "Not verified",
            Self::Version | Self::Unreadable => "Incompatible",
            Self::Unchecked => "Not checked",
        }
    }

    /// One color and icon for the connection and the health together.
    pub(super) fn look(self, p: Palette) -> (Tone, IconName) {
        match self {
            Self::Ready => (p.current.into(), IconName::CircleCheck),
            Self::Starting | Self::Connecting | Self::Checking => (p.live.into(), IconName::Info),
            Self::Lost(_) => (p.stale.into(), IconName::ClockAlert),
            Self::NotSetUp | Self::Unchecked => (Tone::neutral(p), IconName::Info),
            Self::Failed
            | Self::NotRunning
            | Self::NoResponse
            | Self::NotOwner
            | Self::NotVerified
            | Self::Version
            | Self::Unreadable => (p.denied.into(), IconName::CircleX),
        }
    }

    /// What the service has reported and may be shown. Last known facts stand
    /// under a heading that says so.
    fn facts(self, obs: &Observation) -> Option<Facts> {
        let snapshot = obs.snapshot()?;
        let status = match self {
            Self::Ready | Self::Starting | Self::Failed => None,
            Self::Checking | Self::Lost(_) => Some(match snapshot.health {
                Health::Ready => Self::Ready.word(),
                Health::Starting => Self::Starting.word(),
                Health::Failed | Health::Stopped => Self::Failed.word(),
            }),
            Self::Connecting
            | Self::NotRunning
            | Self::NoResponse
            | Self::NotSetUp
            | Self::NotOwner
            | Self::NotVerified
            | Self::Version
            | Self::Unreadable
            | Self::Unchecked => return None,
        };
        Some(Facts {
            host: snapshot.target.clone(),
            last_known: status,
        })
    }
}

struct Facts {
    host: String,
    /// The status, if it is no longer current.
    last_known: Option<&'static str>,
}

impl Workspace {
    /// Runs before each frame of Omacus. Decides what is worth announcing, and
    /// keeps the day of a lost connection right in a window that stays open.
    pub(super) fn follow_now(&mut self, cx: &mut Context<Self>) {
        if self.observation.product() != Product::Omacus {
            return;
        }
        let situation = Situation::of(&self.observation);
        self.follow_day(situation, cx);
        let removed = self.removed;
        let now = &mut self.now;
        if let Some((about, explained)) = &mut now.about
            && *about == situation
            && (removed.is_none() || *explained == removed)
        {
            // Taking an explanation away is not worth a word either. Do not
            // leave it behind for a screen reader to find.
            if *explained != removed {
                *explained = None;
                now.said.clear();
            }
            now.recheck = None;
        } else if !self.visible {
            // The client looks again only once the window is back.
            now.recheck = None;
        } else if situation == Situation::Checking && now.about.is_some() {
            if now.recheck.is_none() {
                now.recheck = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(RECHECK).await;
                    let _ = this.update(cx, |this, cx| {
                        this.say();
                        cx.notify();
                    });
                }));
            }
        } else {
            now.recheck = None;
            self.say();
        }
    }

    fn say(&mut self) {
        let situation = Situation::of(&self.observation);
        let sentence = situation.sentence(&(self.now.clock)());
        let mut text = format!("{}. {sentence}", situation.heading());
        if let Some(removal) = self.removal() {
            text = format!("{text} {removal}");
        }
        self.now.said = text;
        self.now.about = Some((situation, self.removed));
    }

    /// Draw again when the day ends, so that the time of loss gets its date.
    /// Look every minute, because a computer that sleeps stops the timer.
    fn follow_day(&mut self, situation: Situation, cx: &mut Context<Self>) {
        if !matches!(situation, Situation::Lost(_)) {
            self.now.day = None;
            return;
        }
        let today = (self.now.clock)().date();
        if self.now.day.as_ref().is_some_and(|(day, _)| *day == today) {
            return;
        }
        let task = cx.spawn(async move |this, cx| {
            loop {
                let Ok(second) = this.read_with(cx, |this, _| (this.now.clock)().second()) else {
                    return;
                };
                let rest = Duration::from_secs(60 - second.clamp(0, 59) as u64);
                cx.background_executor().timer(rest).await;
                let over = this.update(cx, |this, cx| {
                    let over = (this.now.clock)().date() != today;
                    if over {
                        cx.notify();
                    }
                    over
                });
                if over.unwrap_or(true) {
                    return;
                }
            }
        });
        self.now.day = Some((today, task));
    }

    pub(super) fn now_panel(&self, p: Palette) -> impl IntoElement + use<> {
        let situation = Situation::of(&self.observation);
        let sentence = situation.sentence(&(self.now.clock)()).into_owned();
        let page = div()
            .id("workspace-panel")
            .debug_selector(|| "now".into())
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(theme::GUTTER))
            .pb(px(theme::GUTTER))
            .gap(px(theme::GAP))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .gap_1()
                    .child(
                        div()
                            .id("situation")
                            .debug_selector(|| "situation".into())
                            .role(Role::Heading)
                            .aria_level(1)
                            .aria_label(situation.heading())
                            .text_size(px(theme::TITLE))
                            .line_height(px(26.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(situation.heading()),
                    )
                    .child(
                        div()
                            .id("explanation")
                            .debug_selector(|| "explanation".into())
                            .role(Role::Paragraph)
                            .aria_label(sentence.clone())
                            .text_color(rgb(p.secondary))
                            .child(sentence),
                    ),
            )
            .when_some(self.removal(), |s, message| {
                s.child(Alert::info("removed", message).small())
            });
        let Some(facts) = situation.facts(&self.observation) else {
            return page;
        };
        // The label stands above its value, which can then wrap in the whole
        // width, however narrow the window.
        let fact = |label: &'static str, value: String| {
            div()
                .id(label)
                .debug_selector(|| label.to_owned())
                .role(Role::Group)
                .aria_label(format!("{label}: {value}"))
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(theme::SMALL))
                        .text_color(rgb(p.secondary))
                        .child(label),
                )
                .child(div().min_w_0().whitespace_normal().child(value))
        };
        let card = div()
            .flex()
            .flex_col()
            .gap(px(theme::GAP))
            .child(fact("ExOS host", facts.host))
            .when_some(facts.last_known, |card, status| {
                card.child(fact("Status", status.into()))
            });
        page.when(facts.last_known.is_some(), |page| {
            page.child(section("Last known"))
        })
        .child(group("facts", p).child(card))
    }
}

/// " at 14:02", with the date if it was on another day. Empty for a clock that
/// is set outside the calendar.
pub(super) fn when(at: SystemTime, now: &ZonedDateTime) -> String {
    let zone: TimeZone = now.time_zone().clone();
    let Ok(at) = jiff::Timestamp::try_from(at) else {
        return String::new();
    };
    let at = at.to_zoned_datetime(zone);
    if at.date() == now.date() {
        at.strftime(" at %H:%M").to_string()
    } else {
        at.strftime(" on %-d %B %Y at %H:%M").to_string()
    }
}

#[cfg(test)]
#[path = "omacus_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "omacus_view_tests.rs"]
mod view_tests;
