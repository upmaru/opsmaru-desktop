//! Shared presentation. Only the caller supplies observations.
mod appearance;
pub use appearance::{Choice, Desktop, WindowLayout};
pub mod assets;
pub mod fonts;
mod history;
mod installation;
mod mark;
pub use installation::{Inspect, Installation, Location, Registration, Reply, Unavailable};
mod navigation;
mod panel;
pub mod theme;
use gpui_kit::{
    App, Bounds, Context, Entity, FocusHandle, FontWeight, KeyDownEvent, Role, TitlebarOptions,
    Window, WindowBounds, WindowOptions, component::live_region::LiveRegion, div, prelude::*, px,
    rgb, size,
};
use observation::{Connection, Freshness, Health, Observation, Product};
use theme::{Palette, palette};

/// Shared by the native launcher and headless view tests.
pub fn initialize(cx: &mut App) {
    fonts::register(cx);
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
        // Center the 14 px native buttons in the header's height.
        let top = (theme::HEADER - 14.) / 2.;
        titlebar.traffic_light_position = Some(gpui_kit::point(px(16.), px(top)));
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
            "The service disconnected. Last known health is stale until a new verified response arrives.",
        ),
        Connection::Denied => (
            "Access denied",
            "The service refused access. Check your permissions for this installation.",
        ),
        Connection::Incompatible => (
            "Incompatible version",
            "This client cannot read the service version. Check the installed versions.",
        ),
        Connection::Outdated => (
            "Update required",
            "The service is running, but its version does not offer live status.",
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
    inspect: [FocusHandle; 2],
    detail: String,
    history: history::History,
    observe: Option<Box<dyn Fn(bool, bool)>>,
    visible: bool,
    removed: bool,
    /// Everything in the history last shown that can hold focus. It outlives
    /// the controls until the next render, which moves focus if they had it.
    history_focus: Vec<FocusHandle>,
    /// The history page holds focus for a filter that is not there yet: the
    /// owner has just opened the page, or the previous filter or table had
    /// focus. Ends when focus moves elsewhere.
    awaiting_filter: bool,
    scroll: gpui_kit::ScrollHandle,
    embedded: bool,
    check: installation::Check,
    /// The principal and target last authenticated for this selection. A
    /// reconnect can pass through updates without a snapshot, so a new
    /// target is compared with this rather than with the previous update.
    identity: Option<(String, String)>,
    check_focus: FocusHandle,
}

impl Workspace {
    pub fn new(observation: Observation, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = std::array::from_fn(|_| cx.focus_handle().tab_stop(true));
        let inspect: [FocusHandle; 2] = std::array::from_fn(|_| cx.focus_handle().tab_stop(true));
        let check_focus = cx.focus_handle().tab_stop(true);
        for handle in inspect.iter().chain([&check_focus]) {
            cx.on_focus(handle, window, |this, _, cx| {
                // The last rows hold these buttons, even when the cards stack.
                this.scroll
                    .set_offset(gpui_kit::point(px(0.), -this.scroll.max_offset().y));
                cx.notify();
            })
            .detach();
        }
        window.focus(&focus[0], cx);
        let identity = identity(&observation);
        Self {
            inspect,
            identity,
            observation,
            page: 0,
            focus,
            detail: String::new(),
            history: history::History::default(),
            observe: None,
            visible: true,
            removed: false,
            history_focus: Vec::new(),
            awaiting_filter: false,
            scroll: Default::default(),
            embedded: false,
            check: Default::default(),
            check_focus,
        }
    }

    /// Place the workspace below another toolbar, as the design review does.
    /// It then leaves no room for the appearance selector or the native
    /// window buttons, which that toolbar holds.
    pub fn embed(&mut self) {
        self.embedded = true;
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

    // The Mac adapter can present saved history even without a live join.
    // Snapshot.access_history only describes the last verified scope.
    fn page_count(&self) -> usize {
        if self.observation.product() == Product::Macus && self.observe.is_some() {
            3
        } else {
            2
        }
    }

    fn title(&self) -> &'static str {
        match (self.page, self.observation.product()) {
            (0, Product::Macus) => "Runtime overview",
            (0, Product::Omacus) => "Service overview",
            _ => TABS[self.page],
        }
    }

    fn interest(&self) {
        if let Some(observe) = &self.observe {
            observe(
                self.visible && self.observation.product() == Product::Macus,
                self.page == 2,
            );
        }
    }

    pub fn receive(&mut self, update: observation::Update, cx: &mut Context<Self>) {
        self.replace(update.observation, cx);
        self.detail = update.detail;
        if self.page == 2 && self.visible {
            let access = match self.observation.connection() {
                Connection::Denied | Connection::Incompatible => Some(observation::Access {
                    source: observation::AccessSource::Denied,
                    ..Default::default()
                }),
                _ => update.access,
            };
            self.history.update(access, cx);
        }
    }

    pub fn replace(&mut self, observation: Observation, cx: &mut Context<Self>) {
        let product_changed = self.observation.product() != observation.product();
        let context =
            product_changed || self.observation.installation() != observation.installation();
        let identity = identity(&observation);
        let changed = context
            || identity
                .as_ref()
                .zip(self.identity.as_ref())
                .is_some_and(|(new, old)| new != old);
        // Another selection starts afresh. Otherwise keep the last identity
        // through updates that carry no snapshot.
        if context || identity.is_some() {
            self.identity = identity;
        }
        self.observation = observation;
        self.detail.clear();
        if changed {
            // A registration describes one selection. Forget it, and the
            // request itself when the selection changes.
            self.check.reset(context);
        }
        if changed
            || matches!(
                self.observation.connection(),
                Connection::Denied | Connection::Incompatible
            )
        {
            self.history = history::History::default();
            self.removed = self.page >= self.page_count();
            if self.removed {
                self.page = 0;
            }
            if product_changed {
                self.interest();
            }
        }
        cx.notify();
    }

    fn escape_history(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.history.clear_filter(w, cx) {
            self.select(0, w, cx);
        }
        cx.stop_propagation();
    }

    fn select(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.page_count() {
            return;
        }
        self.removed = false;
        self.scroll.set_offset(Default::default());
        self.page = index;
        if index != 2 {
            self.history = history::History::default();
        }
        self.interest();
        window.focus(&self.focus[index], cx);
        self.awaiting_filter = index == 2;
        cx.notify();
    }

    /// Move focus to the open page if the control that had it is gone. Focus
    /// anywhere else is the owner's choice, so leave it there.
    fn keep_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let history_gone = !self.history.has_focus(window, cx)
            && self.history_focus.iter().any(|h| h.is_focused(window));
        let page_gone = self.page_count() < 3
            && [&self.inspect[1], &self.focus[2]]
                .iter()
                .any(|h| h.is_focused(window));
        if page_gone {
            self.removed = true;
            self.scroll.set_offset(Default::default());
        }
        if history_gone || page_gone {
            window.focus(&self.focus[self.page], cx);
            self.awaiting_filter = self.page == 2;
        }
        // Once the filter exists, the page has focus for itself.
        self.awaiting_filter &= !self.history.shown() && self.focus[2].is_focused(window);
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.keep_focus(window, cx);
        let p = palette(cx);
        let status = panel::Status::new(&self.observation, p);
        let connection = self.observation.connection();
        // Without access, the announcement is all that the page shows.
        let (content, announcement) = if self.page != 2 {
            let panel = self.panel(&status, p, cx).into_any_element();
            (Some(panel), self.announcement(&status))
        } else if matches!(connection, Connection::Denied | Connection::Incompatible) {
            let message = if self.detail.is_empty() {
                diagnostic(connection).0.to_owned()
            } else {
                self.detail.clone()
            };
            (None, message)
        } else {
            let panel = self.history.panel(self.awaiting_filter, window, cx);
            let announcement = self.history.announcement(window, cx);
            (panel.map(IntoElement::into_any_element), announcement)
        };
        // One region for every page and state. Orca ignores a region that was
        // removed and then added again under the same ID.
        let live = LiveRegion::new("workspace-status", announcement);
        let live = if content.is_some() {
            live.absolute().size_0().overflow_hidden()
        } else {
            live.flex_1().p(px(theme::GUTTER))
        };
        self.history_focus = self.history.focus_handles(window, cx);
        div()
            .size_full()
            .flex()
            .text_color(rgb(p.text))
            .text_size(px(theme::CONTROL))
            // A focused Kit table dispatches Cancel before raw key events.
            // Use the same two-step Escape behavior as the search field.
            .capture_action(
                cx.listener(|this, _: &gpui_kit::base::actions::Cancel, w, cx| {
                    if this.page == 2 {
                        this.escape_history(w, cx);
                    }
                }),
            )
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.page != 2 {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "escape" => this.escape_history(window, cx),
                    key @ ("up" | "down") if this.history.arrow(key, window, cx) => {
                        window.prevent_default();
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let n = this.page_count();
                if this.page != 2 {
                    let scroll = &this.scroll;
                    let offset = scroll.offset();
                    let height = scroll.bounds().size.height;
                    let bottom = -scroll.max_offset().y;
                    let y = match event.keystroke.key.as_str() {
                        "pageup" => Some(offset.y + height),
                        "pagedown" => Some(offset.y - height),
                        "home" => Some(px(0.)),
                        "end" => Some(bottom),
                        _ => None,
                    };
                    if let Some(y) = y {
                        scroll.set_offset(gpui_kit::point(px(0.), y.clamp(bottom, px(0.))));
                        cx.notify();
                        cx.stop_propagation();
                        return;
                    }
                }
                match event.keystroke.key.as_str() {
                    "up" => this.select((this.page + n - 1) % n, window, cx),
                    "down" => this.select((this.page + 1) % n, window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(self.navigation(&status, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .bg(rgb(p.canvas))
                    .flex_col()
                    .child(self.header(&status, p))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .child(live)
                            .children(content),
                    ),
            )
    }
}

fn identity(observation: &Observation) -> Option<(String, String)> {
    observation
        .snapshot()
        .map(|s| (s.principal.clone(), s.target.clone()))
}

#[cfg(test)]
mod tests;
