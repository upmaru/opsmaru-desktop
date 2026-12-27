//! Settings: a window of its own for the choices and the details of this Mac.
//! It shows what the main window knows and asks for nothing by itself. There
//! is one at most, and it goes with the main window.
use crate::{
    Workspace,
    appearance::{self, Choice},
    icons,
    parts::Action,
    scroll,
    theme::{self, Palette, palette},
};
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, Bounds, Context, Div, Entity, FocusHandle, Focusable,
    FontWeight, KeyBinding, KeyDownEvent, Role, ScrollHandle, SharedString, WeakEntity, Window,
    WindowBounds, WindowOptions,
    assets::IconName,
    base::Root,
    component::{
        FocusableExt, Icon, WindowExt,
        button::Button,
        live_region::LiveRegion,
        menu::{DropdownMenu, PopupMenuItem},
    },
    div, point,
    prelude::*,
    px, rgb, size,
};
use observation::{Page, pairing::Agent};

mod agents;
mod mac;
mod row;
use row::{Row, footnote, group};

// `Close` has keys only, because the menus do not name it.
gpui_kit::actions!(macus, [OpenSettings, ShowHome, ShowMap, ShowHistory, Close]);

const CONTEXT: &str = "Settings";
const WIDTH: f32 = 720.;
const HEIGHT: f32 = 640.;
/// The strip with the title. It moves the window.
const STRIP: f32 = 34.;
/// The native window buttons, centered 24 px from both edges.
const BUTTONS: f32 = 17.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    General,
    Agents,
    ThisMac,
}

impl Tab {
    fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Agents => "Agents",
            Self::ThisMac => "This Mac",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::General => icons::SETTINGS,
            Self::Agents => icons::AGENT,
            Self::ThisMac => icons::THIS_MAC,
        }
    }
}

/// What the live region of a window says. With two windows, only the one in
/// front says what changes. The main one says nothing until the next change,
/// so that the owner hears nothing twice.
#[derive(Default)]
pub(super) struct Voice {
    text: String,
    said: bool,
}

impl Voice {
    pub(super) fn say(&mut self, text: &str, front: bool) -> String {
        if text != self.text {
            self.text = text.to_owned();
            self.said = front;
        }
        self.said()
    }

    pub(super) fn said(&self) -> String {
        match self.said {
            true => self.text.clone(),
            false => String::new(),
        }
    }
}

/// What the host gives for the window, and the window while it is there.
pub(super) struct Offer {
    /// Told when the owner sees Settings, and when not any more.
    seen: Box<dyn Fn(bool)>,
    view: WeakEntity<Settings>,
}

impl Workspace {
    /// Offer Settings in a window of its own. `seen` is told whether the owner
    /// sees it, because it shows the state of the product. Without this call
    /// nothing opens it.
    pub fn offer_settings(&mut self, seen: impl Fn(bool) + 'static, cx: &mut Context<Self>) {
        self.settings = Some(Offer {
            seen: Box::new(seen),
            view: WeakEntity::new_invalid(),
        });
        cx.bind_keys([KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-w"
            } else {
                "ctrl-w"
            },
            Close,
            Some(CONTEXT),
        )]);
        cx.notify();
    }

    /// Setup, Connect and Ready are the whole app during the first run.
    pub(super) fn first_run(&self) -> bool {
        self.setup.is_some() || self.cover.as_ref().is_some_and(|cover| cover.is_first())
    }

    pub(super) fn can_open_settings(&self) -> bool {
        self.settings.is_some() && !self.first_run()
    }

    /// Open Settings, or bring it forward. Without a tab it keeps its own.
    pub fn open_settings(&mut self, tab: Option<Tab>, cx: &mut Context<Self>) {
        if !self.can_open_settings() {
            return;
        }
        let Some(offer) = &mut self.settings else {
            return;
        };
        if let Some(view) = offer.view.upgrade() {
            // The window can still be on its way.
            let window = view.update(cx, |view, cx| {
                if let Some(tab) = tab {
                    view.tab = tab;
                    cx.notify();
                }
                view.window
            });
            if let Some(window) = window {
                // Not while another window is in an update.
                cx.defer(move |cx| {
                    let _ = window.update(cx, |_, window, _| window.activate_window());
                });
            }
            return;
        }
        let this = cx.entity();
        // It reads this, so not before the update ends.
        let view = cx.new(|cx| Settings::empty(tab.unwrap_or_default(), this.downgrade(), cx));
        offer.view = view.downgrade();
        cx.observe_release(&view, |this, _, _| {
            if let Some(offer) = &this.settings {
                (offer.seen)(false);
            }
        })
        .detach();
        let options = options(cx);
        cx.open_window(options, move |window, cx| {
            view.update(cx, |view, cx| view.attach(window, cx));
            cx.new(|cx| Root::new(view, window, cx).bg(gpui_kit::transparent_black()))
        })
        .detach_and_log_err(cx);
    }

    /// The Settings window, if it is the one in front.
    pub(super) fn settings_in_front(&self, cx: &App) -> bool {
        let view = self
            .settings
            .as_ref()
            .and_then(|offer| offer.view.upgrade());
        let window = view.and_then(|view| view.read(cx).window);
        window.is_some() && cx.active_window() == window
    }

    /// Whether a menu can open this page now.
    fn can_show(&self, page: Page) -> bool {
        !self.first_run() && self.pages().contains(&page)
    }

    fn show(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        // An open question comes first.
        if self.can_show(page) && !window.has_active_dialog(cx) {
            self.select(page, window, cx);
        }
    }
}

fn options(cx: &App) -> WindowOptions {
    let material = theme::material(cx);
    let bounds = Bounds::centered(None, size(px(WIDTH), px(HEIGHT)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(600.), px(480.))),
        ..crate::window_options("Settings", material, point(px(BUTTONS), px(BUTTONS)))
    }
}

/// Do this in the main window, and bring it forward if it is not in front.
fn in_main(
    view: &WeakEntity<Workspace>,
    window: &mut Window,
    cx: &mut App,
    act: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) {
    let Some(view) = view.upgrade() else {
        return;
    };
    let main = view.read(cx).window;
    if main == window.window_handle() {
        return view.update(cx, |view, cx| act(view, window, cx));
    }
    let _ = main.update(cx, |_, window, cx| {
        window.activate_window();
        view.update(cx, |view, cx| act(view, window, cx));
    });
}

/// What the menus send, in either window. macOS disables an item that nothing
/// takes, so each is taken only while it can do something. `now` is what
/// `view` holds, which can be in an update. The handlers do not keep `view`:
/// Settings must not outlive the main window.
pub(super) fn menus<E: InteractiveElement + FluentBuilder>(
    root: E,
    view: &Entity<Workspace>,
    now: &Workspace,
) -> E {
    let view = view.downgrade();
    root.when(now.can_show(Page::Now), |root| {
        let view = view.clone();
        root.on_action(move |_: &ShowHome, window, cx| {
            in_main(&view, window, cx, move |view, w, cx| {
                view.show(Page::Now, w, cx)
            })
        })
    })
    .when(now.can_show(Page::Map), |root| {
        let view = view.clone();
        root.on_action(move |_: &ShowMap, window, cx| {
            in_main(&view, window, cx, |view, w, cx| view.show(Page::Map, w, cx))
        })
    })
    .when(now.can_find(), |root| {
        let view = view.clone();
        root.on_action(move |_: &crate::titlebar::Find, window, cx| {
            in_main(&view, window, cx, Workspace::open_find)
        })
    })
    .when(now.can_show(Page::History), |root| {
        let view = view.clone();
        root.on_action(move |_: &ShowHistory, window, cx| {
            in_main(&view, window, cx, |view, w, cx| {
                view.show(Page::History, w, cx)
            })
        })
    })
    .when(now.can_open_settings(), |root| {
        let view = view.clone();
        root.on_action(move |_: &OpenSettings, _, cx| {
            let _ = view.update(cx, |view, cx| view.open_settings(None, cx));
        })
    })
    .when(now.can_connect_agent(), |root| {
        root.on_action(move |_: &crate::ready::ConnectAgent, window, cx| {
            in_main(&view, window, cx, |view, w, cx| view.connect_agent(w, cx))
        })
    })
}

/// The content of the window.
pub struct Settings {
    /// The main window goes when the owner closes it, also with this open.
    workspace: WeakEntity<Workspace>,
    /// None in the design review, which shows this inside its own window.
    window: Option<AnyWindowHandle>,
    tab: Tab,
    /// What this window showed last about each subject, and what its live
    /// region says about the last change.
    heard: Option<[String; 3]>,
    said: String,
    tabs: [FocusHandle; 3],
    choice: FocusHandle,
    manage: [FocusHandle; 3],
    connect_agent: FocusHandle,
    connect: FocusHandle,
    check_focus: FocusHandle,
    scroll: ScrollHandle,
    focused: Option<FocusHandle>,
    /// The control that this drawing scrolls to.
    reveal: Option<FocusHandle>,
}

impl Settings {
    /// For design review, which has no second window.
    pub fn new(workspace: &Entity<Workspace>, tab: Tab, cx: &mut Context<Self>) -> Self {
        let mut this = Self::empty(tab, workspace.downgrade(), cx);
        this.observe(cx);
        this
    }

    fn empty(tab: Tab, workspace: WeakEntity<Workspace>, cx: &mut Context<Self>) -> Self {
        let handle = |cx: &mut Context<Self>| cx.focus_handle().tab_stop(true);
        Self {
            workspace,
            window: None,
            tab,
            heard: None,
            said: String::new(),
            tabs: std::array::from_fn(|_| cx.focus_handle()),
            choice: handle(cx),
            manage: std::array::from_fn(|_| handle(cx)),
            connect_agent: handle(cx),
            connect: handle(cx),
            check_focus: handle(cx),
            scroll: Default::default(),
            focused: None,
            reveal: None,
        }
    }

    fn observe(&mut self, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.upgrade() else {
            return;
        };
        cx.observe(&workspace, |_, _, cx| cx.notify()).detach();
        if let Some(ready) = workspace.read(cx).ready.clone() {
            cx.observe(&ready, |_, _, cx| cx.notify()).detach();
        }
    }

    /// The window is there.
    fn attach(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.upgrade() else {
            // The owner closed the main window meanwhile.
            return window.defer(cx, |window, _| window.remove_window());
        };
        self.window = Some(window.window_handle());
        self.observe(cx);
        appearance::follow(window, cx);
        cx.observe_release_in(&workspace, window, |_, _, window, _| window.remove_window())
            .detach();
        self.seen(window.is_visible(), cx);
        cx.observe_window_visibility(window, |this, visibility, _, cx| {
            this.seen(visibility.is_visible(), cx)
        })
        .detach();
        window.focus(&self.tabs[self.tab as usize], cx);
    }

    fn seen(&self, visible: bool, cx: &App) {
        if let Some(workspace) = self.workspace.upgrade()
            && let Some(offer) = &workspace.read(cx).settings
        {
            (offer.seen)(visible);
        }
    }

    fn select(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = tab;
        self.scroll.set_offset(Default::default());
        window.focus(&self.tabs[tab as usize], cx);
        cx.notify();
    }

    /// Whatever the keyboard gives the focus comes into view. The mouse can
    /// also move the focus, but must not move the page under the pointer.
    fn follow_focus(&mut self, window: &Window, cx: &App) {
        let focused = window.focused(cx);
        let moved = focused != self.focused && window.last_input_was_keyboard();
        self.focused = focused;
        self.reveal = self.focused.clone().filter(|_| moved);
    }

    /// A button at the end of a row. It scrolls into view when it gets the
    /// focus.
    fn button(&self, action: Action, focus: &FocusHandle) -> AnyElement {
        div()
            .relative()
            .flex_shrink_0()
            .child(action)
            .children(
                (self.reveal.as_ref() == Some(focus))
                    .then(|| scroll::bring_into_view(&self.scroll)),
            )
            .into_any_element()
    }

    /// What changed since the last drawing, for the one live region, on every
    /// tab: the owner can go on while a check or an attempt to connect runs.
    /// Nothing is said when the window opens, because nothing changed.
    fn hear(&mut self, texts: [String; 3], front: bool) {
        let Some(before) = self.heard.replace(texts.clone()) else {
            return;
        };
        let changed = texts.into_iter().zip(before);
        let changed: Vec<_> = changed
            .filter(|(text, before)| text != before)
            .map(|(text, _)| text)
            .collect();
        if !changed.is_empty() {
            let said = changed.into_iter().filter(|text| front && !text.is_empty());
            self.said = said.collect::<Vec<_>>().join(" ");
        }
    }

    fn top(&self, tabs: &[Tab], p: Palette, window: &Window, cx: &mut Context<Self>) -> Div {
        // Kit moves the window from the strip and follows the system's
        // double-click setting. AppKit owns the actual window buttons.
        #[cfg(target_os = "macos")]
        let strip = gpui_kit::component::TitleBar::new()
            .bg(gpui_kit::transparent_black())
            .border_b_0()
            .h(px(STRIP));
        #[cfg(not(target_os = "macos"))]
        let strip = div().h(px(STRIP));
        let title = div()
            .id("settings-title")
            .debug_selector(|| "settings-title".into())
            .role(Role::Heading)
            .aria_level(1)
            .aria_label("Settings")
            .absolute()
            .top(px(12.))
            .left_0()
            .right_0()
            .text_center()
            .line_height(px(20.))
            .font_weight(FontWeight::SEMIBOLD)
            .child("Settings");
        let count = tabs.len();
        let buttons = tabs.iter().enumerate().map(|(i, &tab)| {
            let on = tab == self.tab;
            // The arrows go from one tab to the next, so Tab stops here once.
            let focus = self.tabs[tab as usize].clone().tab_stop(on);
            let ring = theme::focus_ring(&focus, window, cx).map(|ring| ring.rounded(px(10.)));
            div()
                .id(tab.label())
                .debug_selector(move || format!("settings-{}", tab.label()))
                .role(Role::Tab)
                .aria_label(tab.label())
                .aria_selected(on)
                .aria_position_in_set(i + 1)
                .aria_size_of_set(count)
                .relative()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.))
                .w(px(76.))
                .py(px(8.))
                .rounded(px(10.))
                .text_size(px(theme::SMALL))
                .line_height(px(16.))
                .font_weight(match on {
                    true => FontWeight::SEMIBOLD,
                    false => FontWeight::MEDIUM,
                })
                .cursor_default()
                .map(|s| match on {
                    true => s.bg(rgb(p.selection)),
                    false => s.hover(|s| s.bg(rgb(p.hover))),
                })
                .track_focus(&focus)
                .on_click(cx.listener(move |this, _, window, cx| this.select(tab, window, cx)))
                .child(Icon::new(tab.icon()).size(px(22.)))
                .child(tab.label())
                .children(ring)
        });
        let buttons: Vec<_> = buttons.collect();
        let order = tabs.to_vec();
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(p.divider))
            .bg(theme::sidebar(cx).fill)
            .child(div().id("settings-strip").child(strip))
            .child(title)
            .child(
                div()
                    .id("settings-tabs")
                    .debug_selector(|| "settings-tabs".into())
                    .role(Role::TabList)
                    .aria_label("Settings")
                    .flex()
                    .justify_center()
                    .gap(px(4.))
                    .pb(px(10.))
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                        let step = match event.keystroke.key.as_str() {
                            "left" => order.len() - 1,
                            "right" => 1,
                            _ => return,
                        };
                        let now = order.iter().position(|tab| *tab == this.tab);
                        let next = (now.unwrap_or(0) + step) % order.len();
                        this.select(order[next], window, cx);
                        cx.stop_propagation();
                    }))
                    .children(buttons),
            )
    }

    fn general(&self, p: Palette, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let now = Choice::now(cx);
        let ring = theme::focus_ring(&self.choice, window, cx);
        let button = Button::new("appearance-choice")
            .accessibility_label(format!("Appearance: {}. Change", now.label()))
            .outline()
            .w(px(124.))
            .h(px(theme::ROW))
            .px(px(10.))
            .bg(rgb(p.surface))
            .border_color(rgb(p.control))
            .track_focus(&self.choice)
            .focus_ring(false)
            .child(
                div()
                    .flex()
                    .w_full()
                    .items_center()
                    .text_size(px(theme::CONTROL))
                    .font_weight(FontWeight::MEDIUM)
                    .child(div().flex_1().child(now.label()))
                    .child(Icon::new(icons::CHOOSE).size(px(16.))),
            )
            .dropdown_menu_with_anchor(gpui_kit::Anchor::TopRight, move |menu, _, cx| {
                let now = Choice::now(cx);
                let items = appearance::OPTIONS.map(|choice| {
                    PopupMenuItem::new(choice.label())
                        .checked(choice == now)
                        .on_click(move |_, window, cx| {
                            appearance::choose(choice, window.appearance(), cx)
                        })
                });
                items.into_iter().fold(menu, |menu, item| menu.item(item))
            });
        let choice = div()
            .debug_selector(|| "appearance-choice".into())
            .relative()
            .flex_shrink_0()
            .child(button)
            .children(ring);
        vec![
            group(
                "Windows",
                [Row::new("appearance", "Appearance")
                    .note("Every window of Macus follows it")
                    .side(choice)],
                p,
            ),
            footnote(
                "appearance-note",
                "Macus does not keep this choice. It follows the system again when you open it the next time.",
                p,
            ),
        ]
    }
}

impl Focusable for Settings {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.tabs[self.tab as usize].clone()
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        // The window closes with the main window.
        let Some(entity) = self.workspace.upgrade() else {
            return div().into_any_element();
        };
        // The app shows no tab for something the host does not offer.
        let mut tabs = vec![Tab::General, Tab::Agents, Tab::ThisMac];
        tabs.retain(|tab| *tab != Tab::Agents || entity.read(cx).ready.is_some());
        if !tabs.contains(&self.tab) {
            self.tab = Tab::General;
        }
        self.follow_focus(window, cx);
        let front = self.window.is_some() && cx.active_window() == self.window;
        let facts = mac::Facts::new(entity.read(cx), p, cx);
        self.keep_focus(&facts, window, cx);
        let texts = [
            facts.state.clone(),
            facts.workloads_said(),
            facts.check_said(),
        ];
        self.hear(texts, front);
        let live = LiveRegion::new("settings-status", self.said.clone())
            .absolute()
            .size_0()
            .overflow_hidden();
        let content = match self.tab {
            Tab::General => self.general(p, window, cx),
            Tab::Agents => self.agents(&entity, p, cx),
            Tab::ThisMac => self.this_mac(&entity, facts, p, cx),
        };
        let name: SharedString = self.tab.label().into();
        menus(div(), &entity, entity.read(cx))
            .key_context(CONTEXT)
            .size_full()
            .flex()
            .flex_col()
            .text_color(rgb(p.text))
            .text_size(px(theme::CONTROL))
            .line_height(px(20.))
            .when(self.window.is_some(), |s| {
                s.on_action(|_: &Close, window, _| window.remove_window())
            })
            .on_key_down(cx.listener(|this, event, _, cx| {
                if scroll::scroll_by_key(&this.scroll, event) {
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            .child(live)
            .child(self.top(&tabs, p, window, cx))
            .child(
                div()
                    .id(("settings-page", self.tab as usize))
                    .debug_selector(|| "settings-page".into())
                    .role(Role::TabPanel)
                    .aria_label(name)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(18.))
                    .pt(px(18.))
                    .px(px(40.))
                    .pb(px(24.))
                    .bg(rgb(p.canvas))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(content),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;
