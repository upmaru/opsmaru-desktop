//! Shared presentation. Only the caller supplies observations.
mod appearance;
pub use appearance::{Desktop, WindowLayout};
mod history;
pub mod theme;
use gpui_kit::{
    App, Bounds, Context, Entity, FocusHandle, FontWeight, KeyDownEvent, Role, TitlebarOptions,
    Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};
use observation::{Connection, Freshness, Health, Observation, Product};
use theme::{Palette, palette};

/// Shared by the native launcher and headless view tests.
pub fn initialize(cx: &mut App) {
    gpui_kit::init(cx);
    theme::apply(cx, Default::default(), None);
}

fn window_options(title: &'static str, material: theme::Material) -> WindowOptions {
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
    #[cfg(target_os = "macos")]
    {
        // Center the 14 px native buttons in the shared 42 px header.
        titlebar.traffic_light_position = Some(gpui_kit::point(px(16.), px(14.)));
    }
    options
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
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            cx.set_app_identity(id, title);
            initialize(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            let material = theme::Material::at_launch();
            cx.set_global(material);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(960.), px(640.)),
                    cx,
                ))),
                window_min_size: Some(size(px(800.), px(540.))),
                app_id: Some(id.to_owned()),
                ..window_options(title, material)
            };
            cx.open_window(options, move |window, cx| {
                let content = build(window, cx);
                cx.new(|cx| window_root(content, layout, window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}

pub fn open_local(product: Product) {
    let id = match product {
        Product::Macus => "com.upmaru.macus.app",
        Product::Omacus => "com.upmaru.omacus.app",
    };
    launch(
        id,
        name(product),
        WindowLayout::Sidebar,
        move |window, cx| {
            cx.new(|cx| Workspace::new(Observation::new(product, "Default"), window, cx))
        },
    );
}

fn name(product: Product) -> &'static str {
    match product {
        Product::Macus => "Macus",
        Product::Omacus => "Omacus",
    }
}

fn diagnostic(connection: Connection) -> (&'static str, &'static str) {
    match connection {
        Connection::Unsupported => (
            "Adapter unavailable",
            "This build has no live adapter. The local installation has not been checked.",
        ),
        Connection::Missing => (
            "Setup required",
            "No service is configured for this installation. Complete setup in the host product.",
        ),
        Connection::Connecting => (
            "Connecting",
            "Waiting for a verified response from the selected installation.",
        ),
        Connection::Offline => (
            "Offline",
            "The local service is unreachable. Check its status on this machine.",
        ),
        Connection::Stale => (
            "Connection lost",
            "Showing the last verified status. It may have changed since the connection was lost.",
        ),
        Connection::Denied => (
            "Access denied",
            "The service refused access. Check your permissions for this installation.",
        ),
        Connection::Incompatible => (
            "Incompatible version",
            "This client cannot read the service version. Check the installed versions.",
        ),
        Connection::Live => (
            "Connected",
            "Receiving authenticated observations from the selected installation.",
        ),
    }
}

const TABS: [&str; 3] = ["Overview", "Connection", "Access history"];

pub struct Workspace {
    observation: Observation,
    page: usize,
    focus: [FocusHandle; 3],
    detail: String,
    history: history::History,
    observe: Option<Box<dyn Fn(bool, bool)>>,
    visible: bool,
}

impl Workspace {
    pub fn new(observation: Observation, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = std::array::from_fn(|_| cx.focus_handle().tab_stop(true));
        window.focus(&focus[0], cx);
        Self {
            observation,
            page: 0,
            focus,
            detail: String::new(),
            history: history::History::default(),
            observe: None,
            visible: true,
        }
    }

    pub fn bind(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        observe: impl Fn(bool, bool) + 'static,
    ) {
        self.observe = Some(Box::new(observe));
        self.interest();
        cx.observe_window_visibility(window, |this, v, _, cx| {
            this.visible = v.is_visible();
            this.interest();
            if !this.visible {
                this.history = history::History::default();
            }
            cx.notify();
        })
        .detach();
        cx.on_release(|this, _| {
            this.visible = false;
            this.interest();
        })
        .detach();
    }

    fn interest(&self) {
        if let Some(observe) = &self.observe {
            observe(self.visible, self.page == 2);
        }
    }

    pub fn receive(&mut self, update: observation::Update, cx: &mut Context<Self>) {
        self.detail = update.detail;
        if self.page == 2 && self.visible {
            let access = match update.observation.connection() {
                Connection::Denied | Connection::Incompatible => None,
                _ => update.access,
            };
            self.history.update(access, cx);
        }
        self.replace(update.observation, cx);
    }

    pub fn replace(&mut self, observation: Observation, cx: &mut Context<Self>) {
        self.observation = observation;
        cx.notify();
    }

    fn select(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.page = index;
        if index != 2 {
            self.history = history::History::default();
        }
        self.interest();
        window.focus(&self.focus[index], cx);
        cx.notify();
    }

    fn navigation(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let sidebar = theme::sidebar(cx);
        let product = name(self.observation.product());
        let tabs = TABS
            .into_iter()
            .take(if self.observe.is_some() { 3 } else { 2 })
            .enumerate()
            .map(|(index, label)| {
                let active = index == self.page;
                div()
                    .id(label)
                    .role(Role::Tab)
                    .aria_label(label)
                    .aria_selected(active)
                    .track_focus(&self.focus[index])
                    .cursor_pointer()
                    .px_3()
                    .py_2()
                    .rounded(px(theme::CONTROL_RADIUS))
                    .when(active, |s| s.bg(rgb(p.selection)))
                    .text_color(rgb(if active { p.action } else { sidebar.label }))
                    .border_1()
                    .border_color(gpui_kit::transparent_black())
                    .when(active, |s| s.border_color(rgb(p.action)))
                    .hover(|s| s.bg(rgb(p.surface)))
                    .focus_visible(|s| {
                        // Distinguish focus from the selected row's action edge.
                        s.border_color(rgb(if active { p.text } else { sidebar.focus }))
                    })
                    .child(label)
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.select(index, window, cx)),
                    )
            });
        div()
            .debug_selector(|| "workspace-sidebar".into())
            .w(px(theme::SIDEBAR))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .px_4()
            .py_6()
            .bg(sidebar.fill)
            .border_r_1()
            .border_color(rgb(p.divider))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_2()
                    .mb_8()
                    .child(
                        div()
                            .size_8()
                            .bg(rgb(p.action))
                            .rounded(px(theme::CARD_RADIUS))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(p.on_action))
                            .font_weight(FontWeight::BOLD)
                            .child(if product == "Macus" { "M" } else { "O" }),
                    )
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(product),
                    ),
            )
            .child(
                div()
                    .id("pages")
                    .role(Role::TabList)
                    .aria_label("Workspace")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(tabs),
            )
            .child(div().flex_1())
            .child(
                div()
                    .px_3()
                    .text_sm()
                    .text_color(rgb(sidebar.label))
                    .child("Local workspace"),
            )
    }

    fn panel(&self, p: Palette) -> impl IntoElement + use<> {
        let obs = &self.observation;
        let (label, explanation) = diagnostic(obs.connection());
        let (freshness, accent) = match obs.freshness() {
            Freshness::Current => ("Current", p.current.text),
            Freshness::Stale => ("Stale", p.stale.text),
            Freshness::Unavailable => ("Unavailable", p.secondary),
        };
        let target = obs.snapshot().map_or("Unverified", |s| s.target.as_str());
        let health = obs.snapshot().map_or("Unknown", |s| match s.health {
            Health::Ready => "Ready",
            Health::Starting => "Starting",
            Health::Stopped => "Stopped",
            Health::Failed => "Failed",
        });
        let rows = if self.page == 0 {
            [
                ("Installation", obs.installation()),
                ("Target", target),
                ("Service health", health),
                ("Freshness", freshness),
            ]
        } else {
            let access = match obs.snapshot() {
                None => "Unavailable",
                Some(s) if s.access_history => "Status and access history",
                Some(_) => "Status only",
            };
            [
                ("Installation", obs.installation()),
                ("Target", target),
                ("Last verified scope", access),
                ("Connection", label),
            ]
        };
        let status = format!("{label}. Service health: {health}. Freshness: {freshness}.");
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .p(px(theme::GUTTER))
            .gap(px(theme::GAP))
            .child(
                div()
                    .id("page")
                    .role(Role::Heading)
                    .aria_label(TABS[self.page])
                    .aria_level(1)
                    .text_size(px(theme::TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(TABS[self.page]),
            )
            .child(
                div()
                    .id("status")
                    .role(Role::Status)
                    .aria_label(format!("{status} {explanation} {}", self.detail))
                    .flex()
                    .flex_col()
                    .p_5()
                    .gap_2()
                    .rounded(px(theme::CARD_RADIUS))
                    .bg(rgb(p.surface))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(div().size_2().rounded_full().bg(rgb(accent)))
                            .child(label),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(p.secondary))
                            .child(explanation),
                    )
                    .when(!self.detail.is_empty(), |panel| {
                        panel.child(div().text_sm().child(self.detail.clone()))
                    }),
            )
            .child(
                div()
                    .bg(rgb(p.surface))
                    .border_1()
                    .border_color(rgb(p.divider))
                    .rounded(px(theme::CARD_RADIUS))
                    .px_5()
                    .children(rows.into_iter().enumerate().map(|(i, (field, value))| {
                        div()
                            .id(field)
                            .role(Role::Group)
                            .aria_label(format!("{field}: {value}"))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(theme::GAP))
                            .py_3()
                            .when(i > 0, |row| row.border_t_1().border_color(rgb(p.divider)))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_color(rgb(p.secondary))
                                    .child(field),
                            )
                            .child(div().min_w_0().truncate().child(value.to_owned()))
                    })),
            )
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let content = if self.page == 2 {
            if self.history.empty() && !self.detail.is_empty() {
                div()
                    .flex_1()
                    .p(px(theme::GUTTER))
                    .child(
                        div()
                            .id("history-diagnostic")
                            .role(Role::Status)
                            .aria_label(self.detail.clone())
                            .child(self.detail.clone()),
                    )
                    .into_any_element()
            } else {
                self.history.panel(cx).into_any_element()
            }
        } else {
            self.panel(p).into_any_element()
        };
        div()
            .size_full()
            .flex()
            .text_color(rgb(p.text))
            .text_size(px(theme::CONTROL))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.page == 2 && this.history.key(event, cx) {
                    cx.stop_propagation();
                    return;
                }
                let n = if this.observe.is_some() { 3 } else { 2 };
                match event.keystroke.key.as_str() {
                    "up" => this.select((this.page + n - 1) % n, window, cx),
                    "down" => this.select((this.page + 1) % n, window, cx),
                    "escape" if this.page == 2 => this.select(0, window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(self.navigation(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .bg(rgb(p.canvas))
                    .child(content),
            )
    }
}

#[cfg(test)]
mod tests;
