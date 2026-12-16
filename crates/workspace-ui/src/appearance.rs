use crate::theme::{self, palette};
use gpui_kit::{
    Context, Entity, FocusHandle, Role, Window, WindowAppearance,
    component::{
        IconName, Selectable, Sizable, ThemeMode,
        button::{Button, ButtonGroup},
    },
    div,
    prelude::*,
    px, rgb,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Choice {
    #[default]
    System,
    Light,
    Dark,
}

impl Choice {
    fn resolve(self, appearance: Option<WindowAppearance>) -> ThemeMode {
        match self {
            Self::System => appearance.map(ThemeMode::from).unwrap_or_default(),
            Self::Light => ThemeMode::Light,
            Self::Dark => ThemeMode::Dark,
        }
    }
}

const OPTIONS: [(Choice, &str); 3] = [
    (Choice::System, "System"),
    (Choice::Light, "Light"),
    (Choice::Dark, "Dark"),
];

// The toolbar is a sibling of the content, so its keyboard events never
// enter workspace navigation or the history filter.
pub(crate) struct Desktop<V: Render> {
    content: Entity<V>,
    choice: Choice,
    focus: [FocusHandle; 3],
}

impl<V: Render> Desktop<V> {
    pub(crate) fn new(content: Entity<V>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let desktop = Self {
            content,
            choice: Choice::default(),
            focus: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
        };
        desktop.refresh(Some(window.appearance()), cx);
        cx.observe_window_appearance(window, |this, w, cx| this.refresh(Some(w.appearance()), cx))
            .detach();
        cx.observe_window_visibility(window, |this, visibility, w, cx| {
            if visibility.is_visible() {
                this.refresh(Some(w.appearance()), cx);
            }
        })
        .detach();
        desktop
    }

    fn refresh(&self, appearance: Option<WindowAppearance>, cx: &mut Context<Self>) {
        theme::apply(cx, self.choice.resolve(appearance), None);
    }
}

impl<V: Render> Render for Desktop<V> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let buttons = OPTIONS.iter().enumerate().map(|(i, &(choice, label))| {
            let selected = self.choice == choice;
            Button::new(label)
                .label(label)
                .w(px(96.))
                .selected(selected)
                .track_focus(&self.focus[i])
                .when(selected, |b| b.icon(IconName::Check))
        });
        let selector = ButtonGroup::new("appearance-options")
            .small()
            .children(buttons)
            .on_click(cx.listener(|this, indices: &Vec<usize>, w, cx| {
                if let Some(&i) = indices.first() {
                    this.choice = OPTIONS[i].0;
                    this.refresh(Some(w.appearance()), cx);
                    cx.notify();
                }
            }));
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(p.canvas))
            .text_color(rgb(p.text))
            .child(
                div()
                    .id("appearance")
                    .role(Role::Group)
                    .aria_label("Appearance")
                    .flex()
                    .items_center()
                    .justify_end()
                    .flex_shrink_0()
                    .gap(px(theme::GAP))
                    .px(px(theme::GUTTER))
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(p.divider))
                    .text_size(px(theme::CONTROL))
                    .child("Appearance")
                    .child(selector),
            )
            .child(div().flex().flex_1().min_h_0().child(self.content.clone()))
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
    use std::sync::Arc;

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
    fn toolbar_repaints_in_place_and_follows_system_again(cx: &mut TestAppContext) {
        use crate::Workspace;
        use observation::{Observation, Product};
        cx.update(crate::initialize);
        let (desktop, window) = cx.add_window_view(|w, cx| {
            let content =
                cx.new(|cx| Workspace::new(Observation::new(Product::Macus, "Local"), w, cx));
            Desktop::new(content, w, cx)
        });
        window.simulate_accessibility_activation();
        let content = window.update(|w, cx| {
            w.draw(cx).clear(cx);
            let tree = w.debug_a11y_tree_json().unwrap();
            for label in ["Appearance", "System", "Light", "Dark"] {
                assert!(tree.contains(label), "{label}");
            }
            assert_eq!(desktop.read(cx).choice, Choice::System);
            desktop.read(cx).content.clone()
        });
        window.simulate_keystrokes("down");
        desktop.update(window, |view, cx| {
            view.refresh(Some(WindowAppearance::Dark), cx)
        });
        window.update(|w, cx| {
            assert_eq!(Theme::global(cx).mode, ThemeMode::Dark);
            assert_eq!(palette(cx).canvas, 0x191f29);
            assert_eq!(content.read(cx).page, 1);
            assert!(content.read(cx).focus[1].is_focused(w));
        });
        for (i, expected) in [(1, Choice::Light), (2, Choice::Dark), (0, Choice::System)] {
            window.update(|w, cx| w.focus(&desktop.read(cx).focus[i].clone(), cx));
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
            window.simulate_visibility_change(WindowVisibility::Hidden);
            window.simulate_visibility_change(WindowVisibility::Visible);
            window.run_until_parked();
            window.update(|w, cx| {
                let view = desktop.read(cx);
                assert_eq!(view.choice, expected);
                assert_eq!(
                    Theme::global(cx).mode,
                    expected.resolve(Some(w.appearance()))
                );
                assert_eq!(view.content, content);
                assert_eq!(content.read(cx).page, 1);
            });
        }
    }
}
