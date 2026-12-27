//! The colors and icons of a connection.
use crate::tests::observe;
use gpui_kit::TestAppContext;
use observation::{Event, Health, Observation, PROTOCOL, Product, Snapshot};

/// `tests/status.rs` replays the states on screen. This covers every connection
/// where no renderer can draw text and icons.
#[gpui_kit::test]
fn each_connection_takes_one_color_and_icon(cx: &mut TestAppContext) {
    use crate::panel::{Status, Tone};
    use crate::theme::Material;
    use gpui_kit::{assets::IconName, component::ThemeMode};
    use observation::Connection;
    cx.update(crate::initialize);
    let mut connecting = Observation::new(Product::Macus, "Test installation");
    connecting.begin();
    let mut live = Observation::new(Product::Macus, "Test installation");
    let generation = live.begin();
    live.apply(
        &generation,
        Event::Authenticated(Snapshot {
            principal: "owner".into(),
            target: "Host A".into(),
            protocol: PROTOCOL,
            health: Health::Ready,
            access_history: false,
        }),
    );
    let mut lost = live.clone();
    lost.apply(&generation, Event::Offline);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        cx.update(|cx| crate::theme::apply(cx, mode, None));
        let p = cx.update(|cx| crate::theme::palette(cx));
        let neutral = Tone {
            text: p.secondary,
            fill: p.sidebar,
            border: p.divider,
        };
        for (obs, connection, tone, icon) in [
            (
                live.clone(),
                Connection::Live,
                p.current.into(),
                IconName::CircleCheck,
            ),
            (
                connecting.clone(),
                Connection::Connecting,
                p.live.into(),
                IconName::Info,
            ),
            (
                lost.clone(),
                Connection::Stale,
                p.stale.into(),
                IconName::ClockAlert,
            ),
            (
                observe(Event::Offline),
                Connection::Offline,
                p.denied.into(),
                IconName::CircleX,
            ),
            (
                observe(Event::Denied),
                Connection::Denied,
                p.denied.into(),
                IconName::CircleX,
            ),
            (
                observe(Event::Incompatible),
                Connection::Incompatible,
                p.denied.into(),
                IconName::CircleX,
            ),
            (
                observe(Event::Outdated),
                Connection::Outdated,
                p.denied.into(),
                IconName::CircleX,
            ),
            (
                observe(Event::Missing),
                Connection::Missing,
                neutral,
                IconName::Info,
            ),
            (
                Observation::new(Product::Macus, "Default"),
                Connection::Unsupported,
                neutral,
                IconName::Info,
            ),
        ] {
            assert_eq!(obs.connection(), connection);
            let status = Status::new(&obs, p);
            assert_eq!(
                (status.tone, status.icon),
                (tone, icon),
                "{connection:?} {mode:?}"
            );
            // The icon beside the device. `muted` can fall below 3:1 on glass.
            for material in [Material::Solid, Material::Frosted] {
                cx.update(|cx| cx.set_global(material));
                let bar = cx.update(|cx| crate::theme::sidebar(cx));
                let expected = match (tone == neutral, material) {
                    (true, Material::Frosted) => p.text,
                    _ => tone.text,
                };
                assert_eq!(
                    status.tone.on_sidebar(p, &bar),
                    expected,
                    "{connection:?} {mode:?} {material:?}"
                );
            }
        }
    }
}
