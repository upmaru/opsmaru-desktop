use super::*;
use crate::{
    instances::tests::*,
    place::Place,
    tests::{nodes, tree},
    theme::Material,
};
use gpui_kit::{MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext, component::ThemeMode};
use observation::{Outdated, Roster};

type View = Entity<Workspace>;

fn many(count: usize) -> Vec<Instance> {
    let name = |n| format!("web-{n:05}");
    (0..count)
        .map(|n| instance("default", &name(n), "Running"))
        .collect()
}

fn listed(instances: Vec<Instance>) -> Instances {
    let mut roster = Roster::default();
    roster.complete(instances);
    roster.snapshot()
}

fn go(view: &View, w: Cx, place: Place) {
    view.update_in(w, |view, w, cx| view.go(place, w, cx));
    tree(w);
}

fn resize(w: Cx, width: f32, height: f32) {
    w.simulate_resize(gpui_kit::size(px(width), px(height)));
    tree(w);
}

/// The tiles that exist, as assistive technology reads them.
fn read(tree: &str) -> Vec<String> {
    labels(tree, "ListBoxOption")
}

fn area(w: Cx, id: &str) -> Option<gpui_kit::Bounds<gpui_kit::Pixels>> {
    w.debug_bounds(Box::leak(id.to_owned().into_boxed_str()))
}

/// Whether all of this tile is in the part that scrolls.
fn in_view(view: &View, w: Cx, id: &str) -> bool {
    let page = view.read_with(w, |view, _| view.scroll.bounds());
    area(w, id).is_some_and(|tile| tile.top() >= page.top() && tile.bottom() <= page.bottom())
}

fn press(w: Cx, at: gpui_kit::Point<gpui_kit::Pixels>, count: usize) -> String {
    w.simulate_event(MouseDownEvent {
        position: at,
        button: MouseButton::Left,
        click_count: count,
        ..Default::default()
    });
    w.simulate_event(MouseUpEvent {
        position: at,
        button: MouseButton::Left,
        click_count: count,
        ..Default::default()
    });
    tree(w)
}

fn opened(view: &View, w: Cx) -> Option<InstanceKey> {
    w.update(|_, cx| {
        let list = &view.read(cx).projects.read(cx).instances;
        list.opened.as_ref().map(|open| open.key().clone())
    })
}

#[test]
fn the_keys_follow_the_columns() {
    assert_eq!(
        [100., 178., 367., 368., 1000.].map(columns),
        [1, 1, 1, 2, 5]
    );
    // Three columns: 0 1 2 / 3 4 5 / 6 7.
    for (key, from, to) in [
        ("right", 0, 1),
        ("right", 2, 3),
        ("right", 7, 7),
        ("left", 3, 2),
        ("left", 0, 0),
        ("down", 1, 4),
        ("down", 4, 7),
        // Nothing is right below. The last one is the nearest.
        ("down", 5, 7),
        ("down", 6, 6),
        ("up", 7, 4),
        ("up", 2, 2),
        ("home", 7, 0),
        ("end", 0, 7),
    ] {
        assert_eq!(step(key, from, 8, 3), Some(to), "{key} from {from}");
    }
    assert_eq!(step("a", 0, 8, 3), None);
    assert_eq!(step("down", 0, 0, 3), None);
}

#[test]
fn the_cursor_stays_with_its_instance() {
    let rows = |names: &[&str]| -> InstanceRows {
        let rows = names
            .iter()
            .map(|name| instance("default", name, "Running"));
        rows.map(Arc::new).collect()
    };
    let mut cursor = Cursor::default();
    // Also before anything is selected.
    cursor.settle(&rows(&["b", "c"]));
    cursor.settle(&rows(&["a", "b", "c"]));
    assert_eq!((cursor.at(), cursor.selected()), (1, None));
    cursor.go(2, &rows(&["a", "b", "c"]), true);
    cursor.settle(&rows(&["c"]));
    assert_eq!((cursor.at(), cursor.selected()), (0, Some(0)));
    // The neighbor takes its place, but nobody selected it.
    cursor.settle(&rows(&["a", "b"]));
    assert_eq!((cursor.at(), cursor.selected()), (0, None));
}

/// The rows of the table that are in view, by the name of their instance.
fn in_table(view: &View, w: Cx) -> Vec<String> {
    w.update(|_, cx| {
        let list = &view.read(cx).projects.read(cx).instances;
        let (seen, rows) = (list.seen(cx), list.rows().unwrap());
        rows[seen].iter().map(|row| row.name.clone()).collect()
    })
}

#[gpui_kit::test]
fn both_looks_share_order_selection_and_place(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    resize(w, 800., 540.);
    let first = show(&view, w, listed(many(60)));
    assert!(read(&first)[0].starts_with("web-00000, Container, Running"));
    focus_list(&view, w);
    w.simulate_keystrokes("end up up up up left");
    let tiles = tree(w);
    let chosen = selected(&view, w).unwrap();
    assert_eq!(chosen, "default/web-00054");
    let tile = format!("tile-{chosen}");
    assert!(in_view(&view, w, &tile));
    let on = nodes(&tiles).into_iter().filter(|n| n["selected"] == true);
    assert_eq!(on.count(), 1);

    let list = show_as(&view, w, Look::List);
    assert!(read(&list).is_empty() && list.contains("Open web-00054 in"));
    assert_eq!(selected(&view, w).as_deref(), Some(&*chosen));
    let seen = in_table(&view, w);
    assert!(seen.contains(&"web-00054".to_owned()), "{seen:?}");
    assert!(seen.is_sorted() && seen.len() < 20);
    // The other look moves the same selection.
    focus_list(&view, w);
    w.simulate_keystrokes(["up"; 24].join(" ").as_str());
    assert_eq!(selected(&view, w).as_deref(), Some("default/web-00030"));
    show_as(&view, w, Look::Tiles);
    assert_eq!(selected(&view, w).as_deref(), Some("default/web-00030"));
    assert!(in_view(&view, w, "tile-default/web-00030"));

    // Without a selection the first instance in view stays there.
    focus_list(&view, w);
    w.simulate_keystrokes("escape");
    tree(w);
    tree(w);
    assert_eq!(selected(&view, w), None);
    assert!(in_view(&view, w, "tile-default/web-00030"));
    let first = w.update(|_, cx| view.read(cx).projects.read(cx).instances.grid.first());
    assert!(first > 20);
    show_as(&view, w, Look::List);
    assert_eq!(in_table(&view, w)[0], format!("web-{first:05}"));
    show_as(&view, w, Look::Tiles);
    assert!(in_view(&view, w, &format!("tile-default/web-{first:05}")));
    assert_eq!(selected(&view, w), None);
}

#[gpui_kit::test]
fn the_look_holds_and_its_controls_keep_the_focus(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    let data = listed(vec![
        instance("default", "a", "Running"),
        instance("shop", "b", "Running"),
    ]);
    show(&view, w, data.clone());
    show_as(&view, w, Look::List);
    let focused = |w: Cx| {
        w.update(|w, cx| {
            let list = &view.read(cx).projects.read(cx).instances;
            list.focus_handles(cx).last().unwrap().is_focused(w)
        })
    };
    assert!(focused(w));
    for (project, name) in [("shop", "b"), ("default", "a")] {
        go(&view, w, Place::Now);
        go(&view, w, Place::Project(project.into()));
        let shown = show(&view, w, data.clone());
        assert!(read(&shown).is_empty(), "{shown}");
        assert_eq!(in_table(&view, w), [name]);
    }
    show_as(&view, w, Look::Tiles);
}

#[gpui_kit::test]
fn arrows_follow_the_tiles_after_a_change_of_width(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    show(&view, w, listed(many(40)));
    let mut seen = Vec::new();
    for (width, height) in [(1280., 820.), (960., 640.), (800., 540.), (1280., 820.)] {
        resize(w, width, height);
        focus_list(&view, w);
        w.simulate_keystrokes("home right");
        tree(w);
        let scrolled = |w: Cx| view.read_with(w, |view, _| view.scroll.offset().y);
        let from = area(w, "tile-default/web-00001").unwrap();
        let before = from.top() - scrolled(w);
        w.simulate_keystrokes("down");
        tree(w);
        let below = format!("tile-{}", selected(&view, w).unwrap());
        let to = area(w, &below).unwrap();
        let after = to.top() - scrolled(w);
        assert!(to.left() == from.left() && after > before, "{width}");
        assert_eq!(to.size.width, px(WIDTH));
        assert!(to.right() <= px(width));
        seen.push(below);
        // The selection stays in view when the width moves it.
        w.simulate_keystrokes("end");
        tree(w);
        assert!(in_view(&view, w, "tile-default/web-00039"), "{width}");
        w.simulate_keystrokes("up up");
        tree(w);
    }
    assert_eq!(seen[0], seen[3]);
    assert!(seen[0] > seen[1] && seen[1] > seen[2], "{seen:?}");
    let chosen = format!("tile-{}", selected(&view, w).unwrap());
    resize(w, 800., 540.);
    assert!(in_view(&view, w, &chosen));
}

#[gpui_kit::test]
fn only_what_is_visible_is_drawn(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    resize(w, 1280., 820.);
    let first = show(&view, w, listed(many(10_000)));
    assert_eq!(read(&first).len(), 20);
    let sizes = nodes(&first)
        .into_iter()
        .filter(|n| n["role"] == "ListBoxOption");
    assert!(sizes.clone().all(|node| node["size_of_set"] == 10_000));
    focus_list(&view, w);
    w.simulate_keystrokes("end");
    let last = tree(w);
    assert!(read(&last).len() <= 25 && in_view(&view, w, "tile-default/web-09999"));
    // The tile with the focus stays when the page moves away from it.
    w.simulate_keystrokes("pageup pageup");
    let away = tree(w);
    // With all of its row.
    assert!(read(&away).len() <= 30 && list_focused(&view, w));
    assert!(!in_view(&view, w, "tile-default/web-09999"));
    w.simulate_keystrokes("left");
    tree(w);
    assert!(in_view(&view, w, "tile-default/web-09998"));

    show_as(&view, w, Look::List);
    assert!(in_table(&view, w).len() < 40);
}

#[gpui_kit::test]
fn every_status_has_its_word_and_icon(cx: &mut TestAppContext) {
    use scene::State::*;
    let (view, _, w) = open(cx);
    let cases = [
        ("Running", "Running", Meaning::Healthy, Running),
        ("Stopped", "Stopped", Meaning::Neutral, Stopped),
        ("Frozen", "Frozen", Meaning::Neutral, Other),
        ("Stopping", "Stopping", Meaning::Progress, Other),
        ("Error", "Error", Meaning::Failed, Other),
        (
            "Reticu\u{202E}lating",
            "Reticulating",
            Meaning::Neutral,
            Other,
        ),
        ("", "Unknown", Meaning::Neutral, Other),
    ];
    let row = |status| instance("default", "web", status);
    for (status, word, meaning, picture) in cases {
        let shown = Condition::of(&row(status), false, false);
        assert_eq!((&*shown.word, shown.meaning), (word, meaning));
        assert_eq!((shown.picture, &*shown.spoken()), (picture, word));
        let past = Condition::of(&row(status), true, true);
        assert_eq!((&*past.word, past.meaning), (word, Meaning::Stale));
        assert_eq!(past.spoken(), format!("{word}, last known"));
        for look in [Look::Tiles, Look::List] {
            show(&view, w, listed(vec![row(status)]));
            show_as(&view, w, look);
            let label = format!("state-{word}");
            assert!(area(w, &label).is_some(), "{word} {look:?}");
        }
    }
    let made = Condition::of(&row("Stopped"), true, false);
    assert_eq!((&*made.word, made.picture), ("Creating", Creating));
    // A status of this name is not what this app does.
    let theirs = Condition::of(&row("Creating"), false, false);
    assert_eq!((theirs.meaning, theirs.picture), (Meaning::Neutral, Other));
}

#[gpui_kit::test]
fn a_list_that_is_not_current_marks_every_state(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    let mut roster = Roster::default();
    roster.complete(many(3));
    roster.outdated(Outdated::Interrupted);
    let tiles = show(&view, w, roster.snapshot());
    let rows = show_as(&view, w, Look::List);
    for shown in [&tiles, &rows] {
        assert!(labels(shown, "Heading").contains(&"Last known list".into()));
        assert!(shown.contains("was interrupted"));
        let mut states = [labels(shown, "ListBoxOption"), labels(shown, "Cell")].concat();
        states.retain(|label| label.contains("Running"));
        assert_eq!(states.len(), 3, "{states:?}");
        assert!(states.iter().all(|label| label.ends_with("last known")));
    }
    focus_list(&view, w);
    w.simulate_keystrokes("down");
    // The details mark it too.
    let label = area(w, "state-Running").unwrap();
    let details = area(w, "details-panel").unwrap();
    assert!(details.contains(&label.center()));
}

#[gpui_kit::test]
fn an_empty_project_has_nothing_to_choose(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    show(&view, w, listed(many(3)));
    focus_list(&view, w);
    w.simulate_keystrokes("right");
    let empty = show(&view, w, listed(Vec::new()));
    assert!(empty.contains("There are no instances in this project."));
    assert!(read(&empty).is_empty() && area(w, "show-list").is_none());
    w.update(|w, cx| assert!(view.read(cx).focus(Page::Instances).is_focused(w)));
    // Nothing is selected when they are back.
    show(&view, w, listed(many(3)));
    assert_eq!(selected(&view, w), None);
}

#[gpui_kit::test]
fn the_projects_of_docker_say_who_manages_them(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    let data = listed(vec![instance("macus-containers", "engine", "Running")]);
    show(&view, w, data);
    go(&view, w, Place::Project("macus-containers".into()));
    for look in [Look::Tiles, Look::List] {
        show_as(&view, w, look);
        focus_list(&view, w);
        w.simulate_keystrokes("home down");
        let shown = tree(w);
        assert!(shown.contains("Docker manages the instances of this project."));
        assert!(area(w, "instances-changes").is_none());
        assert!(area(w, "open-instance").is_some());
        for action in ["Start", "Stop", "Restart", "Create instance"] {
            assert!(!labels(&shown, "Button").contains(&action.into()));
        }
    }
}

#[gpui_kit::test]
fn a_press_selects_and_return_or_two_presses_open(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    resize(w, 1280., 820.);
    show(&view, w, listed(many(8)));
    let tile = |w: Cx, n: usize| area(w, &format!("tile-default/web-0000{n}")).unwrap();
    let before = tile(w, 6);
    press(w, before.center(), 1);
    assert_eq!(selected(&view, w).as_deref(), Some("default/web-00006"));
    assert!(list_focused(&view, w));
    // The details take room, so another tile is there for the second press.
    assert_ne!(tile(w, 6), before);
    assert_eq!(opened(&view, w), None);
    press(w, before.center(), 2);
    let key = |name: &str| Some(("default".to_owned(), name.to_owned()));
    assert_eq!(opened(&view, w), key("web-00006"));
    w.simulate_keystrokes("escape");
    tree(w);
    assert_eq!(selected(&view, w).as_deref(), Some("default/web-00006"));
    assert!(list_focused(&view, w));

    // Escape first lets go of the selection. The place stays.
    w.simulate_keystrokes("escape");
    tree(w);
    assert_eq!(selected(&view, w), None);
    assert!(list_focused(&view, w));
    crate::tests::activate(w, "space");
    assert_eq!(selected(&view, w).as_deref(), Some("default/web-00006"));
    w.simulate_keystrokes("escape enter");
    tree(w);
    assert_eq!(opened(&view, w), key("web-00006"));
    w.simulate_keystrokes("escape escape escape");
    tree(w);
    w.update(|_, cx| assert_eq!(view.read(cx).page, Page::Now));
}

#[gpui_kit::test]
fn every_picture_and_platform_stays_in_its_tile(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    let kinds = ["container", "virtual-machine", "sample"];
    let states = ["Running", "Stopped", "Error", "Starting", "Sample status"];
    let rows: Vec<_> = (kinds.iter())
        .flat_map(|kind| states.iter().map(move |state| (kind, state)))
        .enumerate()
        .map(|(n, (kind, state))| Instance {
            kind: kind.to_string(),
            ..instance("default", &format!("web-{n:05}"), state)
        })
        .collect();
    let count = rows.len();
    let current = listed(rows);
    let making = Instances {
        making: Some(current.rows[0].key()),
        ..current.clone()
    };
    let past = Instances {
        state: InstanceState::NotCurrent(Outdated::Interrupted),
        ..current.clone()
    };
    let platforms = {
        let p = w.update(|_, cx| palette(cx));
        [
            Platform::selected(p),
            Platform::hovered(true, p),
            Platform::resting(true, p).unwrap(),
            Platform::focus(p),
        ]
    };
    // All of them are in view.
    resize(w, 1280., 2000.);
    for data in [current, making, past] {
        show(&view, w, data);
        // A list that is not current has another title.
        let title = area(w, "Instances");
        let mut above = title.map_or(px(0.), |title| title.bottom());
        for n in 0..count {
            let tile = area(w, &format!("tile-default/web-{n:05}")).unwrap();
            let picture = area(w, &format!("instance-picture-{n}")).unwrap();
            let name = area(w, &format!("instance-cell-{n}-0")).unwrap();
            assert_eq!(picture.intersect(&tile), picture, "{n}");
            assert_eq!(name.intersect(&tile), name, "{n}");
            assert!(tile.top() >= above, "{n}");
            if (n + 1) % 5 == 0 {
                above = tile.bottom();
            }
            let origin = picture.origin + gpui_kit::point(px(IN_PICTURE[0]), px(IN_PICTURE[1]));
            for platform in platforms {
                let [side, up, down] = platform.reach().map(px);
                assert!(origin.x - side >= tile.left() && origin.x + side <= tile.right());
                assert!(origin.y - up >= tile.top() && origin.y + down <= name.top());
            }
        }
    }
}

#[gpui_kit::test]
fn each_state_has_its_platform(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    show(&view, w, listed(many(1)));
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        for material in [Material::Solid, Material::Contrast] {
            let p = w.update(|_, cx| {
                cx.set_global(material);
                theme::apply(cx, mode, None);
                palette(cx)
            });
            let contrast = material == Material::Contrast;
            let look = |platform: Platform| (platform.fill, platform.line);
            // Its line says that it is selected, also without the color inside.
            assert_eq!(
                look(Platform::selected(p)),
                (Some(p.selection), Some((1.6, p.focus)))
            );
            let edge = contrast.then_some((1., p.divider));
            assert_eq!(look(Platform::hovered(contrast, p)), (Some(p.hover), edge));
            assert_eq!(
                Platform::resting(contrast, p).map(look),
                edge.map(|edge| (None, Some(edge)))
            );
            assert_eq!(look(Platform::focus(p)), (None, Some((2.4, p.focus))));
            // Each line is clear of the page.
            assert!(theme::contrast(p.focus, p.canvas) >= 3., "{mode:?}");
            assert!(!contrast || theme::contrast(p.divider, p.canvas) >= 3.);
        }
    }
}

/// Whether a tile has a rectangle behind it, filled or as an edge.
fn boxed(w: Cx, id: &str) -> bool {
    let tile = area(w, id).unwrap();
    w.update(|w, _| {
        let tile = tile.scale(w.scale_factor());
        w.painted_quads().iter().any(|quad| quad.bounds == tile)
    })
}

#[gpui_kit::test]
fn no_tile_has_a_rectangle_and_all_of_it_can_be_pressed(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    show(&view, w, listed(many(3)));
    let tile = "tile-default/web-00001";
    for material in [Material::Solid, Material::Contrast] {
        w.update(|w, cx| {
            cx.set_global(material);
            theme::apply(cx, ThemeMode::Light, None);
            w.refresh();
        });
        focus_list(&view, w);
        w.simulate_keystrokes("escape escape");
        go(&view, w, Place::Project("default".into()));
        assert!(!boxed(w, tile));
        let whole = area(w, tile).unwrap();
        let name = area(w, "instance-cell-1-0").unwrap();
        let corner = whole.origin + gpui_kit::point(px(1.), px(1.));
        for place in [name.center(), corner, whole.center()] {
            w.simulate_mouse_move(place, None, Default::default());
            tree(w);
            assert!(!boxed(w, tile));
            press(w, place, 1);
            assert_eq!(selected(&view, w).as_deref(), Some("default/web-00001"));
            assert!(!boxed(w, tile));
            w.simulate_keystrokes("escape");
            tree(w);
            assert_eq!(selected(&view, w), None);
            assert!(!boxed(w, tile));
        }
    }
}

#[gpui_kit::test]
fn the_focus_shows_with_and_without_a_selection(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    show(&view, w, listed(many(3)));
    let ring = |w: Cx| {
        tree(w);
        area(w, "tile-focus")
    };
    assert_eq!(ring(w), None);
    // Only the keyboard shows it.
    let second = area(w, "tile-default/web-00001").unwrap();
    press(w, second.center(), 1);
    assert_eq!(ring(w), None);
    w.simulate_keystrokes("left");
    let first = area(w, "tile-default/web-00000");
    assert_eq!(selected(&view, w).as_deref(), Some("default/web-00000"));
    assert_eq!(ring(w), first);
    w.simulate_keystrokes("escape");
    assert_eq!(selected(&view, w), None);
    let first = {
        tree(w);
        area(w, "tile-default/web-00000")
    };
    assert_eq!(ring(w), first);
    w.update(|w, cx| w.blur(cx));
    assert_eq!(ring(w), None);
}

#[gpui_kit::test]
fn tiles_fit_every_window_and_shorten_long_names(cx: &mut TestAppContext) {
    let (view, _, w) = open(cx);
    let mut rows = many(5);
    rows[1].name = "w".repeat(200);
    rows[1].status = "Reticulating splines for a long time".into();
    show(&view, w, listed(rows));
    for (width, height) in [(1280., 820.), (960., 640.), (800., 540.)] {
        resize(w, width, height);
        focus_list(&view, w);
        w.simulate_keystrokes("home");
        tree(w);
        let tile = area(w, "tile-default/web-00000").unwrap();
        let name = area(w, "instance-cell-1-0").unwrap();
        // The bar and the title stand above, the last line below.
        assert!(tile.top() >= area(w, "Instances").unwrap().bottom());
        assert!(name.size.width <= px(WIDTH - 16.), "{width}");
        let foot = area(w, "instances-changes").unwrap();
        assert!(foot.bottom() <= px(height) && foot.right() <= px(width));
        let page = view.read_with(w, |view, _| view.scroll.bounds());
        assert!(page.bottom() <= foot.top());
    }
}
