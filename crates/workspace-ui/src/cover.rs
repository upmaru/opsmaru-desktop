//! What lies over the page that is open: Connect and Ready during the first
//! run, and Ready beside the sidebar later. The page below goes on as if it
//! were shown.
use super::*;
use crate::{connect::Connect, page::AnyPage};
use gpui_kit::{AnyElement, component::WindowExt};
use observation::pairing::Agent;

/// What takes the whole window after setup, or the page beside the sidebar.
pub(super) enum Cover {
    Connect(Entity<Connect>),
    /// Over the page that is open, if the owner came from the menu.
    Ready(Option<Below>),
}

impl Cover {
    /// Part of the first run.
    pub(super) fn is_first(&self) -> bool {
        !matches!(self, Self::Ready(Some(_)))
    }
}

/// The page below Ready. It goes on as if it were shown.
pub(super) struct Below {
    /// Has the focus after **Done**.
    focus: Option<FocusHandle>,
    /// An instance was open.
    instance: bool,
}

impl Workspace {
    /// Offer the page that connects an agent. Without this call the first run
    /// ends after Connect.
    pub fn offer_agents(&mut self, host: ready::Host, window: &mut Window, cx: &mut Context<Self>) {
        let ready = cx.new(|cx| ready::Ready::new(host, self.clock, cx));
        cx.subscribe_in(&ready, window, |this, _, _: &ready::Done, window, cx| {
            this.leave_ready(window, cx)
        })
        .detach();
        // The sidebar and Now show who has access.
        cx.observe(&ready, |_, _, cx| cx.notify()).detach();
        self.ready = Some(ready);
        cx.notify();
    }

    /// Show Connect as if setup had ended just now. For design review only: in
    /// an app it follows setup.
    pub fn rehearse_connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_connect(window, cx);
    }

    /// The setup flow is over, so the app itself is next.
    pub(super) fn open_connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(place::Place::Now, window, cx);
        let facts = self.facts(cx);
        let connect = cx.new(|cx| Connect::new(facts, window, cx));
        Self::listen(&connect, window, cx);
        cx.subscribe_in(&connect, window, |this, _, left: &connect::Left, w, cx| {
            this.leave_connect(left.connected, w, cx)
        })
        .detach();
        self.cover = Some(Cover::Connect(connect));
        cx.notify();
    }

    fn leave_connect(&mut self, connected: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.cover = None;
        self.go(place::Place::Now, window, cx);
        if connected && let Some(ready) = self.ready.clone() {
            self.cover = Some(Cover::Ready(None));
            ready.update(cx, |ready, cx| {
                ready.open(true, Agent::ClaudeCode, window, cx)
            });
        }
        self.read_agents(cx);
        cx.notify();
    }

    /// Whether **Connect an Agent…** can open the page now. Not during the
    /// first run, which ends with it, and not while it is open.
    pub(super) fn can_connect_agent(&self) -> bool {
        self.ready.is_some() && self.setup.is_none() && self.cover.is_none()
    }

    /// From a menu. The page stays open below, and so does a shell.
    pub fn connect_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.can_connect_agent() {
            self.manage_agent(Agent::ClaudeCode, window, cx);
        }
    }

    /// Show the access of this agent, on the page that connects one.
    pub(super) fn manage_agent(
        &mut self,
        agent: Agent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // An open question or card comes first, also for Settings.
        if self.has_card() || window.has_active_dialog(cx) {
            return;
        }
        let Some(ready) = self.ready.clone() else {
            return;
        };
        if let Some(Cover::Ready(Some(_))) = self.cover {
            return ready.update(cx, |ready, cx| ready.select(agent, cx));
        }
        if !self.can_connect_agent() {
            return;
        }
        self.cover = Some(Cover::Ready(Some(Below {
            focus: window.focused(cx),
            instance: self.projects.read(cx).has_open(),
        })));
        ready.update(cx, |ready, cx| ready.open(false, agent, window, cx));
        cx.notify();
    }

    /// The owner goes to another place from the page that connects an agent.
    pub(super) fn uncover(&mut self, cx: &mut Context<Self>) {
        if let Some(Cover::Ready(_)) = self.cover.take_if(|cover| !cover.is_first())
            && let Some(ready) = &self.ready
        {
            ready.update(cx, |ready, _| ready.leave());
        }
    }

    pub(super) fn leave_ready(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ready) = &self.ready {
            ready.update(cx, |ready, _| ready.leave());
        }
        if let Some(Cover::Ready(below)) = self.cover.take() {
            // What had the focus can have gone with its instance.
            let below = below.filter(|b| !b.instance || self.projects.read(cx).has_open());
            let back = below.and_then(|below| below.focus);
            let back = back.unwrap_or_else(|| self.focus(self.page).clone());
            window.focus(&back, cx);
        }
        cx.notify();
    }

    /// Let something move the focus of the page. Below a card or Ready, that is
    /// where the focus goes when they close, and they or a question over them
    /// keep it.
    pub(super) fn below(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        act: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>),
    ) {
        let back = match &self.cover {
            _ if let Some(before) = self.overlay.before() => Some(before.clone()),
            Some(Cover::Ready(Some(below))) => below.focus.clone(),
            _ => None,
        };
        let (Some(back), Some(top)) = (back, window.focused(cx)) else {
            return act(self, window, cx);
        };
        window.focus(&back, cx);
        act(self, window, cx);
        let back = window.focused(cx);
        if let Some(before) = self.overlay.before() {
            *before = back.unwrap_or_else(|| before.clone());
        } else if let Some(Cover::Ready(Some(below))) = &mut self.cover {
            below.focus = back;
        }
        window.focus(&top, cx);
    }

    /// What lies over the open page, if there is one.
    pub(super) fn cover_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match self.cover.as_ref()? {
            Cover::Connect(connect) => {
                let connect = connect.clone();
                AnyPage::receive(&connect, self.facts(cx), cx);
                AnyPage::draw(&connect, window, cx).page
            }
            Cover::Ready(_) => {
                // Quitting asks about the shell here too.
                self.projects
                    .update(cx, |projects, cx| projects.follow_question(window, cx));
                Some(self.ready.clone()?.into_any_element())
            }
        }
    }
}
