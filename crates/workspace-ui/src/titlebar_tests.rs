use super::{Control, Field, Find, Group, TitleBar};
use crate::{
    icons,
    tests::{activate, nodes, tree},
    theme::{self, Material, palette},
};
use gpui_kit::{
    App, Bounds, Context, Entity, FocusHandle, IntoElement, KeyBinding, Pixels, Render,
    SharedString, TestAppContext, VisualTestContext, Window,
    component::{ThemeMode, input::InputState},
    div,
    prelude::*,
    px,
};

/// A page with the widest bar of the approved design.
struct Page {
    title: SharedString,
    width: f32,
    list: bool,
    presses: Vec<&'static str>,
    filter: Entity<InputState>,
    focus: [FocusHandle; 5],
}

impl Page {
    fn new(title: &'static str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let page = cx.weak_entity();
        App::on_action(cx, move |_: &Find, cx| {
            _ = page.update(cx, |page, _| page.presses.push("find"));
        });
        Self {
            title: title.into(),
            width: 800.,
            list: false,
            presses: vec![],
            filter: cx.new(|cx| InputState::new(window, cx).placeholder("Search history")),
            focus: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
        }
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let [back, tiles, list, find, stop] = &self.focus;
        let press = |name: &'static str| {
            cx.listener(move |this: &mut Self, _: &gpui_kit::ClickEvent, _, cx| {
                this.presses.push(name);
                this.list = name == "list";
                cx.notify();
            })
        };
        div().w(px(self.width)).child(
            TitleBar::new(self.title.clone())
                .subtitle("3 instances on This Mac")
                .back(Group::new([Control::icon(
                    "back",
                    icons::BACK,
                    "Back to shop",
                    back,
                )
                .on_press(press("back"))]))
                .child(
                    Group::new([
                        Control::icon("tiles", icons::TILES, "Tiles", tiles)
                            .on(!self.list)
                            .on_press(press("tiles")),
                        Control::icon("list", icons::LIST, "List", list)
                            .on(self.list)
                            .on_press(press("list")),
                    ])
                    .label("Show as"),
                )
                .child(Field::new(&self.filter, "Search history"))
                .child(Group::new([
                    Control::find(find),
                    Control::text("stop", "Stop", stop)
                        .disabled(true)
                        .on_press(press("stop")),
                ])),
        )
    }
}

fn open<'a>(
    title: &'static str,
    cx: &'a mut TestAppContext,
) -> (Entity<Page>, &'a mut VisualTestContext) {
    cx.update(crate::initialize);
    let (page, window) = cx.add_window_view(|w, cx| Page::new(title, w, cx));
    window.simulate_accessibility_activation();
    window.run_until_parked();
    (page, window)
}

fn bounds(window: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    window.debug_bounds(name).expect(name)
}

const CONTROLS: [&str; 6] = ["back", "tiles", "list", "title-field", "find", "stop"];

#[gpui_kit::test]
fn a_long_title_gets_shorter_before_a_control_does(cx: &mut TestAppContext) {
    let long = "a-project-with-a-name-that-never-fits-a-project-with-a-name-that-never-fits";
    let (page, window) = open("shop", cx);
    let wide = CONTROLS.map(|name| bounds(window, name).size);
    // The page of the smallest window is 576 wide.
    for (title, width) in [("shop", 576.), (long, 800.), (long, 576.)] {
        page.update(window, |page, cx| {
            (page.title, page.width) = (title.into(), width);
            cx.notify();
        });
        let labels = tree(window);
        assert!(labels.contains(title), "all of it is read: {labels}");
        let bar = bounds(window, "title-bar");
        assert_eq!(bar.size.width, px(width));
        assert_eq!(bar.size.height, px(theme::HEADER));
        let mut left = bar.left();
        for (name, size) in CONTROLS.into_iter().zip(wide) {
            let control = bounds(window, name);
            assert_eq!(control.size, size, "{name} at {width}");
            assert!(control.left() >= left, "{name} at {width}");
            assert!(control.right() <= bar.right(), "{name} at {width}");
            left = control.right();
        }
        for name in ["page-title", "page-subtitle"] {
            let text = bounds(window, name);
            assert!(text.left() >= bounds(window, "back").right(), "{name}");
            assert!(text.right() <= bounds(window, "tiles").left(), "{name}");
        }
    }
}

#[gpui_kit::test]
fn the_controls_work_by_pointer_and_by_keyboard(cx: &mut TestAppContext) {
    let (page, window) = open("shop", cx);
    let presses = |window: &mut VisualTestContext| {
        page.update(window, |page, _| std::mem::take(&mut page.presses))
    };
    for name in ["back", "list", "tiles", "find", "stop"] {
        let center = bounds(window, name).center();
        window.simulate_click(center, Default::default());
    }
    // The disabled one does nothing.
    assert_eq!(presses(window), ["back", "list", "tiles", "find"]);

    let focus = page.update(window, |page, _| page.focus.clone());
    for (at, key, name) in [
        (0, "enter", "back"),
        (2, "space", "list"),
        (3, "enter", "find"),
    ] {
        window.update(|w, cx| focus[at].focus(w, cx));
        activate(window, key);
        assert_eq!(presses(window), [name]);
        // A press keeps the focus where it is.
        window.update(|w, _| assert!(focus[at].is_focused(w), "{name}"));
    }
    window.update(|w, cx| focus[4].focus(w, cx));
    activate(window, "enter");
    assert!(presses(window).is_empty());
}

#[gpui_kit::test]
fn find_shows_only_keys_that_open_it(cx: &mut TestAppContext) {
    let (page, window) = open("shop", cx);
    let presses = |window: &mut VisualTestContext| {
        page.update(window, |page, _| std::mem::take(&mut page.presses))
    };
    let plain = bounds(window, "find").size.width;
    assert!(!tree(window).contains("+K"));
    activate(window, "secondary-k");
    assert!(presses(window).is_empty());

    let mac = cfg!(target_os = "macos");
    // The last one that is bound holds.
    let bound = match mac {
        true => [("cmd-k", "Meta+K"), ("shift-cmd-f", "Shift+Meta+F")],
        false => [("ctrl-k", "Control+K"), ("ctrl-shift-f", "Control+Shift+F")],
    };
    for (keys, name) in bound {
        window.update(|_, cx| cx.bind_keys([KeyBinding::new(keys, Find, None)]));
        page.update(window, |_, cx| cx.notify());
        let labels = tree(window);
        assert!(labels.contains(name), "{name} in {labels}");
        assert!(bounds(window, "find").size.width > plain);
        // From nowhere, and from another control.
        window.update(|w, cx| w.blur(cx));
        activate(window, keys);
        let list = page.update(window, |page, _| page.focus[2].clone());
        window.update(|w, cx| list.focus(w, cx));
        activate(window, keys);
        assert_eq!(presses(window), ["find", "find"], "{keys}");
    }
}

#[gpui_kit::test]
fn the_controls_say_what_they_are(cx: &mut TestAppContext) {
    let (page, window) = open("shop", cx);
    let labels = tree(window);
    let json: serde_json::Value = serde_json::from_str(&labels).unwrap();
    let named = |json: &serde_json::Value, name: &str| {
        fn find(node: &serde_json::Value, name: &str) -> Option<String> {
            match node {
                serde_json::Value::Object(map) => {
                    let hit = map.values().any(|v| v.as_str() == Some(name));
                    let own: serde_json::Map<_, _> = map
                        .iter()
                        .filter(|(_, v)| !v.is_array())
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    if hit {
                        return Some(serde_json::Value::Object(own).to_string());
                    }
                    map.values().find_map(|v| find(v, name))
                }
                serde_json::Value::Array(all) => all.iter().find_map(|v| find(v, name)),
                _ => None,
            }
        }
        find(json, name).unwrap_or_else(|| panic!("{name} in {json}"))
    };
    // The names of controls that show an icon alone, and of the group.
    for name in ["Back to shop", "Show as", "Search history", "Find", "Stop"] {
        named(&json, name);
    }
    let on = named(&json, "Tiles");
    let off = named(&json, "List");
    assert_ne!(on.replace("Tiles", ""), off.replace("List", ""), "{on}");
    page.update(window, |page, cx| {
        page.list = true;
        cx.notify();
    });
    let json = serde_json::from_str(&tree(window)).unwrap();
    assert!(named(&json, "List").to_lowercase().contains("true"));
}

/// One control, and what assistive technology gets of it.
struct Spoken(fn(&FocusHandle) -> Control, FocusHandle);

impl Render for Spoken {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(Group::new([(self.0)(&self.1)]))
    }
}

fn spoken_of(cx: &mut TestAppContext, control: fn(&FocusHandle) -> Control) -> serde_json::Value {
    cx.update(crate::initialize);
    let (_, window) = cx.add_window_view(|_, cx| Spoken(control, cx.focus_handle()));
    window.simulate_accessibility_activation();
    window.run_until_parked();
    let nodes = nodes(&tree(window));
    let mut buttons = nodes.into_iter().filter(|node| node["role"] == "Button");
    let button = buttons.next().unwrap();
    assert!(buttons.next().is_none());
    button
}

#[gpui_kit::test]
fn a_name_is_read_instead_of_the_text(cx: &mut TestAppContext) {
    let plain = spoken_of(cx, |focus| Control::text("stop", "Stop…", focus));
    assert_eq!(plain["label"], "Stop…");
    let named = spoken_of(cx, |focus| {
        Control::text("stop", "Stop…", focus).name("Stop web in default")
    });
    assert_eq!(named["label"], "Stop web in default");
    assert!(named["description"].is_null(), "{named}");
}

#[gpui_kit::test]
fn a_description_is_read_beside_the_name(cx: &mut TestAppContext) {
    let plain = spoken_of(cx, |focus| Control::text("stop", "Stop…", focus));
    assert!(plain["description"].is_null(), "{plain}");
    // Also for a control that is off, which is what it is for.
    let off = spoken_of(cx, |focus| {
        Control::text("stop", "Stop…", focus)
            .description("The list is not current.")
            .disabled(true)
    });
    assert_eq!(off["label"], "Stop…");
    assert_eq!(off["description"], "The list is not current.");
}

/// The edge of a group and of the choice that holds show against what is
/// around them if the owner asks for more contrast.
#[gpui_kit::test]
fn increased_contrast_draws_every_edge(cx: &mut TestAppContext) {
    cx.update(crate::initialize);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        cx.update(|cx| {
            cx.set_global(Material::Contrast);
            theme::apply(cx, mode, None);
            let p = palette(cx);
            for (what, edge, around) in [
                ("group", p.divider, p.canvas),
                ("group", p.divider, p.surface),
                ("choice", p.text, p.surface),
                ("choice", p.text, p.selection),
            ] {
                assert!(theme::contrast(edge, around) >= 3., "{what} in {mode:?}");
            }
        });
    }
}
