//! A small page, and something small that lies over a page, as a track would
//! write them. Only the tests have them. They use nothing of the frame but
//! `page.rs` and the parts that every page has.
use crate::{
    icons,
    page::{Ask, Drawn, Facts, PageView},
    place::Place,
    titlebar::{Control, Group, TitleBar},
};
use gpui_kit::{
    App, Context, EventEmitter, FocusHandle, Keystroke, Window, component::button::Button, div,
    prelude::*, px,
};
use std::rc::Rc;

pub(super) struct Sample {
    facts: Rc<Facts>,
    more: FocusHandle,
    go: FocusHandle,
    extra: FocusHandle,
    /// The extra button shows.
    pub(super) shows_extra: bool,
    /// Wants the focus once there are instances.
    awaiting: bool,
    pub(super) behind: bool,
    pub(super) tall: bool,
    /// What the frame told it, in order.
    pub(super) heard: Vec<&'static str>,
}

impl Sample {
    pub(super) fn new(facts: Rc<Facts>, cx: &mut Context<Self>) -> Self {
        let handle = || cx.focus_handle().tab_stop(true);
        Self {
            facts,
            more: handle(),
            go: handle(),
            extra: handle(),
            shows_extra: false,
            awaiting: false,
            behind: false,
            tall: false,
            heard: Vec::new(),
        }
    }

    fn count(&self) -> usize {
        let list = self.facts.instances.as_ref();
        list.map_or(0, |list| list.rows.len())
    }
}

impl EventEmitter<Ask> for Sample {}

impl PageView for Sample {
    fn receive(&mut self, facts: Rc<Facts>) {
        self.facts = facts;
    }

    fn title_bar(&mut self, cx: &mut Context<Self>) -> TitleBar {
        let more = Control::icon("sample-more", icons::ADD, "More", &self.more)
            .on(self.shows_extra)
            .on_press(cx.listener(|this, _, _, cx| {
                this.shows_extra = !this.shows_extra;
                cx.notify();
            }));
        TitleBar::new("Sample")
            .subtitle(format!("{} instances", self.count()))
            .children([Group::new([more])])
    }

    fn draw(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Drawn {
        if self.awaiting && self.count() > 0 {
            self.awaiting = false;
            if self.facts.entry.is_focused(window) {
                window.focus(&self.go, cx);
            }
        }
        let go = Button::new("sample-go")
            .label("Requests")
            .track_focus(&self.go)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Go(Place::History))));
        let extra = self.shows_extra.then(|| {
            Button::new("sample-extra")
                .label("Extra")
                .track_focus(&self.extra)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.shows_extra = false;
                    cx.notify();
                }))
        });
        let page = div()
            .id("sample")
            .debug_selector(|| "sample".into())
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.facts.scroll)
            .child(div().debug_selector(|| "sample-go".into()).child(go))
            .children(extra)
            .children(self.tall.then(|| div().h(px(4_000.))));
        let words = match self.shows_extra {
            true => "The extra button shows.",
            false => "Nothing extra.",
        };
        let drawn = Drawn::new(page, words);
        match self.behind {
            true => drawn.behind(),
            false => drawn,
        }
    }

    fn focus_handles(&self, _: &Window, _: &App) -> Vec<FocusHandle> {
        let mut handles = vec![self.more.clone(), self.go.clone()];
        handles.extend(self.shows_extra.then(|| self.extra.clone()));
        handles
    }

    fn fallback(&self, _: &Window, _: &App) -> Option<FocusHandle> {
        Some(self.more.clone())
    }

    fn opened(&mut self, _: &mut Context<Self>) {
        self.heard.push("opened");
    }

    fn closed(&mut self, _: &mut Context<Self>) {
        self.heard.push("closed");
        self.awaiting = false;
    }

    fn hidden(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.heard.push("hidden");
    }

    fn await_focus(&mut self) {
        self.awaiting = true;
    }

    fn stay_away(&mut self) {
        self.awaiting = false;
    }

    fn key_first(&mut self, key: &Keystroke, _: &mut Window, cx: &mut Context<Self>) -> bool {
        let shows = key.key == "x" && !self.shows_extra;
        if shows {
            self.shows_extra = true;
            cx.notify();
        }
        shows
    }

    fn key(&mut self, key: &Keystroke, _: &mut Window, cx: &mut Context<Self>) -> bool {
        let closes = key.key == "escape" && self.shows_extra;
        if closes {
            self.shows_extra = false;
            cx.notify();
        }
        closes
    }
}

/// Stands for Find.
pub(super) struct Over {
    facts: Rc<Facts>,
    field: FocusHandle,
    open: bool,
    /// Gets the focus back. Some once this took it.
    before: Option<FocusHandle>,
}

impl Over {
    pub(super) fn new(facts: Rc<Facts>, cx: &mut Context<Self>) -> Self {
        Self {
            facts,
            field: cx.focus_handle().tab_stop(true),
            open: false,
            before: None,
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = false;
        if let Some(before) = self.before.take() {
            window.focus(&before, cx);
        }
        cx.notify();
    }
}

impl EventEmitter<Ask> for Over {}

impl PageView for Over {
    fn receive(&mut self, facts: Rc<Facts>) {
        self.facts = facts;
    }

    fn opened(&mut self, _: &mut Context<Self>) {
        self.open = true;
    }

    fn draw(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Drawn {
        if !self.open {
            return Drawn::default();
        }
        if self.before.is_none() {
            let entry = || self.facts.entry.clone();
            self.before = Some(window.focused(cx).unwrap_or_else(entry));
            window.focus(&self.field, cx);
        }
        let page = div()
            .id("over")
            .debug_selector(|| "over".into())
            .absolute()
            .top(px(90.))
            .left(px(300.))
            .size(px(200.))
            .track_focus(&self.field)
            .on_key_down(
                cx.listener(|this, event: &gpui_kit::KeyDownEvent, window, cx| {
                    match event.keystroke.key.as_str() {
                        "escape" => this.close(window, cx),
                        "enter" => {
                            let first = this.facts.instances.as_ref();
                            if let Some(first) = first.and_then(|list| list.rows.first()) {
                                cx.emit(Ask::Go(Place::Instance(first.clone())));
                            }
                            this.open = false;
                            this.before = None;
                            cx.notify();
                        }
                        _ => return,
                    }
                    cx.stop_propagation();
                }),
            );
        Drawn::new(page, "Over the page.")
    }

    fn focus_handles(&self, _: &Window, _: &App) -> Vec<FocusHandle> {
        self.open.then(|| self.field.clone()).into_iter().collect()
    }
}
