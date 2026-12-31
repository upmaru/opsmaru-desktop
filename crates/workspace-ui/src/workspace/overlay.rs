//! A card belongs to the window, independent of the page behind it.
//! Only the holder of the selected notice supplies its contents.
use super::*;
use crate::{
    access::agent_name,
    request::{Card, Host, Left, Request, Wants},
};
use std::cell::Cell;

struct Review {
    notice: WaitingRequest,
    retired: Rc<Cell<bool>>,
    card: Entity<Card>,
    before: FocusHandle,
}

/// The project track supplies the form. A missing callback offers nothing.
type Open = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Default)]
pub(super) struct Overlay {
    review: Option<Review>,
    restore: Option<FocusHandle>,
    open: Option<Open>,
    offer: usize,
    pub(super) find_requested: bool,
}

impl Overlay {
    pub(super) fn card(&self) -> Option<Entity<Card>> {
        self.review.as_ref().map(|review| review.card.clone())
    }

    pub(super) fn close(&mut self) {
        if let Some(review) = self.review.take() {
            review.retired.set(true);
            self.restore = Some(review.before);
        }
    }

    pub(super) fn hide(&mut self, side: &mut sidebar::Side) {
        self.close();
        // Keep the keyboard position, but invalidate a press from before hiding.
        self.offer += 1;
        if self.open.is_some() {
            side.refresh_plus(self.offer);
        }
    }

    pub(super) fn clear(&mut self) {
        self.close();
        self.open = None;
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
    pub(crate) fn reviewing(&self) -> bool {
        self.overlay.review.is_some()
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
        if !self.is_macus()
            || !self.is_ready()
            || !self.visible
            || !window.is_visible()
            || self.reviewing()
            || self.finding
            || self.overlay.find_requested
            || self.setup.is_some()
            || self.cover.is_some()
            || window.has_active_dialog(cx)
            || request.ends <= (self.clock)()
        {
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
        // A list update can retire a card and immediately open another.
        // Carry forward the original return target across both cards.
        let before = self
            .overlay
            .restore
            .take()
            .or_else(|| window.focused(cx))
            .unwrap_or_else(|| self.side.focus.clone());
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
        let card = cx.new(|cx| Card::new(request, host, request::Place::Window, window, cx));
        cx.observe(&card, |this, sender, cx| {
            if let Some(review) = &this.overlay.review
                && review.card == sender
                && (review.retired.get() || sender.read(cx).under_question)
                && sender.read(cx).needs_notice()
            {
                this.overlay.close();
                cx.notify();
            }
        })
        .detach();
        cx.subscribe_in(&card, window, |this, sender, _: &Left, window, cx| {
            if this.overlay.card().as_ref() == Some(sender) {
                this.overlay.close();
                this.restore_focus(window, cx);
                cx.notify();
            }
        })
        .detach();
        self.overlay.review = Some(Review {
            notice,
            retired,
            card,
            before,
        });
        cx.notify();
        true
    }

    pub(crate) fn check_review(&mut self, cx: &App) {
        // A last-known list has no current request. Like a removal, it
        // retires the prompt without guessing what happened to an answer.
        if let Some(review) = &self.overlay.review
            && self.first.read(cx).current_request(&review.notice.id) != Some(&review.notice)
        {
            // A later list with the same ID cannot unretire this card.
            review.retired.set(true);
            if review.card.read(cx).needs_notice() {
                self.overlay.close();
            }
        }
    }

    pub(super) fn before_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(review) = &mut self.overlay.review else {
            return;
        };
        if review.card.read(cx).under_question {
            return;
        }
        if review.card.read(cx).needs_notice() {
            self.overlay.close();
        } else {
            review.card.update(cx, |card, _| card.under_question = true);
            self.overlay.restore = Some(review.before.clone());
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
        let Some(review) = self
            .overlay
            .review
            .as_mut()
            .filter(|r| r.card.read(cx).under_question)
        else {
            return;
        };
        // Visibility, access or owner changes already discarded the entity.
        if quit || !window.is_visible() || review.card.read(cx).needs_notice() {
            self.overlay.close();
        } else {
            review
                .card
                .update(cx, |card, cx| card.return_from_question(window, cx));
        }
        cx.notify();
    }

    pub(super) fn restore_focus(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(before) = self.overlay.restore.take()
            && !window.has_active_dialog(cx)
            && self.setup.is_none()
            && self.cover.is_none()
        {
            let target = if before.is_rendered(window) {
                &before
            } else {
                self.focus(self.page)
            };
            window.focus(target, cx);
        }
    }

    /// Register only the action offered by this installation. A new owner,
    /// loss of access or a disconnect needs a fresh offer.
    pub fn offer_open_project(
        &mut self,
        permitted: bool,
        open: impl Fn(&mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.overlay.offer += 1;
        if self.overlay.open.is_some() && permitted {
            self.side.refresh_plus(self.overlay.offer);
        }
        self.overlay.open =
            (permitted && self.is_macus() && self.is_ready()).then(|| Rc::new(open) as Open);
        cx.notify();
    }

    // Each offer gets its own element ID. A press on the old one that
    // ends on a new installation must never open the new one's form.
    pub(crate) fn project_offer(&self) -> Option<usize> {
        (self.overlay.open.is_some()
            && self.visible
            && self.is_macus()
            && self.is_ready()
            && self.cover.is_none()
            && self.setup.is_none())
        .then_some(self.overlay.offer)
    }

    pub(crate) fn open_project(&self, offer: usize, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.weak_entity();
        window.defer(cx, move |window, cx| {
            let Some(view) = view.upgrade() else { return };
            let this = view.read(cx);
            if window.is_visible()
                && this.project_offer() == Some(offer)
                && !this.reviewing()
                && !this.finding
                && !this.overlay.find_requested
                && let Some(open) = this.overlay.open.clone()
                && !window.has_active_dialog(cx)
            {
                open(window, cx);
            }
        });
    }
}

#[cfg(test)]
#[path = "overlay_tests.rs"]
pub(crate) mod tests;
