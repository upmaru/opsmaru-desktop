//! Small parts that several pages share.
use crate::{
    fonts, icons,
    panel::Tone,
    status::{Meaning, State},
    theme::{self, Palette},
};
use gpui_kit::{
    AnyElement, App, BoxShadow, ClickEvent, Div, FocusHandle, FontWeight, IntoElement, RenderOnce,
    Role, ScrollHandle, SharedString, Window,
    assets::IconName,
    base::A11yDisabledExt,
    component::{Icon, Theme},
    div,
    prelude::*,
    px, relative, rgb, rgba,
};
use std::rc::Rc;

/// A state in words. The icon and color repeat it.
pub(super) struct Notice {
    pub(super) tone: Tone,
    pub(super) icon: IconName,
    title: &'static str,
    pub(super) body: String,
}

impl Notice {
    pub(super) fn title(&self) -> &'static str {
        self.title
    }

    /// For the live region.
    pub(super) fn words(&self) -> String {
        format!("{}. {}", self.title, self.body).trim().to_owned()
    }
}

pub(super) fn notice(tone: Tone, icon: IconName, title: &'static str, body: &str) -> Notice {
    let body = body.to_owned();
    Notice {
        tone,
        icon,
        title,
        body,
    }
}

pub(super) fn heading(notice: &Notice) -> impl IntoElement + use<> {
    div()
        .id("instances-title")
        .debug_selector(|| "instances-title".into())
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(notice.title)
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_2()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(theme::HEADING))
        .child(
            div()
                .debug_selector(|| "instances-icon".into())
                .child(Icon::new(notice.icon).text_color(rgb(notice.tone.text))),
        )
        .child(notice.title)
}

pub(super) fn text(id: &'static str, text: &str, p: Palette) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::Group)
        .aria_label(text.to_owned())
        .min_w_0()
        .text_color(rgb(p.secondary))
        .child(text.to_owned())
}

/// Below what stands on a page or floats over it.
pub(crate) fn shadow(down: f32, blur: f32, color: u32) -> BoxShadow {
    BoxShadow::new(px(0.), px(down), rgba(color).into()).blur_radius(px(blur))
}

/// `shadow-raised`
fn raised(dark: bool) -> Vec<BoxShadow> {
    match dark {
        true => vec![shadow(1., 2., 0x00000066), shadow(16., 40., 0x00000080)],
        false => vec![shadow(1., 2., 0x1b2a5714), shadow(12., 32., 0x1b2a571f)],
    }
}

type Press = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type Close = Rc<dyn Fn(&mut Window, &mut App)>;

/// A button of a panel or a notice, as tall as a row. The page keeps the focus
/// handle.
#[derive(IntoElement)]
pub struct Action {
    id: &'static str,
    label: SharedString,
    name: Option<SharedString>,
    focus: FocusHandle,
    icon: Option<IconName>,
    primary: bool,
    disabled: bool,
    press: Option<Press>,
}

impl Action {
    pub fn new(id: &'static str, label: impl Into<SharedString>, focus: &FocusHandle) -> Self {
        Self {
            id,
            label: label.into(),
            name: None,
            focus: focus.clone(),
            icon: None,
            primary: false,
            disabled: false,
            press: None,
        }
    }

    /// What assistive technology reads instead of the label, for one of
    /// several buttons with the same label.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The one that the page expects. There is one at most.
    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    /// It keeps the focus if it had it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_press(
        mut self,
        press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.press = Some(Box::new(press));
        self
    }
}

impl RenderOnce for Action {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = theme::palette(cx);
        let id = self.id;
        let (text, fill, border, hover) = match (self.disabled, self.primary) {
            (true, _) => (p.secondary, p.sidebar, p.divider, p.sidebar),
            (false, true) => (p.on_action, p.action, p.action, p.action_hover),
            (false, false) => (p.text, p.surface, p.control, p.hover),
        };
        let ring = theme::focus_ring(&self.focus, window, cx);
        // The border is too close to the focus color to stand beside a ring, so
        // it becomes the ring. The main button has a fill that is too close as
        // well, and gets a ring around it.
        let edge = ring.is_some() && !self.primary;
        let around = ring
            .filter(|_| self.primary)
            .map(|ring| ring.inset(px(-5.)).rounded(px(theme::CONTROL_RADIUS + 4.)));
        div()
            .id(id)
            .debug_selector(|| id.into())
            .relative()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .h(px(theme::ROW))
            .max_w_full()
            .px(px(12.))
            .rounded(px(theme::CONTROL_RADIUS))
            .border_1()
            .border_color(rgb(border))
            .when(edge, |s| {
                s.border_2().px(px(11.)).border_color(rgb(p.focus))
            })
            .bg(rgb(fill))
            .text_color(rgb(text))
            .text_size(px(theme::CONTROL))
            .line_height(px(20.))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_default()
            .role(Role::Button)
            .aria_label(self.name.unwrap_or_else(|| self.label.clone()))
            .track_focus(&self.focus)
            .children(
                self.icon
                    .map(|icon| Icon::new(icon).size(px(16.)).flex_shrink_0()),
            )
            .child(div().min_w_0().truncate().child(self.label))
            .children(around)
            .when_some(self.press.filter(|_| !self.disabled), |s, press| {
                s.hover(|s| s.bg(rgb(hover))).on_click(press)
            })
            .a11y_disabled(self.disabled)
    }
}

/// A state in one or a few words, with its icon and color. A page that shows
/// the same words twice puts each in an element with its own identifier, or
/// assistive technology finds one of them only.
#[derive(IntoElement)]
pub struct StateLabel {
    meaning: Meaning,
    icon: IconName,
    text: SharedString,
}

impl StateLabel {
    pub fn new(meaning: Meaning, text: impl Into<SharedString>) -> Self {
        Self {
            meaning,
            icon: meaning.icon(),
            text: text.into(),
        }
    }

    /// Another icon than the one of the meaning.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = icon;
        self
    }
}

impl From<State> for StateLabel {
    fn from(state: State) -> Self {
        Self::new(state.meaning(), state.word())
    }
}

impl RenderOnce for StateLabel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tone = self.meaning.tone(theme::palette(cx));
        let text = self.text;
        div()
            .id(SharedString::from(format!("state-{text}")))
            .debug_selector(|| format!("state-{text}"))
            .role(Role::Label)
            .aria_label(text.clone())
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(6.))
            .max_w_full()
            .h(px(22.))
            .px(px(8.))
            .rounded(px(4.))
            .bg(rgb(tone.fill))
            .text_color(rgb(tone.text))
            .text_size(px(theme::SMALL))
            .line_height(px(16.))
            .font_weight(FontWeight::MEDIUM)
            .child(Icon::new(self.icon).size(px(14.)).flex_shrink_0())
            .child(div().min_w_0().truncate().child(text))
    }
}

/// Something the owner should know, in one line of a page, with what they can
/// do about it at the right.
#[derive(IntoElement)]
pub struct NoticeLine {
    id: &'static str,
    meaning: Meaning,
    icon: IconName,
    title: SharedString,
    body: SharedString,
    action: Option<AnyElement>,
}

impl NoticeLine {
    pub fn new(
        id: &'static str,
        meaning: Meaning,
        title: impl Into<SharedString>,
        body: impl Into<SharedString>,
    ) -> Self {
        Self {
            id,
            meaning,
            icon: meaning.icon(),
            title: title.into(),
            body: body.into(),
            action: None,
        }
    }

    /// Another icon than the one of the meaning.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = icon;
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl RenderOnce for NoticeLine {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = theme::palette(cx);
        let id = self.id;
        let words = format!("{}. {}", self.title, self.body);
        div()
            .debug_selector(|| id.into())
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(12.))
            .w_full()
            .min_h(px(48.))
            .px(px(10.))
            .py(px(6.))
            .child(
                Icon::new(self.icon)
                    .size(px(16.))
                    .flex_shrink_0()
                    .text_color(rgb(self.meaning.tone(p).text)),
            )
            .child(
                div()
                    .id(id)
                    .role(Role::Group)
                    .aria_label(words)
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(theme::CONTROL))
                            .line_height(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.title),
                    )
                    .child(
                        div()
                            .text_size(px(theme::RECORD))
                            .line_height(px(18.))
                            .text_color(rgb(p.secondary))
                            .child(self.body),
                    ),
            )
            .children(self.action)
    }
}

/// One fact about something: what it is called, and its value.
pub struct Fact {
    field: SharedString,
    value: SharedString,
    record: bool,
    share: Option<f32>,
}

impl Fact {
    pub fn new(field: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            field: field.into(),
            value: value.into(),
            record: false,
            share: None,
        }
    }

    /// An address or an identifier, in the font of records.
    pub fn record(mut self) -> Self {
        self.record = true;
        self
    }

    /// How much of the whole is used, from 0 to 1, as a bar below the value.
    /// The value has to say it too.
    pub fn share(mut self, share: f32) -> Self {
        self.share = share.is_finite().then(|| share.clamp(0., 1.));
        self
    }
}

/// Facts below each other, with a line between them. A long value wraps.
#[derive(IntoElement)]
pub struct FactList(Vec<Fact>);

impl FactList {
    pub fn new(facts: impl IntoIterator<Item = Fact>) -> Self {
        Self(facts.into_iter().collect())
    }
}

impl RenderOnce for FactList {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = theme::palette(cx);
        let row = |(i, fact): (usize, Fact)| {
            let Fact { field, value, .. } = fact;
            let words = format!("{field}: {value}");
            div()
                .id(("fact", i))
                .debug_selector(|| format!("fact-{field}"))
                .role(Role::Group)
                .aria_label(words)
                .flex()
                .py(px(7.))
                .when(i > 0, |s| s.border_t_1().border_color(rgb(p.divider)))
                .child(
                    div()
                        .flex_shrink_0()
                        .w(px(96.))
                        .pr_2()
                        .text_color(rgb(p.secondary))
                        .child(field),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .when(fact.record, |s| {
                                    s.font_family(fonts::RECORDS).text_size(px(theme::RECORD))
                                })
                                .child(value),
                        )
                        .children(fact.share.map(|share| {
                            div()
                                .mt(px(6.))
                                .h(px(6.))
                                .rounded_full()
                                .overflow_hidden()
                                .bg(rgb(p.divider))
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(share))
                                        .rounded_full()
                                        .bg(rgb(p.text)),
                                )
                        })),
                )
        };
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w_full()
            .text_size(px(theme::CONTROL))
            .line_height(px(20.))
            .text_color(rgb(p.text))
            .children(self.0.into_iter().enumerate().map(row))
    }
}

/// The buttons at the end of a panel. They wrap if there is no room.
fn buttons(buttons: Vec<AnyElement>) -> Option<Div> {
    (!buttons.is_empty()).then(|| {
        div()
            .flex()
            .flex_shrink_0()
            .flex_wrap()
            .gap_2()
            .children(buttons)
    })
}

fn panel_title(title: SharedString) -> impl IntoElement {
    div()
        .id("panel-title")
        .debug_selector(|| "panel-title".into())
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(title.clone())
        .min_w_0()
        .text_size(px(theme::HEADING))
        .line_height(px(20.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(title)
}

/// A few facts that float over a page, beside what they are about. It is never
/// taller than the place it gets, and its middle then scrolls.
///
/// The page puts it in place, and moves the focus into it when it opens. The
/// panel gives the focus back when the owner closes it with its button, or with
/// Escape while the focus is in it. A page that takes the panel away in another
/// way moves the focus itself.
#[derive(IntoElement)]
pub struct SmallPanel {
    title: SharedString,
    focus: FocusHandle,
    opener: FocusHandle,
    close: Close,
    content: Vec<AnyElement>,
    buttons: Vec<AnyElement>,
}

impl SmallPanel {
    /// `focus` is for the close button. `opener` is what the owner opened the
    /// panel from, or another control that stays. It has the focus again when
    /// `close` runs, which can still move it.
    pub fn new(
        title: impl Into<SharedString>,
        focus: &FocusHandle,
        opener: &FocusHandle,
        close: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            title: title.into(),
            focus: focus.clone(),
            opener: opener.clone(),
            close: Rc::new(close),
            content: Vec::new(),
            buttons: Vec::new(),
        }
    }

    pub fn button(mut self, button: impl IntoElement) -> Self {
        self.buttons.push(button.into_any_element());
        self
    }
}

impl ParentElement for SmallPanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl RenderOnce for SmallPanel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = theme::palette(cx);
        let dark = Theme::global(cx).mode.is_dark();
        let focus = self.focus;
        let ring = theme::focus_ring(&focus, window, cx);
        let leave = move |window: &mut Window, cx: &mut App| {
            self.opener.focus(window, cx);
            (self.close)(window, cx);
        };
        let escape = leave.clone();
        let close = div()
            .id("panel-close")
            .debug_selector(|| "panel-close".into())
            .relative()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .size(px(theme::ROW))
            .rounded(px(theme::CONTROL_RADIUS))
            .role(Role::Button)
            .aria_label("Close")
            .track_focus(&focus)
            .hover(|s| s.bg(rgb(p.hover)))
            .child(Icon::new(icons::CLOSE).size(px(16.)))
            .children(ring)
            .on_click(move |_, window, cx| leave(window, cx));
        div()
            .id("small-panel")
            .debug_selector(|| "small-panel".into())
            .role(Role::Dialog)
            .aria_label(self.title.clone())
            .flex()
            .flex_col()
            .w(px(280.))
            .max_h_full()
            .p(px(13.))
            .gap(px(10.))
            .rounded(px(18.))
            .border_1()
            .border_color(rgb(p.divider))
            .bg(rgb(p.surface))
            .text_color(rgb(p.text))
            .shadow(raised(dark))
            .occlude()
            .on_key_down(move |event, window, cx| {
                let key = &event.keystroke;
                if key.key == "escape" && !key.modifiers.modified() {
                    cx.stop_propagation();
                    escape(window, cx);
                }
            })
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(panel_title(self.title)))
                    .child(close),
            )
            .child(
                div()
                    .id("small-panel-content")
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(self.content),
            )
            .children(buttons(self.buttons))
    }
}

/// The details of what is selected, at the right of a page and as tall as it.
#[derive(IntoElement)]
pub struct DetailsPanel {
    title: SharedString,
    scroll: ScrollHandle,
    state: Option<StateLabel>,
    content: Vec<AnyElement>,
    buttons: Vec<AnyElement>,
}

impl DetailsPanel {
    pub const WIDTH: f32 = 288.;

    /// The page keeps the scroll position, and brings a button into view when
    /// it gets the focus.
    pub fn new(title: impl Into<SharedString>, scroll: &ScrollHandle) -> Self {
        Self {
            title: title.into(),
            scroll: scroll.clone(),
            state: None,
            content: Vec::new(),
            buttons: Vec::new(),
        }
    }

    pub fn state(mut self, state: StateLabel) -> Self {
        self.state = Some(state);
        self
    }

    pub fn button(mut self, button: impl IntoElement) -> Self {
        self.buttons.push(button.into_any_element());
        self
    }
}

impl ParentElement for DetailsPanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl RenderOnce for DetailsPanel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = theme::palette(cx);
        div()
            .id("details-panel")
            .debug_selector(|| "details-panel".into())
            .role(Role::Group)
            .aria_label("Details")
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(Self::WIDTH))
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(18.))
            .py(px(16.))
            .gap(px(18.))
            .border_l_1()
            .border_color(rgb(p.divider))
            .bg(rgb(p.canvas))
            .text_color(rgb(p.text))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .items_start()
                    .gap(px(5.5))
                    .child(panel_title(self.title))
                    .children(self.state),
            )
            .children(self.content)
            .children(buttons(self.buttons))
    }
}

/// What the product says that it does now, although it can be ready.
pub(crate) fn restriction(detail: &str) -> AnyElement {
    let title = "Not everything works right now";
    NoticeLine::new("restriction", Meaning::Progress, title, detail.to_owned()).into_any_element()
}

#[cfg(test)]
#[path = "parts_tests.rs"]
mod tests;
