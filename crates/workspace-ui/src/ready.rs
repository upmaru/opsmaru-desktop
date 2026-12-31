//! Ready: connect an agent to a Macus that runs, and see and change what it
//! may do. The product supplies the requests and the command to paste. This
//! crate knows no program and no token, and shows only access that the product
//! reported. It asks when the owner opens the page or presses something on it,
//! and once in each launch by itself, to know which agents have access.
use crate::{Location, access, scroll, setup::Later, theme::palette};
use gpui_kit::{
    ClipboardItem, Context, EventEmitter, FocusHandle, ScrollHandle, Task, WeakFocusHandle, Window,
    component::WindowExt, prelude::*,
};
use observation::pairing::{Access, Agent, Grant, Grants, Standing};
use std::{rc::Rc, time::SystemTime};

pub use crate::access::{ProjectAccess, Projects};
mod view;
mod words;

// In the app's Help menu.
gpui_kit::actions!(macus, [ConnectAgent]);

/// Why a request had no result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// This is not the packaged app.
    NotPackaged,
    /// The bundled helper does not know the request.
    HelperOutdated,
    /// The service that runs does not know the request.
    ServerOutdated,
    NotRunning,
    /// There was no answer to rely on.
    Unclear,
}

/// What the product answers, later.
pub type Reply<T> = Later<Result<T, Trouble>>;

/// What the product supplies. No function may do anything before its result is
/// first polled. Dropping the result of `add` or `remove` after that must not
/// stop the change.
#[derive(Clone)]
pub struct Host {
    /// Where this copy is now. An agent keeps its path.
    pub location: Rc<dyn Fn() -> Location>,
    /// The command that connects this agent, without any secret. None if a
    /// path in it cannot be shown as it is.
    pub command: Rc<dyn Fn(Agent) -> Option<String>>,
    pub list: Rc<dyn Fn() -> Reply<Grants>>,
    /// Issues a token with exactly this access in place of every earlier one.
    pub add: Rc<dyn Fn(Agent, Access) -> Reply<Grant>>,
    pub remove: Rc<dyn Fn(Agent) -> Reply<()>>,
}

/// The owner is done with the page.
pub(crate) struct Done;

/// What the owner pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    /// Opening the page, or **Try Again** after the access could not be read.
    Read {
        again: bool,
    },
    Copy,
    /// The switch, while the agent has a token.
    Change(Access),
    /// **Try Again** while an earlier token still works.
    Repeat(Access),
    Remove,
}

/// The one request under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sent {
    List {
        /// The change before it failed for this reason.
        after: Option<Trouble>,
    },
    Add(Access),
    Remove,
}

enum Answer {
    List(Result<Grants, Trouble>),
    Add(Result<Grant, Trouble>),
    Remove(Result<(), Trouble>),
}

struct Asked {
    press: Press,
    agent: Agent,
    sent: Sent,
    /// The installation or its route changed after this request was sent.
    superseded: bool,
    task: Task<()>,
}

/// The read that nobody asked for.
struct Look {
    installation: u64,
    task: Task<()>,
}

/// What is known of all agents. Only `Grants` can say that none has access.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Known {
    /// Nothing was read yet.
    #[default]
    Reading,
    Grants(Grants),
    /// It could not be read.
    Not(Trouble),
}

fn known(list: Result<Grants, Trouble>) -> Known {
    list.map_or_else(Known::Not, Known::Grants)
}

/// What came of the last press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum News {
    /// `issued` if the agent got this access for it.
    Copied {
        access: Access,
        issued: bool,
    },
    Changed(Access),
    Removed,
    /// The product did not confirm the change.
    Failed(Trouble),
}

impl crate::Workspace {
    /// Review only. The optional callback stands in for choosing a project.
    /// Without it the owner answers in a terminal. No program is run here.
    pub fn rehearse_agent_projects(
        &mut self,
        projects: [Projects; 3],
        open: Option<fn(Agent) -> Projects>,
        cx: &mut Context<Self>,
    ) {
        if let Some(ready) = &self.ready {
            ready.update(cx, |ready, cx| {
                ready.replace_route(access::Route::Exos(Rc::new(projects)), open);
                cx.notify();
            });
        }
    }
}

pub(crate) struct Ready {
    route: access::Route,
    open_project: Option<fn(Agent) -> Projects>,
    project: FocusHandle,
    host: Host,
    clock: fn() -> SystemTime,
    /// Whether this is the end of the first run.
    first: bool,
    open: bool,
    /// Tells an answer for an earlier visit from one for this visit.
    visit: u64,
    location: Location,
    agent: Agent,
    known: Known,
    /// The access for the next token of each agent that has none.
    choice: [Access; 3],
    asked: Option<Asked>,
    /// What this launch knows, also while the page is closed.
    latest: Known,
    /// Last confirmed token scope for each agent on the project route.
    /// Errors and leaving Ready do not tell us whether it changed.
    had_changes: [bool; 3],
    /// Tells an answer about an earlier installation from one about this one.
    installation: u64,
    /// The access was read in this launch, or the owner opened the page.
    looked: bool,
    /// While it is under way.
    look: Option<Look>,
    news: Option<(Agent, News)>,
    /// What the live region says.
    said: String,
    page: FocusHandle,
    tabs: FocusHandle,
    /// Around the switch, which has its own handle.
    switch: FocusHandle,
    copy: FocusHandle,
    repeat: FocusHandle,
    remove: FocusHandle,
    again: FocusHandle,
    done: FocusHandle,
    scroll: ScrollHandle,
    /// What had the focus when the page was last drawn.
    focused: Option<WeakFocusHandle>,
    /// The controls of the access went away.
    lost: bool,
    /// The control that this or the next drawing scrolls to.
    reveal: Option<FocusHandle>,
}

impl EventEmitter<Done> for Ready {}

impl Ready {
    /// Asks for nothing until it is opened, or told to [`Self::look`].
    pub(crate) fn new(host: Host, clock: fn() -> SystemTime, cx: &mut Context<Self>) -> Self {
        let handle = |cx: &mut Context<Self>| cx.focus_handle().tab_stop(true);
        Self {
            host,
            route: Default::default(),
            open_project: None,
            project: handle(cx),
            clock,
            first: false,
            open: false,
            visit: 0,
            location: Location::Uncertain,
            agent: Agent::ClaudeCode,
            known: Known::Reading,
            choice: Default::default(),
            asked: None,
            latest: Known::default(),
            had_changes: [false; 3],
            installation: 0,
            looked: false,
            look: None,
            news: None,
            said: String::new(),
            page: cx.focus_handle(),
            // Kit makes the open tab the stop for the Tab key.
            tabs: cx.focus_handle(),
            switch: cx.focus_handle(),
            copy: handle(cx),
            repeat: handle(cx),
            remove: handle(cx),
            again: handle(cx),
            done: handle(cx),
            scroll: Default::default(),
            focused: None,
            lost: false,
            reveal: None,
        }
    }

    pub(crate) fn open(
        &mut self,
        first: bool,
        agent: Agent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.forget();
        self.first = first;
        self.open = true;
        self.looked = true;
        self.agent = agent;
        self.location = (self.host.location)();
        self.scroll.set_offset(Default::default());
        window.focus(&self.page, cx);
        // A request from the last visit or a look may still be under way. A
        // list answers this one too, and a change then asks for the list.
        self.press(Press::Read { again: false }, window, cx);
        cx.notify();
    }

    /// Nobody sees the page any more. A request that was sent goes on.
    pub(crate) fn leave(&mut self) {
        self.forget();
        self.open = false;
    }

    /// Read the access once in this launch, unless the owner has opened the
    /// page. A failure is not repeated.
    pub(crate) fn look(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.looked, true) || !(self.host.location)().stable() {
            return;
        }
        let host = self.host.clone();
        let task = cx.spawn(async move |this, cx| {
            let answer = (host.list)().await;
            let _ = this.update(cx, |this, cx| this.seen(answer, cx));
        });
        self.look = Some(Look {
            installation: self.installation,
            task,
        });
    }

    /// The answer to a look. The owner may have opened the page meanwhile.
    fn seen(&mut self, answer: Result<Grants, Trouble>, cx: &mut Context<Self>) {
        let Some(look) = self.look.take() else {
            return;
        };
        // This runs inside the task.
        look.task.detach();
        let answer = if look.installation == self.installation {
            if let Ok(grants) = &answer {
                self.reconcile_tokens(grants);
            }
            self.latest = known(answer.clone());
            answer
        } else {
            Err(Trouble::Unclear)
        };
        if self.open {
            self.take_list(answer);
        }
        cx.notify();
    }

    /// What this launch knows of the access.
    pub(crate) fn latest(&self) -> &Known {
        &self.latest
    }

    pub(crate) fn route(&self) -> &access::Route {
        &self.route
    }

    /// Another installation has agents of its own.
    pub(crate) fn forget_latest(&mut self) {
        self.replace_route(access::Route::Direct, None);
        self.latest = Known::default();
        if self.open && self.location.stable() {
            self.take_list(Err(Trouble::Unclear));
        }
        self.installation += 1;
    }

    fn replace_route(&mut self, route: access::Route, open: Option<fn(Agent) -> Projects>) {
        self.route = route;
        self.open_project = open;
        // The owner chose under the previous terms, even if the replacement
        // shows the same words. This includes a choice before the first Copy.
        self.choice = Default::default();
        self.news = None;
        self.said.clear();
        if let Some(asked) = &mut self.asked
            && !asked.superseded
        {
            asked.superseded = true;
            // A pending change may have taken effect. Don't keep showing
            // the old access while the next visit waits for a fresh list.
            if matches!(asked.sent, Sent::Add(_) | Sent::Remove) {
                self.latest = Known::Not(Trouble::Unclear);
                self.known = Known::Reading;
            }
        }
        self.had_changes = match (&self.route, &self.latest) {
            (access::Route::Exos(_), Known::Grants(grants)) => {
                let now = (self.clock)();
                Agent::ALL.map(|agent| {
                    matches!(
                        grants.standing(agent, now),
                        Standing::HasAccess {
                            access: Access::Changes,
                            ..
                        }
                    )
                })
            }
            _ => [false; 3],
        };
    }

    fn forget(&mut self) {
        self.visit += 1;
        self.known = Known::Reading;
        self.choice = Default::default();
        self.news = None;
        self.lost = false;
        self.said.clear();
    }

    fn offer_project(&self) -> bool {
        self.open_project.is_some()
            && matches!(
                self.standing(self.agent),
                Some(Standing::HasAccess {
                    access: Access::LookOnly,
                    ..
                })
            )
            && matches!(self.route.words(self.agent).projects, Some(Projects::Known(rows)) if rows.is_empty())
    }

    fn choose_project(&mut self, cx: &mut Context<Self>) {
        if !self.offer_project() || self.asked.is_some() {
            return;
        }
        if let (Some(open), access::Route::Exos(all)) = (self.open_project, &mut self.route) {
            let projects = open(self.agent);
            self.said = projects.message(Access::LookOnly);
            Rc::make_mut(all)[self.agent as usize] = projects;
            cx.notify();
        }
    }

    fn standing(&self, agent: Agent) -> Option<Standing> {
        let Known::Grants(grants) = &self.known else {
            return None;
        };
        let mut held = grants.standing(agent, (self.clock)());
        // A token issued before the route changed cannot supply the owner's
        // new agreement. Both the switch and Try Again use this lower scope.
        if let Standing::HasAccess { access, .. } = &mut held
            && matches!(
                self.route.words(agent).projects,
                Some(Projects::AgreementNeeded)
            )
        {
            *access = Access::LookOnly;
        }
        Some(held)
    }

    /// What the switch shows: the access of the token in the agent's file, or
    /// the owner's choice for the next one.
    fn access(&self, agent: Agent) -> Access {
        match self.standing(agent) {
            Some(Standing::HasAccess { access, .. }) => access,
            _ => self.choice[agent as usize],
        }
    }

    pub(crate) fn agent(&self) -> Agent {
        self.agent
    }

    pub(crate) fn select(&mut self, agent: Agent, cx: &mut Context<Self>) {
        if self.agent != agent && matches!(self.route, access::Route::Exos(_)) {
            // Don't carry a project's announcement over to another agent.
            self.said.clear();
        }
        self.agent = agent;
        cx.notify();
    }

    fn switch(&mut self, to: Access, window: &mut Window, cx: &mut Context<Self>) {
        if self.asked.is_some() {
            return;
        }
        match self.standing(self.agent) {
            Some(Standing::HasAccess { access, .. }) if access != to => {
                self.press(Press::Change(to), window, cx)
            }
            Some(Standing::HasAccess { .. }) | None => {}
            Some(_) => {
                self.choice[self.agent as usize] = to;
                cx.notify();
            }
        }
    }

    /// Replace both tokens of an unfinished change.
    fn repeat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Standing::HasAccess { access, .. }) = self.standing(self.agent) {
            self.press(Press::Repeat(access), window, cx);
        }
    }

    fn press(&mut self, press: Press, window: &mut Window, cx: &mut Context<Self>) {
        let busy = self.asked.is_some() || self.look.is_some();
        if busy || !self.open || !self.location.stable() {
            return;
        }
        self.news = None;
        // The result can be the same words as the last one. These are said
        // in between, so that it is news again.
        self.said = words::started(press).into();
        let sent = match press {
            Press::Read { .. } | Press::Copy => Sent::List { after: None },
            Press::Change(access) | Press::Repeat(access) => Sent::Add(access),
            Press::Remove => Sent::Remove,
        };
        self.send(press, self.agent, sent, window, cx);
    }

    fn send(
        &mut self,
        press: Press,
        agent: Agent,
        sent: Sent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (host, visit) = (self.host.clone(), self.visit);
        let task = cx.spawn_in(window, async move |this, cx| {
            let answer = match sent {
                Sent::List { .. } => Answer::List((host.list)().await),
                Sent::Add(access) => Answer::Add((host.add)(agent, access).await),
                Sent::Remove => Answer::Remove((host.remove)(agent).await),
            };
            let _ = this.update_in(cx, |this, w, cx| this.receive(visit, answer, w, cx));
        });
        self.asked = Some(Asked {
            press,
            agent,
            sent,
            superseded: false,
            task,
        });
        cx.notify();
    }

    fn receive(&mut self, visit: u64, answer: Answer, window: &mut Window, cx: &mut Context<Self>) {
        let Some(asked) = self.asked.take() else {
            return;
        };
        let (press, agent, sent) = (asked.press, asked.agent, asked.sent);
        // This runs inside the task. Let it finish rather than cancel it.
        asked.task.detach();
        cx.notify();
        if asked.superseded {
            // Never continue a Copy or apply a change across routes. Read
            // afresh only if the page is still open.
            return self.press(Press::Read { again: false }, window, cx);
        }
        self.keep(agent, press, sent, &answer);
        if visit != self.visit {
            // The owner has left since. If they are back, they see what holds.
            return match answer {
                Answer::List(list) => {
                    if self.open {
                        self.take_list(list);
                    }
                }
                _ => self.press(Press::Read { again: false }, window, cx),
            };
        }
        match answer {
            Answer::List(Ok(grants)) => {
                self.take_list(Ok(grants));
                match (sent, press) {
                    (Sent::List { after: Some(why) }, _) => self.failed(press, agent, why),
                    (_, Press::Copy) => match self.standing(agent) {
                        Some(Standing::HasAccess { access, .. }) => {
                            self.copy(agent, access, false, cx)
                        }
                        _ => {
                            let access = self.choice[agent as usize];
                            self.send(press, agent, Sent::Add(access), window, cx);
                        }
                    },
                    (_, Press::Read { again: true }) => {
                        if let Some(standing) = self.standing(self.agent) {
                            let next = self.access(self.agent);
                            self.said = words::status(
                                self.agent,
                                standing,
                                next,
                                self.route.words(self.agent),
                            );
                        }
                    }
                    _ => {}
                }
            }
            Answer::List(Err(why)) => self.take_list(Err(why)),
            Answer::Add(Ok(grant)) => {
                if let Known::Grants(grants) = &mut self.known {
                    grants.replace(agent, grant);
                }
                self.choice[agent as usize] = Access::default();
                if press == Press::Copy {
                    self.copy(agent, grant.access, true, cx);
                } else {
                    self.tell(agent, News::Changed(grant.access));
                }
            }
            Answer::Remove(Ok(())) => {
                if let Known::Grants(grants) = &mut self.known {
                    grants.remove(agent);
                }
                self.tell(agent, News::Removed);
            }
            // Only the list tells what holds after a failure.
            Answer::Add(Err(why)) | Answer::Remove(Err(why)) => {
                let list = Sent::List { after: Some(why) };
                self.send(press, agent, list, window, cx);
            }
        }
    }

    /// A successful list covers all three agents, no matter which tab
    /// asked for it. An earlier token is not the one in the agent's file.
    fn reconcile_tokens(&mut self, grants: &Grants) {
        if matches!(self.route, access::Route::Direct) {
            return;
        }
        let now = (self.clock)();
        for agent in Agent::ALL {
            let current = match grants.standing(agent, now) {
                Standing::HasAccess { access, .. } => Some(access),
                _ => None,
            };
            self.reconcile_token(agent, current);
        }
    }

    fn reconcile_token(&mut self, agent: Agent, current: Option<Access>) {
        let access::Route::Exos(all) = &mut self.route else {
            return;
        };
        let index = agent as usize;
        let changes = current == Some(Access::Changes);
        let previous = std::mem::replace(&mut self.had_changes[index], changes);
        // Only a new project report can confirm that exOS ended the old
        // grants. A delayed token list proves the same loss as an immediate one.
        if (current.is_none() || previous && !changes)
            && matches!(&all[index], Projects::Known(rows) if !rows.is_empty())
        {
            Rc::make_mut(all)[index] = Projects::Withdrawing;
        }
    }

    /// Keep what an answer says, also if the owner has left the page.
    fn keep(&mut self, agent: Agent, press: Press, sent: Sent, answer: &Answer) {
        match answer {
            Answer::List(Ok(grants)) => self.reconcile_tokens(grants),
            Answer::Remove(Ok(())) => self.reconcile_token(agent, None),
            Answer::Add(Ok(grant)) => {
                let current = grant.in_file && grant.active && grant.expires > (self.clock)();
                self.reconcile_token(agent, current.then_some(grant.access));
            }
            _ => {}
        }
        match (answer, &mut self.latest) {
            (Answer::List(list), latest) => *latest = known(list.clone()),
            (Answer::Add(Ok(grant)), Known::Grants(grants)) => {
                grants.replace(agent, *grant);
                // Only a successful issue for the owner's explicit choice
                // counts. A list refresh or a retry never supplies consent.
                if let access::Route::Exos(all) = &mut self.route
                    && matches!(all[agent as usize], Projects::AgreementNeeded)
                    && matches!(press, Press::Change(Access::Changes) | Press::Copy)
                    && sent == Sent::Add(Access::Changes)
                    && matches!(
                        grants.standing(agent, (self.clock)()),
                        Standing::HasAccess {
                            access: Access::Changes,
                            ..
                        }
                    )
                {
                    Rc::make_mut(all)[agent as usize] = Projects::Known(Vec::new());
                }
            }
            (Answer::Remove(Ok(())), Known::Grants(grants)) => {
                grants.remove(agent);
            }
            // It may have happened all the same.
            (Answer::Add(Err(why)) | Answer::Remove(Err(why)), latest) => {
                *latest = Known::Not(*why)
            }
            _ => {}
        }
    }

    /// Show the list on the open page.
    fn take_list(&mut self, list: Result<Grants, Trouble>) {
        match list {
            Ok(grants) => self.learn(grants),
            Err(why) => {
                self.known = Known::Not(why);
                self.said = access::trouble(why).into();
                self.lost = true;
            }
        }
    }

    fn learn(&mut self, grants: Grants) {
        self.known = Known::Grants(grants);
        for agent in Agent::ALL {
            // A choice ends with the token that it was for, so that a later
            // renewal never keeps the wider access unnoticed.
            if matches!(self.standing(agent), Some(Standing::HasAccess { .. })) {
                self.choice[agent as usize] = Access::default();
            }
        }
    }

    fn failed(&mut self, press: Press, agent: Agent, why: Trouble) {
        let pressed = match press {
            Press::Change(_) => &self.switch,
            Press::Repeat(_) => &self.repeat,
            Press::Remove => &self.remove,
            Press::Copy | Press::Read { .. } => &self.copy,
        };
        let pressed = pressed.clone();
        // Someone else has removed it already.
        let gone = self.standing(agent) == Some(Standing::NoAccess);
        self.tell(
            agent,
            match press {
                Press::Remove if gone => News::Removed,
                _ => News::Failed(why),
            },
        );
        self.reveal = Some(pressed);
    }

    fn copy(&mut self, agent: Agent, access: Access, issued: bool, cx: &mut Context<Self>) {
        let Some(command) = (self.host.command)(agent) else {
            self.said.clear();
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(command));
        self.tell(agent, News::Copied { access, issued });
    }

    fn tell(&mut self, agent: Agent, news: News) {
        self.news = Some((agent, news));
        self.said = words::news(agent, news, self.route.words(agent));
        // The message moves what is below it. A press of the mouse gives a
        // button no focus, so name the control.
        self.reveal = Some(match news {
            News::Changed(_) => self.switch.clone(),
            _ => self.copy.clone(),
        });
    }

    /// The controls of the access are gone, and Kit keeps the switch's own
    /// focus. The tabs and the button at the end stay. A question over the
    /// page keeps the focus until it is answered.
    fn focus_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.lost || window.has_active_dialog(cx) {
            return;
        }
        self.lost = false;
        let stays = [&self.page, &self.tabs, &self.done];
        if !stays
            .iter()
            .any(|handle| handle.contains_focused(window, cx))
        {
            window.focus(&self.again, cx);
        }
    }

    /// Move the focus on if the control that had it is gone.
    fn keep_focus(&self, shown: Shown, window: &mut Window, cx: &mut Context<Self>) {
        let gone = [
            (&self.copy, shown.copy),
            (&self.repeat, shown.repeat),
            (&self.remove, shown.remove),
            (&self.again, shown.again),
            (&self.project, self.offer_project()),
        ]
        .into_iter()
        .any(|(handle, shown)| !shown && handle.is_focused(window));
        if gone {
            let next = match shown {
                Shown { copy: true, .. } => &self.copy,
                Shown { again: true, .. } => &self.again,
                _ => &self.page,
            };
            window.focus(next, cx);
        }
    }

    /// Whatever the keyboard gives the focus comes into view, and stays there
    /// when news moves the page. A press of the mouse can also move the focus,
    /// but must not move the page under the pointer.
    fn follow_focus(&mut self, window: &Window, cx: &mut Context<Self>) {
        let focused = window.focused(cx);
        let now = focused.as_ref().map(FocusHandle::downgrade);
        let moved = now != self.focused;
        self.focused = now;
        if window.last_input_was_keyboard() && (moved || self.reveal.is_some()) {
            self.reveal = focused;
        }
    }

    /// A child for the positioned element around the control of `handle`.
    fn in_view(&self, handle: &FocusHandle, window: &Window) -> Option<impl IntoElement + use<>> {
        let wanted = self.reveal.as_ref()?;
        // Kit's switch and tabs have handles of their own inside.
        handle
            .contains(wanted, window)
            .then(|| scroll::bring_into_view(&self.scroll))
    }

    fn is_asking(&self, press: impl Fn(Press) -> bool) -> bool {
        let asked = self.asked.as_ref();
        asked.is_some_and(|asked| asked.agent == self.agent && press(asked.press))
    }
}

/// The controls that can go away.
#[derive(Clone, Copy, Default)]
struct Shown {
    copy: bool,
    repeat: bool,
    remove: bool,
    again: bool,
}

impl Render for Ready {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        self.draw(p, window, cx)
            .on_key_down(cx.listener(|this, event, _, cx| {
                if scroll::scroll_by_key(&this.scroll, event) {
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
    }
}

#[cfg(test)]
#[path = "ready/tests.rs"]
mod tests;
