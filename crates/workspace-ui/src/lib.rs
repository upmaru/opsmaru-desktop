//! Shared presentation. Only the caller supplies observations.
mod access;
mod actions;
mod appearance;
pub use appearance::{Choice, Desktop, WindowLayout};
pub mod assets;
mod card;
mod connect;
mod cover;
mod creation;
mod find;
pub mod fonts;
mod history;
pub mod icons;
mod installation;
mod instance;
mod instances;
pub mod map;
mod mark;
pub use installation::{Inspect, Installation, Location, Registration, Reply, Unavailable};
mod navigation;
mod now;
pub use now::{Asking, WaitingRequest};
mod omacus;
mod page;
mod panel;
pub mod parts;
mod place;
mod project;
/// The cards that change a project of agents.
pub use project::card as project_card;
pub mod ready;
pub mod request;
mod rows;
pub mod scene;
mod scroll;
pub mod settings;
pub mod setup;
mod shell;
mod sidebar;
mod step;
pub use shell::{Console, ShellNews};
pub mod status;
pub mod theme;
pub mod titlebar;
mod workspace;
use gpui_kit::{
    App, Bounds, Context, Entity, FocusHandle, FontWeight, KeyDownEvent, Pixels, Point, Role, Size,
    TitlebarOptions, Window, WindowBounds, WindowOptions, component::live_region::LiveRegion, div,
    point, prelude::*, px, rgb, size,
};
use observation::{Connection, Freshness, Health, Observation, Page, Product};
use theme::{Palette, palette};
pub use workspace::Workspace;
use workspace::{diagnostic, label, name};

/// Shared by the native launcher and headless view tests.
pub fn initialize(cx: &mut App) {
    fonts::register(cx);
    gpui_kit::init(cx);
    theme::apply(cx, Default::default(), None);
}

/// `buttons` is where macOS draws the first of the native window buttons.
fn window_options(
    title: &'static str,
    material: theme::Material,
    buttons: Point<Pixels>,
) -> WindowOptions {
    #[cfg(target_os = "macos")]
    let mut options = gpui_kit::component::TitleBar::window_options();
    #[cfg(not(target_os = "macos"))]
    let mut options = WindowOptions::default();
    if material == theme::Material::Frosted {
        options.window_background = gpui_kit::WindowBackgroundAppearance::Blurred;
    }
    let titlebar = options
        .titlebar
        .get_or_insert_with(TitlebarOptions::default);
    titlebar.title = Some(title.into());
    if cfg!(target_os = "macos") {
        titlebar.traffic_light_position = Some(buttons);
    }
    options
}

/// The 14 px native buttons, centered in the header's height.
fn main_buttons() -> Point<Pixels> {
    point(px(16.), px((theme::HEADER - 14.) / 2.))
}

fn window_root<V: Render>(
    content: Entity<V>,
    layout: WindowLayout,
    window: &mut Window,
    cx: &mut Context<gpui_kit::base::Root>,
) -> gpui_kit::base::Root {
    let view = cx.new(|cx| Desktop::new(content, layout, window, cx));
    // Override Kit's opaque root fill only. The workspace paints
    // the canvas and sidebar independently above the native blur.
    gpui_kit::base::Root::new(view, window, cx).bg(gpui_kit::transparent_black())
}

/// How large the window opens, if the screen has room.
pub const WINDOW: Size<Pixels> = size(px(960.), px(640.));
pub const MACUS_WINDOW: Size<Pixels> = size(px(1280.), px(820.));

/// In the middle of the part of the screen that the menu bar and the Dock
/// leave, and never larger than that.
fn opening(wanted: Size<Pixels>, screen: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds::centered_at(screen.center(), wanted.min(&screen.size))
}

pub fn launch<V: Render>(
    id: &'static str,
    title: &'static str,
    layout: WindowLayout,
    wanted: Size<Pixels>,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) {
    gpui_kit::application()
        .with_assets(assets::Source)
        .run(move |cx| {
            cx.set_app_identity(id, title);
            let material = theme::Material::at_launch();
            cx.set_global(material);
            initialize(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            let screen = cx.primary_display().map(|screen| screen.visible_bounds());
            let screen = screen.unwrap_or(Bounds::new(Point::default(), wanted));
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(opening(wanted, screen))),
                window_min_size: Some(size(px(800.), px(540.))),
                app_id: Some(id.to_owned()),
                ..window_options(title, material, main_buttons())
            };
            cx.open_window(options, move |window, cx| {
                let content = build(window, cx);
                cx.new(|cx| window_root(content, layout, window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod opening_tests {
    use super::*;
    use gpui_kit::point;

    #[test]
    fn the_window_opens_in_the_middle_and_never_larger_than_the_screen() {
        // What the menu bar and the Dock leave of the screen.
        let screen =
            |x, y, width, height| Bounds::new(point(px(x), px(y)), size(px(width), px(height)));
        for (screen, expected) in [
            // Large, and with a second screen at its left.
            (screen(0., 25., 2560., 1330.), size(px(1280.), px(820.))),
            (screen(1920., 25., 1920., 1055.), size(px(1280.), px(820.))),
            (screen(0., 25., 1470., 880.), size(px(1280.), px(820.))),
            // Small.
            (screen(0., 25., 1200., 700.), size(px(1200.), px(700.))),
            (screen(0., 25., 1440., 790.), size(px(1280.), px(790.))),
            // Very small. The system does not make it smaller than its limit.
            (screen(0., 25., 1024., 560.), size(px(1024.), px(560.))),
        ] {
            let window = opening(MACUS_WINDOW, screen);
            assert_eq!(window.size, expected);
            assert_eq!(window.center(), screen.center());
            assert!(window.top() >= screen.top() && window.left() >= screen.left());
        }
        // Omacus keeps its size.
        let window = opening(WINDOW, screen(0., 0., 1920., 1080.));
        assert_eq!(window.size, size(px(960.), px(640.)));
    }
}
