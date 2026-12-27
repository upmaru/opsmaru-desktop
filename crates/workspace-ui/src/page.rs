//! What the frame and a page know of each other, and nothing else. The frame
//! gives a page the current [`Facts`]. The page asks with [`Ask`], and gives
//! its bar, its content, what the live region says and what can have the
//! focus. `docs/workspace/README.md` says how to build a page with it.
use crate::{panel::Status, place::Place, settings::Tab, status::State, titlebar::TitleBar};
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Keystroke, ScrollHandle, Window,
    prelude::*,
};
use observation::{
    Connection, Health, Instances, Observation, Page, Product,
    pairing::{Agent, Standing},
};
use std::{rc::Rc, time::SystemTime};

/// What the app knows when it draws. Nothing here was read for a page.
#[derive(Clone)]
pub(crate) struct Facts {
    /// The connection to the selected installation, and what it said last.
    pub(crate) observation: Observation,
    /// What the product says about its state, in its own words.
    pub(crate) detail: String,
    /// The detail is something to show while Macus is ready too.
    pub(crate) restricted: bool,
    /// The time now, for ages and days.
    pub(crate) clock: fn() -> SystemTime,
    /// The product offers instances at all.
    pub(crate) offers_instances: bool,
    /// The list as a page may show it, or none.
    pub(crate) instances: Option<Instances>,
    /// This app has access to workloads, whatever became of the list.
    pub(crate) connected: bool,
    /// The agents that can connect. Empty also if that is not known.
    pub(crate) agents: Vec<(Agent, Standing)>,
    /// Macus said which agents have access.
    pub(crate) agents_known: bool,
    pub(crate) can: Can,
    /// The pages that [`Ask::Go`] can open now.
    #[allow(dead_code)] // Find is the first to list them.
    pub(crate) pages: Vec<Page>,
    /// Why the page that was open is gone. Only Now says it.
    pub(crate) removal: Option<String>,
    /// What is wrong with the place of the app on this Mac.
    pub(crate) location: Option<&'static str>,
    /// Has the focus while the owner is on this page but on no control of it:
    /// the entry in the sidebar.
    pub(crate) entry: FocusHandle,
    /// Of the page. Page Up, Page Down, Home and End move it.
    pub(crate) scroll: ScrollHandle,
}

/// What the owner can do now. A page leaves out what is not possible, and the
/// frame ignores a wish for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Can {
    /// [`Ask::Connect`]
    pub(crate) connect: bool,
    /// [`Place::NewInstance`]
    pub(crate) create: bool,
    /// [`Ask::ConnectAgent`] and [`Ask::Agent`]
    pub(crate) connect_agent: bool,
    /// [`Ask::TryAgain`]
    pub(crate) try_again: bool,
    /// [`Ask::Settings`]
    #[allow(dead_code)] // Find is the first to offer it.
    pub(crate) settings: bool,
}

impl Facts {
    /// Before anything else is known.
    pub(crate) fn new(observation: Observation, entry: FocusHandle, scroll: ScrollHandle) -> Self {
        Self {
            observation,
            detail: String::new(),
            restricted: false,
            clock: SystemTime::now,
            offers_instances: false,
            instances: None,
            connected: false,
            agents: Vec::new(),
            agents_known: false,
            can: Can::default(),
            pages: Vec::new(),
            removal: None,
            location: None,
            entry,
            scroll,
        }
    }

    pub(crate) fn is_macus(&self) -> bool {
        self.observation.product() == Product::Macus
    }

    pub(crate) fn state(&self) -> State {
        State::of(&self.observation)
    }

    /// Macus answers, and says that it is ready.
    pub(crate) fn is_ready(&self) -> bool {
        is_ready(&self.observation)
    }

    /// What the state means, in a sentence.
    pub(crate) fn explanation(&self, status: &Status) -> &'static str {
        status.explanation(&self.observation, &self.detail)
    }
}

pub(crate) fn is_ready(observation: &Observation) -> bool {
    let health = observation.snapshot().map(|s| s.health);
    observation.connection() == Connection::Live && health == Some(Health::Ready)
}

/// What only the frame can do. It asks about a used shell first where that
/// would end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    /// The owner goes on to this place.
    Go(Place),
    /// The owner connects this app to workloads.
    Connect,
    /// Try the connection to Macus now. It starts and changes nothing.
    TryAgain,
    /// The page that connects an agent.
    ConnectAgent,
    /// The access of this agent, on the same page.
    Agent(Agent),
    /// Settings, on this tab or on the one it had last.
    #[allow(dead_code)] // Find is the first page to ask for it.
    Settings(Option<Tab>),
    /// Nothing here can take the focus, so it goes to the sidebar.
    Focus,
}

/// What a page shows, and what the live region says about it.
#[derive(Default)]
pub(crate) struct Drawn {
    /// None if there is nothing more to show than the words.
    pub(crate) page: Option<AnyElement>,
    pub(crate) said: String,
    /// No other window says these words, so they are said also while Settings
    /// is in front.
    pub(crate) own: bool,
    /// The content begins at the top of the window, behind the bar.
    pub(crate) behind: bool,
}

impl Drawn {
    pub(crate) fn new(page: impl IntoElement, said: impl Into<String>) -> Self {
        Self {
            page: Some(page.into_any_element()),
            said: said.into(),
            ..Self::default()
        }
    }

    /// The words are all that there is to show.
    pub(crate) fn only(said: impl Into<String>) -> Self {
        Self {
            said: said.into(),
            ..Self::default()
        }
    }

    pub(crate) fn own(mut self, own: bool) -> Self {
        self.own = own;
        self
    }

    /// For a page whose picture reaches behind the bar. It keeps
    /// `theme::HEADER` free of anything to read or press.
    #[allow(dead_code)] // The picture of Now and the map are the first.
    pub(crate) fn behind(mut self) -> Self {
        self.behind = true;
        self
    }
}

/// A page of its own. The frame calls this, in this order for each drawing:
/// `receive`, `focus_handles`, `draw`, `focus_handles`, `title_bar`. A page
/// calls `cx.notify()` when it has to be drawn again.
pub(crate) trait PageView: EventEmitter<Ask> + Sized + 'static {
    /// The facts for this drawing, and for every key until the next one.
    fn receive(&mut self, facts: Rc<Facts>);

    /// The title, the way back and the controls. The frame adds Find.
    fn title_bar(&mut self, _: &mut Context<Self>) -> TitleBar {
        TitleBar::untitled()
    }

    fn draw(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Drawn;

    /// Everything on the page, or in its bar, that can go away while it has
    /// the focus. If that happens, the focus goes to [`Self::fallback`].
    fn focus_handles(&self, window: &Window, cx: &App) -> Vec<FocusHandle>;

    /// None is the page's entry in the sidebar.
    fn fallback(&self, _: &Window, _: &App) -> Option<FocusHandle> {
        None
    }

    /// The owner came to this page, or chose it again.
    fn opened(&mut self, _: &mut Context<Self>) {}

    /// The owner went to another page.
    fn closed(&mut self, _: &mut Context<Self>) {}

    /// Nobody sees the window any more.
    fn hidden(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    /// The focus is on the page's entry, because the owner chose the page or
    /// because a control that had the focus is gone. The page may take it
    /// once it has something for it, if it is still there.
    fn await_focus(&mut self) {}

    /// The owner goes on in the sidebar. The page leaves the focus there.
    fn stay_away(&mut self) {}

    /// Before any control gets the key, also one that has the focus in the
    /// sidebar. True if that was all. Not for a page with a terminal.
    fn key_first(&mut self, _: &Keystroke, _: &mut Window, _: &mut Context<Self>) -> bool {
        false
    }

    /// After every control. True if the key did something here. Escape first
    /// closes what is open on the page. Then the frame goes one level up.
    fn key(&mut self, _: &Keystroke, _: &mut Window, _: &mut Context<Self>) -> bool {
        false
    }

    /// Page Up, Page Down, Home and End are for something on the page.
    fn scrolls_itself(&self, _: &App) -> bool {
        false
    }
}

/// A page of any kind, for the frame.
pub(crate) trait AnyPage {
    fn receive(&self, facts: Rc<Facts>, cx: &mut App);
    fn title_bar(&self, cx: &mut App) -> TitleBar;
    fn draw(&self, window: &mut Window, cx: &mut App) -> Drawn;
    fn focus_handles(&self, window: &Window, cx: &App) -> Vec<FocusHandle>;
    fn fallback(&self, window: &Window, cx: &App) -> Option<FocusHandle>;
    fn opened(&self, cx: &mut App);
    fn closed(&self, cx: &mut App);
    fn hidden(&self, window: &mut Window, cx: &mut App);
    fn await_focus(&self, cx: &mut App);
    fn stay_away(&self, cx: &mut App);
    fn key_first(&self, key: &Keystroke, window: &mut Window, cx: &mut App) -> bool;
    fn key(&self, key: &Keystroke, window: &mut Window, cx: &mut App) -> bool;
    fn scrolls_itself(&self, cx: &App) -> bool;
}

impl<P: PageView> AnyPage for Entity<P> {
    fn receive(&self, facts: Rc<Facts>, cx: &mut App) {
        self.update(cx, |page, _| page.receive(facts));
    }

    fn title_bar(&self, cx: &mut App) -> TitleBar {
        self.update(cx, |page, cx| page.title_bar(cx))
    }

    fn draw(&self, window: &mut Window, cx: &mut App) -> Drawn {
        self.update(cx, |page, cx| page.draw(window, cx))
    }

    fn focus_handles(&self, window: &Window, cx: &App) -> Vec<FocusHandle> {
        self.read(cx).focus_handles(window, cx)
    }

    fn fallback(&self, window: &Window, cx: &App) -> Option<FocusHandle> {
        self.read(cx).fallback(window, cx)
    }

    fn opened(&self, cx: &mut App) {
        self.update(cx, |page, cx| page.opened(cx));
    }

    fn closed(&self, cx: &mut App) {
        self.update(cx, |page, cx| page.closed(cx));
    }

    fn hidden(&self, window: &mut Window, cx: &mut App) {
        self.update(cx, |page, cx| page.hidden(window, cx));
    }

    fn await_focus(&self, cx: &mut App) {
        self.update(cx, |page, _| page.await_focus());
    }

    fn stay_away(&self, cx: &mut App) {
        self.update(cx, |page, _| page.stay_away());
    }

    fn key_first(&self, key: &Keystroke, window: &mut Window, cx: &mut App) -> bool {
        self.update(cx, |page, cx| page.key_first(key, window, cx))
    }

    fn key(&self, key: &Keystroke, window: &mut Window, cx: &mut App) -> bool {
        self.update(cx, |page, cx| page.key(key, window, cx))
    }

    fn scrolls_itself(&self, cx: &App) -> bool {
        self.read(cx).scrolls_itself(cx)
    }
}

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
