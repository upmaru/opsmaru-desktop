//! The parts that the pages of Macus share, with invented content. No page of
//! the app uses them yet.
use gpui_kit::{
    ClickEvent, Context, Entity, FocusHandle, FontWeight, IntoElement, KeyBinding, Render, Role,
    ScrollHandle, SharedString, Window,
    assets::IconName,
    component::{
        Icon,
        input::{InputEvent, InputState},
    },
    div,
    prelude::*,
    px, rgb,
};
use workspace_ui::{
    icons,
    parts::{Action, DetailsPanel, Fact, FactList, NoticeLine, SmallPanel, StateLabel},
    status::{Meaning, State},
    theme::{self, palette},
    titlebar::{Control, Field, Find, Group, TitleBar},
};

/// Every state of Macus.
const STATES: [State; 12] = [
    State::Connecting,
    State::Ready,
    State::Starting,
    State::Stopped,
    State::Failed,
    State::Lost,
    State::Offline,
    State::NotSetUp,
    State::NoAccess,
    State::WrongVersion,
    State::UpdateNeeded,
    State::NotAvailable,
];

pub struct Parts {
    /// Tiles or a list.
    list: bool,
    /// Actions or requests.
    requests: bool,
    panel: bool,
    pressed: Option<SharedString>,
    filter: Entity<InputState>,
    scroll: ScrollHandle,
    focus: [FocusHandle; 15],
}

impl Parts {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Search history"));
        cx.subscribe(&filter, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        let keys = match cfg!(target_os = "macos") {
            true => "cmd-k",
            false => "ctrl-k",
        };
        cx.bind_keys([KeyBinding::new(keys, Find, None)]);
        Self {
            list: false,
            requests: false,
            panel: true,
            pressed: None,
            filter,
            scroll: ScrollHandle::new(),
            focus: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
        }
    }

    /// What the sample Find does, by its control and by its keys.
    #[allow(dead_code)] // The example that draws the parts presses nothing.
    pub fn find(&mut self, cx: &mut Context<Self>) {
        self.pressed = Some("Find".into());
        cx.notify();
    }

    /// Remembers what was pressed, for the line that says it.
    fn press(
        &self,
        name: &'static str,
        cx: &Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static {
        cx.listener(move |this, _, _, cx| {
            this.pressed = Some(name.into());
            cx.notify();
        })
    }

    fn choose(
        &self,
        change: fn(&mut Self),
        cx: &Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static {
        cx.listener(move |this, _, _, cx| {
            change(this);
            cx.notify();
        })
    }

    fn bars(&self, cx: &Context<Self>) -> [TitleBar; 4] {
        let f = &self.focus;
        [
            TitleBar::new("shop")
                .subtitle("3 instances on This Mac")
                .child(
                    Group::new([
                        Control::icon("tiles", icons::TILES, "Tiles", &f[0])
                            .on(!self.list)
                            .on_press(self.choose(|this| this.list = false, cx)),
                        Control::icon("list", icons::LIST, "List", &f[1])
                            .on(self.list)
                            .on_press(self.choose(|this| this.list = true, cx)),
                    ])
                    .label("Show as"),
                )
                .child(Group::new([Control::find(&f[2])])),
            TitleBar::new("History")
                .subtitle("From the gateway on This Mac")
                .child(
                    Group::new([
                        Control::text("actions", "Actions", &f[3])
                            .on(!self.requests)
                            .on_press(self.choose(|this| this.requests = false, cx)),
                        Control::text("requests", "Gateway requests", &f[4])
                            .on(self.requests)
                            .on_press(self.choose(|this| this.requests = true, cx)),
                    ])
                    .label("Show"),
                )
                .child(Field::new(&self.filter, "Search history")),
            TitleBar::new("a-project-with-a-name-that-never-fits-".repeat(5))
                .subtitle("The way back, and one control that has nothing to do now")
                .back(Group::new([Control::icon(
                    "back",
                    icons::BACK,
                    "Back to shop",
                    &f[5],
                )
                .on_press(self.press("Back", cx))]))
                .child(Group::new([
                    Control::text("stop", "Stop", &f[6]).disabled(true)
                ])),
            TitleBar::untitled().child(Group::new([Control::icon(
                "add",
                icons::ADD,
                "Add or connect",
                &f[7],
            )
            .on_press(self.press("Add or connect", cx))])),
        ]
    }

    fn panels(&self, cx: &Context<Self>) -> impl IntoElement {
        let f = &self.focus;
        let parts = cx.entity();
        let small = SmallPanel::new("web-build", &f[8], &f[14], move |_, cx| {
            parts.update(cx, |this, cx| {
                this.panel = false;
                cx.notify();
            });
        })
        .child(FactList::new([
            Fact::new("Working", "On the checkout tests"),
            Fact::new("Uses", "12% of 2 CPUs, 1.2 GiB"),
            Fact::new("Shares", "~/Code/shop-checkout-fix").record(),
        ]))
        .button(Action::new("open-task", "Open task", &f[9]).on_press(self.press("Open task", cx)))
        .button(
            Action::new("show", "Show in shop", &f[10]).on_press(self.press("Show in shop", cx)),
        );
        let details = DetailsPanel::new("web-build", &self.scroll)
            .state(StateLabel::new(Meaning::Progress, "Tests are running"))
            .child(FactList::new([
                Fact::new("Type", "Debian 12 container"),
                Fact::new("Address", "10.92.0.11").record(),
                Fact::new("CPU", "12% of 2"),
                Fact::new("Memory", "1.2 of 2 GiB").share(0.6),
                Fact::new("Internet", "No access"),
            ]))
            .button(
                Action::new("open-terminal", "Open terminal", &f[11])
                    .icon(icons::TERMINAL)
                    .on_press(self.press("Open terminal", cx)),
            )
            .button(
                Action::new("open-task-too", "Open task", &f[12])
                    .on_press(self.press("Open task", cx)),
            );
        div()
            .debug_selector(|| "sample-panels".into())
            .flex()
            .flex_shrink_0()
            .flex_wrap()
            .gap(px(32.))
            .when(self.panel, |s| s.child(div().h(px(420.)).child(small)))
            .child(div().h(px(420.)).child(details))
            .child(
                Action::new("open-panel", "Open small panel", &f[14]).on_press(cx.listener(
                    |this, _, window, cx| {
                        this.panel = true;
                        this.focus[8].focus(window, cx);
                        cx.notify();
                    },
                )),
            )
    }

    fn notices(&self, cx: &Context<Self>) -> [NoticeLine; 5] {
        [
            NoticeLine::new(
                "notice-failed",
                Meaning::Failed,
                "Codex couldn't delete build-ci",
                "Your settings don't allow it",
            ),
            NoticeLine::new(
                "notice-healthy",
                Meaning::Healthy,
                "postgres started in shop",
                "You approved it",
            ),
            NoticeLine::new(
                "notice-stale",
                Meaning::Stale,
                "Nobody confirmed that docs-site stopped",
                "The connection dropped before Macus answered",
            )
            .action(
                Action::new("try-again", "Try again", &self.focus[13])
                    .primary()
                    .icon(icons::REFRESH)
                    .on_press(self.press("Try again", cx)),
            ),
            NoticeLine::new(
                "notice-progress",
                Meaning::Progress,
                "dev-box is starting",
                "Macus has not confirmed it yet",
            ),
            NoticeLine::new(
                "notice-neutral",
                Meaning::Neutral,
                "ci has no instances",
                "Create one, or let an agent do it",
            )
            .icon(icons::NOTE),
        ]
    }
}

fn heading(text: &'static str) -> impl IntoElement {
    div()
        .id(text)
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(text)
        .flex_shrink_0()
        .text_size(px(theme::HEADING))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

fn icon(at: usize, (icon, name): (IconName, &'static str)) -> impl IntoElement {
    div()
        .id(("icon", at))
        .role(Role::Label)
        .aria_label(name)
        .flex()
        .items_center()
        .gap_2()
        .w(px(190.))
        .child(Icon::new(icon).size(px(16.)))
        .child(name)
}

impl Render for Parts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let wrap = || div().flex().flex_shrink_0().flex_wrap().gap(px(theme::GAP));
        let bars = self.bars(cx).into_iter().enumerate().map(|(i, bar)| {
            div()
                .id(("bar", i))
                .flex_shrink_0()
                .border_1()
                .border_color(rgb(p.divider))
                .child(bar)
        });
        let pressed = self.pressed.clone();
        let said = pressed.map_or("Nothing pressed yet".into(), |name| {
            SharedString::from(format!("Pressed: {name}"))
        });
        div()
            .debug_selector(|| "shared-parts".into())
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(theme::GAP))
            .child(heading("Title bars of Macus"))
            .children(bars)
            .child(
                div()
                    .id("pressed")
                    .role(Role::Status)
                    .aria_label(said.clone())
                    .text_color(rgb(p.secondary))
                    .child(said),
            )
            .child(heading("States of Macus"))
            .child(
                wrap().children(
                    (STATES.into_iter().enumerate())
                        .map(|(i, state)| div().id(("state", i)).child(StateLabel::from(state))),
                ),
            )
            .child(heading("Notices of Macus"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .children(self.notices(cx)),
            )
            .child(heading("Panels of Macus"))
            .child(self.panels(cx))
            .child(heading("Icons of Macus"))
            .child(wrap().children(icons::ALL.iter().enumerate().map(|(i, at)| icon(i, *at))))
    }
}

/// What assistive technology finds, for the test of the gallery.
#[cfg(test)]
pub fn labels() -> Vec<String> {
    let states = STATES.iter().map(|state| state.word());
    let icons = icons::ALL.iter().map(|(_, name)| *name);
    let parts = [
        "shop",
        "3 instances on This Mac",
        "Show as",
        "Back to shop",
        "Search history",
        "Memory: 1.2 of 2 GiB",
        "postgres started in shop. You approved it",
        "Details",
    ];
    (states.chain(icons).chain(parts))
        .map(String::from)
        .collect()
}

// The example that draws the parts has no ring to measure.
#[cfg(all(test, debug_assertions))]
mod tests {
    use super::Parts;
    use crate::ring;
    use gpui_kit::{
        HeadlessAppContext, Hsla, Keystroke, NoopTextSystem, base::Root, prelude::*, px, rgb, size,
    };
    use std::{collections::BTreeMap, sync::Arc};
    use workspace_ui::{Choice, Desktop, WindowLayout, theme};

    /// Every control that Tab reaches shows a whole ring that stands out from
    /// what is around it.
    #[test]
    fn every_shared_control_shows_a_whole_ring() {
        if !ring::available() {
            return;
        }
        let mut app = HeadlessAppContext::with_platform(
            Arc::new(NoopTextSystem),
            Arc::new(workspace_ui::assets::Source),
            gpui_kit::platform::current_headless_renderer,
        );
        app.update(workspace_ui::initialize);
        let mut views = None;
        let window = app
            .open_window(size(px(900.), px(1500.)), |w, cx| {
                let parts = cx.new(|cx| Parts::new(w, cx));
                // It chooses the appearance and is not drawn.
                let desktop =
                    cx.new(|cx| Desktop::new(parts.clone(), WindowLayout::Toolbar, w, cx));
                views = Some(desktop);
                cx.new(|cx| Root::new(parts, w, cx))
            })
            .expect("headless window")
            .into();
        app.simulate_window_scale_factor_change(window, ring::SCALE);
        let desktop = views.unwrap();
        for choice in [Choice::Light, Choice::Dark] {
            app.update_window(window, |_, w, cx| {
                desktop.update(cx, |d, cx| d.choose(choice, w, cx));
                w.blur(cx);
            })
            .unwrap();
            let mut found = BTreeMap::new();
            for _ in 0..16 {
                app.run_until_parked();
                app.update_window(window, |_, w, cx| {
                    w.draw(cx).clear(cx);
                    w.dispatch_keystroke(Keystroke::parse("tab").unwrap(), cx);
                    w.draw(cx).clear(cx);
                })
                .unwrap();
                let focus = app.update(|cx| theme::palette(cx).focus);
                let mut quads = app
                    .update_window(window, |_, w, _| {
                        let color = Hsla::from(rgb(focus));
                        let wide = 2. * ring::SCALE;
                        w.painted_quads()
                            .into_iter()
                            .filter(|q| q.border_color == color)
                            .filter(|q| q.border_widths.top.as_f32() == wide)
                            .map(|q| {
                                let radius = q.corner_radii.top_left.as_f32() / ring::SCALE;
                                let area = q.bounds.map(|v| px(v.as_f32() / ring::SCALE));
                                (area, radius)
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap();
                // GPUI paints a ring in pieces with the same bounds.
                quads.dedup();
                let [(area, radius)] = quads[..] else {
                    panic!("{choice:?} after {}: {quads:?}", found.len());
                };
                let radius = radius.min(area.size.height.as_f32() / 2.);
                let whole = ring::Ring {
                    width: 2.,
                    radii: [radius; 4],
                    band: 0.,
                };
                let frame = ring::Frame::capture(&mut app, window);
                if let Err(wrong) = frame.measure(area, whole, focus) {
                    panic!("{choice:?} {area:?}: {wrong}");
                }
                found.insert(format!("{:?}", area.origin), radius);
            }
            // The eight controls and the filter of the title bars are round. The
            // panels and the notice have six buttons and a way to close.
            assert_eq!(found.len(), 16, "{choice:?}: {found:?}");
            let round = found.values().filter(|radius| **radius >= 15.).count();
            assert_eq!(round, 9, "{choice:?}: {found:?}");
        }
    }
}
