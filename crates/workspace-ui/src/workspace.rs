//! The frame: which page is open, what it shows of the observation, and what
//! goes on in the window around it. Only the caller supplies observations.
use super::*;
use crate::{
    page::{AnyPage, Can, Drawn, Facts},
    place::Place,
    project::Projects,
};
use gpui_kit::{Keystroke, component::WindowExt};
use observation::{
    Action, Actions, Creations, Instance, InstanceKey, InstanceState, Order, ShellUser,
};
use std::{rc::Rc, sync::Arc};
use titlebar::Group;

pub(crate) mod overlay;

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
    /// The first page of Omacus. It is part of the frame.
    pub(super) now: omacus::Now,
    /// The first page of Macus.
    pub(super) first: Entity<now::Now>,
    pub(super) side: sidebar::Side,
    pub(super) map: Rc<dyn AnyPage>,
    pub(super) history: Entity<history::History>,
    /// The pages of instances, once the product offers them.
    pub(super) projects: Entity<Projects>,
    pub(super) offers_instances: bool,
    /// Lies over the page while it is open.
    pub(super) find: Rc<dyn AnyPage>,
    /// Of the control at the right of every bar.
    find_focus: FocusHandle,
    /// Find is open, so the keys are not for the page.
    finding: bool,
    pub(super) overlay: overlay::Overlay,
    /// Tells the adapter to try the connection now.
    pub(super) again: Option<Box<dyn Fn()>>,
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
    pub(super) cover: Option<cover::Cover>,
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
        let entry = if macus { &side.focus } else { &focus[0] };
        window.focus(entry, cx);
        let identity = identity(&observation);
        let scroll = gpui_kit::ScrollHandle::default();
        // Each page gets the facts of the moment before it is drawn.
        let facts = Facts::new(observation.clone(), side.focus.clone(), scroll.clone());
        let facts = Rc::new(facts);
        let first = cx.new(|cx| now::Now::new(facts.clone(), cx));
        Self::listen(&first, window, cx);
        // The embedded review app has no observation adapter to bind.
        cx.observe_window_visibility(window, |this, visibility, _, cx| {
            this.visible = visibility.is_visible();
            if !this.visible {
                this.hide_cards(cx);
                this.first.update(cx, |now, _| now.hide_requests());
                cx.notify();
            }
        })
        .detach();
        let history = cx.new(|_| history::History::new(facts.clone()));
        Self::listen(&history, window, cx);
        let map = cx.new(|cx| map::MapPage::new(facts.clone(), window, cx));
        Self::listen(&map, window, cx);
        let find = cx.new(|cx| find::Find::new(facts.clone(), window, cx));
        Self::listen(&find, window, cx);
        let projects = cx.new(|cx| Projects::new(facts, cx));
        Self::listen(&projects, window, cx);
        cx.subscribe_in(&projects, window, |this, _, ask, window, cx| match ask {
            project::Ask::Inside => this.show_inside(cx),
            project::Ask::Shell(user) => this.start_shell(user.clone(), window, cx),
            project::Ask::QuitAnswered(quit) => this.after_quit_question(*quit, window, cx),
            project::Ask::Change(id, change) => this.change_project(id, *change, window, cx),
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
            first,
            side,
            map: Rc::new(map),
            history,
            projects,
            offers_instances: false,
            find: Rc::new(find),
            find_focus: cx.focus_handle().tab_stop(true),
            finding: false,
            overlay: Default::default(),
            again: None,
            opener: None,
            observe: None,
            visible: true,
            removed: None,
            page_focus: Vec::new(),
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
        cx.observe_window_visibility(window, |this, _, window, cx| {
            this.interest();
            if !this.visible {
                for view in this.views() {
                    view.hidden(window, cx);
                }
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

    /// Read the instance whose details show beside the others. `select` gets it
    /// as soon as the owner selects it, and none when they close the details.
    /// It has to wait until the selection rests. If the owner opens the same
    /// instance, only the `open` of [`Self::offer_instances`] gets it, and the
    /// reading goes on. Without this call the details have only what the list
    /// says.
    pub fn offer_details(
        &mut self,
        select: impl Fn(Option<observation::InstanceKey>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.projects.update(cx, |projects, cx| {
            projects.offer_details(select);
            cx.notify();
        });
    }

    /// Offer to try the connection again at once. It must not start, stop or
    /// change anything. Without this call there is no **Try Again**.
    pub fn offer_try_again(&mut self, again: impl Fn() + 'static, cx: &mut Context<Self>) {
        self.again = Some(Box::new(again));
        cx.notify();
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
        // No answer to an agent is implied by asking to quit. The shell
        // question must have the only focus trap and return to the terminal.
        self.before_quit(window, cx);
        let asked = self.projects.update(cx, |projects, cx| {
            projects.asks_to_leave(shell::Leave::Quit, window, cx)
        });
        if !asked {
            self.close_card(cx);
        }
        !asked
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
        self.withdraw_cards(cx);
        self.first.update(cx, |now, _| now.forget_requests());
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
            pages.extend(adapter.then_some(Map));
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
        page::is_ready(&self.observation)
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
                projects.update(update.instances, update.opened, cx)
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
            self.history
                .update(cx, |history, cx| history.update(access, cx));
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
            .update(cx, |projects, _| projects.connected(connection));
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
            self.first.update(cx, |now, _| now.forget_requests());
            self.history.update(cx, |history, _| history.clear());
            self.projects.update(cx, |projects, _| projects.clear());
            self.removed = None;
        }
        // After the projects of another installation are gone, so that nothing
        // is read of them.
        if changed || !self.is_ready() {
            self.withdraw_cards(cx);
        }
        if changed {
            self.overlay.source += 1;
            self.projects
                .update(cx, |projects, _| projects.creation.drop_form());
            if let Some(ready) = &self.ready {
                ready.update(cx, |ready, _| ready.forget_latest());
            }
        }
        if !self.is_ready() {
            self.first.update(cx, |now, _| now.requests_last_known());
        }
        let pages = self.pages();
        self.removed = self.removed.filter(|page| !pages.contains(page));
        let gone = !pages.contains(&self.page);
        if gone {
            self.removed = Some(self.page).filter(|page| *page != Page::Now);
            self.turn(Page::Now, cx);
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
        if !self.is_macus() || !self.has_lost_workloads(cx) {
            return;
        }
        self.close_project_card(cx);
        if self.page == Page::Instances {
            self.projects.update(cx, |projects, _| projects.leave());
            self.arrive(Page::Now, cx);
            cx.notify();
        }
    }

    /// The app may not see what runs in Macus, or not yet.
    pub(crate) fn has_lost_workloads(&self, cx: &App) -> bool {
        let list = &self.projects.read(cx).instances;
        let state = list.data.as_ref().map(|data| data.state);
        matches!(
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
        )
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
        if self.has_card() || !self.pages().contains(&page) {
            return;
        }
        let projects = self.projects.read(cx);
        // A link from Find or Map can still name an older instance.
        let place = match place {
            Place::Instance(row) | Place::Details(row)
                if projects.gone_from_incus(&row.project) =>
            {
                Place::Project(row.project.clone())
            }
            other => other,
        };
        let inside = projects.is_inside();
        let shown = match &place {
            Place::Instance(instance) => projects.shows(instance),
            Place::NewInstance if !projects.can_create() => return,
            Place::NewInstance => projects.creation.has_form(),
            _ => false,
        };
        if shown {
            if self.cover.as_ref().is_some_and(|cover| !cover.is_first()) {
                self.leave_ready(window, cx);
            }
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
        if let Place::Instance(_) | Place::NewInstance = place {
            // It opens on the page of its project, which then shows.
            self.side.moved();
            return self.projects.update(cx, |projects, cx| {
                if inside {
                    projects.leave();
                }
                match place {
                    Place::Instance(instance) => projects.open_listed(instance, window, cx),
                    _ => projects.open_form(None, window, cx),
                }
            });
        }
        if back
            && self
                .projects
                .update(cx, |projects, cx| projects.go_back(window, cx))
        {
            self.side.moved();
            return;
        }
        self.arrive(page, cx);
        self.projects.update(cx, |projects, _| {
            if !back {
                projects.leave();
            }
            match &place {
                Place::Project(name) => projects.instances.choose(name),
                Place::Details(instance) => projects.instances.show(instance),
                _ => {}
            }
        });
        window.focus(self.focus(page), cx);
        if let Some(view) = self.view() {
            view.await_focus(cx);
        }
        // Without access there is no project to show.
        self.give_way(cx);
        cx.notify();
    }

    /// This page shows from now on, from its top.
    fn arrive(&mut self, page: Page, cx: &mut Context<Self>) {
        self.removed = None;
        self.scroll.set_offset(Default::default());
        self.turn(page, cx);
        self.side.moved();
        self.interest();
    }

    /// Tell the pages which of them is open from now on.
    fn turn(&mut self, page: Page, cx: &mut Context<Self>) {
        if page != self.page
            && let Some(view) = self.view()
        {
            view.closed(cx);
        }
        self.page = page;
        if let Some(view) = self.view() {
            view.opened(cx);
        }
    }

    /// An instance or the form opened. Its page shows it.
    fn show_inside(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Instances && self.projects.read(cx).is_inside() {
            self.arrive(Page::Instances, cx);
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
        let Some(view) = self.top() else {
            return Vec::new();
        };
        let mut handles = view.focus_handles(window, cx);
        if self.page == Page::Now && !self.finding {
            // The lines about an action or a creation, which Now shows.
            handles.extend(self.projects.read(cx).line_handles());
        }
        handles
    }

    /// Keys that the page takes before any control gets them.
    fn key_first(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.view().filter(|_| !self.finding);
        if view.is_some_and(|view| view.key_first(key, window, cx)) {
            cx.stop_propagation();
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
            let inside = self.top().filter(|_| content_gone);
            let inside = inside.and_then(|view| view.fallback(window, cx));
            let target = inside.unwrap_or_else(|| self.focus(self.page).clone());
            window.focus(&target, cx);
            if let Some(view) = self.view() {
                view.await_focus(cx);
            }
        }
    }
}

/// The pages, each in a view of its own. `page.rs` is all that they and the
/// frame know of each other.
impl Workspace {
    /// The open page. Now on Omacus is part of the frame.
    pub(super) fn view(&self) -> Option<Rc<dyn AnyPage>> {
        Some(match self.page {
            Page::Now if !self.is_macus() => return None,
            Page::Now => Rc::new(self.first.clone()),
            Page::Map => self.map.clone(),
            Page::History => Rc::new(self.history.clone()),
            Page::Instances => Rc::new(self.projects.clone()),
        })
    }

    /// What has the keys: Find while it is open, and else the page.
    fn top(&self) -> Option<Rc<dyn AnyPage>> {
        match self.finding {
            true => Some(self.find.clone()),
            false => self.view(),
        }
    }

    fn views(&self) -> impl Iterator<Item = Rc<dyn AnyPage>> + use<> {
        let pages: [Rc<dyn AnyPage>; 5] = [
            Rc::new(self.first.clone()),
            Rc::new(self.history.clone()),
            Rc::new(self.projects.clone()),
            self.map.clone(),
            self.find.clone(),
        ];
        pages.into_iter()
    }

    /// Draw when this page has something new, and do what it asks for.
    pub(super) fn listen<P: page::PageView>(
        page: &Entity<P>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        cx.observe(page, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(page, window, |this, _, ask: &page::Ask, window, cx| {
            this.answer(ask.clone(), window, cx)
        })
        .detach();
    }

    fn answer(&mut self, ask: page::Ask, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_card() {
            return;
        }
        match ask {
            page::Ask::Go(place) => self.go(place, window, cx),
            page::Ask::Connect => self
                .projects
                .update(cx, |projects, cx| projects.connect(cx)),
            page::Ask::TryAgain => {
                if let Some(again) = &self.again {
                    again();
                }
            }
            page::Ask::ConnectAgent => self.connect_agent(window, cx),
            page::Ask::Agent(agent) => self.manage_agent(agent, window, cx),
            page::Ask::Settings(tab) => self.open_settings(tab, cx),
            page::Ask::Focus => window.focus(self.focus(self.page), cx),
        }
    }

    /// What the app knows now.
    pub(super) fn facts(&self, cx: &App) -> Rc<Facts> {
        let projects = self.projects.read(cx);
        let known = self.agents(cx);
        let entry = self.focus(self.page).clone();
        Rc::new(Facts {
            detail: self.detail.clone(),
            restricted: self.restricted,
            clock: self.clock,
            offers_instances: self.offers_instances,
            instances: projects.list(),
            connected: projects.is_connected(),
            agents: self.agents_with_access(cx),
            agent_route: self
                .ready
                .as_ref()
                .map(|r| r.read(cx).route().clone())
                .unwrap_or_default(),
            agents_known: matches!(known, Some(ready::Known::Grants(_))),
            can: Can {
                connect: projects.instances.can_connect(),
                create: projects.can_create(),
                connect_agent: self.can_connect_agent(),
                try_again: self.again.is_some(),
                settings: self.can_open_settings(),
                change_projects: self.can_change_projects(cx),
            },
            pages: self.pages(),
            removal: self.removal(),
            location: self.check.location().and_then(|at| at.warning()),
            ..Facts::new(self.observation.clone(), entry, self.scroll.clone())
        })
    }

    pub(super) fn can_find(&self) -> bool {
        !self.first_run() && !self.has_card()
    }

    /// Open Find over the page. Ready goes, because Find leads on from there.
    pub(super) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // An open question comes first.
        if !self.can_find() || window.has_active_dialog(cx) {
            return;
        }
        if self.cover.is_some() {
            self.leave_ready(window, cx);
        }
        self.overlay.find_requested = true;
        self.find.clone().opened(cx);
        cx.notify();
    }

    /// The bar above the open page of Macus.
    fn title_bar(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let bar = self.view().map(|view| view.title_bar(cx));
        let find = Group::new([titlebar::Control::find(&self.find_focus)]);
        bar.unwrap_or_else(titlebar::TitleBar::untitled)
            .child(find)
            .into_any_element()
    }

    /// The open page, and what is said about it.
    fn draw_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Drawn {
        let p = palette(cx);
        let Some(view) = self.view() else {
            return Drawn::new(self.now_panel(p), self.now.said());
        };
        if self.page != Page::Now {
            return view.draw(window, cx);
        }
        let lines = self.projects.update(cx, |projects, cx| projects.lines(cx));
        self.first.update(cx, |now, _| now.take_lines(lines));
        let drawn = view.draw(window, cx);
        let (said, news) = self
            .projects
            .update(cx, |projects, _| projects.announce(&drawn.said, p));
        Drawn { said, ..drawn }.own(news)
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        if self.setup.is_some() || self.cover.is_some() {
            self.projects.update(cx, |projects, _| projects.covered());
        }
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
            // In the first run it is the whole app, with a ground of its own.
            if self.first_run() {
                return root.child(cover).into_any_element();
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
        let facts = self.facts(cx);
        if let Some(view) = self.view() {
            view.receive(facts.clone(), cx);
        }
        // Deadlines apply to the sidebar on every page. A clock jump can
        // also remove the row that had focus before a review.
        self.first
            .update(cx, |now, cx| now.check_waiting(self.clock, window, cx));
        self.follow_project_card(window, cx);
        self.restore_focus(window, cx);
        self.keep_focus(window, cx);
        self.projects
            .update(cx, |projects, cx| projects.follow_question(window, cx));
        self.follow_now(cx);
        // With Settings in front, that window says what changes.
        let front = !self.settings_in_front(cx);
        let drawn = self.draw_page(window, cx);
        self.find.receive(facts, cx);
        let over = self.find.draw(window, cx);
        let over = Some(over).filter(|over| over.page.is_some());
        self.finding = over.is_some();
        self.overlay.find_requested = false;
        let (behind, words) = (drawn.behind, drawn.said);
        let (speaks, own) = match &over {
            Some(over) => (&over.said, over.own),
            None => (&words, drawn.own),
        };
        // Only the visible live region counts as an announcement. The page
        // under a card still draws, but the card has its own region.
        let announcement = self.first.update(cx, |now, _| {
            let silent = self.has_card() || !window.is_visible();
            if silent || over.is_some() || !(front || own) {
                let unheard = now.interrupt_arrivals();
                // Voice remembers muted words to avoid repeating Settings.
                // Keep deferred arrivals out of its cache until we can speak.
                return (silent || (over.is_none() && unheard)).then(String::new);
            }
            let sidebar =
                (self.page != Page::Now).then(|| now.sidebar_announcement(speaks, self.clock));
            now.confirm_arrivals();
            sidebar
        });
        let said = self
            .voice
            .say(announcement.as_deref().unwrap_or(speaks), front || own);
        // The page still shows what it does not announce.
        let shown = (drawn.page.is_none() && said != words).then(|| words.clone());
        let content = drawn.page.or_else(|| {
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
            false => {
                let status = panel::Status::new(&self.observation, p);
                (self.navigation(window, cx), self.header(&status, p, cx))
            }
        };
        let content = div()
            .flex()
            .min_h_0()
            .min_w_0()
            .child(live)
            .children(content);
        let page = div().flex().flex_1().min_w_0().bg(rgb(p.canvas)).flex_col();
        let page = match behind {
            false => page.child(bar).child(content.flex_1()),
            // The bar is above the content: it takes the presses, and Tab still
            // comes to it first. No press gets to what else moves the window,
            // so this does it with what the controls leave.
            true => {
                let empty = appearance::moves_window(div().flex_1().h_full());
                let empty = div().id("behind-bar").absolute().inset_0().child(empty);
                page.relative()
                    .child(content.absolute().size_full().tab_group().tab_index(1))
                    .child(
                        div()
                            .relative()
                            .block_mouse_except_scroll()
                            .child(empty)
                            .child(div().relative().child(bar)),
                    )
            }
        };
        let background = settings::menus(div(), &cx.entity(), self)
            .size_full()
            .flex()
            .text_color(rgb(p.text))
            .text_size(px(theme::CONTROL))
            // A focused Kit table dispatches Cancel before raw key events.
            .capture_action(
                cx.listener(|this, _: &gpui_kit::base::actions::Cancel, window, cx| {
                    let escape = Keystroke {
                        key: "escape".into(),
                        ..Default::default()
                    };
                    this.key_first(&escape, window, cx);
                }),
            )
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.key_first(&event.keystroke, window, cx);
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = &event.keystroke;
                // What Find leaves of them is not for the page below it.
                if this.finding {
                    return;
                }
                let view = this.view();
                if view.as_ref().is_some_and(|view| view.key(key, window, cx)) {
                    cx.stop_propagation();
                    return;
                }
                if !view.is_some_and(|view| view.scrolls_itself(cx)) {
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
                let inside = this.projects.read(cx).is_inside();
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
            .child(page)
            .children(over.and_then(|over| over.page));
        // The card is a sibling. Neither its keys nor actions bubble to
        // the page, the terminal, or the workspace shortcuts.
        match self.overlay.view(cx) {
            Some(card) => div()
                .relative()
                .size_full()
                .child(background)
                .child(card)
                .into_any_element(),
            None => background.into_any_element(),
        }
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
