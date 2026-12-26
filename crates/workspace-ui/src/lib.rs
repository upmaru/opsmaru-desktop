//! Shared presentation. Only the caller supplies observations.
mod actions;
mod appearance;
pub use appearance::{Choice, Desktop, WindowLayout};
pub mod assets;
mod connect;
mod creation;
pub mod fonts;
mod history;
mod installation;
mod instance;
mod instances;
pub mod map;
mod mark;
pub use installation::{Inspect, Installation, Location, Registration, Reply, Unavailable};
mod navigation;
mod now;
mod panel;
pub mod ready;
pub mod scene;
pub mod setup;
mod shell;
mod step;
pub use shell::{Console, ShellNews};
pub mod theme;
use gpui_kit::{
    App, Bounds, Context, Entity, FocusHandle, FontWeight, KeyDownEvent, Role, TitlebarOptions,
    Window, WindowBounds, WindowOptions, component::live_region::LiveRegion, div, prelude::*, px,
    rgb, size,
};
use observation::{Connection, Freshness, Health, Observation, Page, Product};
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

fn label(page: Page) -> &'static str {
    match page {
        Page::Overview => "Overview",
        Page::Instances => "Instances",
        Page::Connection => "Connection",
        Page::History => "Access history",
        Page::Now => "Now",
    }
}

fn home(product: Product) -> Page {
    match product {
        Product::Macus => Page::Overview,
        Product::Omacus => Page::Now,
    }
}

/// Every product has one, so its coming and going needs no explanation.
fn first(page: Page) -> bool {
    [Product::Macus, Product::Omacus].map(home).contains(&page)
}

/// Tells an adapter whether the window is visible, and the open page.
type Observe = Box<dyn Fn(bool, Page)>;

pub struct Workspace {
    observation: Observation,
    page: Page,
    /// One for each `Page`, in its order.
    focus: [FocusHandle; 5],
    inspect: [FocusHandle; 2],
    detail: String,
    now: now::Now,
    history: history::History,
    instances: instances::List,
    /// The confirmation and the result of an action on an instance.
    board: actions::Board,
    /// The form for a new instance, and what became of it.
    creation: creation::Board,
    /// The host's shells, if it offers any.
    shells: shell::Shells,
    /// The adapter, and the one product it observes.
    observe: Option<(Product, Observe)>,
    visible: bool,
    removed: Option<Page>,
    /// Everything on the page last shown that can go away while it has focus.
    /// It outlives the controls until the next render, which moves focus if
    /// they had it.
    page_focus: Vec<FocusHandle>,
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
    /// Tells how long ago an agent started.
    clock: fn() -> std::time::SystemTime,
    /// The first run, which takes the whole window while there is one.
    setup: Option<Entity<setup::Setup>>,
    /// The page that connects an agent, if the host offers it.
    ready: Option<Entity<ready::Ready>>,
    /// What takes the whole window after setup.
    cover: Option<connect::Cover>,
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
        let page = home(observation.product());
        window.focus(&focus[page as usize], cx);
        let identity = identity(&observation);
        Self {
            inspect,
            identity,
            observation,
            page,
            focus,
            detail: String::new(),
            now: Default::default(),
            history: history::History::default(),
            instances: instances::List::new(cx),
            board: actions::Board::new(cx),
            creation: creation::Board::new(cx),
            shells: Default::default(),
            observe: None,
            visible: true,
            removed: None,
            page_focus: Vec::new(),
            awaiting_filter: false,
            scroll: Default::default(),
            embedded: false,
            check: Default::default(),
            check_focus,
            clock: std::time::SystemTime::now,
            setup: None,
            ready: None,
            cover: None,
        }
    }

    /// Count ages to another time than now, for data that has its own.
    pub fn use_clock(&mut self, clock: fn() -> std::time::SystemTime) {
        self.clock = clock;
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
        observe: impl Fn(bool, Page) + 'static,
    ) {
        self.observe = Some((self.observation.product(), Box::new(observe)));
        self.interest();
        cx.observe_window_visibility(window, |this, v, window, cx| {
            this.visible = v.is_visible();
            this.interest();
            if !this.visible {
                this.history = history::History::default();
                this.instances.hide();
                this.cancel_action(window, cx);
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

    /// Offer the Instances page. `connect` runs only when the owner asks to
    /// connect to workloads. `open` gets the instance the owner opens, and
    /// none when they leave it. Without this call the page does not exist.
    pub fn offer_instances(
        &mut self,
        connect: impl Fn() + 'static,
        open: impl Fn(Option<observation::InstanceKey>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.instances.actions = Some(instances::Actions {
            connect: std::rc::Rc::new(connect),
            open: std::rc::Rc::new(open),
        });
        cx.notify();
    }

    /// Show the first run if there is something to set up or to know about a
    /// setup. Only Macus has one, and it asks for nothing before the owner
    /// presses a button. It takes the whole window, so it never covers an open
    /// instance, which can have a shell.
    pub fn offer_setup(&mut self, host: setup::Host, window: &mut Window, cx: &mut Context<Self>) {
        let needed = host.standing.is_fresh() || host.standing.unfinished().is_some();
        if !needed
            || self.observation.product() != Product::Macus
            || self.instances.opened.is_some()
        {
            return;
        }
        let setup = cx.new(|cx| setup::Setup::new(host, self.clock, window, cx));
        cx.subscribe_in(&setup, window, |this, _, leave, window, cx| {
            this.setup = None;
            match leave {
                setup::Leave::Continue if this.pages().contains(&Page::Instances) => {
                    this.open_connect(window, cx)
                }
                _ => this.select(home(this.observation.product()), window, cx),
            }
        })
        .detach();
        self.setup = Some(setup);
        cx.notify();
    }

    // The Mac adapter can present saved history even without a live join.
    // Snapshot.access_history only describes the last verified scope.
    fn pages(&self) -> Vec<Page> {
        use Page::*;
        if self.observation.product() == Product::Omacus {
            self.now.pages(&self.observation, self.observe.is_some())
        } else if self.observe.is_none() {
            vec![Overview, Connection]
        } else if self.instances.actions.is_some() {
            vec![Overview, Instances, Connection, History]
        } else {
            vec![Overview, Connection, History]
        }
    }

    fn focus(&self, page: Page) -> &FocusHandle {
        &self.focus[page as usize]
    }

    fn title(&self) -> String {
        match self.page {
            Page::Overview => "Runtime overview".into(),
            _ => match &self.instances.opened {
                Some(instance) => instance.title(),
                None if self.creation.has_form() => "Create an instance".into(),
                None => label(self.page).into(),
            },
        }
    }

    fn interest(&self) {
        if let Some((product, observe)) = &self.observe {
            observe(
                self.visible && self.observation.product() == *product,
                self.page,
            );
        }
    }

    pub fn receive(&mut self, update: observation::Update, cx: &mut Context<Self>) {
        self.replace(update.observation, cx);
        self.detail = update.detail;
        let health = self.observation.snapshot().map(|s| s.health);
        if self.observation.connection() == Connection::Live
            && health == Some(Health::Ready)
            && let Some(setup) = &self.setup
        {
            setup.update(cx, |setup, cx| setup.connected(cx));
        }
        if self.page == Page::Instances && self.visible {
            let connection = self.observation.connection();
            let state = update.instances.as_ref().map(|data| data.state);
            let listed = update
                .instances
                .and_then(|d| instances::known(connection, d));
            self.instances.update(listed, cx);
            self.instances.follow(state, update.opened, cx);
        }
        if self.page == Page::History && self.visible {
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
            self.instances.clear();
            self.removed = None;
        }
        if changed {
            self.creation.drop_form();
        }
        let pages = self.pages();
        self.removed = self.removed.filter(|page| !pages.contains(page));
        let gone = !pages.contains(&self.page);
        if gone {
            self.removed = Some(self.page).filter(|page| !first(*page));
            self.page = home(self.observation.product());
            self.creation.drop_form();
            self.scroll.set_offset(Default::default());
        }
        if gone || product_changed {
            self.interest();
        }
        cx.notify();
    }

    fn escape_history(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.history.clear_filter(w, cx) {
            self.select(Page::Overview, w, cx);
        }
        cx.stop_propagation();
    }

    fn select(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if !self.pages().contains(&page) {
            return;
        }
        if page == Page::Instances && self.instances.opened.is_some() {
            self.close_instance(window, cx);
            return;
        }
        if page == Page::Instances && self.creation.has_form() {
            self.leave_form(window, cx);
            return;
        }
        if self.asks_to_leave(shell::Leave::Page(page), window, cx) {
            return;
        }
        self.removed = None;
        self.scroll.set_offset(Default::default());
        self.page = page;
        if page != Page::History {
            self.history = history::History::default();
        }
        if page != Page::Instances {
            self.creation.drop_form();
            self.instances.clear();
        }
        self.interest();
        window.focus(self.focus(page), cx);
        self.awaiting_filter = page == Page::History;
        cx.notify();
    }

    /// Open the page `step` places further in the sidebar, around its ends.
    fn step(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let pages = self.pages();
        if pages.len() < 2 {
            return;
        }
        let open = pages.iter().position(|p| *p == self.page).unwrap_or(0);
        let next = (open as isize + step).rem_euclid(pages.len() as isize);
        self.select(pages[next as usize], window, cx);
    }

    /// What the open page holds now that can go away.
    fn page_handles(&self, window: &Window, cx: &App) -> Vec<FocusHandle> {
        match self.page {
            Page::Instances if self.creation.has_form() => self.creation_handles(),
            Page::Instances => {
                let mut handles = self.instances.focus_handles(cx);
                handles.extend(self.action_handles());
                if self.instances.opened.is_none() {
                    handles.extend(self.creation_handles());
                }
                handles
            }
            Page::History => self.history.focus_handles(window, cx),
            _ => Vec::new(),
        }
    }

    /// Move focus to the open page if the control that had it is gone. Focus
    /// anywhere else is the owner's choice, so leave it there.
    fn keep_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focused =
            |handles: &[FocusHandle]| handles.iter().any(|h| h.contains_focused(window, cx));
        let content_gone = focused(&self.page_focus) && !focused(&self.page_handles(window, cx));
        let pages = self.pages();
        use Page::*;
        let every = [Overview, Now, Instances, Connection, History];
        let page_gone = every.into_iter().find(|page| {
            !pages.contains(page)
                && (self.focus(*page).is_focused(window)
                    || *page == Page::History && self.inspect[1].is_focused(window))
        });
        if let Some(page) = page_gone {
            if !first(page) {
                self.removed = page_gone;
            }
            self.scroll.set_offset(Default::default());
        }
        if content_gone || page_gone.is_some() {
            let inside = match self.page {
                Page::Instances if content_gone => {
                    let first = self.creation_fallback();
                    let first = first.or_else(|| self.action_fallback(window));
                    first.or_else(|| self.instances.fallback(cx))
                }
                _ => None,
            };
            let target = inside.unwrap_or_else(|| self.focus(self.page).clone());
            window.focus(&target, cx);
            self.awaiting_filter = self.page == Page::History;
        }
        // Once the filter exists, the page has focus for itself.
        self.awaiting_filter &=
            !self.history.shown() && self.focus(Page::History).is_focused(window);
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        if let Some(setup) = &self.setup {
            return div()
                .size_full()
                .bg(rgb(p.canvas))
                .text_color(rgb(p.text))
                .child(setup.clone())
                .into_any_element();
        }
        if let Some(cover) = self.cover_view(window, cx) {
            return div()
                .size_full()
                .bg(rgb(p.canvas))
                .text_color(rgb(p.text))
                .child(cover)
                .into_any_element();
        }
        self.keep_focus(window, cx);
        self.follow_question(window, cx);
        self.follow_now(cx);
        let status = panel::Status::new(&self.observation, p);
        let connection = self.observation.connection();
        // Without access, the announcement is all that the page shows.
        let (content, announcement) = if self.page == Page::Instances {
            let (panel, announcement) = self.instances_panel(&status, window, cx);
            let announcement = self.board.announce(announcement, p);
            let announcement = self.creation.announce(announcement, p);
            (Some(panel), announcement)
        } else if self.page == Page::Now {
            let panel = self.now_panel(p).into_any_element();
            (Some(panel), self.now.said())
        } else if self.page != Page::History {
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
        self.page_focus = self.page_handles(window, cx);
        div()
            .size_full()
            .flex()
            .text_color(rgb(p.text))
            .text_size(px(theme::CONTROL))
            // Without it, the item in the menu is disabled.
            .when(self.can_connect_agent(), |s| {
                s.on_action(cx.listener(|this, _: &ready::ConnectAgent, window, cx| {
                    this.connect_agent(window, cx)
                }))
            })
            // A focused Kit table dispatches Cancel before raw key events.
            // Use the same two-step Escape behavior as the search field.
            .capture_action(
                cx.listener(|this, _: &gpui_kit::base::actions::Cancel, w, cx| {
                    if this.page == Page::History {
                        this.escape_history(w, cx);
                    }
                }),
            )
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.page != Page::History {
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
                let key = &event.keystroke;
                let opened = this.instances.opened.is_some();
                let form = this.creation.has_form();
                let command = key.modifiers.platform;
                let back = match key.key.as_str() {
                    "escape" => !key.modifiers.modified(),
                    "[" => command,
                    _ => false,
                };
                if key.key == "escape"
                    && let Some(open) = &mut this.instances.opened
                    && open.clear_from_agents(window, cx)
                {
                    cx.stop_propagation();
                    return;
                }
                if opened && back {
                    this.close_instance(window, cx);
                    cx.stop_propagation();
                    return;
                }
                if form && back {
                    this.leave_form(window, cx);
                    cx.stop_propagation();
                    return;
                }
                if key.key == "enter"
                    && !opened
                    && !form
                    && let Some(row) = this.instances.focused_row(window, cx)
                {
                    this.open_instance(row, window, cx);
                    cx.stop_propagation();
                    return;
                }
                if key.key == "enter"
                    && let Some(open) = &this.instances.opened
                    && open.agents_focused(window, cx)
                {
                    open.go_to_process(window, cx);
                    cx.stop_propagation();
                    return;
                }
                // A table scrolls itself, and so does a terminal.
                let terminal = this.instances.opened.as_ref();
                let terminal = terminal.is_some_and(|open| open.shell.shown());
                let rows = this.instances.shows_rows() && !form;
                if this.page != Page::History && !rows && !terminal {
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
                // Inside an instance or the form only the sidebar switches pages.
                if (opened || form) && !this.focus.iter().any(|page| page.is_focused(window)) {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "up" => this.step(-1, window, cx),
                    "down" => this.step(1, window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(self.navigation(&status, window, cx))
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
            .into_any_element()
    }
}

fn identity(observation: &Observation) -> Option<(String, String)> {
    observation
        .snapshot()
        .map(|s| (s.principal.clone(), s.target.clone()))
}

#[cfg(test)]
mod tests;
