use super::{
    images::{FILES, decode, held, place},
    parts::{AGENTS, Part, Sheet},
    plan::Plan,
    view::{BALL, LABEL, NAMES, SMALLEST_ORB, fit, fit_beside},
    *,
};
use gpui_kit::{
    Bounds, Context, IntoElement, ParentElement, Render, Styled, SvgRenderer, TestAppContext,
    Window, component::ThemeMode, div, point, px, size,
};
use std::{sync::Arc, time::Duration};

const KINDS: [Kind; 3] = [Kind::Container, Kind::Machine, Kind::Other];
const STATES: [State; 6] = [
    State::Running,
    State::Working,
    State::Stopped,
    State::Creating,
    State::Unconfirmed,
    State::Other,
];

fn instance(project: &str, name: &str, state: State) -> Instance {
    Instance {
        key: (project.into(), name.into()),
        kind: Kind::Container,
        state,
        note: format!("{state:?}").into(),
    }
}

fn many(count: usize) -> Vec<Instance> {
    (0..count)
        .map(|i| instance("default", &format!("web-{i}"), State::Running))
        .collect()
}

fn agents(count: usize) -> Vec<Agent> {
    ["Claude Code", "Codex", "Other agents"][..count]
        .iter()
        .map(|name| Agent {
            name: (*name).into(),
            note: "Look only".into(),
        })
        .collect()
}

fn names(places: &Places, instances: &[Instance]) -> Vec<(Slot, String)> {
    let mut taken: Vec<_> = (places.taken(instances).iter())
        .map(|(slot, i)| (*slot, format!("{}/{}", i.key.0, i.key.1)))
        .collect();
    taken.sort_by_key(|(_, name)| name.clone());
    taken
}

#[test]
fn running_instances_get_the_first_places() {
    let mut rows = many(17);
    for row in &mut rows[..14] {
        row.state = State::Stopped;
    }
    let mut places = Places::default();
    places.update(&rows);
    let shown: Vec<_> = (names(&places, &rows).into_iter())
        .map(|(_, name)| name)
        .collect();
    assert_eq!(
        shown,
        [
            "default/web-0",
            "default/web-1",
            "default/web-14",
            "default/web-15",
            "default/web-16"
        ]
    );
}

#[test]
fn an_instance_keeps_its_place_until_it_is_gone() {
    let mut rows = many(5);
    rows.push(instance("lab", "web-1", State::Running));
    let mut places = Places::default();
    places.update(&rows);
    let before = names(&places, &rows);
    assert_eq!(before.len(), 5);
    assert!(before.iter().all(|(_, name)| name != "lab/web-1"));

    let first = |slot, name: &str| assert!(before.contains(&(slot, format!("default/{name}"))));
    first(Slot::Left, "web-0");
    first(Slot::FrontRight, "web-4");

    // Neither another state nor another order moves anything.
    rows[0].state = State::Stopped;
    rows.reverse();
    places.update(&rows);
    assert_eq!(names(&places, &rows), before);

    // The same name in another project is another instance.
    let gone = rows.iter().position(|i| i.key.0 == "default").unwrap();
    let removed = rows.remove(gone);
    let free = before
        .iter()
        .find(|(_, name)| *name == format!("default/{}", removed.key.1))
        .unwrap();
    places.update(&rows);
    let after = names(&places, &rows);
    assert!(after.contains(&(free.0, "lab/web-1".into())));
    assert_eq!(after.iter().filter(|p| before.contains(p)).count(), 4);

    // A list that has not caught up shows no other instance in its place.
    assert!(places.taken(&[]).is_empty());
}

#[test]
fn every_drawing_of_every_plan_is_in_its_file() {
    let mut plans: Vec<Plan> = [Step::Welcome, Step::SettingUp, Step::Ready]
        .map(Plan::setup)
        .into();
    for past in [false, true] {
        for kind in KINDS {
            for state in STATES {
                plans.push(Plan::tile(kind, state, past));
                let taken = Slot::ALL.map(|slot| (slot, kind, state));
                for pose in Pose::ALL {
                    plans.extend((0..=4).map(|n| Plan::scene(&taken, n, pose, past)));
                }
            }
        }
    }
    for plan in &plans {
        for placed in &plan.0 {
            assert!(place(placed.sheet, placed.part).is_some(), "{placed:?}");
        }
    }
}

#[test]
fn a_scene_draws_only_what_it_was_given() {
    let empty = Plan::scene(&[], 0, Pose::Awake, false);
    let objects = |plan: &Plan| {
        let object = |part| matches!(part, Part::Instance(..) | Part::Laptop | Part::Plinth);
        plan.0.iter().filter(|p| object(p.part)).count()
    };
    assert_eq!(objects(&empty), 0);
    // An unknown type or state gets an empty place, and no guess.
    for (kind, state) in [(Kind::Other, State::Running), (Kind::Machine, State::Other)] {
        let plan = Plan::scene(&[(Slot::Right, kind, state)], 0, Pose::Awake, false);
        assert_eq!(objects(&plan), 1);
    }
    let plan = Plan::scene(&[], 9, Pose::Awake, false);
    assert_eq!(objects(&plan), 2 * AGENTS.len());

    // What was last known is gray, and the orb rests.
    let taken = Slot::ALL.map(|slot| (slot, Kind::Container, State::Working));
    let past = Plan::scene(&taken, 3, Pose::Think, true);
    assert_eq!(past.sheets(), [Sheet::Past]);
    assert!(past.0.iter().any(|p| p.part == Part::Orb(Pose::Rest)));
}

#[test]
fn only_the_near_place_covers_the_orb() {
    let taken = Slot::ALL.map(|slot| (slot, Kind::Machine, State::Running));
    let plan = Plan::scene(&taken, 0, Pose::Awake, false);
    let orb = plan.0.iter().position(|p| matches!(p.part, Part::Orb(_)));
    let after: Vec<_> = plan.0[orb.unwrap()..]
        .iter()
        .filter(|p| matches!(p.part, Part::Instance(..)))
        .collect();
    let [x, y] = Slot::FrontRight.at();
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].at, parts::project(x, y, 0.));
}

#[test]
fn a_picture_that_is_damaged_or_has_another_size_is_not_drawn() {
    let renderer = SvgRenderer::new(Arc::new(crate::assets::Source));
    let bytes = |name: &str| FILES.iter().find(|(n, _)| *n == name).unwrap().1;
    for sheet in Sheet::ALL {
        for dark in [false, true] {
            let file = bytes(sheet.file(dark));
            assert!(decode(sheet, file, renderer.clone()).is_some(), "{sheet:?}");
        }
    }
    let ring = bytes(Sheet::Ring.file(false));
    assert!(decode(Sheet::Setup, ring, renderer.clone()).is_none());
    assert!(decode(Sheet::Ring, &ring[..ring.len() / 2], renderer.clone()).is_none());
    assert!(decode(Sheet::Ring, b"not a picture", renderer.clone()).is_none());
    assert!(decode(Sheet::Ring, b"", renderer).is_none());
}

#[test]
fn a_scene_fits_and_its_orb_stays_large_enough() {
    for agents in 0..=3 {
        for width in (480..=1400).step_by(20).map(|w| w as f32) {
            let height = Scene::height(width, agents);
            let bounds = Bounds::new(point(px(0.), px(0.)), size(px(width), px(height)));
            let fit = fit(bounds, agents);
            let plan = Plan::scene(&[], agents, Pose::Awake, false);
            for placed in &plan.0 {
                // Shadows fade out beyond the edge, and roads are inside.
                let ([left, top, right, bottom], solid) = match placed.part {
                    Part::RingBack | Part::RingFront | Part::Gate | Part::Laptop => {
                        let [x, y, w, h] = placed.part.area().map(|v| v as f32);
                        ([x, y, x + w, y + h], true)
                    }
                    _ => ([0.; 4], false),
                };
                if !solid {
                    continue;
                }
                let x = f32::from(fit.origin.x) + placed.at[0] * fit.scale;
                let y = f32::from(fit.origin.y) + placed.at[1] * fit.scale;
                let inside = x + left * fit.scale >= -0.5
                    && y + top * fit.scale >= -0.5
                    && x + right * fit.scale <= width + 0.5
                    && y + bottom * fit.scale <= height + 0.5;
                assert!(inside, "{:?} at {width} with {agents}", placed.part);
            }
            assert!(fit.scale <= 1.);
            // Below this the page uses the flat mark. No window is that small.
            if width >= 560. {
                assert!(BALL * fit.scale >= 0.8 * SMALLEST_ORB, "{width}");
            }
        }
    }
    let label = Scene::height(NAMES, 3) - Scene::height(NAMES - 1., 3);
    assert!(
        label > 0. && label < LABEL,
        "room for names only with names"
    );
}

/// The ring stands where the approved design has it, whoever is outside.
#[test]
fn beside_a_title_the_ring_has_one_place() {
    let origin = point(px(224.), px(50.));
    for (width, x) in [(1000., 600.), (1010., 610.), (1020., 620.), (1060., 620.)] {
        let fit = fit_beside(Bounds::new(origin, size(px(width), px(552.))));
        assert_eq!((fit.scale, fit.origin.x), (1., origin.x + px(x)), "{width}");
        // 282 from the top of the window, with the bar and the lift.
        assert_eq!(fit.origin.y, px(282.));
    }
    let two = Scene::height_beside(2);
    assert_eq!(two, 552.);
    assert_eq!([0, 1].map(Scene::height_beside), [two; 2]);
    assert!(Scene::height_beside(3) > two);
}

#[test]
fn the_description_has_every_fact_of_the_picture() {
    let mut rows = many(7);
    rows[1].state = State::Stopped;
    rows[1].note = "Stopped".into();
    let text = Scene::new("scene", rows, agents(1)).describe();
    let start = "Picture of 7 instances and 1 agent with access. ";
    let end = " 2 more. Claude Code: Look only.";
    let shown = text.strip_prefix(start).and_then(|t| t.strip_suffix(end));
    let mut shown: Vec<_> = shown.expect(&text).split_inclusive('.').collect();
    shown.sort_by_key(|fact| fact.trim());
    let expected = ["0", "2", "3", "4", "5"].map(|n| format!("web-{n}: Running."));
    assert!(shown.iter().map(|f| f.trim()).eq(expected), "{text}");
    let partial = Scene::new("scene", many(6), Vec::new()).partial(true);
    let text = partial.describe();
    assert!(text.starts_with("Picture of at least 6 instances and no agents with access."));
    assert!(text.ends_with("At least 1 more."), "{text}");
    let past = Scene::new("scene", Vec::new(), Vec::new()).last_known(true);
    assert_eq!(
        past.describe(),
        "Last known picture of no instances and no agents with access."
    );
    // Other people's input cannot hide or reorder text.
    let odd = instance("default", "a\u{202e}b\u{200b}", State::Running);
    let text = Scene::new("scene", vec![odd], Vec::new()).describe();
    assert!(text.contains(" ab: Running."), "{text}");
}

struct Page {
    scene: bool,
    drawn: usize,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.drawn += 1;
        let scene = || Scene::new("scene", many(6), agents(2)).pose(Pose::Awake);
        div()
            .w(px(1060.))
            .h(px(590.))
            .children(self.scene.then(scene))
    }
}

#[gpui_kit::test]
fn it_keeps_only_the_files_of_the_theme_and_never_moves(cx: &mut TestAppContext) {
    cx.update(crate::initialize);
    let (page, cx) = cx.add_window_view(|_, _| Page {
        scene: true,
        drawn: 0,
    });
    let set = |mode, cx: &mut gpui_kit::VisualTestContext| {
        cx.update(|window, cx| {
            gpui_kit::component::Theme::change(mode, Some(window), cx);
            window.refresh();
        });
        cx.run_until_parked();
        cx.update(|_, cx| held(cx))
    };
    let light = set(ThemeMode::Light, cx);
    let orb = "pictures/orb.png";
    assert_eq!(
        light,
        [orb, "pictures/parts-light.png", "pictures/ring-light.png"]
    );
    assert_eq!(
        set(ThemeMode::Dark, cx),
        [orb, "pictures/parts-dark.png", "pictures/ring-dark.png"]
    );
    assert_eq!(set(ThemeMode::Light, cx), light);

    let drawn = page.read_with(cx, |page, _| page.drawn);
    cx.executor().advance_clock(Duration::from_secs(600));
    cx.run_until_parked();
    assert_eq!(page.read_with(cx, |page, _| page.drawn), drawn);
}
