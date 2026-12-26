use super::{Action, DetailsPanel, Fact, FactList, NoticeLine, SmallPanel, StateLabel};
use crate::{
    status::{Meaning, State},
    tests::{activate, tree},
    theme::{self, Material, palette},
};
use gpui_kit::{
    App, Bounds, Context, Entity, FocusHandle, IntoElement, Pixels, Render, ScrollHandle,
    TestAppContext, VisualTestContext, Window, component::ThemeMode, div, prelude::*, px,
};

struct Page {
    height: f32,
    facts: usize,
    presses: Vec<&'static str>,
    scroll: ScrollHandle,
    focus: [FocusHandle; 4],
}

const LONG: &str = "~/Code/a-folder-with-a-name-that-never-fits-in-one-line/of-a-panel";

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let [close, open, stop, again] = &self.focus;
        let press = |name: &'static str| {
            cx.listener(move |this: &mut Self, _: &gpui_kit::ClickEvent, _, cx| {
                this.presses.push(name);
                cx.notify();
            })
        };
        const NAMES: [&str; 6] = ["Type", "Address", "Memory", "Shares", "Uses", "Internet"];
        let facts = || {
            FactList::new((0..self.facts).map(|i| match i % NAMES.len() {
                1 => Fact::new("Address", "10.92.0.11").record(),
                2 => Fact::new("Memory", "1.2 of 2 GiB").share(0.6),
                3 => Fact::new("Shares", LONG).record(),
                at => Fact::new(NAMES[at], "Something"),
            }))
        };
        let page = cx.entity();
        let leave = move |window: &mut Window, cx: &mut App| {
            page.update(cx, |this, _| {
                // It has the focus back by now.
                assert!(this.focus[3].is_focused(window));
                this.presses.push("close");
            });
        };
        div()
            .flex()
            .w(px(800.))
            .h(px(self.height))
            .child(
                div().h_full().child(
                    SmallPanel::new("web-build", close, again, leave)
                        .child(facts())
                        .button(Action::new("open", "Open", open).on_press(press("open"))),
                ),
            )
            .child(
                div().flex_1().min_w_0().child(
                    NoticeLine::new("lost", Meaning::Stale, "Macus isn't answering", LONG).action(
                        Action::new("again", "Try again", again)
                            .primary()
                            .on_press(press("again")),
                    ),
                ),
            )
            .child(
                DetailsPanel::new("postgres", &self.scroll)
                    .state(State::Lost.into())
                    .child(facts())
                    .button(
                        Action::new("stop", "Stop", stop)
                            .disabled(true)
                            .on_press(press("stop")),
                    ),
            )
    }
}

fn open(
    facts: usize,
    height: f32,
    cx: &mut TestAppContext,
) -> (Entity<Page>, &mut VisualTestContext) {
    cx.update(crate::initialize);
    let (page, window) = cx.add_window_view(|_, cx| Page {
        height,
        facts,
        presses: vec![],
        scroll: ScrollHandle::new(),
        focus: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
    });
    window.simulate_accessibility_activation();
    window.run_until_parked();
    (page, window)
}

fn bounds(window: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    window.debug_bounds(name).expect(name)
}

#[gpui_kit::test]
fn the_parts_read_as_whole_sentences(cx: &mut TestAppContext) {
    let (_, window) = open(4, 540., cx);
    let labels = tree(window);
    for name in [
        "web-build",
        "postgres",
        "Close",
        "Details",
        "Not answering",
        "Address: 10.92.0.11",
        "Memory: 1.2 of 2 GiB",
        &format!("Macus isn't answering. {LONG}"),
        "Try again",
    ] {
        assert!(labels.contains(&format!("\"{name}\"")), "{name}: {labels}");
    }
}

#[gpui_kit::test]
fn the_parts_keep_their_size_and_place(cx: &mut TestAppContext) {
    let (page, window) = open(4, 540., cx);
    let small = bounds(window, "small-panel");
    let details = bounds(window, "details-panel");
    assert_eq!(small.size.width, px(280.));
    assert_eq!(details.size.width, px(DetailsPanel::WIDTH));
    assert_eq!(details.size.height, px(540.));
    // A long value wraps and stays in its panel.
    let fact = bounds(window, "fact-Shares");
    assert!(fact.size.height > px(34.) && fact.right() <= details.right());
    let label = bounds(window, "state-Not answering");
    assert_eq!(label.size.height, px(22.));
    // The text of a notice wraps, and its button keeps its size.
    let (notice, again) = (bounds(window, "lost"), bounds(window, "again"));
    assert!(notice.size.height >= px(48.));
    assert!(again.right() <= details.left() && again.size.height == px(theme::ROW));

    // Far more facts than there is room for: the middle of the small panel
    // scrolls, so the way out and the buttons stay.
    page.update(window, |page, cx| {
        (page.height, page.facts) = (300., 24);
        cx.notify();
    });
    window.run_until_parked();
    let small = bounds(window, "small-panel");
    assert_eq!(small.size.height, px(300.));
    for name in ["panel-close", "open"] {
        let control = bounds(window, name);
        assert!(control.size.height > px(20.), "{name}");
        assert!(small.contains(&control.origin), "{name}");
        assert!(small.contains(&control.bottom_right()), "{name}");
    }
    // The details scroll as a whole.
    assert_eq!(bounds(window, "details-panel").size.height, px(300.));
    let below = page.update(window, |page, _| page.scroll.max_offset());
    assert!(below.y > px(0.), "{below:?}");
}

#[gpui_kit::test]
fn the_buttons_work_by_pointer_and_by_keyboard(cx: &mut TestAppContext) {
    let (page, window) = open(1, 540., cx);
    let presses = |window: &mut VisualTestContext| {
        page.update(window, |page, _| std::mem::take(&mut page.presses))
    };
    for name in ["panel-close", "open", "again", "stop"] {
        let center = bounds(window, name).center();
        window.simulate_click(center, Default::default());
    }
    // The disabled one does nothing.
    assert_eq!(presses(window), ["close", "open", "again"]);
    let focus = page.update(window, |page, _| page.focus.clone());
    // From the control with the focus, to the one that has it after the key.
    for (from, key, names, to) in [
        (0, "enter", vec!["close"], 3),
        (0, "escape", vec!["close"], 3),
        (1, "escape", vec!["close"], 3),
        (1, "enter", vec!["open"], 1),
        (2, "enter", vec![], 2),
        (3, "enter", vec!["again"], 3),
        // The page decides, as the focus is not in the panel.
        (3, "escape", vec![], 3),
    ] {
        window.update(|w, cx| focus[from].focus(w, cx));
        activate(window, key);
        assert_eq!(presses(window), names, "{from} {key}");
        window.update(|w, _| assert!(focus[to].is_focused(w), "{from} {key}"));
    }
}

#[test]
fn a_share_is_a_part_of_the_whole() {
    let share = |share| Fact::new("Memory", "").share(share).share;
    assert_eq!(share(0.5), Some(0.5));
    assert_eq!(share(7.), Some(1.));
    assert_eq!(share(-1.), Some(0.));
    assert_eq!(share(f32::NAN), None);
}

#[test]
fn a_state_becomes_its_label() {
    let label = StateLabel::from(State::Lost);
    assert_eq!(label.text, State::Lost.word());
    assert_eq!(label.meaning, State::Lost.meaning());
}

/// What `theme.rs` does not check for the whole app.
#[gpui_kit::test]
fn the_parts_can_be_told_from_what_is_around_them(cx: &mut TestAppContext) {
    cx.update(crate::initialize);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        for material in [Material::Solid, Material::Contrast] {
            cx.update(|cx| {
                cx.set_global(material);
                theme::apply(cx, mode, None);
                let p = palette(cx);
                let mut pairs = vec![
                    ("the used part of a bar", p.text, p.divider, 3.),
                    ("a button", p.control, p.surface, 3.),
                    ("a button", p.control, p.canvas, 3.),
                    ("the main button", p.action, p.canvas, 3.),
                    ("its text", p.on_action, p.action, 4.5),
                    ("its text", p.on_action, p.action_hover, 4.5),
                    ("a button without use", p.secondary, p.sidebar, 4.5),
                    ("a name", p.secondary, p.surface, 4.5),
                    ("a value", p.text, p.surface, 4.5),
                    ("the ring", p.focus, p.surface, 3.),
                    ("the ring", p.focus, p.canvas, 3.),
                ];
                if material == Material::Contrast {
                    pairs.push(("the edge of a panel", p.divider, p.surface, 3.));
                    pairs.push(("the edge of a panel", p.divider, p.canvas, 3.));
                }
                for (what, a, b, least) in pairs {
                    let ratio = theme::contrast(a, b);
                    assert!(ratio >= least, "{what} in {mode:?} {material:?}: {ratio}");
                }
            });
        }
    }
}
