use crate::{
    Workspace,
    theme::{self, DesktopTheme, palette},
};
use gpui_kit::{
    App, Context, Entity, FocusHandle, Global, Role, Window, WindowAppearance,
    component::{
        FocusableExt, IconName, Selectable, Sizable, ThemeMode,
        button::{Button, ButtonGroup},
    },
    div,
    prelude::*,
    px, rgb,
};

/// What the owner chose in this launch. Every window shows the same.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Choice {
    #[default]
    System,
    Light,
    Dark,
}

impl Global for Choice {}

impl Choice {
    pub(crate) fn now(cx: &App) -> Self {
        cx.try_global().copied().unwrap_or_default()
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    fn resolve(self, appearance: Option<WindowAppearance>) -> ThemeMode {
        match self {
            Self::System => appearance.map(ThemeMode::from).unwrap_or_default(),
            Self::Light => ThemeMode::Light,
            Self::Dark => ThemeMode::Dark,
        }
    }
}

pub(crate) const OPTIONS: [Choice; 3] = [Choice::System, Choice::Light, Choice::Dark];

/// Show every window as the owner wants it. `appearance` is what the system
/// reports for one of them.
pub(crate) fn choose(choice: Choice, appearance: WindowAppearance, cx: &mut App) {
    cx.set_global(choice);
    refresh(appearance, cx);
}

fn refresh(appearance: WindowAppearance, cx: &mut App) {
    let choice = Choice::now(cx);
    // System means the desktop's own theme if there is one. Its mode comes
    // first even if its colors cannot be used, because the system reports
    // light or dark later.
    let desktop = match choice {
        Choice::System => cx.try_global::<DesktopTheme>().copied(),
        Choice::Light | Choice::Dark => None,
    }
    .unwrap_or_default();
    let mode = desktop.mode();
    let mode = mode.unwrap_or_else(|| choice.resolve(Some(appearance)));
    theme::apply(cx, mode, desktop.palette().ok());
}

/// Keep up with the choice and with the system while this window is there.
pub(crate) fn follow<T: 'static>(window: &mut Window, cx: &mut Context<T>) {
    refresh(window.appearance(), cx);
    cx.observe_window_appearance(window, |_, w, cx| refresh(w.appearance(), cx))
        .detach();
    cx.observe_window_visibility(window, |_, visibility, w, cx| {
        if visibility.is_visible() {
            refresh(w.appearance(), cx);
        }
    })
    .detach();
    cx.observe_global_in::<DesktopTheme>(window, |_, w, cx| refresh(w.appearance(), cx))
        .detach();
    // Another window can have made the choice.
    cx.observe_global::<Choice>(|_, cx| cx.notify()).detach();
}

const CHOICE: f32 = 88.;
/// The width of the selector, which the header of a page leaves free.
pub(crate) const SELECTOR: f32 = CHOICE * OPTIONS.len() as f32;

/// What lies beneath the window controls and the appearance selector.
#[derive(Clone, Copy, PartialEq)]
pub enum WindowLayout {
    /// The content fills the window. Its sidebar lies under the native window
    /// buttons and its own header under the selector. The pages of Macus have
    /// no selector, because its Settings has the choice.
    Sidebar,
    /// A toolbar above the content, for content that has no such header.
    Toolbar,
}

// The selector is a sibling of the content, so its keyboard events never
// enter workspace navigation or the history filter.
pub struct Desktop<V: Render> {
    content: Entity<V>,
    layout: WindowLayout,
    pub(crate) focus: [FocusHandle; 3],
}

impl<V: Render> Desktop<V> {
    pub fn new(
        content: Entity<V>,
        layout: WindowLayout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let desktop = Self {
            content,
            layout,
            focus: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
        };
        follow(window, cx);
        desktop
    }

    pub fn choose(&mut self, choice: Choice, window: &Window, cx: &mut Context<Self>) {
        choose(choice, window.appearance(), cx);
        cx.notify();
    }
}

/// The height of the header, with nothing to see but what is in it. Kit moves
/// the window from the empty space and follows the system's double-click
/// setting. AppKit owns the actual traffic lights.
#[cfg(target_os = "macos")]
pub(crate) fn moves_window(controls: impl IntoElement) -> impl IntoElement {
    gpui_kit::component::TitleBar::new()
        .bg(gpui_kit::transparent_black())
        .border_b_0()
        .h(px(theme::HEADER))
        .child(controls)
}

/// The window manager's decorations move the window.
#[cfg(not(target_os = "macos"))]
pub(crate) fn moves_window(controls: impl IntoElement) -> impl IntoElement {
    div().flex().h(px(theme::HEADER)).child(controls)
}

impl<V: Render> Render for Desktop<V> {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        // The space above still moves the window.
        let offered = self.layout == WindowLayout::Toolbar || self.offers_choice(cx);
        let controls = match offered {
            true => self.selector(w, cx).into_any_element(),
            false => div().flex_1().h_full().into_any_element(),
        };

        let bar = moves_window(controls);

        let content = div().flex().flex_1().min_h_0().child(self.content.clone());
        let desktop = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .text_color(rgb(p.text));
        match self.layout {
            // The bar has no fill, so the page's header shows through it.
            WindowLayout::Sidebar => {
                let bar = div().absolute().top_0().left_0().right_0().child(bar);
                match offered {
                    true => desktop.child(content).child(bar),
                    // Pages with controls of their own up there take a press
                    // first. The bar moves the window with what they leave.
                    false => desktop.child(bar).child(content),
                }
            }
            WindowLayout::Toolbar => desktop
                .child(div().flex_shrink_0().bg(rgb(p.sidebar)).child(bar))
                .child(content),
        }
    }
}

impl<V: Render> Desktop<V> {
    /// Whether the pages leave room for the selector. Other content does.
    fn offers_choice(&self, cx: &App) -> bool {
        let content = self.content.clone().into_any();
        let view = content.downcast::<Workspace>();
        view.map_or(true, |view| view.read(cx).offers_appearance())
    }

    fn selector(&self, w: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<V> {
        let now = Choice::now(cx);
        let buttons = OPTIONS.iter().enumerate().map(|(i, &choice)| {
            let selected = now == choice;
            Button::new(choice.label())
                .label(choice.label())
                .w(px(CHOICE))
                .selected(selected)
                .track_focus(&self.focus[i])
                // Kit leaves the solid border off a selected option and off
                // the edge that two options share.
                .focus_ring(false)
                .when(selected, |b| b.icon(IconName::Check))
        });
        let ring = self.focus.iter().enumerate().find_map(|(i, focus)| {
            let start = CHOICE * i as f32;
            // Cover the border shared with the option before. Only the outer
            // corners of the group are round.
            let shared = if i > 0 { 1. } else { 0. };
            Some(
                theme::focus_ring(focus, w, cx)?
                    .left(px(start - shared))
                    .w(px(CHOICE + shared))
                    .when(i > 0, |r| r.rounded_l_none())
                    .when(i + 1 < OPTIONS.len(), |r| r.rounded_r_none()),
            )
        });
        let selector = ButtonGroup::new("appearance-options")
            .small()
            .children(buttons)
            .on_click(cx.listener(|this, indices: &Vec<usize>, w, cx| {
                if let Some(&i) = indices.first() {
                    this.choose(OPTIONS[i], w, cx);
                }
            }));
        div()
            .id("appearance")
            .role(Role::Group)
            .aria_label("Appearance")
            .flex()
            .flex_1()
            .h_full()
            .items_center()
            .justify_end()
            .pr(px(theme::GUTTER))
            .text_size(px(theme::CONTROL))
            .child(
                div()
                    .debug_selector(|| "appearance-buttons".into())
                    .relative()
                    .child(selector)
                    .children(ring),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{
        AssetSource, SvgRenderer, TestAppContext, WindowVisibility,
        assets::Assets,
        component::{IconNamed, Theme},
    };
    use observation::Page;
    use std::sync::Arc;

    #[test]
    fn window_chrome_keeps_native_controls() {
        let options = crate::window_options("Macus", theme::Material::Solid, crate::main_buttons());
        use gpui_kit::WindowBackgroundAppearance;
        assert_eq!(
            options.window_background,
            WindowBackgroundAppearance::Opaque
        );
        let glass = crate::window_options("Macus", theme::Material::Frosted, crate::main_buttons());
        assert_eq!(glass.window_background, WindowBackgroundAppearance::Blurred);
        let titlebar = options.titlebar.unwrap();
        assert_eq!(titlebar.title.as_deref(), Some("Macus"));
        assert_eq!(titlebar.appears_transparent, cfg!(target_os = "macos"));
        assert_eq!(options.app_owns_titlebar_drag, cfg!(target_os = "macos"));
        // The 14 px buttons share the header's center line.
        assert_eq!(
            titlebar.traffic_light_position.map(|p| p.y + px(7.)),
            cfg!(target_os = "macos").then_some(px(theme::HEADER / 2.))
        );
    }

    #[test]
    fn selected_icon_renders_without_network() {
        let bytes = Assets.load(&IconName::Check.path()).unwrap().unwrap();
        let renderer = SvgRenderer::new(Arc::new(Assets));
        let frame = renderer.render_single_frame(&bytes, 1.).unwrap();
        assert!(
            frame
                .as_bytes(0)
                .unwrap()
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] > 0)
        );
    }

    #[test]
    fn new_session_follows_platform_with_light_fallback() {
        for (appearance, expected) in [
            (None, ThemeMode::Light),
            (Some(WindowAppearance::VibrantDark), ThemeMode::Dark),
            (Some(WindowAppearance::VibrantLight), ThemeMode::Light),
        ] {
            assert_eq!(Choice::default().resolve(appearance), expected);
            assert_eq!(Choice::Light.resolve(appearance), ThemeMode::Light);
            assert_eq!(Choice::Dark.resolve(appearance), ThemeMode::Dark);
        }
    }

    #[gpui_kit::test]
    fn sidebar_and_page_fill_the_window_height(cx: &mut TestAppContext) {
        use observation::{Observation, Product};
        cx.update(crate::initialize);
        cx.update(|cx| cx.set_global(theme::Material::Frosted));
        let (_, window) = cx.add_window_view(|w, cx| {
            let workspace = cx
                .new(|cx| crate::Workspace::new(Observation::new(Product::Macus, "Local"), w, cx));
            crate::window_root(workspace, WindowLayout::Sidebar, w, cx)
        });
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            window.update(|w, cx| {
                theme::apply(cx, mode, None);
                w.draw(cx).clear(cx);
                let quads = w.painted_quads();
                let fills = |x, y| {
                    let point = gpui_kit::point(px(x), px(y)).scale(w.scale_factor());
                    quads
                        .iter()
                        .filter(|q| {
                            q.bounds.contains(&point) && q.content_mask.bounds.contains(&point)
                        })
                        .filter_map(|q| q.background.as_solid())
                        .filter(|fill| fill.a > 0.)
                        .collect::<Vec<_>>()
                };
                let tint = theme::sidebar(cx).fill;
                assert!(tint.a < 1.);
                // Beside the entries of the sidebar. The header has the page's color and nothing of its own.
                let bottom = w.viewport_size().height / px(1.) - 1.;
                for y in [1., 26., theme::HEADER - 1., theme::HEADER + 1., bottom] {
                    assert_eq!(fills(4., y), vec![gpui_kit::Hsla::from(tint)], "{y}");
                    for x in [1., 200.] {
                        assert_eq!(
                            fills(theme::SIDEBAR + x, y),
                            vec![gpui_kit::Hsla::from(rgb(palette(cx).canvas))],
                            "{x} {y}"
                        );
                    }
                }
                // Only the round shape of Find has a border there.
                let header = gpui_kit::Bounds {
                    origin: gpui_kit::point(px(theme::SIDEBAR), px(0.)),
                    size: gpui_kit::size(
                        w.viewport_size().width - px(theme::SIDEBAR),
                        px(theme::HEADER),
                    ),
                }
                .scale(w.scale_factor());
                let mut borders = quads.iter().filter(|q| {
                    let b = q.border_widths;
                    [b.top, b.right, b.bottom, b.left]
                        .iter()
                        .any(|b| b.as_f32() > 0.)
                        && q.border_color.a > 0.
                        && q.bounds.intersects(&header)
                });
                assert!(borders.all(|q| q.corner_radii.top_left.as_f32() > 0.));
            });
        }
    }

    #[gpui_kit::test]
    fn appearance_keeps_page_focus_and_scroll(cx: &mut TestAppContext) {
        use crate::{Workspace, tests::tree};
        use observation::{Observation, Product};
        cx.update(crate::initialize);
        let (desktop, window) = cx.add_window_view(|w, cx| {
            let content = cx.new(|cx| {
                let mut workspace =
                    Workspace::new(Observation::new(Product::Macus, "Local"), w, cx);
                workspace.bind(w, cx, |_, _| {});
                workspace.offer_instances(|| {}, |_| {}, cx);
                workspace
            });
            Desktop::new(content, WindowLayout::Sidebar, w, cx)
        });
        window.simulate_accessibility_activation();
        // Short enough that Now scrolls.
        window.simulate_resize(gpui_kit::size(px(800.), px(320.)));
        scroll_now(&desktop, window);
        tree(window);
        let content = window.update(|_, cx| desktop.read(cx).content.clone());
        let offset = window.update(|_, cx| content.read(cx).scroll.offset());
        assert!(offset.y < px(0.), "Now must scroll");
        for choice in [Choice::Dark, Choice::Light, Choice::System] {
            window.update(|w, cx| desktop.update(cx, |view, cx| view.choose(choice, w, cx)));
            tree(window);
            window.update(|w, cx| {
                let view = content.read(cx);
                assert_eq!(view.page, Page::Now);
                assert!(view.focus(Page::Now).is_focused(w));
                assert_eq!(view.scroll.offset(), offset);
            });
        }
    }

    /// Fill Now with instances and scroll to the last one.
    fn scroll_now(
        desktop: &Entity<Desktop<crate::Workspace>>,
        window: &mut gpui_kit::VisualTestContext,
    ) {
        use observation::*;
        let snapshot = Snapshot {
            principal: "owner".into(),
            target: "Host A".into(),
            protocol: PROTOCOL,
            health: Health::Ready,
            access_history: true,
        };
        let rows = (0..20).map(|n| Instance {
            project: "default".into(),
            name: format!("sample-{n:02}"),
            kind: "container".into(),
            status: "Running".into(),
            image: None,
        });
        let update = Update {
            observation: crate::tests::observe(Event::Authenticated(snapshot)),
            detail: String::new(),
            restricted: false,
            access: None,
            instances: Some(Instances {
                state: InstanceState::Current,
                rows: rows.map(std::sync::Arc::new).collect(),
                more: false,
                making: None,
            }),
            opened: None,
        };
        let content = window.update(|_, cx| desktop.read(cx).content.clone());
        content.update(window, |view, cx| view.receive(update, cx));
        crate::tests::tree(window);
        window.simulate_keystrokes("pagedown");
        crate::tests::tree(window);
    }

    /// Invented themes, one for each mode.
    fn desktop_theme(mode: ThemeMode) -> DesktopTheme {
        let (background, text, accent) = if mode.is_dark() {
            (0x101418, 0xe8ecf0, 0x90b8f0)
        } else {
            (0xfdfcfa, 0x0c0a08, 0x1c4c9c)
        };
        DesktopTheme {
            mode: Some(mode),
            background: Some(background),
            text: Some(text),
            accent: Some(accent),
        }
    }

    /// Views and controls show the colors of `theme`, or the built-in ones.
    fn assert_shown(cx: &gpui_kit::App, mode: ThemeMode, theme: Option<DesktopTheme>) {
        let canvas = match (theme, mode) {
            (Some(theme), _) => theme.background.unwrap(),
            (None, ThemeMode::Light) => 0xffffff,
            (None, ThemeMode::Dark) => 0x0e131f,
        };
        assert_eq!(Theme::global(cx).mode, mode);
        assert_eq!(palette(cx).canvas, canvas);
        assert_eq!(Theme::global(cx).background, rgb(canvas).into());
    }

    #[gpui_kit::test]
    fn a_desktop_theme_keeps_page_focus_scroll_and_connection(cx: &mut TestAppContext) {
        use crate::{Workspace, tests::tree};
        use observation::{Observation, Product};
        cx.update(crate::initialize);
        let calls = std::rc::Rc::new(std::cell::Cell::new(0));
        let record = calls.clone();
        let (desktop, window) = cx.add_window_view(|w, cx| {
            let content = cx.new(|cx| {
                let mut workspace =
                    Workspace::new(Observation::new(Product::Macus, "Local"), w, cx);
                workspace.bind(w, cx, move |_, _| record.set(record.get() + 1));
                workspace.offer_instances(|| {}, |_| {}, cx);
                workspace
            });
            Desktop::new(content, WindowLayout::Sidebar, w, cx)
        });
        window.simulate_accessibility_activation();
        window.simulate_resize(gpui_kit::size(px(800.), px(320.)));
        scroll_now(&desktop, window);
        // Every announcement is a node. The part before them counts frames.
        let nodes = |window: &mut _| {
            let tree = tree(window);
            tree[tree.find("\"nodes\"").unwrap()..].to_owned()
        };
        let before = nodes(window);
        assert!(before.contains("workspace-status"));
        let content = window.update(|_, cx| desktop.read(cx).content.clone());
        let offset = window.update(|_, cx| content.read(cx).scroll.offset());
        assert!(offset.y < px(0.), "Now must scroll");
        let asked = calls.get();
        let (light, dark) = (ThemeMode::Light, ThemeMode::Dark);
        for (theme, mode, shown) in [
            (desktop_theme(dark), dark, true),
            (desktop_theme(light), light, true),
            // Refused: only its mode counts.
            (
                DesktopTheme {
                    accent: None,
                    ..desktop_theme(dark)
                },
                dark,
                false,
            ),
            (desktop_theme(dark), dark, true),
            // No theme: the system's mode, which is light here.
            (DesktopTheme::default(), light, false),
        ] {
            window.update(|_, cx| theme::supply(cx, theme));
            assert!(nodes(window) == before, "announced: {theme:?}");
            window.update(|w, cx| {
                assert_shown(cx, mode, shown.then_some(theme));
                let view = content.read(cx);
                assert_eq!(view.page, Page::Now);
                assert!(view.focus(Page::Now).is_focused(w));
                assert_eq!(view.scroll.offset(), offset);
            });
        }
        // The adapter was not told anything, so its connection stays.
        assert_eq!(calls.get(), asked);
    }

    #[gpui_kit::test]
    fn only_system_follows_the_desktop_theme(cx: &mut TestAppContext) {
        use observation::{Observation, Product};
        cx.update(crate::initialize);
        let (light, dark) = (ThemeMode::Light, ThemeMode::Dark);
        let (paper, slate) = (desktop_theme(light), desktop_theme(dark));
        // The theme is there before the window, so its first frame shows it.
        cx.update(|cx| theme::supply(cx, slate));
        let (desktop, window) = cx.add_window_view(|w, cx| {
            let content = cx
                .new(|cx| crate::Workspace::new(Observation::new(Product::Omacus, "Local"), w, cx));
            Desktop::new(content, WindowLayout::Sidebar, w, cx)
        });
        window.update(|_, cx| assert_shown(cx, dark, Some(slate)));

        // The system still reports light, now or in a late update.
        let report = |window: &mut gpui_kit::VisualTestContext, appearance| {
            window.update(|_, cx| refresh(appearance, cx));
            window.run_until_parked();
        };
        report(window, WindowAppearance::Light);
        window.update(|_, cx| assert_shown(cx, dark, Some(slate)));

        for (choice, mode) in [(Choice::Light, light), (Choice::Dark, dark)] {
            window.update(|w, cx| desktop.update(cx, |view, cx| view.choose(choice, w, cx)));
            for theme in [paper, slate] {
                window.update(|_, cx| theme::supply(cx, theme));
                window.run_until_parked();
                window.update(|_, cx| assert_shown(cx, mode, None));
            }
        }
        // The theme changed meanwhile. System shows the present one at once.
        window.update(|_, cx| theme::supply(cx, paper));
        window.run_until_parked();
        window.update(|w, cx| {
            desktop.update(cx, |view, cx| view.choose(Choice::System, w, cx));
            assert_shown(cx, light, Some(paper));
        });

        // A change while the window is hidden is there when it returns.
        window.simulate_visibility_change(WindowVisibility::Hidden);
        window.update(|_, cx| theme::supply(cx, slate));
        window.run_until_parked();
        window.simulate_visibility_change(WindowVisibility::Visible);
        window.run_until_parked();
        window.update(|_, cx| assert_shown(cx, dark, Some(slate)));

        // Without a theme the system decides again.
        window.update(|_, cx| theme::supply(cx, DesktopTheme::default()));
        window.run_until_parked();
        report(window, WindowAppearance::Dark);
        window.update(|_, cx| assert_shown(cx, dark, None));
        report(window, WindowAppearance::Light);
        window.update(|_, cx| assert_shown(cx, light, None));
    }

    /// Press, move and release on one spot. The test platform cannot move a
    /// window and panics when it is asked to.
    #[cfg(debug_assertions)]
    fn drag(
        cx: &mut TestAppContext,
        product: observation::Product,
        spot: fn(&mut gpui_kit::VisualTestContext) -> gpui_kit::Point<gpui_kit::Pixels>,
    ) {
        cx.update(crate::initialize);
        let (_, window) = cx.add_window_view(|w, cx| {
            let observation = observation::Observation::new(product, "Local");
            let workspace = cx.new(|cx| crate::Workspace::new(observation, w, cx));
            crate::window_root(workspace, WindowLayout::Sidebar, w, cx)
        });
        window.simulate_resize(gpui_kit::size(px(800.), px(540.)));
        window.update(|w, cx| w.draw(cx).clear(cx));
        let at = spot(window);
        let to = at + gpui_kit::point(px(2.), px(0.));
        let left = gpui_kit::MouseButton::Left;
        window.simulate_mouse_down(at, left, Default::default());
        window.simulate_mouse_move(to, Some(left), Default::default());
        window.simulate_mouse_up(to, left, Default::default());
        window.run_until_parked();
    }

    /// Left of the control of Now, whose bar has no title.
    #[cfg(debug_assertions)]
    fn in_the_empty_bar(
        window: &mut gpui_kit::VisualTestContext,
    ) -> gpui_kit::Point<gpui_kit::Pixels> {
        let bar = window.debug_bounds("title-bar").unwrap();
        gpui_kit::point(bar.left() + px(40.), bar.center().y)
    }

    #[cfg(all(target_os = "macos", debug_assertions))]
    #[gpui_kit::test]
    #[should_panic(expected = "not implemented")]
    fn dragging_the_empty_header_moves_the_window(cx: &mut TestAppContext) {
        drag(cx, observation::Product::Macus, in_the_empty_bar);
    }

    #[cfg(all(not(target_os = "macos"), debug_assertions))]
    #[gpui_kit::test]
    fn dragging_the_header_leaves_the_window_to_its_manager(cx: &mut TestAppContext) {
        drag(cx, observation::Product::Macus, in_the_empty_bar);
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn controls_and_the_page_do_not_move_the_window(cx: &mut TestAppContext) {
        use observation::Product;
        drag(cx, Product::Macus, |window| {
            gpui_kit::point(
                px(700.),
                window.debug_bounds("title-bar").unwrap().bottom() + px(4.),
            )
        });
        drag(cx, Product::Omacus, |window| {
            let selector = window.debug_bounds("appearance-buttons").unwrap();
            gpui_kit::point(selector.right() - px(20.), selector.center().y)
        });
        // The press on Dark still chose it.
        cx.update(|cx| assert_eq!(Theme::global(cx).mode, ThemeMode::Dark));
    }

    #[gpui_kit::test]
    fn the_selector_repaints_in_place_and_follows_system_again(cx: &mut TestAppContext) {
        use crate::Workspace;
        use observation::{Observation, Product};
        cx.update(crate::initialize);
        let notifications = std::rc::Rc::new(std::cell::Cell::new(0));
        let record = notifications.clone();
        let (desktop, window) = cx.add_window_view(|w, cx| {
            let content = cx.new(|cx| {
                let mut workspace =
                    Workspace::new(Observation::new(Product::Omacus, "Local"), w, cx);
                workspace.bind(w, cx, move |_, _| record.set(record.get() + 1));
                workspace
            });
            Desktop::new(content, WindowLayout::Sidebar, w, cx)
        });
        window.simulate_accessibility_activation();
        let content = window.update(|w, cx| {
            w.draw(cx).clear(cx);
            let tree = w.debug_a11y_tree_json().unwrap();
            for label in ["Appearance", "System", "Light", "Dark"] {
                assert!(tree.contains(label), "{label}");
            }
            assert_eq!(Choice::now(cx), Choice::System);
            desktop.read(cx).content.clone()
        });
        #[cfg(debug_assertions)]
        {
            let height = window.update(|w, _| w.viewport_size().height);
            let side = window.debug_bounds("workspace-sidebar").unwrap();
            assert_eq!((side.top(), side.bottom()), (px(0.), height));
            assert!(side.right() < window.debug_bounds("appearance-buttons").unwrap().left());
            // The native buttons end 33 px from the top.
            #[cfg(target_os = "macos")]
            assert!(window.debug_bounds("sidebar-brand").unwrap().top() >= px(theme::HEADER));
        }
        window.simulate_keystrokes("down");
        window.update(|_, cx| refresh(WindowAppearance::Dark, cx));
        window.update(|w, cx| {
            assert_eq!(Theme::global(cx).mode, ThemeMode::Dark);
            assert_eq!(palette(cx).canvas, 0x0e131f);
            assert_eq!(content.read(cx).page, Page::Now);
            assert!(content.read(cx).focus(Page::Now).is_focused(w));
        });
        for (i, expected) in [(1, Choice::Light), (2, Choice::Dark), (0, Choice::System)] {
            window.update(|w, cx| w.focus(&desktop.read(cx).focus[i].clone(), cx));
            let before = notifications.get();
            // Kit commits keyboard clicks on release. Dispatch both halves.
            let keystroke = window.update(|_, cx| {
                gpui_kit::Keystroke::parse_with_os("enter", cx.platform_info().os).unwrap()
            });
            window.simulate_event(gpui_kit::KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            window.simulate_event(gpui_kit::KeyUpEvent { keystroke });
            window.run_until_parked();
            assert_eq!(notifications.get(), before);
            window.simulate_visibility_change(WindowVisibility::Hidden);
            window.simulate_visibility_change(WindowVisibility::Visible);
            window.run_until_parked();
            window.update(|w, cx| {
                let view = desktop.read(cx);
                assert_eq!(Choice::now(cx), expected);
                assert_eq!(
                    Theme::global(cx).mode,
                    expected.resolve(Some(w.appearance()))
                );
                assert_eq!(view.content, content);
                assert_eq!(content.read(cx).page, Page::Now);
            });
        }
    }

    /// Its Settings has the choice, and no page keeps room for it.
    #[gpui_kit::test]
    fn no_page_of_macus_has_the_selector(cx: &mut TestAppContext) {
        use crate::tests::tree;
        use observation::{Observation, Product};
        cx.update(crate::initialize);
        for (product, shown) in [(Product::Macus, false), (Product::Omacus, true)] {
            let (_, window) = cx.add_window_view(|w, cx| {
                let view = Observation::new(product, "Local");
                let view = cx.new(|cx| crate::Workspace::new(view, w, cx));
                crate::window_root(view, WindowLayout::Sidebar, w, cx)
            });
            window.simulate_accessibility_activation();
            let tree = tree(window);
            for label in ["Appearance", "System", "Light", "Dark"] {
                let found = tree.contains(&format!("\"label\": \"{label}\""))
                    || tree.contains(&format!("\"label\":\"{label}\""));
                assert_eq!(found, shown, "{product:?}: {label}");
            }
        }
    }
}
