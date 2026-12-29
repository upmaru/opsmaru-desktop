//! Find: a panel over the page that leads to any page, project, instance,
//! agent or command by its name. It has the same connection to the frame as a
//! page. `find/search.rs` decides what fits the text.
use crate::{
    icons,
    page::{Ask, Drawn, Facts, PageView},
    parts::shadow,
    place::Place,
    ready,
    scroll::bring_into_view,
    settings::{OpenSettings, ShowHistory, ShowHome, ShowMap, Tab},
    theme::{self, Material, palette},
};
use gpui_kit::{
    Action, App, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyContext, Keystroke, Role, ScrollHandle, SharedString, Subscription, Window,
    component::{
        ActiveTheme, FocusTrapElement, Icon,
        input::{Enter, Escape, Input, InputEvent, InputState, MoveDown, MoveUp},
        kbd::Kbd,
    },
    div, point,
    prelude::*,
    px, relative, rgb,
};
use search::{Index, Item, LONGEST, Results, Target, note};
use std::rc::Rc;

mod search;

/// Whether the frame offers Find.
pub const READY: bool = true;

const WIDTH: f32 = 560.;
/// Of a panel with many results, which then ends inside a row and so shows
/// that there are more. A low window makes it lower.
const HEIGHT: f32 = 550.;
/// From the top of a window that is 820 px high.
const TOP: f32 = 132.;
const RADIUS: f32 = 22.;
const ROW: f32 = 40.;
const NAME: &str = "Find or do something";

/// The frame calls `opened` when the owner opens Find. The next `draw` then
/// has a page, and takes the focus. While it has one, the page below gets no
/// keys, and the live region says the words of Find. To close, Find gives the
/// focus back to what had it and draws nothing again.
pub(crate) struct Find {
    facts: Rc<Facts>,
    input: Entity<InputState>,
    /// Around the field, so that Tab stays inside.
    panel: FocusHandle,
    stage: Stage,
    index: Index,
    /// The facts that the index is from.
    indexed: Option<Rc<Facts>>,
    results: Results,
    /// The result that Return opens, and where it is or was.
    chosen: Option<Item>,
    at: usize,
    /// What was chosen is not there any more.
    gone: bool,
    scroll: ScrollHandle,
    /// Bring the chosen result into view with the next drawing, or the line
    /// that says that it is gone.
    follow: bool,
    /// The focus went back to where it was, which can be gone by now.
    returned: bool,
    _subscriptions: [Subscription; 2],
}

enum Stage {
    Closed,
    /// The next drawing takes the focus.
    Opening,
    /// What had the focus before.
    Open(FocusHandle),
}

impl Find {
    pub(crate) fn new(facts: Rc<Facts>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(NAME)
                .validate(|text, _| text.chars().count() <= LONGEST)
        });
        let typed = cx.subscribe(&input, |find, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                find.search_anew(cx);
            }
        });
        let lost = cx.on_focus_lost(window, |find, _, cx| {
            if std::mem::take(&mut find.returned) {
                cx.emit(Ask::Focus);
            }
        });
        Self {
            facts,
            input,
            panel: cx.focus_handle(),
            stage: Stage::Closed,
            index: Index::default(),
            indexed: None,
            results: Results::default(),
            chosen: None,
            at: 0,
            gone: false,
            scroll: ScrollHandle::new(),
            follow: false,
            returned: false,
            _subscriptions: [typed, lost],
        }
    }

    /// Another text, so the best result is the chosen one.
    fn search_anew(&mut self, cx: &mut Context<Self>) {
        self.results = self.index.search(&self.input.read(cx).value(), None);
        self.choose(0);
        cx.notify();
    }

    fn choose(&mut self, at: usize) {
        self.at = at;
        self.chosen = self.results.items.get(at).cloned();
        self.gone = false;
        self.follow = true;
    }

    /// Show what the app knows now. The chosen result stays the same item, and
    /// comes into view if it moved. Otherwise the list stays where it is.
    fn follow_facts(&mut self, cx: &App) {
        let indexed = self.indexed.as_ref();
        if indexed.is_some_and(|indexed| Index::same(indexed, &self.facts)) {
            return;
        }
        self.index = Index::new(&self.facts);
        self.indexed = Some(self.facts.clone());
        let chosen = self.chosen.as_ref().map(|item| &item.target);
        self.results = self.index.search(&self.input.read(cx).value(), chosen);
        let Some(chosen) = chosen else {
            return self.choose(0);
        };
        match self.results.position(chosen) {
            Some(at) => {
                self.follow |= self.gone || self.at != at;
                self.at = at;
                self.chosen = self.results.items.get(at).cloned();
                self.gone = false;
            }
            None => {
                self.follow |= !self.gone;
                self.gone = true;
            }
        }
    }

    fn step(&mut self, down: bool, cx: &mut Context<Self>) {
        let Some(last) = self.results.items.len().checked_sub(1) else {
            return;
        };
        self.choose(match (down, self.gone) {
            // The next one has moved up to the place of what is gone.
            (true, true) => self.at.min(last),
            (true, false) => (self.at + 1).min(last),
            (false, _) => self.at.saturating_sub(1).min(last),
        });
        cx.notify();
    }

    /// Close, and give the focus back.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Stage::Open(before) = std::mem::replace(&mut self.stage, Stage::Closed) {
            self.returned = true;
            window.focus(&before, cx);
        }
        self.forget();
        cx.notify();
    }

    fn forget(&mut self) {
        self.stage = Stage::Closed;
        self.index = Index::default();
        self.indexed = None;
        self.results = Results::default();
        self.chosen = None;
        self.gone = false;
    }

    /// Go to the chosen result, by the rules of the sidebar.
    fn open_chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.gone {
            return;
        }
        if let Some(item) = &self.chosen {
            let target = item.target.clone();
            self.open(target, window, cx);
        }
    }

    fn open(&mut self, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        // Not every target takes the focus, and a question gives it back.
        self.close(window, cx);
        cx.emit(match target {
            Target::Go(place) => Ask::Go(place),
            Target::Agent(agent) => Ask::Agent(agent),
            Target::ConnectAgent => Ask::ConnectAgent,
            Target::Settings => Ask::Settings(None),
            Target::ThisMac => Ask::Settings(Some(Tab::ThisMac)),
        });
    }

    /// Take the focus once, and close if something else took it since, such as
    /// a page that the owner chose in the menu.
    fn keep_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.input.focus_handle(cx);
        match self.stage {
            Stage::Closed => {}
            Stage::Opening => {
                let before = window.focused(cx);
                let before = before.unwrap_or_else(|| self.facts.entry.clone());
                self.input
                    .update(cx, |input, cx| input.set_value("", window, cx));
                window.focus(&field, cx);
                self.returned = false;
                self.stage = Stage::Open(before);
            }
            Stage::Open(_) if field.is_focused(window) => {}
            // A press beside the results.
            Stage::Open(_) if self.panel.contains_focused(window, cx) => window.focus(&field, cx),
            Stage::Open(_) => self.forget(),
        }
    }

    /// The chosen result with its place, and why there is none.
    fn said(&self, text: &str) -> String {
        let total = self.results.total;
        let mut said = match &self.chosen {
            Some(item) if self.gone => format!("{} is gone.", item.name),
            Some(item) => {
                let count = if total == 1 { "result" } else { "results" };
                format!("{}. {} of {total} {count}.", item.spoken(), self.at + 1)
            }
            None => nothing(text),
        };
        if (text.is_empty() || self.chosen.is_none())
            && let Some(note) = note(&self.facts)
        {
            said = format!("{said} {note}");
        }
        said
    }

    fn row(
        &self,
        at: usize,
        item: &Item,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = palette(cx);
        let on = !self.gone && self.at == at;
        let target = item.target.clone();
        let edge = on && theme::material(cx) == Material::Contrast;
        let key = match on {
            true => Some("Return".to_owned()),
            false => shortcut(&item.target, window),
        };
        div()
            // Not its position, so that a press on one never opens another.
            .id(SharedString::from(item.target.id()))
            .debug_selector(|| format!("find-result-{at}"))
            .role(Role::ListBoxOption)
            .aria_label(item.spoken())
            .aria_selected(on)
            .aria_position_in_set(at + 1)
            .aria_size_of_set(self.results.total)
            .relative()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(12.))
            .h(px(ROW))
            .px(px(10.))
            .rounded(px(10.))
            .cursor_default()
            .text_size(px(theme::CONTROL))
            .line_height(px(20.))
            .when(on, |s| s.bg(rgb(p.selection)))
            .when(edge, |s| s.border_1().border_color(rgb(p.text)))
            .when(!on, |s| s.hover(|s| s.bg(rgb(p.hover))))
            .when(on && self.follow && at > 0, |s| {
                s.child(bring_into_view(&self.scroll))
            })
            .child(Icon::new(item.target.icon()).size(px(16.)).flex_shrink_0())
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(item.name.clone()),
                    )
                    // It tells two of the same name apart, so a long name gets
                    // shorter first.
                    .child(
                        div()
                            .flex_shrink_0()
                            .max_w(relative(0.6))
                            .truncate()
                            .when(!on, |s| s.text_color(rgb(p.secondary)))
                            .child(item.detail.clone()),
                    ),
            )
            .children(item.old.then(|| {
                Icon::new(icons::STALE)
                    .size(px(16.))
                    .flex_shrink_0()
                    .text_color(rgb(p.stale.text))
            }))
            .children(key.map(|key| {
                div()
                    .flex_shrink_0()
                    .text_size(px(theme::SMALL))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .when(!on, |s| s.text_color(rgb(p.secondary)))
                    .child(key)
            }))
            .on_click(cx.listener(move |find, _, window, cx| {
                find.open(target.clone(), window, cx);
            }))
    }

    fn list(
        &self,
        text: &str,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = palette(cx);
        let line = |id: &'static str, text: String| {
            div()
                .id(id)
                .debug_selector(|| id.into())
                .role(Role::Label)
                .aria_label(text.clone())
                .flex_shrink_0()
                .px(px(10.))
                .py(px(8.))
                .text_size(px(theme::RECORD))
                .line_height(px(18.))
                .text_color(rgb(p.secondary))
                .child(text)
        };
        let gone = self.chosen.as_ref().filter(|_| self.gone);
        let gone = gone.map(|item| line("find-gone", format!("{} is gone.", item.name)));
        let items = &self.results.items;
        let nothing = items.is_empty() && gone.is_none();
        let mut rows = Vec::new();
        let mut group = None;
        for (at, item) in items.iter().enumerate() {
            let command = item.target.is_command();
            if group.replace(command) != Some(command) {
                rows.push(heading(if command { "Do" } else { "Go to" }, cx).into_any_element());
            }
            rows.push(self.row(at, item, window, cx).into_any_element());
        }
        let more = self.results.total - items.len();
        div()
            .id("find-results")
            .debug_selector(|| "find-results".into())
            .role(Role::ListBox)
            .aria_label("Results")
            .flex()
            .flex_col()
            .min_h_0()
            .p(px(8.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children(gone)
            .children(nothing.then(|| line("find-nothing", self::nothing(text))))
            .children(rows)
            .children((more > 0).then(|| line("find-more", format!("{more} more"))))
            .children(note(&self.facts).map(|note| line("find-note", note)))
    }
}

fn nothing(text: &str) -> String {
    format!("Nothing matches “{}”.", text.trim())
}

fn heading(name: &'static str, cx: &App) -> impl IntoElement + use<> {
    div()
        .id(name)
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(name)
        .flex_shrink_0()
        .px(px(10.))
        .pt(px(6.))
        .pb(px(2.))
        .text_size(px(theme::SMALL))
        .line_height(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette(cx).secondary))
        .child(name)
}

/// The keys that do the same from anywhere, if the app has bound any.
fn shortcut(target: &Target, window: &Window) -> Option<String> {
    let action: &dyn Action = match target {
        Target::Go(Place::Now) => &ShowHome,
        Target::Go(Place::Map) => &ShowMap,
        Target::Go(Place::History) => &ShowHistory,
        Target::ConnectAgent => &ready::ConnectAgent,
        Target::Settings => &OpenSettings,
        _ => return None,
    };
    let everywhere = KeyContext::default();
    let binding = window.highest_precedence_binding_for_action_in_context(action, everywhere)?;
    let [key] = binding.keystrokes() else {
        return None;
    };
    Some(Kbd::format(&Keystroke {
        modifiers: *key.modifiers(),
        key: key.key().into(),
        key_char: None,
    }))
}

impl EventEmitter<Ask> for Find {}

impl PageView for Find {
    fn receive(&mut self, facts: Rc<Facts>) {
        self.facts = facts;
    }

    /// Open already, it stays as it is.
    fn opened(&mut self, _: &mut Context<Self>) {
        if matches!(self.stage, Stage::Closed) {
            self.stage = Stage::Opening;
        }
    }

    fn draw(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Drawn {
        self.keep_focus(window, cx);
        if matches!(self.stage, Stage::Closed) {
            return Drawn::default();
        }
        self.follow_facts(cx);
        let p = palette(cx);
        let dark = cx.theme().is_dark();
        let text: SharedString = self.input.read(cx).value();
        // The line about what is gone is above the first result.
        if self.follow && (self.at == 0 || self.gone) {
            self.scroll.set_offset(point(px(0.), px(0.)));
        }
        let list = self.list(&text, window, cx);
        self.follow = false;
        let field = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(12.))
            .px(px(18.))
            .py(px(14.))
            .border_b_1()
            .border_color(rgb(p.divider))
            .child(
                Icon::new(icons::FIND)
                    .size(px(20.))
                    .flex_shrink_0()
                    .text_color(rgb(p.secondary)),
            )
            .child(
                Input::new(&self.input)
                    .appearance(false)
                    .aria_label(NAME)
                    .p_0()
                    .h(px(26.))
                    .text_size(px(theme::TITLE))
                    .line_height(px(26.)),
            );
        let panel = div()
            .id("find-panel")
            .debug_selector(|| "find-panel".into())
            .role(Role::Dialog)
            .aria_label("Find")
            .flex()
            .flex_col()
            .w(px(WIDTH))
            .max_h(px(HEIGHT))
            .min_h_0()
            .overflow_hidden()
            .rounded(px(RADIUS))
            .border_1()
            .border_color(rgb(p.divider))
            .bg(rgb(p.surface))
            // GPUI blurs twice as far as the design's number says.
            .shadow(vec![shadow(
                24.,
                40.,
                if dark { 0x00000080 } else { 0x0b122452 },
            )])
            .occlude()
            .capture_action(cx.listener(|find, _: &MoveUp, _, cx| {
                cx.stop_propagation();
                find.step(false, cx);
            }))
            .capture_action(cx.listener(|find, _: &MoveDown, _, cx| {
                cx.stop_propagation();
                find.step(true, cx);
            }))
            .capture_action(cx.listener(|find, _: &Enter, window, cx| {
                cx.stop_propagation();
                find.open_chosen(window, cx);
            }))
            .capture_action(cx.listener(|find, _: &Escape, window, cx| {
                cx.stop_propagation();
                find.close(window, cx);
            }))
            .child(field)
            .child(list)
            .focus_trap("find-panel", &self.panel);
        let height = window.viewport_size().height;
        let page = div()
            .id("find")
            .debug_selector(|| "find".into())
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(TOP).min(height * (TOP / 820.)))
            .pb(px(theme::PAGE))
            .occlude()
            .on_any_mouse_down(cx.listener(|find, _, window, cx| {
                cx.stop_propagation();
                find.close(window, cx);
            }))
            .child(panel);
        Drawn::new(page, self.said(&text))
    }

    fn focus_handles(&self, _: &Window, cx: &App) -> Vec<FocusHandle> {
        match self.stage {
            Stage::Open(_) => vec![self.input.focus_handle(cx), self.panel.clone()],
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
#[path = "find/tests.rs"]
mod tests;
