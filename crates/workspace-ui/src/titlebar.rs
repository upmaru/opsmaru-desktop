//! The bar above a page of Macus: the title at the left, and round groups of
//! controls at the right. A page gives it what to show, and keeps the focus
//! handles, so that it knows which control has the focus. When it takes away a
//! control that has the focus, it moves the focus to one that stays.
use crate::{
    icons,
    parts::shadow,
    theme::{self, Material, palette},
};
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, Entity, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyContext, Keystroke, RenderOnce, Role, SharedString, Window,
    accesskit::Toggled,
    assets::IconName,
    base::A11yDisabledExt,
    component::{
        Icon, Sizable,
        input::{Input, InputState},
        kbd::Kbd,
    },
    div,
    prelude::*,
    px, rgb,
};

/// A group, with its border.
const GROUP: f32 = 34.;
pub(crate) const CONTROL: f32 = 30.;
/// The narrowest control, and one with an icon alone.
const SQUARE: f32 = 34.;
const ICON: f32 = 16.;
/// The text of a filter.
const FIELD: f32 = 148.;

type Press = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

gpui_kit::actions!(macus, [Find]);

/// The bar itself. Its children are the groups at the right.
#[derive(IntoElement)]
pub struct TitleBar {
    title: SharedString,
    subtitle: Option<SharedString>,
    back: Option<AnyElement>,
    controls: Vec<AnyElement>,
}

impl TitleBar {
    /// The title is the heading of the page. It gets shorter before a control
    /// does, and assistive technology reads all of it.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            back: None,
            controls: Vec::new(),
        }
    }

    /// For a page that shows its heading with its content, as Now does.
    pub fn untitled() -> Self {
        Self::new("")
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// The way up one level, before the title.
    pub fn back(mut self, group: impl IntoElement) -> Self {
        self.back = Some(group.into_any_element());
        self
    }
}

impl ParentElement for TitleBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.controls.extend(elements);
    }
}

impl RenderOnce for TitleBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let title = div()
            .flex_1()
            .min_w_0()
            .when(!self.title.is_empty(), |s| {
                s.child(
                    div()
                        .id("page-title")
                        .debug_selector(|| "page-title".into())
                        .role(Role::Heading)
                        .aria_level(1)
                        .aria_label(self.title.clone())
                        .text_size(px(theme::HEADING))
                        .line_height(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate()
                        .child(self.title),
                )
            })
            .when_some(self.subtitle, |s, subtitle| {
                s.child(
                    div()
                        .id("page-subtitle")
                        .debug_selector(|| "page-subtitle".into())
                        .role(Role::Label)
                        .aria_label(subtitle.clone())
                        .text_size(px(theme::SMALL))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(p.secondary))
                        .truncate()
                        .child(subtitle),
                )
            });
        div()
            .debug_selector(|| "title-bar".into())
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .w_full()
            .h(px(theme::HEADER))
            .pl(px(20.))
            .pr(px(14.))
            .children(self.back)
            .child(title)
            .children(self.controls)
    }
}

/// What a group and a filter have in common. Solid, because GPUI cannot blur
/// what is behind it in the window.
pub(crate) fn pill(cx: &App) -> Div {
    let p = palette(cx);
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .h(px(GROUP))
        .rounded_full()
        .border_1()
        .border_color(rgb(p.divider))
        .bg(rgb(p.surface))
        .shadow(vec![shadow(1., 2., 0x1b2a5714)])
}

/// Controls that belong together, in one round shape.
#[derive(IntoElement)]
pub struct Group {
    label: Option<SharedString>,
    controls: Vec<Control>,
}

impl Group {
    pub fn new(controls: impl IntoIterator<Item = Control>) -> Self {
        Self {
            label: None,
            controls: controls.into_iter().collect(),
        }
    }

    /// What the owner chooses here, such as "Show as". Only read aloud.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl RenderOnce for Group {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.controls.first().map_or("empty", |c| c.id);
        pill(cx)
            .px(px(1.))
            .id(SharedString::from(format!("group-{id}")))
            .when_some(self.label, |s, label| s.role(Role::Group).aria_label(label))
            .children(self.controls)
    }
}

/// One button in a group.
#[derive(IntoElement)]
pub struct Control {
    id: &'static str,
    focus: FocusHandle,
    icon: Option<IconName>,
    text: Option<SharedString>,
    name: Option<SharedString>,
    description: Option<SharedString>,
    /// It sends `Find`, and shows the keys that do so too.
    find: bool,
    on: Option<bool>,
    disabled: bool,
    press: Option<Press>,
}

impl Control {
    fn empty(id: &'static str, focus: &FocusHandle) -> Self {
        Self {
            id,
            focus: focus.clone(),
            icon: None,
            text: None,
            name: None,
            description: None,
            find: false,
            on: None,
            disabled: false,
            press: None,
        }
    }

    /// An icon alone. The name says what it does.
    pub fn icon(
        id: &'static str,
        icon: IconName,
        name: impl Into<SharedString>,
        focus: &FocusHandle,
    ) -> Self {
        Self {
            icon: Some(icon),
            name: Some(name.into()),
            ..Self::empty(id, focus)
        }
    }

    pub fn text(id: &'static str, text: impl Into<SharedString>, focus: &FocusHandle) -> Self {
        Self {
            text: Some(text.into()),
            ..Self::empty(id, focus)
        }
    }

    /// The way to Find, at the right of every page. A press sends the action
    /// `Find`, as its keys do, so that both do the same. The app binds the
    /// keys without a key context and handles the action with `App::on_action`,
    /// so that they work wherever the focus is. The control shows the keys that
    /// are bound, or none.
    pub fn find(focus: &FocusHandle) -> Self {
        Self {
            find: true,
            ..Self::text("find", "Find", focus).with_icon(icons::FIND)
        }
        .on_press(|_, window, cx| window.dispatch_action(Box::new(Find), cx))
    }

    /// What assistive technology reads instead of the text.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// What assistive technology reads after the name, such as why it is
    /// disabled.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn with_icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// One of several choices, and whether it is the one that holds.
    pub fn on(mut self, on: bool) -> Self {
        self.on = Some(on);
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

/// The keys that open Find wherever the focus is.
fn find_keys(window: &Window) -> Option<Keystroke> {
    let everywhere = KeyContext::default();
    let binding = window.highest_precedence_binding_for_action_in_context(&Find, everywhere)?;
    let [key] = binding.keystrokes() else {
        return None;
    };
    Some(Keystroke {
        modifiers: *key.modifiers(),
        key: key.key().into(),
        key_char: None,
    })
}

/// Keys as assistive technology expects them, such as "Meta+K".
fn spoken(keys: &Keystroke) -> String {
    let held = [
        (keys.modifiers.control, "Control+"),
        (keys.modifiers.alt, "Alt+"),
        (keys.modifiers.shift, "Shift+"),
        (keys.modifiers.platform, "Meta+"),
    ];
    let held = held.into_iter().filter(|(held, _)| *held);
    held.map(|(_, name)| name).collect::<String>() + &keys.key.to_uppercase()
}

impl RenderOnce for Control {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let id = self.id;
        let on = self.on == Some(true);
        let ring = theme::focus_ring(&self.focus, window, cx).map(|ring| ring.rounded_full());
        // The fill of a choice is faint. Give it an edge for those who ask
        // for more contrast. A ring is one already.
        let more = cx.try_global::<Material>() == Some(&Material::Contrast);
        let edge = on && more && ring.is_none();
        let square = self.text.is_none();
        let keys = (self.find && !self.disabled).then(|| find_keys(window));
        let keys = keys.flatten();
        let name = self.name.or_else(|| self.text.clone()).unwrap_or_default();
        div()
            .id(id)
            .debug_selector(|| id.into())
            .relative()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .h(px(CONTROL))
            .min_w(px(SQUARE))
            .when(!square, |s| s.px(px(10.)))
            .rounded_full()
            .text_size(px(theme::RECORD))
            .line_height(px(20.))
            .font_weight(match on {
                true => FontWeight::SEMIBOLD,
                false => FontWeight::MEDIUM,
            })
            .whitespace_nowrap()
            .cursor_default()
            .text_color(rgb(if self.disabled { p.secondary } else { p.text }))
            .role(Role::Button)
            .aria_label(name)
            .when_some(self.description, |s, words| s.aria_description(words))
            .when_some(self.on, |s, on| s.aria_toggled(Toggled::from(on)))
            .when_some(keys.as_ref(), |s, keys| s.aria_keyshortcuts(spoken(keys)))
            .track_focus(&self.focus)
            .when(on, |s| s.bg(rgb(p.selection)))
            .when(edge, |s| s.border_1().border_color(rgb(p.text)))
            .children(self.icon.map(|icon| Icon::new(icon).size(px(ICON))))
            .children(self.text)
            .children(keys.map(|keys| {
                div()
                    .text_size(px(theme::SMALL))
                    .text_color(rgb(p.secondary))
                    .child(Kbd::format(&keys))
            }))
            .children(ring)
            .when_some(self.press.filter(|_| !self.disabled), |s, press| {
                s.when(!on, |s| s.hover(|s| s.bg(rgb(p.hover))))
                    .on_click(press)
            })
            .a11y_disabled(self.disabled)
    }
}

/// A filter in the bar. The page listens to its input.
#[derive(IntoElement)]
pub struct Field {
    input: Entity<InputState>,
    name: SharedString,
}

impl Field {
    pub fn new(input: &Entity<InputState>, name: impl Into<SharedString>) -> Self {
        Self {
            input: input.clone(),
            name: name.into(),
        }
    }
}

impl RenderOnce for Field {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = self.input.focus_handle(cx);
        let ring = theme::focus_ring(&focus, window, cx).map(|ring| ring.rounded_full());
        pill(cx)
            .debug_selector(|| "title-field".into())
            .relative()
            .gap(px(8.))
            .px(px(11.))
            .child(Icon::new(icons::FIND).size(px(ICON)))
            .child(
                div().w(px(FIELD)).child(
                    Input::new(&self.input)
                        .appearance(false)
                        .small()
                        .aria_label(self.name)
                        .p_0()
                        .text_size(px(theme::RECORD))
                        .font_weight(FontWeight::MEDIUM),
                ),
            )
            .children(ring)
    }
}

#[cfg(test)]
#[path = "titlebar_tests.rs"]
mod tests;
