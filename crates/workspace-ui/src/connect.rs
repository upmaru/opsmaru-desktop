//! Connect: the step of the first run in which this app gets access to
//! workloads. It is the Instances page without the list. The enrollment, its
//! states and their explanations are the same, and so is what the app observes.
use super::*;
use crate::step::{Primary, bar, column, frame, paragraph, title};
use access::{UNDO, describe};
use gpui_kit::{AnyElement, component::button::Button};
use observation::{InstanceState, pairing::Agent};
use parts::{heading, notice, text};

const SENTENCE: &str = "This lets the app show your containers and virtual machines, create one, and start and stop them when you confirm.";

/// What takes the whole window after setup, or the page beside the sidebar.
pub(super) enum Cover {
    Connect(Connect),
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

pub(super) struct Connect {
    page: FocusHandle,
    connect: FocusHandle,
    go_on: FocusHandle,
    skip: FocusHandle,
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
        let handle = |cx: &mut Context<Self>| cx.focus_handle().tab_stop(true);
        let connect = Connect {
            page: cx.focus_handle(),
            connect: handle(cx),
            go_on: handle(cx),
            skip: handle(cx),
        };
        window.focus(&connect.page, cx);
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
        use gpui_kit::component::WindowExt;
        // An open question comes first.
        if window.has_active_dialog(cx) {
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

    /// Let something move the focus of the page. Below Ready, that is where
    /// the focus goes after **Done**, and Ready or a question over it keeps it.
    pub(super) fn below(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        act: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>),
    ) {
        let back = match &self.cover {
            Some(Cover::Ready(Some(below))) => below.focus.clone(),
            _ => None,
        };
        let (Some(back), Some(top)) = (back, window.focused(cx)) else {
            return act(self, window, cx);
        };
        window.focus(&back, cx);
        act(self, window, cx);
        if let Some(Cover::Ready(Some(below))) = &mut self.cover {
            below.focus = window.focused(cx);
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
            Cover::Ready(_) => {
                // Quitting asks about the shell here too.
                self.projects
                    .update(cx, |projects, cx| projects.follow_question(window, cx));
                Some(self.ready.clone()?.into_any_element())
            }
            Cover::Connect(_) => self.connect_view(window, cx),
        }
    }

    /// The gateway sent the instances, or did before. That shows that it
    /// trusts this app.
    fn is_connected(&self, cx: &App) -> bool {
        self.projects
            .read(cx)
            .instances
            .data
            .as_ref()
            .is_some_and(|data| {
                matches!(
                    data.state,
                    InstanceState::Current | InstanceState::NotCurrent(_)
                )
            })
    }

    fn connect_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = palette(cx);
        let connection = self.observation.connection();
        let projects = self.projects.read(cx);
        let (data, can_connect) = (projects.list(), projects.instances.can_connect());
        let connected = self.is_connected(cx);
        let status = panel::Status::new(&self.observation, p);
        let state = data.as_ref().map(|data| data.state);
        let connecting = state == Some(InstanceState::Connecting);
        let offered = data.is_some() && (connecting || can_connect);
        let notice = if connected {
            Some(access::connected(p))
        } else if let Some(data) = &data {
            Some(describe(data, p))
        } else if connection != Connection::Live {
            let body = format!("{} {}", status.message, self.detail);
            Some(notice(
                status.tone,
                status.icon,
                status.connection,
                body.trim(),
            ))
        } else {
            // The first update is on its way.
            None
        };
        let Some(Cover::Connect(connect)) = &self.cover else {
            return None;
        };
        // Connect and Not Now are gone once the app is connected.
        if (!offered && connect.connect.is_focused(window))
            || (connected && connect.skip.is_focused(window))
        {
            let next = if connected {
                &connect.go_on
            } else {
                &connect.page
            };
            window.focus(next, cx);
        } else if !connected && connect.go_on.is_focused(window) {
            window.focus(&connect.page, cx);
        }
        let announcement = notice.as_ref().map(|n| n.words()).unwrap_or_default();
        let button = offered.then(|| {
            Primary {
                id: "connect-workloads",
                label: "Connect to workloads",
                loading: connecting,
                disabled: connecting,
            }
            .draw(
                &connect.connect,
                |this: &mut Self, _, cx| {
                    this.projects
                        .update(cx, |projects, cx| projects.connect(cx))
                },
                window,
                cx,
            )
        });
        let undo =
            (state == Some(InstanceState::NotConnected)).then(|| text("connect-undo", UNDO, p));
        let go_on = Primary {
            id: "continue",
            label: "Continue",
            loading: false,
            disabled: !connected,
        }
        .draw(
            &connect.go_on,
            |this: &mut Self, w, cx| {
                if this.is_connected(cx) {
                    this.leave_connect(true, w, cx)
                }
            },
            window,
            cx,
        );
        let skip = (!connected).then(|| {
            div()
                .debug_selector(|| "not-now".into())
                .child(
                    Button::new("not-now")
                        .label("Not Now")
                        .outline()
                        .track_focus(&connect.skip)
                        .on_click(cx.listener(|this, _, w, cx| this.leave_connect(false, w, cx))),
                )
                .into_any_element()
        });
        let content = column()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(title("connect-title", "Connect this app", &connect.page))
                    .child(paragraph("connect-sentence", SENTENCE, p)),
            )
            .children(notice.map(|notice| {
                panel::group("connect-state", p).child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap_2()
                        .child(heading(&notice))
                        .child(text("connect-reason", &notice.body, p))
                        .children(undo)
                        .children(button),
                )
            }));
        Some(
            frame("connect", announcement)
                .on_key_down(cx.listener(|this, event, _, cx| {
                    if step::scroll_by_key(&this.scroll, event) {
                        cx.notify();
                        cx.stop_propagation();
                    }
                }))
                .child(step::page(&self.scroll, content))
                .child(bar(p, [Some(go_on), skip].into_iter().flatten()))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
#[path = "connect_tests.rs"]
mod tests;
