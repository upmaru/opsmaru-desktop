//! The frame: which page is open, what it shows of the observation, and what
//! goes on in the window around it. Only the caller supplies observations.
use super::*;
use crate::{place::Place, project::Projects};
use observation::{
    Action, Actions, Creations, Instance, InstanceKey, InstanceState, Order, ShellUser,
};
use std::{rc::Rc, sync::Arc};
use titlebar::{Group, TitleBar};

pub(super) fn name(product: Product) -> &'static str {
    match product {
        Product::Macus => "Macus",
        Product::Omacus => "Omacus",
    }
}

pub(super) fn diagnostic(connection: Connection) -> (&'static str, &'static str) {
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

pub(super) fn label(page: Page) -> &'static str {
    match page {
        Page::Now => "Now",
        Page::Map => "Map",
        Page::Instances => "Instances",
        Page::History => "Access history",
    }
}

/// Tells an adapter whether the window is visible, and the open page.
type Observe = Box<dyn Fn(bool, Page)>;

pub struct Workspace {
    pub(super) observation: Observation,
    pub(super) page: Page,
    /// The entries of Omacus in the sidebar, one for each `Page` in its order.
    /// Macus does not use them, because its whole sidebar has one, in `side`.
    pub(super) focus: [FocusHandle; 4],
    pub(super) detail: String,
    /// The detail is something to show while Macus is ready too.
    pub(super) restricted: bool,
    /// The first page of Omacus, and that of Macus.
    pub(super) now: omacus::Now,
    pub(super) first: now::Page,
    pub(super) side: sidebar::Side,
    /// Of the control at the right of every bar.
    find: FocusHandle,
    pub(super) history: history::History,
    /// The pages of instances, once the product offers them.
    pub(super) projects: Entity<Projects>,
    pub(super) offers_instances: bool,
    /// Opens a shell of the host, if it offers any.
    pub(super) opener: Option<shell::Opener>,
    /// The adapter, and the one product it observes.
    pub(super) observe: Option<(Product, Observe)>,
    pub(super) visible: bool,
    pub(super) removed: Option<Page>,
    /// Everything on the page last shown that can go away while it has focus.
    /// It outlives the controls until the next render, which moves focus if
    /// they had it.
    pub(super) page_focus: Vec<FocusHandle>,
    /// The history page holds focus for a filter that is not there yet: the
    /// owner has just opened the page, or the previous filter or table had
    /// focus. Ends when focus moves elsewhere.
    pub(super) awaiting_filter: bool,
    pub(super) scroll: gpui_kit::ScrollHandle,
    pub(super) embedded: bool,
    pub(super) check: installation::Check,
    /// The principal and target last authenticated for this selection. A
    /// reconnect can pass through updates without a snapshot, so a new
    /// target is compared with this rather than with the previous update.
    pub(super) identity: Option<(String, String)>,
    /// Tells how long ago an agent started.
    pub(super) clock: fn() -> std::time::SystemTime,
    /// The first run, which takes the whole window while there is one.
    pub(super) setup: Option<Entity<setup::Setup>>,
    /// The page that connects an agent, if the host offers it.
    pub(super) ready: Option<Entity<ready::Ready>>,
    /// What takes the whole window after setup.
    pub(super) cover: Option<connect::Cover>,
    /// The main window, which shows this.
    pub(super) window: gpui_kit::AnyWindowHandle,
    /// Settings, if the host offers it.
    pub(super) settings: Option<settings::Offer>,
    voice: settings::Voice,
}

impl Workspace {
    pub fn new(observation: Observation, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = std::array::from_fn(|_| cx.focus_handle().tab_stop(true));
        let side = sidebar::Side::new(cx);
        let macus = observation.product() == Product::Macus;
        let first = if macus { &side.focus } else { &focus[0] };
        window.focus(first, cx);
        let identity = identity(&observation);
        let scroll = gpui_kit::ScrollHandle::default();
        let entry = side.focus.clone();
        let connection = observation.connection();
        let projects = cx.new(|cx| Projects::new(connection, entry, scroll.clone(), cx));
        cx.observe(&projects, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(&projects, window, |this, _, ask, window, cx| match ask {
            project::Ask::Go(place) => this.go(place.clone(), window, cx),
            project::Ask::Inside => this.show_inside(cx),
            project::Ask::Focus => window.focus(this.focus(this.page), cx),
            project::Ask::Shell(user) => this.start_shell(user.clone(), window, cx),
        })
        .detach();
        Self {
            identity,
            observation,
            page: Page::Now,
            focus,
            detail: String::new(),
            restricted: false,
            now: Default::default(),
            first: now::Page::new(cx),
            side,
            find: cx.focus_handle().tab_stop(true),
            history: history::History::default(),
            projects,
            offers_instances: false,
            opener: None,
            observe: None,
            visible: true,
            removed: None,
            page_focus: Vec::new(),
            awaiting_filter: false,
            scroll,
            embedded: false,
            check: Default::default(),
            clock: std::time::SystemTime::now,
            setup: None,
            ready: None,
            cover: None,
            window: window.window_handle(),
            settings: None,
            voice: Default::default(),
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
                this.projects
                    .update(cx, |projects, cx| projects.hide(window, cx));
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

    /// Offer the instances, on Now and on the page of each project. `connect`
    /// runs only when the owner asks to connect to workloads. `open` gets the
    /// instance the owner opens, and none when they leave it, also for another
    /// page. Without this call no page mentions them.
    pub fn offer_instances(
        &mut self,
        connect: impl Fn() + 'static,
        open: impl Fn(Option<observation::InstanceKey>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.offers_instances = true;
        self.projects.update(cx, |projects, cx| {
            projects.offer(connect, open);
            cx.notify();
        });
    }

    /// Offer to start, stop and restart an instance. `ask` reads it for a
    /// confirmation and returns the number of that. `confirm` runs once, when
    /// the owner confirms. `dismiss` runs when they do not. Without this call
    /// nothing can be changed.
    pub fn offer_actions(
        &mut self,
        ask: impl Fn(InstanceKey, Action) -> u64 + 'static,
        confirm: impl Fn(u64) + 'static,
        dismiss: impl Fn() + 'static,
        cx: &mut Context<Self>,
    ) {
        let control = actions::Control {
            ask: Rc::new(ask),
            confirm: Rc::new(confirm),
            dismiss: Rc::new(dismiss),
        };
        self.projects.update(cx, |projects, cx| {
            projects.board.control = Some(control);
            cx.notify();
        });
    }

    /// Show what the product says about the confirmation and the action.
    pub fn receive_actions(
        &mut self,
        actions: Actions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.projects.update(cx, |projects, cx| {
            projects.receive_actions(actions, window, cx)
        });
    }

    /// Offer to create an instance. `open` reads what the form has to show
    /// and returns the number of the form. `check` reads it again. `close`
    /// runs when the owner leaves the form. `create` runs once, when the
    /// owner chooses **Create and start**, with the ticket of the form.
    /// Without this call nothing can be created.
    pub fn offer_creation(
        &mut self,
        open: impl Fn() -> u64 + 'static,
        check: impl Fn() + 'static,
        close: impl Fn() + 'static,
        create: impl Fn(u64, Order) + 'static,
        cx: &mut Context<Self>,
    ) {
        let control = creation::Control {
            open: Rc::new(open),
            check: Rc::new(check),
            close: Rc::new(close),
            create: Rc::new(create),
        };
        self.projects.update(cx, |projects, cx| {
            projects.creation.control = Some(control);
            cx.notify();
        });
    }

    /// Show what the product says about the form and the creation.
    pub fn receive_creations(
        &mut self,
        state: Creations,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.projects.update(cx, |projects, cx| {
            projects.receive_creations(state, window, cx)
        });
    }

    /// Offer a shell in the open instance. `open` runs only when the owner
    /// chooses **Open shell**, once for each time. The host then reports to
    /// [`Self::receive_shell`]. Without this call there is no Terminal tab.
    pub fn offer_shell(
        &mut self,
        open: impl Fn(ShellUser, &mut Window, &mut Context<Self>) -> Option<Box<dyn Console>> + 'static,
        cx: &mut Context<Self>,
    ) {
        self.opener = Some(Rc::new(open));
        self.projects.update(cx, |projects, cx| {
            projects.shells.offered = true;
            cx.notify();
        });
    }

    /// Show what became of the shell. The page can be below the one that
    /// connects an agent.
    pub fn receive_shell(&mut self, news: ShellNews, window: &mut Window, cx: &mut Context<Self>) {
        let take = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            this.projects.update(cx, |projects, cx| {
                projects.take_shell_news(news, window, cx)
            })
        };
        match news {
            // Only a new state moves the focus.
            ShellNews::State(_) => self.below(window, cx, take),
            _ => take(self, window, cx),
        }
    }

    /// The owner chose **Open shell**. The host opens it.
    fn start_shell(&mut self, user: ShellUser, window: &mut Window, cx: &mut Context<Self>) {
        let console = self.opener.clone().and_then(|open| open(user, window, cx));
        self.projects.update(cx, |projects, cx| {
            projects.take_console(console, window, cx)
        });
    }

    /// Show the Terminal tab of this instance without a shell, or open one for
    /// this user, as if the owner had chosen it. For design review only: in an
    /// app, nothing but the owner opens a shell.
    pub fn rehearse_shell(
        &mut self,
        instance: Arc<Instance>,
        user: &str,
        open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.page != Page::Instances {
            self.select(Page::Instances, window, cx);
        }
        let user = self.projects.update(cx, |projects, cx| {
            projects.rehearse_shell(instance, user, open, window, cx)
        });
        if let Some(user) = user {
            self.start_shell(user, window, cx);
        }
    }

    /// Whether the window can close, which quits the app. If not, the owner is
    /// asked and the app quits when they choose it.
    pub fn may_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        !self.projects.update(cx, |projects, cx| {
            projects.asks_to_leave(shell::Leave::Quit, window, cx)
        })
    }

    /// Show the first run if there is something to set up or to know about a
    /// setup. Only Macus has one, and it asks for nothing before the owner
    /// presses a button. It takes the whole window, so it never covers an open
    /// instance, which can have a shell.
    pub fn offer_setup(&mut self, host: setup::Host, window: &mut Window, cx: &mut Context<Self>) {
        let needed = host.standing.is_fresh() || host.standing.unfinished().is_some();
        if !needed
            || self.observation.product() != Product::Macus
            || self.projects.read(cx).has_open()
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
                _ => this.go(Place::Now, window, cx),
            }
            this.read_agents(cx);
        })
        .detach();
        self.setup = Some(setup);
        cx.notify();
    }

    // The Mac adapter can present saved history even without a live join.
    // Snapshot.access_history only describes the last verified scope.
    pub(super) fn pages(&self) -> Vec<Page> {
        use Page::*;
        if self.observation.product() == Product::Omacus {
            self.now.pages(&self.observation, self.observe.is_some())
        } else {
            let adapter = self.observe.is_some();
            let mut pages = vec![Now];
            pages.extend((adapter && map::READY).then_some(Map));
            pages.extend((adapter && self.offers_instances).then_some(Instances));
            pages.extend(adapter.then_some(History));
            pages
        }
    }

    pub(super) fn is_macus(&self) -> bool {
        self.observation.product() == Product::Macus
    }

    /// Where the focus is when it is not on the page: in the sidebar.
    pub(super) fn focus(&self, page: Page) -> &FocusHandle {
        match self.is_macus() {
            true => &self.side.focus,
            false => &self.focus[page as usize],
        }
    }

    pub(super) fn title(&self, cx: &App) -> String {
        let inside = self.projects.read(cx).title();
        inside.unwrap_or_else(|| label(self.page).into())
    }

    fn interest(&self) {
        if let Some((product, observe)) = &self.observe {
            observe(
                self.visible && self.observation.product() == *product,
                self.page,
            );
        }
    }

    /// Macus answers, and says that it is ready.
    pub(super) fn is_ready(&self) -> bool {
        let health = self.observation.snapshot().map(|s| s.health);
        self.observation.connection() == Connection::Live && health == Some(Health::Ready)
    }

    /// Read once in each launch which agents have access. Not before Macus is
    /// ready, not while nobody sees the window and not during the first run.
    pub(super) fn read_agents(&mut self, cx: &mut Context<Self>) {
        if self.is_ready()
            && self.visible
            && self.setup.is_none()
            && self.cover.is_none()
            && let Some(ready) = &self.ready
        {
            ready.update(cx, |ready, cx| ready.look(cx));
        }
    }

    /// What this launch knows of the agents' access.
    pub fn agents<'a>(&self, cx: &'a App) -> Option<&'a ready::Known> {
        Some(self.ready.as_ref()?.read(cx).latest())
    }

    pub fn receive(&mut self, update: observation::Update, cx: &mut Context<Self>) {
        self.replace(update.observation, cx);
        self.detail = update.detail;
        self.restricted = update.restricted;
        if self.is_ready()
            && let Some(setup) = &self.setup
        {
            setup.update(cx, |setup, cx| setup.connected(cx));
        }
        self.read_agents(cx);
        // Every page can show instances, so moving between pages asks for
        // nothing and loses nothing.
        if self.visible {
            self.projects.update(cx, |projects, cx| {
                projects.receive(update.instances, update.opened, cx)
            });
            self.give_way(cx);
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
        let connection = self.observation.connection();
        self.projects
            .update(cx, |projects, _| projects.connection = connection);
        self.detail.clear();
        self.restricted = false;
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
            self.projects
                .update(cx, |projects, _| projects.instances.clear());
            self.removed = None;
        }
        if changed {
            self.projects
                .update(cx, |projects, _| projects.creation.drop_form());
            if let Some(ready) = &self.ready {
                ready.update(cx, |ready, _| ready.forget_latest());
            }
        }
        let pages = self.pages();
        self.removed = self.removed.filter(|page| !pages.contains(page));
        let gone = !pages.contains(&self.page);
        if gone {
            self.removed = Some(self.page).filter(|page| *page != Page::Now);
            self.page = Page::Now;
            self.projects.update(cx, |projects, _| projects.leave());
            self.scroll.set_offset(Default::default());
        }
        if gone || product_changed {
            self.interest();
        }
        self.give_way(cx);
        cx.notify();
    }

    /// The page of a project stays only while the app has access to workloads
    /// and Macus can answer. Now says why it is gone.
    fn give_way(&mut self, cx: &mut Context<Self>) {
        if !self.is_macus() || self.page != Page::Instances {
            return;
        }
        let list = &self.projects.read(cx).instances;
        let state = list.data.as_ref().map(|data| data.state);
        let ended = matches!(
            self.observation.connection(),
            Connection::Denied
                | Connection::Incompatible
                | Connection::Outdated
                | Connection::Missing
                | Connection::Unsupported
        ) || matches!(
            state,
            Some(
                InstanceState::NotConnected
                    | InstanceState::Connecting
                    | InstanceState::Failed(_)
                    | InstanceState::Removed
            )
        );
        if ended {
            self.projects.update(cx, |projects, _| projects.leave());
            self.arrive(Page::Now);
            cx.notify();
        }
    }

    fn escape_history(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.history.clear_filter(w, cx) {
            self.select(Page::Now, w, cx);
        }
        cx.stop_propagation();
    }

    /// Go to this page. That of the instances shows the project that was open
    /// last.
    pub(super) fn select(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        let place = match page {
            Page::Now => Place::Now,
            Page::Map => Place::Map,
            Page::History => Place::History,
            Page::Instances => {
                Place::Project(self.projects.read(cx).instances.project().to_owned())
            }
        };
        self.go(place, window, cx);
    }

    /// Go to this place, or ask first if that ends a shell. An instance or a
    /// form that is open closes, and so does the page that connects an agent.
    pub(super) fn go(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        let page = place.page();
        if !self.pages().contains(&page) {
            return;
        }
        let here = self.page == page && self.place(cx) == place;
        let back = page == Page::Instances && here;
        let stays = self.projects.update(cx, |projects, cx| {
            projects.asks_to_leave(shell::Leave::Go(place.clone()), window, cx)
        });
        if stays {
            return;
        }
        self.uncover(cx);
        if back
            && self
                .projects
                .update(cx, |projects, cx| projects.go_back(window, cx))
        {
            self.side.moved();
            return;
        }
        self.arrive(page);
        self.projects.update(cx, |projects, _| {
            if !back {
                projects.leave();
            }
            if let Place::Project(name) = &place {
                projects.instances.choose(name);
            }
        });
        window.focus(self.focus(page), cx);
        self.awaiting_filter = page == Page::History;
        // Without access there is no project to show.
        self.give_way(cx);
        cx.notify();
    }

    /// This page shows from now on, from its top.
    fn arrive(&mut self, page: Page) {
        self.removed = None;
        self.scroll.set_offset(Default::default());
        if page != self.page {
            self.first.opened();
        }
        self.page = page;
        if page != Page::History {
            self.history = history::History::default();
        }
        self.side.moved();
        self.interest();
    }

    /// An instance or the form opened. Its page shows it.
    fn show_inside(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Instances && self.projects.read(cx).is_inside() {
            self.arrive(Page::Instances);
        }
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
            Page::Instances => self.projects.read(cx).focus_handles(cx),
            Page::History => self.history.focus_handles(window, cx),
            Page::Now if self.is_macus() => self.first_handles(cx),
            Page::Now | Page::Map => Vec::new(),
        }
    }

    /// Move focus to the open page if the control that had it is gone. Focus
    /// anywhere else is the owner's choice, so leave it there.
    fn keep_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focused =
            |handles: &[FocusHandle]| handles.iter().any(|h| h.contains_focused(window, cx));
        let content_gone = focused(&self.page_focus) && !focused(&self.page_handles(window, cx));
        let pages = self.pages();
        // The sidebar of Macus has one handle, which is always there.
        let every = [Page::Now, Page::Map, Page::Instances, Page::History];
        let page_gone = every
            .into_iter()
            .find(|page| !pages.contains(page) && self.focus[*page as usize].is_focused(window));
        // Omacus has no such sidebar.
        let content_gone = content_gone || (!self.is_macus() && self.side.focus.is_focused(window));
        if let Some(page) = page_gone {
            if page != Page::Now {
                self.removed = page_gone;
            }
            self.scroll.set_offset(Default::default());
        }
        if content_gone || page_gone.is_some() {
            let inside = match self.page {
                Page::Instances if content_gone => self.projects.read(cx).fallback(window, cx),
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

impl Workspace {
    /// The bar above the open page of Macus.
    fn title_bar(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let bar = match self.page {
            Page::Now => {
                let focus = &self.first.connect_agent;
                let connect = self.can_connect_agent().then(|| {
                    let name = "Connect an agent";
                    let plus = titlebar::Control::icon("connect-agent", icons::ADD, name, focus);
                    Group::new([plus.on_press(
                        cx.listener(|this, _, window, cx| this.connect_agent(window, cx)),
                    )])
                });
                TitleBar::untitled().children(connect)
            }
            Page::Map => TitleBar::new("Map"),
            Page::History => TitleBar::new("History").subtitle("Requests recorded on this Mac"),
            Page::Instances => self
                .projects
                .update(cx, |projects, cx| projects.title_bar(cx)),
        };
        let find = find::READY.then(|| Group::new([titlebar::Control::find(&self.find)]));
        bar.children(find).into_any_element()
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        if let Some(setup) = &self.setup {
            return div()
                .size_full()
                .text_color(rgb(p.text))
                .child(setup.clone())
                .into_any_element();
        }
        if let Some(cover) = self.cover_view(window, cx) {
            let root = settings::menus(div(), &cx.entity(), self)
                .size_full()
                .text_color(rgb(p.text));
            // In the first run it is the whole app.
            if self.first_run() {
                return root.bg(rgb(p.canvas)).child(cover).into_any_element();
            }
            let sidebar = self.sidebar(window, cx);
            let page = div().flex_1().min_w_0().h_full().bg(rgb(p.canvas));
            return root
                .flex()
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if project::is_back(&event.keystroke) {
                        this.leave_ready(window, cx);
                        cx.stop_propagation();
                    }
                }))
                .child(sidebar)
                .child(page.child(cover))
                .into_any_element();
        }
        self.keep_focus(window, cx);
        self.projects
            .update(cx, |projects, cx| projects.follow_question(window, cx));
        self.follow_now(cx);
        // With Settings in front, that window says what changes.
        let mut front = !self.settings_in_front(cx);
        let status = panel::Status::new(&self.observation, p);
        let connection = self.observation.connection();
        // Without access, the announcement is all that the page shows.
        let (content, announcement) = if self.page == Page::Instances {
            let facts = project::Facts {
                status: &status,
                detail: &self.detail,
                restricted: self.restricted,
                clock: self.clock,
            };
            let (panel, announcement, own) = self
                .projects
                .update(cx, |projects, cx| projects.draw(facts, window, cx));
            front |= own;
            (Some(panel), announcement)
        } else if self.page == Page::Now && self.is_macus() {
            let (page, words) = self.first_page(&status, window, cx);
            let (words, news) = self
                .projects
                .update(cx, |projects, _| projects.announce(&words, p));
            front |= news;
            (Some(page), words)
        } else if self.page == Page::Map {
            let (page, words) = map::page(self, window, cx);
            (Some(page), words)
        } else if self.page == Page::Now {
            let panel = self.now_panel(p).into_any_element();
            (Some(panel), self.now.said())
        } else if matches!(connection, Connection::Denied | Connection::Incompatible) {
            let message = if self.detail.is_empty() {
                diagnostic(connection).0.to_owned()
            } else {
                self.detail.clone()
            };
            (None, message)
        } else {
            let macus = self.is_macus();
            let filter = self.awaiting_filter;
            let panel = self.history.panel(filter, macus, window, cx);
            let announcement = self.history.announcement(window, cx);
            (panel.map(IntoElement::into_any_element), announcement)
        };
        let said = self.voice.say(&announcement, front);
        // The page still shows what it does not announce.
        let shown = (content.is_none() && said != announcement).then(|| announcement.clone());
        let content = content.or_else(|| {
            shown.map(|text| {
                div()
                    .id("workspace-reason")
                    .role(Role::Group)
                    .aria_label(text.clone())
                    .flex_1()
                    .p(px(theme::GUTTER))
                    .child(text)
                    .into_any_element()
            })
        });
        // One region for every page and state. Orca ignores a region that was
        // removed and then added again under the same ID.
        let live = LiveRegion::new("workspace-status", said);
        let live = if content.is_some() {
            live.absolute().size_0().overflow_hidden()
        } else {
            live.flex_1().p(px(theme::GUTTER))
        };
        self.page_focus = self.page_handles(window, cx);
        let (sidebar, bar) = match self.is_macus() {
            true => (self.sidebar(window, cx), self.title_bar(cx)),
            false => (self.navigation(window, cx), self.header(&status, p, cx)),
        };
        settings::menus(div(), &cx.entity(), self)
            .size_full()
            .flex()
            .text_color(rgb(p.text))
            .text_size(px(theme::CONTROL))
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
                let taken = this
                    .projects
                    .update(cx, |projects, cx| projects.key(key, window, cx));
                if taken {
                    cx.stop_propagation();
                    return;
                }
                let projects = this.projects.read(cx);
                let (inside, scrolls) = (projects.is_inside(), projects.scrolls_itself());
                if this.page != Page::History && !scrolls {
                    let scroll = &this.scroll;
                    let offset = scroll.offset();
                    let height = scroll.bounds().size.height;
                    let bottom = -scroll.max_offset().y;
                    let y = match key.key.as_str() {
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
                if this.is_macus() {
                    // One level up. Now is the last.
                    if project::is_back(key) && this.page != Page::Now {
                        this.go(Place::Now, window, cx);
                        cx.stop_propagation();
                    }
                    return;
                }
                // Inside an instance or the form only the sidebar switches pages.
                if inside && !this.focus.iter().any(|page| page.is_focused(window)) {
                    return;
                }
                match key.key.as_str() {
                    "up" => this.step(-1, window, cx),
                    "down" => this.step(1, window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(sidebar)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .bg(rgb(p.canvas))
                    .flex_col()
                    .child(bar)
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
#[path = "workspace_tests.rs"]
mod tests;
