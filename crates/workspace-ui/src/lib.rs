//! Shared presentation. Only the caller supplies observations.
mod access;
mod actions;
mod appearance;
pub use appearance::{Choice, Desktop, WindowLayout};
pub mod assets;
mod connect;
mod creation;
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
mod omacus;
mod panel;
pub mod parts;
mod project;
pub mod ready;
pub mod scene;
pub mod settings;
pub mod setup;
mod shell;
mod step;
pub use shell::{Console, ShellNews};
pub mod status;
pub mod theme;
pub mod titlebar;
mod workspace;
use gpui_kit::{
    App, Bounds, Context, Entity, FocusHandle, FontWeight, KeyDownEvent, Pixels, Point, Role,
    TitlebarOptions, Window, WindowBounds, WindowOptions, component::live_region::LiveRegion, div,
    point, prelude::*, px, rgb, size,
};
use observation::{Connection, Freshness, Health, Observation, Page, Product};
use theme::{Palette, palette};
pub use workspace::Workspace;
use workspace::{diagnostic, home, label, name};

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

pub fn launch<V: Render>(
    id: &'static str,
    title: &'static str,
    layout: WindowLayout,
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
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(960.), px(640.)),
                    cx,
                ))),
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
