//! Connect: the step of the first run in which this app gets access to
//! workloads. It is the page of a project without the list. The enrollment, its
//! states and their explanations are the same, and so is what the app observes.
use super::*;
use crate::{
    page::{Ask, Drawn, Facts, PageView},
    step::{Primary, bar, column, frame, paragraph, title},
};
use access::{UNDO, describe};
use gpui_kit::{EventEmitter, component::button::Button};
use observation::InstanceState;
use parts::{heading, notice, text};
use std::rc::Rc;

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
}

impl PageView for Connect {
    fn receive(&mut self, facts: Rc<Facts>) {
        self.facts = facts;
    }

    /// Its frame has a live region of its own.
    fn draw(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Drawn {
        let p = palette(cx);
        let facts = self.facts.clone();
        let connection = facts.observation.connection();
        let (data, connected) = (&facts.instances, facts.connected);
        let status = panel::Status::new(&facts.observation, p);
        let state = data.as_ref().map(|data| data.state);
        let connecting = state == Some(InstanceState::Connecting);
        let offered = data.is_some() && (connecting || facts.can.connect);
        let notice = if connected {
            Some(access::connected(p))
        } else if let Some(data) = data {
            Some(describe(data, p))
        } else if connection != Connection::Live {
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
        };
        // Connect and Not Now are gone once the app is connected.
        if (!offered && self.connect.is_focused(window))
            || (connected && self.skip.is_focused(window))
        {
            let next = if connected { &self.go_on } else { &self.page };
            window.focus(next, cx);
        } else if !connected && self.go_on.is_focused(window) {
            window.focus(&self.page, cx);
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
                &self.connect,
                |_: &mut Self, _, cx| cx.emit(Ask::Connect),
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
            &self.go_on,
            |this: &mut Self, _, cx| {
                if this.facts.connected {
                    cx.emit(Left { connected: true })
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
                        .track_focus(&self.skip)
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(Left { connected: false }))),
                )
                .into_any_element()
        });
        let content = column()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(title("connect-title", "Connect this app", &self.page))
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
        let page = frame("connect", announcement)
            .bg(rgb(p.canvas))
            .on_key_down(cx.listener(|this, event, _, cx| {
                if scroll::scroll_by_key(&this.facts.scroll, event) {
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            .child(step::page(&facts.scroll, content))
            .child(bar(p, [Some(go_on), skip].into_iter().flatten()));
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
