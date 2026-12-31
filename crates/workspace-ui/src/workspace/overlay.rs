//! A card belongs to the window, independent of the page behind it. There is
//! one at a time: the request of an agent, whose contents only the holder of
//! the selected notice supplies, or a change of a project, in `project.rs`.
//! `docs/workspace/README.md` says what comes first when two things want the
//! window.
use super::*;
use crate::{
    access::agent_name,
    project::card as project_card,
    request::{Host, Left, Request, Wants},
};
use gpui_kit::AnyView;
use std::cell::Cell;

mod project;

enum Card {
    Request {
        card: Entity<request::Card>,
        notice: WaitingRequest,
    },
    Project(project::Form),
}

/// The card that is open.
struct Shown {
    card: Card,
    /// Nothing more goes out from it.
    retired: Rc<Cell<bool>>,
    /// Had the focus before, and gets it back.
    before: FocusHandle,
}

impl Shown {
    fn view(&self) -> AnyView {
        match &self.card {
            Card::Request { card, .. } => card.clone().into(),
            Card::Project(form) => form.card.clone().into(),
        }
    }

    /// The owner has not answered it, so it can go without a word.
    fn asks(&self, cx: &App) -> bool {
        match &self.card {
            Card::Request { card, .. } => card.read(cx).needs_notice(),
            Card::Project(form) => form.card.read(cx).is_asking(),
        }
    }

    /// The question before the app quits lies in its place.
    fn is_under_question(&self, cx: &App) -> bool {
        match &self.card {
            Card::Request { card, .. } => card.read(cx).under_question,
            Card::Project(form) => form.card.read(cx).under_question,
        }
    }

    fn go_under_question(&self, cx: &mut App) {
        match &self.card {
            Card::Request { card, .. } => card.update(cx, |card, _| card.under_question = true),
            Card::Project(form) => form.card.update(cx, |card, _| card.under_question = true),
        }
    }

    fn return_from_question(&self, window: &mut Window, cx: &mut App) {
        match &self.card {
            Card::Request { card, .. } => {
                card.update(cx, |card, cx| card.return_from_question(window, cx))
            }
            Card::Project(form) => form
                .card
                .update(cx, |card, cx| card.return_from_question(window, cx)),
        }
    }
}

#[derive(Default)]
pub(crate) struct Overlay {
    shown: Option<Shown>,
    restore: Option<FocusHandle>,
    /// What the product does for the cards of projects. Without it none opens.
    projects: Option<project_card::Host>,
    /// Counts the offers of the +. A press on an older one opens nothing.
    offer: usize,
    /// Counts the installations. An answer from an older one changes nothing.
    pub(super) source: usize,
    pub(super) find_requested: bool,
}

impl Overlay {
    /// None while the question before the app quits lies in its place.
    pub(super) fn view(&self, cx: &App) -> Option<AnyView> {
        let shown = self.shown.as_ref()?;
        (!shown.is_under_question(cx)).then(|| shown.view())
    }

    /// What gets the focus when the open card closes.
    pub(crate) fn before(&mut self) -> Option<&mut FocusHandle> {
        Some(&mut self.shown.as_mut()?.before)
    }

    fn is(&self, card: gpui_kit::EntityId) -> bool {
        self.shown
            .as_ref()
            .is_some_and(|shown| shown.view().entity_id() == card)
    }
}

fn matches(notice: &WaitingRequest, request: &Request) -> bool {
    notice.id == request.id
        && notice.ends == request.ends
        && request.agent == agent_name(notice.agent)
        && match (&notice.asking, &request.wants) {
            (
                Asking::OpenProject,
                Wants::OpenProject { .. }
                | Wants::NoMoreProjects { .. }
                | Wants::ReopenProject { .. },
            ) => true,
            (Asking::JoinProject(name), Wants::JoinProject { project, .. }) => name == project,
            (Asking::Container(name), Wants::CreateContainer(container)) => {
                name == &container.project
            }
            _ => false,
        }
}

impl Workspace {
    pub(crate) fn has_card(&self) -> bool {
        self.overlay.shown.is_some()
    }

    /// Nothing else has the window, or is about to take it.
    fn has_room(&self, window: &mut Window, cx: &mut App) -> bool {
        self.is_macus()
            && self.is_ready()
            && self.visible
            && window.is_visible()
            && !self.has_card()
            && !self.finding
            && !self.overlay.find_requested
            && self.setup.is_none()
            && self.cover.is_none()
            && !window.has_active_dialog(cx)
    }

    /// What gets the focus after the next card. One can go and another open
    /// before a drawing, so this can be from before the first of them.
    fn focus_before(&mut self, window: &Window, cx: &App) -> FocusHandle {
        let restore = self.overlay.restore.take();
        restore
            .or_else(|| window.focused(cx))
            .unwrap_or_else(|| self.side.focus.clone())
    }

    /// Take the card away without an answer. What was sent goes on.
    pub(crate) fn close_card(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = self.overlay.shown.take() else {
            return;
        };
        shown.retired.set(true);
        self.overlay.restore = Some(shown.before);
        if let Card::Project(form) = shown.card {
            self.left_project_card(&form, cx);
        }
    }

    /// A project is out of reach. What stands on a request does not need it.
    pub(super) fn close_project_card(&mut self, cx: &mut Context<Self>) {
        let shown = self.overlay.shown.as_ref();
        if shown.is_some_and(|shown| matches!(shown.card, Card::Project(_))) {
            self.close_card(cx);
            cx.notify();
        }
    }

    pub(super) fn hide_cards(&mut self, cx: &mut Context<Self>) {
        self.close_card(cx);
        // Keep the keyboard position, but invalidate a press from before hiding.
        self.overlay.offer += 1;
        if self.overlay.projects.is_some() {
            self.side.refresh_plus(self.overlay.offer);
        }
    }

    /// A new owner, loss of access or a disconnect needs a fresh offer.
    pub(super) fn withdraw_cards(&mut self, cx: &mut Context<Self>) {
        self.close_card(cx);
        self.overlay.projects = None;
    }

    /// An explicit press opens one card. A replacement notice cannot retarget
    /// a card or a delayed press. The card owns all answers and their timing.
    pub fn review_request(
        &mut self,
        request: Request,
        mut host: Host,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.has_room(window, cx) || request.ends <= (self.clock)() {
            return false;
        }
        let Some(notice) = self
            .first
            .read(cx)
            .current_request(&request.id)
            .filter(|row| matches(row, &request))
            .cloned()
        else {
            return false;
        };
        let before = self.focus_before(window, cx);
        host.clock = self.clock;
        // An answer already sent gets its result. If sending failed, a
        // queued press must not answer a retired notice before we redraw.
        let retired = Rc::new(Cell::new(false));
        let guard = retired.clone();
        let answer = host.answer;
        host.answer = Rc::new(move |request, choice| {
            if guard.get() {
                Box::pin(std::future::ready(request::Outcome::NotSent))
            } else {
                answer(request, choice)
            }
        });
        let card =
            cx.new(|cx| request::Card::new(request, host, request::Place::Window, window, cx));
        cx.subscribe_in(&card, window, |this, sender, _: &Left, window, cx| {
            if this.overlay.is(sender.entity_id()) {
                this.close_card(cx);
                this.restore_focus(window, cx);
                cx.notify();
            }
        })
        .detach();
        self.show_card(
            &card.clone(),
            Card::Request { card, notice },
            retired,
            before,
            cx,
        );
        true
    }

    fn show_card<T: 'static>(
        &mut self,
        entity: &Entity<T>,
        card: Card,
        retired: Rc<Cell<bool>>,
        before: FocusHandle,
        cx: &mut Context<Self>,
    ) {
        // An answer that did not go through must not be given again on a card
        // that is over, or behind the question before the app quits.
        cx.observe(entity, |this, sender, cx| {
            if let Some(shown) = &this.overlay.shown
                && shown.view().entity_id() == sender.entity_id()
                && (shown.retired.get() || shown.is_under_question(cx))
                && shown.asks(cx)
            {
                this.close_card(cx);
                cx.notify();
            }
        })
        .detach();
        self.overlay.shown = Some(Shown {
            card,
            retired,
            before,
        });
        cx.notify();
    }

    pub(crate) fn check_review(&mut self, cx: &mut Context<Self>) {
        // A last-known list has no current request. Like a removal, it
        // retires the prompt without guessing what happened to an answer.
        if let Some(shown) = &self.overlay.shown
            && let Card::Request { notice, .. } = &shown.card
            && self.first.read(cx).current_request(&notice.id) != Some(notice)
        {
            // A later list with the same ID cannot unretire this card.
            shown.retired.set(true);
            if shown.asks(cx) {
                self.close_card(cx);
            }
        }
    }

    pub(super) fn before_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = &self.overlay.shown else {
            return;
        };
        if shown.is_under_question(cx) {
            return;
        }
        if shown.asks(cx) {
            self.close_card(cx);
        } else {
            shown.go_under_question(cx);
            self.overlay.restore = Some(shown.before.clone());
        }
        self.restore_focus(window, cx);
        cx.notify();
    }

    pub(super) fn after_quit_question(
        &mut self,
        quit: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = self.overlay.shown.as_ref();
        let Some(shown) = shown.filter(|shown| shown.is_under_question(cx)) else {
            return;
        };
        // Visibility, access or owner changes already discarded the entity.
        if quit || !window.is_visible() || shown.asks(cx) {
            self.close_card(cx);
        } else {
            shown.return_from_question(window, cx);
        }
        cx.notify();
    }

    pub(super) fn restore_focus(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(before) = self.overlay.restore.take()
            && !window.has_active_dialog(cx)
            && self.setup.is_none()
            && self.cover.is_none()
        {
            // What had it can be gone with the project or the request.
            let gone = !before.is_rendered(window);
            let near = gone.then(|| self.view()?.fallback(window, cx)).flatten();
            let entry = gone.then(|| self.focus(self.page).clone());
            window.focus(&near.or(entry).unwrap_or(before), cx);
        }
    }
}

#[cfg(test)]
#[path = "overlay_tests.rs"]
pub(crate) mod tests;
