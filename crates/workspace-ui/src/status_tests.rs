use super::{Meaning, State};
use crate::{
    icons,
    panel::Tone,
    theme::{self, Material, palette},
};
use gpui_kit::{TestAppContext, component::ThemeMode};
use observation::{Connection, Event, Health, Observation, PROTOCOL, Product, Reason, Snapshot};

const HEALTHS: [Health; 4] = [
    Health::Ready,
    Health::Starting,
    Health::Stopped,
    Health::Failed,
];

fn live(health: Health) -> Event {
    Event::Authenticated(Snapshot {
        principal: "owner".into(),
        target: "Host A".into(),
        protocol: PROTOCOL,
        health,
        access_history: false,
    })
}

/// Macus after these attempts, one after the other.
fn after(events: impl IntoIterator<Item = Event>) -> Observation {
    let mut obs = Observation::new(Product::Macus, "Test installation");
    for event in events {
        let generation = obs.begin();
        assert!(obs.apply(&generation, event));
    }
    obs
}

/// An attempt that ends without an answer, for each reason an adapter gives.
fn silent() -> [Event; 3] {
    [
        Event::Offline,
        Event::Ended(Reason::NoResponse),
        Event::Ended(Reason::NotRunning),
    ]
}

/// What each state says and means, as the plan has it.
const TABLE: [(State, &str, &str, Meaning); 12] = [
    (
        State::Connecting,
        "Connecting",
        "Looking for Macus",
        Meaning::Progress,
    ),
    (State::Ready, "Ready", "Macus is ready", Meaning::Healthy),
    (
        State::Starting,
        "Starting",
        "Macus is starting",
        Meaning::Progress,
    ),
    (
        State::Stopped,
        "Stopped",
        "Macus is stopped",
        Meaning::Neutral,
    ),
    (
        State::Failed,
        "Failed",
        "Macus has a problem",
        Meaning::Failed,
    ),
    (
        State::Lost,
        "Not answering",
        "Macus isn't answering",
        Meaning::Stale,
    ),
    (
        State::Offline,
        "Not answering",
        "Macus isn't answering",
        Meaning::Failed,
    ),
    (
        State::NotSetUp,
        "Not set up",
        "Macus isn't set up here",
        Meaning::Neutral,
    ),
    (
        State::NoAccess,
        "No access",
        "Macus refused access",
        Meaning::Failed,
    ),
    (
        State::WrongVersion,
        "Wrong version",
        "This app can't read this version of Macus",
        Meaning::Failed,
    ),
    (
        State::UpdateNeeded,
        "Update needed",
        "Macus needs an update",
        Meaning::Failed,
    ),
    (
        State::NotAvailable,
        "Not available",
        "This build can't look for Macus",
        Meaning::Neutral,
    ),
];

#[test]
fn each_state_has_the_words_and_the_meaning_of_the_plan() {
    for (state, word, heading, meaning) in TABLE {
        assert_eq!(state.word(), word, "{state:?}");
        assert_eq!(state.heading(), heading, "{state:?}");
        assert_eq!(state.meaning(), meaning, "{state:?}");
    }
}

/// Every connection, with nothing known before and with every health known.
#[test]
fn every_connection_and_health_gives_one_state() {
    // The health counts only while the connection is live.
    for (health, state) in
        HEALTHS
            .into_iter()
            .zip([State::Ready, State::Starting, State::Stopped, State::Failed])
    {
        let obs = after([live(health)]);
        assert_eq!(obs.connection(), Connection::Live);
        assert_eq!(State::of(&obs), state);
    }

    let ends = |known: Option<Health>| {
        let what = move |event| {
            let obs = after(known.map(live).into_iter().chain([event]));
            (State::of(&obs), obs.connection())
        };
        for event in silent() {
            let lost = known.is_some();
            let (state, connection) = match lost {
                true => (State::Lost, Connection::Stale),
                false => (State::Offline, Connection::Offline),
            };
            assert_eq!(what(event), (state, connection), "{known:?}");
        }
        for (event, state, connection) in [
            (Event::Missing, State::NotSetUp, Connection::Missing),
            (Event::Denied, State::NoAccess, Connection::Denied),
            (
                Event::Incompatible,
                State::WrongVersion,
                Connection::Incompatible,
            ),
            (Event::Outdated, State::UpdateNeeded, Connection::Outdated),
        ] {
            assert_eq!(what(event), (state, connection), "{known:?}");
        }
    };
    ends(None);
    HEALTHS.into_iter().for_each(|health| ends(Some(health)));

    let mut obs = Observation::new(Product::Macus, "Test installation");
    assert_eq!(obs.connection(), Connection::Unsupported);
    assert_eq!(State::of(&obs), State::NotAvailable);
    obs.begin();
    assert_eq!(obs.connection(), Connection::Connecting);
    assert_eq!(State::of(&obs), State::Connecting);
}

/// The app ended the connection itself, for example with the window hidden.
/// That is no failure, until the next attempt fails.
#[test]
fn looking_again_is_connecting_until_an_attempt_fails() {
    for health in HEALTHS {
        let mut obs = after([live(health), Event::Rechecking]);
        assert_eq!(obs.connection(), Connection::Stale);
        assert_eq!(State::of(&obs), State::Connecting);
        // Nor does the next attempt change it before it ends.
        let generation = obs.begin();
        assert_eq!(State::of(&obs), State::Connecting);
        assert!(obs.apply(&generation, Event::Offline));
        assert_eq!(State::of(&obs), State::Lost);
        // Another one that fails is no news.
        let generation = obs.begin();
        assert_eq!(State::of(&obs), State::Lost);
        assert!(obs.apply(&generation, Event::Offline));
        assert_eq!(State::of(&obs), State::Lost);
        let generation = obs.begin();
        assert!(obs.apply(&generation, live(Health::Ready)));
        assert_eq!(State::of(&obs), State::Ready);
    }
}

/// The color never stands alone: each meaning has its own icon, and every pair
/// reads in both appearances, also with increased contrast.
#[gpui_kit::test]
fn each_meaning_has_its_own_icon_and_a_color_that_reads(cx: &mut TestAppContext) {
    cx.update(crate::initialize);
    let icon = |m: Meaning| format!("{:?}", m.icon());
    let all: std::collections::BTreeSet<_> = Meaning::ALL.map(icon).into();
    assert_eq!(all.len(), Meaning::ALL.len());
    assert_eq!(icon(Meaning::Healthy), format!("{:?}", icons::DONE));
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        for material in [Material::Solid, Material::Contrast] {
            cx.update(|cx| {
                cx.set_global(material);
                theme::apply(cx, mode, None);
                let p = palette(cx);
                for (meaning, tone) in [
                    (Meaning::Healthy, Tone::from(p.current)),
                    (Meaning::Progress, p.live.into()),
                    (Meaning::Stale, p.stale.into()),
                    (Meaning::Failed, p.denied.into()),
                    (Meaning::Neutral, Tone::neutral(p)),
                ] {
                    let drawn = meaning.tone(p);
                    assert_eq!(drawn, tone, "{meaning:?}");
                    // The label on its own fill, and the icon of a notice.
                    for below in [drawn.fill, p.canvas, p.surface] {
                        let ratio = theme::contrast(drawn.text, below);
                        assert!(ratio >= 4.5, "{meaning:?} on {below:06x}: {ratio}");
                    }
                }
            });
        }
    }
}
