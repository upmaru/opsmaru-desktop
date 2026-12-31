//! The pages of projects, in one view: the instances of one, the agents that
//! have it, an open instance with its shell, the form for a new one, and the
//! actions. The frame passes on
//! what the product says and shows what this draws. This never reaches into the
//! frame. It asks with [`page::Ask`], as every page, and with [`Ask`].
use super::*;
use crate::page::{Drawn, Facts, PageView};
use access::known;
use gpui_kit::{AnyElement, EventEmitter, Keystroke, ScrollHandle};
use observation::{
    CREATION_PROJECT, Instance, InstanceKey, InstanceState, Instances, Opened, ShellUser, visible,
};
use std::rc::Rc;
use titlebar::{Control, Group, TitleBar};

pub(crate) mod agents;
pub(super) mod beside;
pub mod card;
mod platform;
pub(super) mod tiles;

/// What only this page asks for.
pub(super) enum Ask {
    /// An instance or the form opened, maybe from another page. Show it.
    Inside,
    /// Open a shell for this user in the open instance.
    Shell(ShellUser),
    /// Whether the owner confirmed quitting at the shell question.
    QuitAnswered(bool),
    /// Open the card for this change of the project with this ID.
    Change(String, agents::Change),
}

/// The keys that go up one level.
pub(super) fn is_back(key: &Keystroke) -> bool {
    match key.key.as_str() {
        "escape" => !key.modifiers.modified(),
        "[" => key.modifiers.platform,
        _ => false,
    }
}

pub(super) struct Projects {
    facts: Rc<Facts>,
    /// What Macus says about the projects of agents.
    agents: agents::Board,
    /// To the selected installation, as the frame observes it.
    pub(super) connection: Connection,
    /// The entries of the projects in the sidebar.
    pub(super) entry: FocusHandle,
    /// Where the page is scrolled to. The frame shares it.
    pub(super) scroll: ScrollHandle,
    pub(super) instances: instances::List,
    /// The confirmation and the result of an action on an instance.
    pub(super) board: actions::Board,
    /// The form for a new instance, and what became of it.
    pub(super) creation: creation::Board,
    pub(super) shells: shell::Shells,
    /// The page is narrow, as last drawn. The bar is drawn after it.
    pub(super) narrow: bool,
}

impl EventEmitter<Ask> for Projects {}
impl EventEmitter<page::Ask> for Projects {}

impl Projects {
    pub(super) fn new(facts: Rc<Facts>, cx: &mut Context<Self>) -> Self {
        Self {
            connection: facts.observation.connection(),
            entry: facts.entry.clone(),
            scroll: facts.scroll.clone(),
            facts,
            agents: agents::Board::new(cx),
            instances: instances::List::new(cx),
            board: actions::Board::new(cx),
            creation: creation::Board::new(cx),
            shells: Default::default(),
            narrow: false,
        }
    }

    /// See [`Workspace::offer_instances`].
    pub(super) fn offer(
        &mut self,
        connect: impl Fn() + 'static,
        open: impl Fn(Option<InstanceKey>) + 'static,
    ) {
        self.instances.actions = Some(instances::Actions {
            connect: Rc::new(connect),
            open: Rc::new(open),
        });
    }

    /// See [`Workspace::offer_details`].
    pub(super) fn offer_details(&mut self, select: impl Fn(Option<InstanceKey>) + 'static) {
        self.instances.on_select = Some(Rc::new(select));
    }

    /// The owner chose to connect the app to workloads.
    pub(super) fn connect(&self, cx: &mut Context<Self>) {
        if self.instances.can_connect()
            && let Some(actions) = self.instances.actions.clone()
        {
            (actions.connect)();
            cx.notify();
        }
    }

    /// The connection to the selected installation is this one from now on.
    pub(super) fn connected(&mut self, connection: Connection) {
        self.connection = connection;
        self.agents.follow(connection);
    }

    /// The owner may no longer see any of it, or it is of another installation.
    pub(super) fn clear(&mut self) {
        self.instances.clear();
        self.agents.clear();
    }

    /// The page is below another one, so it does not show.
    pub(super) fn covered(&mut self) {
        self.agents.forget();
    }

    pub(super) fn update(
        &mut self,
        listed: Option<Instances>,
        opened: Option<Opened>,
        cx: &mut Context<Self>,
    ) {
        let state = listed.as_ref().map(|data| data.state);
        // The app has no access to workloads any more.
        if let Some(InstanceState::NotConnected | InstanceState::Removed) = state
            && (self.is_connected() || self.agents.has_any())
        {
            self.agents.clear();
        }
        let listed = listed.and_then(|data| known(self.connection, data));
        self.instances.update(listed);
        self.instances.follow(state, opened, cx);
    }

    /// The gateway sent the instances, or did before. That shows that it
    /// trusts this app.
    pub(super) fn is_connected(&self) -> bool {
        use InstanceState::{Current, NotCurrent};
        let data = self.instances.data.as_ref();
        data.is_some_and(|data| matches!(data.state, Current | NotCurrent(_)))
    }

    /// Whether this instance is open.
    pub(super) fn shows(&self, instance: &Instance) -> bool {
        let opened = self.instances.opened.as_ref();
        opened.is_some_and(|open| *open.key() == instance.key())
    }

    /// The list as a page may show it.
    pub(super) fn list(&self) -> Option<Instances> {
        let data = self.instances.data.clone();
        data.and_then(|data| known(self.connection, data))
    }

    /// Each step of an action or a creation once, between what the page says,
    /// and whether there is one now.
    pub(super) fn announce(&mut self, page: &str, p: Palette) -> (String, bool) {
        let said = self.board.announce(page.to_owned(), p);
        let said = self.creation.announce(said, p);
        let news = said != page;
        (said, news)
    }

    /// What became of an action or a creation, for Now.
    pub(super) fn lines(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let data = self.list();
        let current = data.filter(|data| data.state == InstanceState::Current);
        let rows = current.as_ref().map(|data| &data.rows);
        let creation = self.creation_line(cx);
        let action = self.action_line(actions::Among::All, rows, cx);
        creation.into_iter().chain(action).collect()
    }

    /// What can have focus in these lines.
    pub(super) fn line_handles(&self) -> Vec<FocusHandle> {
        let mut handles = self.creation_line_handles();
        handles.extend(self.action_handles(true));
        handles
    }

    /// The way back from an instance or the form.
    pub(super) fn back(&self) -> Option<&FocusHandle> {
        match &self.instances.opened {
            Some(open) => Some(open.back()),
            None => self.creation.form_back(),
        }
    }

    /// Of an open instance or the form.
    pub(super) fn title(&self) -> Option<String> {
        match &self.instances.opened {
            Some(instance) => Some(instance.title()),
            None if self.creation.has_form() => Some("Create an instance".into()),
            None => None,
        }
    }

    pub(super) fn has_open(&self) -> bool {
        self.instances.opened.is_some()
    }

    /// An instance or the form shows instead of the list.
    pub(super) fn is_inside(&self) -> bool {
        self.has_open() || self.creation.has_form()
    }

    /// From an instance or the form to the list. False if that is open.
    pub(super) fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let inside = self.is_inside();
        if self.has_open() {
            self.close_instance(window, cx);
        } else if inside {
            self.leave_form(window, cx);
        }
        inside
    }

    /// The owner is on another page. The product does not know that this ends
    /// the shell, the form and the question, so each is ended here. The list
    /// stays, because every page can show it.
    pub(super) fn leave(&mut self) {
        self.creation.drop_form();
        self.instances.leave();
        self.agents.forget();
        self.withdraw_action();
    }

    /// What the page holds now that can go away.
    pub(super) fn handles(&self, cx: &App) -> Vec<FocusHandle> {
        if let Some(handles) = self.form_handles() {
            return handles;
        }
        let mut handles = self.instances.focus_handles(cx);
        if !self.has_open() {
            handles.extend(self.agent_handles());
        }
        handles.extend(self.panel_handles());
        handles.extend(self.action_handles(false));
        if !self.has_open() && self.instances.project() == CREATION_PROJECT {
            handles.extend(self.create_handle());
            handles.extend(self.creation_line_handles());
        }
        handles
    }
}

impl PageView for Projects {
    fn receive(&mut self, facts: Rc<Facts>) {
        self.facts = facts;
        self.follow_panel();
    }

    /// The bar above the project, or above what is open in it.
    fn title_bar(&mut self, cx: &mut Context<Self>) -> TitleBar {
        let project = visible(self.instances.project());
        let back = self.back().cloned().map(|focus| {
            let name = format!("Back to {project}");
            let back = Control::icon("back", icons::BACK, name, &focus);
            Group::new([back.on_press(cx.listener(|this, _, window, cx| {
                this.go_back(window, cx);
            }))])
        });
        if let (Some(back), Some(title)) = (back, self.title()) {
            let bar = TitleBar::new(title).back(back);
            return match self.has_open() {
                true => self.instance_bar(bar, cx),
                false => bar.subtitle(project),
            };
        }
        let mac = sidebar::this_mac();
        let count = self.count();
        let bar = match count {
            // No number, because the project is not there at all.
            _ if self.is_gone() => TitleBar::new(project).subtitle("Gone from Incus"),
            // The rest of a partial list can include this agent project.
            Some(0) if self.for_agents().is_some() && self.list().is_some_and(|list| list.more) => {
                TitleBar::new(project)
            }
            None => TitleBar::new(project),
            Some(1) => TitleBar::new(project).subtitle(format!("1 instance on {mac}")),
            Some(n) => TitleBar::new(project).subtitle(format!("{n} instances on {mac}")),
        };
        // An empty page has the button itself, as its main one.
        let current = self.connection == Connection::Live
            && self
                .list()
                .is_some_and(|data| data.state == InstanceState::Current);
        let empty = current && count == Some(0);
        let create = (self.instances.project() == CREATION_PROJECT && !empty)
            .then(|| self.create_control(cx));
        bar.children(create.flatten().map(|create| Group::new([create])))
            .children(self.looks(cx))
    }

    fn draw(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Drawn {
        self.narrow = instance::is_narrow(window);
        let facts = self.facts.clone();
        let (page, shown) = match self.is_inside() {
            true => {
                // The page of the project does not show.
                self.agents.forget();
                self.instances_panel(&facts, window, cx)
            }
            false => {
                self.ask_for_details();
                match self.is_gone() {
                    true => self.gone_page(&facts, window, cx),
                    false => self.instances_panel(&facts, window, cx),
                }
            }
        };
        self.note_agent_focus(window);
        let (said, news) = self.announce(&shown, palette(cx));
        // Settings says when the connection is lost, but not that a shell
        // ended, and nothing about an open instance.
        let shell = self.instances.opened.as_ref();
        let shell = shell.is_some_and(|open| open.shell.shown());
        let inside = self.is_inside() || self.instances.words.speaks();
        let inside = inside && self.connection == Connection::Live;
        Drawn::new(page, said).own(news || shell || inside)
    }

    fn focus_handles(&self, _: &Window, cx: &App) -> Vec<FocusHandle> {
        self.handles(cx)
    }

    /// Where focus goes when a control that had it is gone, if not to the
    /// page's own entry in the sidebar.
    fn fallback(&self, window: &Window, cx: &App) -> Option<FocusHandle> {
        self.creation_fallback()
            .or_else(|| self.action_fallback(window))
            .or_else(|| self.instances.fallback(cx))
    }

    fn opened(&mut self, _: &mut Context<Self>) {
        self.agents.open();
    }

    fn hidden(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.instances.hide();
        self.agents.hide();
        self.cancel_action(window, cx);
    }

    fn stay_away(&mut self) {
        self.instances.stay_away();
    }

    /// Escape closes a confirmation in the details before anything else.
    fn key_first(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let closes = key.key == "escape" && is_back(key) && self.board.inline().is_some();
        if closes {
            self.cancel_action(window, cx);
        }
        closes
    }

    fn key(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let back = is_back(key);
        if key.key == "escape"
            && let Some(open) = &mut self.instances.opened
            && open.clear_from_agents(window, cx)
        {
            return true;
        }
        if back && self.go_back(window, cx) {
            return true;
        }
        // What is open on the page goes first.
        if back && key.key == "escape" && self.deselect() {
            cx.notify();
            return true;
        }
        if key.key != "enter" {
            return false;
        }
        if !self.is_inside()
            && let Some(instance) = self.instances.focused(window, cx)
        {
            self.open_listed(instance, window, cx);
            return true;
        }
        if let Some(open) = &self.instances.opened
            && open.agents_focused(window, cx)
        {
            open.go_to_process(window, cx);
            return true;
        }
        false
    }

    /// A table scrolls itself, and so does a terminal. Tiles do not.
    fn scrolls_itself(&self, _: &App) -> bool {
        let opened = self.instances.opened.as_ref();
        opened.is_some_and(|open| open.shell.shown())
            || self.instances.shows_rows()
                && self.instances.look == tiles::Look::List
                && !self.creation.has_form()
    }
}
