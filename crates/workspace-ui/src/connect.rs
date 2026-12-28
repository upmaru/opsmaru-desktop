//! Connect: the step of the first run in which this app gets access to
//! workloads. It is the page of a project without the list. The enrollment, its
//! states and their explanations are the same, and so is what the app observes.
use super::*;
use crate::{
    page::{Ask, Drawn, Facts, PageView},
    parts::Action,
    step::Words,
};
use access::{UNDO, describe};
use gpui_kit::{AnyElement, Div, EventEmitter, Pixels, Size};
use observation::InstanceState;
use parts::{Notice, notice};
use std::rc::Rc;

const HEADING: &str = "Let the app in";
const SENTENCE: &str = "This lets the app show your containers and virtual machines, create one, and start and stop them when you confirm.";

/// The owner is done here.
pub(super) struct Left {
    /// False for **Not Now**.
    pub(super) connected: bool,
}

pub(super) struct Connect {
    facts: Rc<Facts>,
    page: FocusHandle,
    connect: FocusHandle,
    go_on: FocusHandle,
    skip: FocusHandle,
}

impl EventEmitter<Ask> for Connect {}
impl EventEmitter<Left> for Connect {}

impl Connect {
    /// It takes the focus.
    pub(super) fn new(facts: Rc<Facts>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let handle = |cx: &mut Context<Self>| cx.focus_handle().tab_stop(true);
        let page = cx.focus_handle();
        window.focus(&page, cx);
        Self {
            facts,
            page,
            connect: handle(cx),
            go_on: handle(cx),
            skip: handle(cx),
        }
    }

    /// What the gateway says about this app.
    fn state(&self) -> Option<InstanceState> {
        self.facts.instances.as_ref().map(|data| data.state)
    }

    /// Whether **Connect to workloads** is on the page.
    fn offered(&self) -> bool {
        let connecting = self.state() == Some(InstanceState::Connecting);
        self.facts.instances.is_some() && (connecting || self.facts.can.connect)
    }

    fn notice(&self, p: theme::Palette) -> Option<Notice> {
        let facts = &self.facts;
        if facts.connected {
            Some(access::connected(p))
        } else if let Some(data) = &facts.instances {
            Some(describe(data, p))
        } else if facts.observation.connection() != Connection::Live {
            let status = panel::Status::new(&facts.observation, p);
            let body = format!("{} {}", status.message, facts.detail);
            Some(notice(
                status.tone,
                status.icon,
                status.connection,
                body.trim(),
            ))
        } else {
            // The first update is on its way.
            None
        }
    }

    /// None after a failure and while Macus does not answer.
    fn picture(&self) -> Option<scene::Step> {
        let live = self.facts.observation.connection() == Connection::Live;
        let fine = match self.state() {
            None => live,
            Some(InstanceState::Failed(_) | InstanceState::Removed) => false,
            Some(_) => true,
        };
        (fine || self.facts.connected).then_some(scene::Step::Ready)
    }

    fn page(
        &mut self,
        room: Size<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (picture, scroll) = (self.picture(), self.facts.scroll.clone());
        step::stage(self, room, picture, &scroll, window, cx, |this, _, cx| {
            Words {
                text: this.text(palette(cx)).into_any_element(),
                buttons: Some(this.buttons(cx).into_any_element()),
            }
        })
    }

    fn text(&self, p: theme::Palette) -> Div {
        let undo = (self.state() == Some(InstanceState::NotConnected))
            .then(|| div().pt(px(6.)).child(step::note("connect-undo", UNDO, p)));
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .child(step::headline("connect-title", HEADING, &self.page))
            .child(step::sentence("connect-sentence", SENTENCE))
            .children(self.notice(p).map(|notice| {
                let reason = div()
                    .child(step::note("connect-reason", notice.body.clone(), p))
                    .children(undo);
                let mark = (notice.icon, notice.tone.text);
                div().w_full().max_w(px(step::CARD)).pt(px(8.)).child(
                    step::card(p)
                        .debug_selector(|| "connect-card".into())
                        .child(step::state(
                            "connect-state",
                            mark,
                            notice.title(),
                            Some(reason.into_any_element()),
                            None,
                        )),
                )
            }))
    }

    fn buttons(&self, cx: &mut Context<Self>) -> Div {
        let connected = self.facts.connected;
        let connecting = self.state() == Some(InstanceState::Connecting);
        let connect = self.offered().then(|| {
            let connect = Action::new("connect-workloads", "Connect to workloads", &self.connect)
                .primary()
                .disabled(connecting)
                .on_press(cx.listener(|_, _, _, cx| cx.emit(Ask::Connect)));
            match connecting {
                true => connect.icon(icons::PROGRESS),
                false => connect,
            }
        });
        // Until it can be pressed, Tab goes past it.
        let go_on = self.go_on.clone().tab_stop(connected);
        let go_on = Action::new("continue", "Continue", &go_on)
            .disabled(!connected)
            .on_press(cx.listener(|this, _, _, cx| {
                if this.facts.connected {
                    cx.emit(Left { connected: true })
                }
            }));
        let go_on = match connected {
            true => go_on.primary(),
            false => go_on,
        };
        let skip = (!connected).then(|| {
            Action::new("not-now", "Not Now", &self.skip)
                .on_press(cx.listener(|_, _, _, cx| cx.emit(Left { connected: false })))
        });
        div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(px(8.))
            .children(connect)
            .child(go_on)
            .children(skip)
    }
}

impl PageView for Connect {
    fn receive(&mut self, facts: Rc<Facts>) {
        self.facts = facts;
    }

    /// Its frame has a live region of its own.
    fn draw(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Drawn {
        let p = palette(cx);
        let connected = self.facts.connected;
        // Connect and Not Now are gone once the app is connected.
        if (!self.offered() && self.connect.is_focused(window))
            || (connected && self.skip.is_focused(window))
        {
            let next = if connected { &self.go_on } else { &self.page };
            window.focus(next, cx);
        } else if !connected && self.go_on.is_focused(window) {
            window.focus(&self.page, cx);
        }
        let announcement = self.notice(p).map(|n| n.words()).unwrap_or_default();
        // As translucent as the sidebar, or as solid.
        let page = step::frame("connect", announcement, theme::sidebar(cx).fill, p)
            .on_key_down(cx.listener(|this, event, _, cx| {
                if scroll::scroll_by_key(&this.facts.scroll, event) {
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            .child(step::fitted(cx.entity(), Self::page));
        Drawn::new(page, "")
    }

    /// It moves the focus itself.
    fn focus_handles(&self, _: &Window, _: &App) -> Vec<FocusHandle> {
        Vec::new()
    }
}

#[cfg(test)]
#[path = "connect_tests.rs"]
mod tests;
