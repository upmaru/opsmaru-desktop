//! Find. It is not there yet: while this says "not ready", no page, menu or
//! key mentions it. It lies over the page that is open, and has the same
//! connection to the frame as a page.
use crate::page::{Ask, Drawn, Facts, PageView};
use gpui_kit::{App, Context, EventEmitter, FocusHandle, Window};
use std::rc::Rc;

/// Whether the frame offers Find.
pub const READY: bool = false;

/// The frame calls `opened` when the owner opens Find. The next `draw` then
/// has a page, and takes the focus. While it has one, the page below gets no
/// keys, and the live region says the words of Find. To close, Find gives the
/// focus back to what had it and draws nothing again.
pub(crate) struct Find {
    facts: Rc<Facts>,
}

impl Find {
    pub(crate) fn new(facts: Rc<Facts>, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self { facts }
    }
}

impl EventEmitter<Ask> for Find {}

impl PageView for Find {
    fn receive(&mut self, facts: Rc<Facts>) {
        self.facts = facts;
    }

    fn draw(&mut self, _: &mut Window, _: &mut Context<Self>) -> Drawn {
        Drawn::default()
    }

    fn focus_handles(&self, _: &Window, _: &App) -> Vec<FocusHandle> {
        Vec::new()
    }
}
