//! The pages of projects, in one view: the instances of one, an open instance
//! with its shell, the form for a new one, and the actions. The frame passes on what
//! the product says and shows what this draws. This never reaches into the
//! frame. It asks with [`Ask`].
use super::*;
use access::known;
use gpui_kit::{AnyElement, EventEmitter, Keystroke, ScrollHandle};
use observation::{
    CREATION_PROJECT, InstanceKey, InstanceState, Instances, Opened, ShellUser, visible,
};
use parts::NoticeLine;
use place::Place;
use status::Meaning;
use std::{rc::Rc, time::SystemTime};
use titlebar::{Control, Group, TitleBar};

/// What only the frame can do.
pub(super) enum Ask {
    /// The owner goes on to this place.
    Go(Place),
    /// An instance or the form opened, maybe from another page. Show it.
    Inside,
    /// Nothing here can take the focus.
    Focus,
    /// Open a shell for this user in the open instance.
    Shell(ShellUser),
}

/// What the frame knows when it draws the page.
#[derive(Clone, Copy)]
pub(super) struct Facts<'a> {
    pub(super) status: &'a panel::Status,
    pub(super) detail: &'a str,
    /// The detail is something to show at every project.
    pub(super) restricted: bool,
    /// Tells how long ago an agent started.
    pub(super) clock: fn() -> SystemTime,
}

impl Facts<'_> {
    /// An upgrade, or instances that nobody can reach now.
    pub(super) fn news(&self) -> Option<AnyElement> {
        self.restricted.then(|| restriction(self.detail))
    }
}

/// The keys that go up one level.
pub(super) fn is_back(key: &Keystroke) -> bool {
    match key.key.as_str() {
        "escape" => !key.modifiers.modified(),
        "[" => key.modifiers.platform,
        _ => false,
    }
}

/// What the product says that it does now, although it can be ready.
pub(super) fn restriction(detail: &str) -> AnyElement {
    let title = "Not everything works right now";
    NoticeLine::new("restriction", Meaning::Progress, title, detail.to_owned()).into_any_element()
}

pub(super) struct Projects {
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
}

impl EventEmitter<Ask> for Projects {}

impl Projects {
    pub(super) fn new(
        connection: Connection,
        entry: FocusHandle,
        scroll: ScrollHandle,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            connection,
            entry,
            scroll,
            instances: instances::List::new(cx),
            board: actions::Board::new(cx),
            creation: creation::Board::new(cx),
            shells: Default::default(),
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

    /// The owner chose to connect the app to workloads.
    pub(super) fn connect(&self, cx: &mut Context<Self>) {
        if self.instances.can_connect()
            && let Some(actions) = self.instances.actions.clone()
        {
            (actions.connect)();
            cx.notify();
        }
    }

    pub(super) fn receive(
        &mut self,
        listed: Option<Instances>,
        opened: Option<Opened>,
        cx: &mut Context<Self>,
    ) {
        let state = listed.as_ref().map(|data| data.state);
        let listed = listed.and_then(|data| known(self.connection, data));
        self.instances.update(listed, cx);
        self.instances.follow(state, opened, cx);
    }

    /// The list as a page may show it.
    pub(super) fn list(&self) -> Option<Instances> {
        let data = self.instances.data.clone();
        data.and_then(|data| known(self.connection, data))
    }

    /// The page, what the live region says, and whether no other window says
    /// that: news of an action, of the form, of an open instance or its shell.
    /// Settings says when the connection is lost, but not that a shell ended.
    pub(super) fn draw(
        &mut self,
        facts: Facts,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, String, bool) {
        let (page, shown) = self.instances_panel(facts, window, cx);
        let (said, news) = self.announce(&shown, palette(cx));
        let shell = self.instances.opened.as_ref();
        let shell = shell.is_some_and(|open| open.shell.shown());
        let inside = self.is_inside() && self.connection == Connection::Live;
        (page, said, news || shell || inside)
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

    /// The bar above the project, or above what is open in it.
    pub(super) fn title_bar(&mut self, cx: &mut Context<Self>) -> TitleBar {
        let project = visible(self.instances.project());
        let back = self.back().cloned().map(|focus| {
            let name = format!("Back to {project}");
            let back = Control::icon("back", icons::BACK, name, &focus);
            Group::new([back.on_press(cx.listener(|this, _, window, cx| {
                this.go_back(window, cx);
            }))])
        });
        if let (Some(back), Some(title)) = (back, self.title()) {
            return TitleBar::new(title).subtitle(project).back(back);
        }
        let mac = sidebar::this_mac();
        let count = self.count();
        let bar = match count {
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

    /// A table scrolls itself, and so does a terminal.
    pub(super) fn scrolls_itself(&self) -> bool {
        let opened = self.instances.opened.as_ref();
        opened.is_some_and(|open| open.shell.shown())
            || self.instances.shows_rows() && !self.creation.has_form()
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
        self.withdraw_action();
    }

    /// Nobody sees the window.
    pub(super) fn hide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.instances.hide();
        self.cancel_action(window, cx);
    }

    /// Whether this key did something here.
    pub(super) fn key(
        &mut self,
        key: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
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
        if key.key != "enter" {
            return false;
        }
        if !self.is_inside()
            && let Some(row) = self.instances.focused_row(window, cx)
        {
            self.open_instance(row, window, cx);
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

    /// What the page holds now that can go away.
    pub(super) fn focus_handles(&self, cx: &App) -> Vec<FocusHandle> {
        if let Some(handles) = self.form_handles() {
            return handles;
        }
        let mut handles = self.instances.focus_handles(cx);
        handles.extend(self.action_handles(false));
        if !self.has_open() && self.instances.project() == CREATION_PROJECT {
            handles.extend(self.create_handle());
            handles.extend(self.creation_line_handles());
        }
        handles
    }

    /// Where focus goes when a control that had it is gone, if not to the
    /// page's own entry in the sidebar.
    pub(super) fn fallback(&self, window: &Window, cx: &App) -> Option<FocusHandle> {
        self.creation_fallback()
            .or_else(|| self.action_fallback(window))
            .or_else(|| self.instances.fallback(cx))
    }
}
