//! The labels of the scene with the platform's real text system and the
//! bundled fonts: they never overlap or leave the picture, and a screen reader
//! finds one image. macOS creates the text system only on the main thread, so
//! this test has its own `main`.
use gpui_kit::{
    AppContext, Bounds, Context, Font, FontWeight, IntoElement, ParentElement, Pixels, Render,
    Styled, TestAppContext, TestDispatcher, TextRun, VisualTestContext, Window, base::Root, div,
    font, px, size,
};
use workspace_ui::{
    fonts::INTERFACE,
    scene::{Agent, Instance, Kind, Scene, State},
    theme,
};

struct Page {
    instances: Vec<Instance>,
    agents: Vec<Agent>,
    past: bool,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let scene = Scene::new("scene", self.instances.clone(), self.agents.clone());
        let since = if self.past { " at 10:48" } else { "" };
        div()
            .size_full()
            .child(scene.last_known(self.past).since(since))
    }
}

/// Short, usual and the longest names, with the longest notes a list gives.
fn instances(count: usize, name: &str, note: &'static str) -> Vec<Instance> {
    (0..count)
        .map(|i| Instance {
            key: ("default".into(), format!("{i}{name}")),
            kind: Kind::Container,
            state: State::Unconfirmed,
            note: note.into(),
        })
        .collect()
}

fn agents(count: usize) -> Vec<Agent> {
    [
        ("Claude Code", "Changes"),
        ("Codex", "Look only"),
        ("Other agents", "Look only"),
    ][..count]
        .iter()
        .map(|(name, note)| Agent {
            name: (*name).into(),
            note: (*note).into(),
        })
        .collect()
}

/// The width of a name in this font.
fn shaped(w: &mut VisualTestContext, family: &'static str, name: &'static str) -> f32 {
    w.update(|window, _| {
        let run = TextRun {
            len: name.len(),
            font: Font {
                weight: FontWeight::SEMIBOLD,
                ..font(family)
            },
            color: Default::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let system = window.text_system();
        let line = system.shape_line(name.into(), px(theme::RECORD), &[run], None);
        f32::from(line.width)
    })
}

fn main() {
    let text = gpui_kit::platform::current_platform(true).text_system();
    let cx = Box::leak(Box::new(TestAppContext::build_with_text_system(
        TestDispatcher::new(0),
        None,
        text,
    )));
    cx.update(workspace_ui::initialize);
    let mut view = None;
    let (_, w) = cx.add_window_view(|w, cx| {
        let page = cx.new(|_| Page {
            instances: Vec::new(),
            agents: Vec::new(),
            past: false,
        });
        view = Some(page.clone());
        // The app's root, which sets the font.
        Root::new(page, w, cx)
    });
    let page = view.unwrap();
    w.simulate_accessibility_activation();
    let long = "x".repeat(62);
    let cases = [
        ("-web", "Running", false),
        ("-docs-site", "Stop not confirmed", false),
        (long.as_str(), "Running", true),
    ];
    let mut checked = 0;
    for width in [1060., 736., 620., 619., 576.] {
        for (name, note, past) in cases {
            for count in [0, 1, 3, 5, 6, 17] {
                for outside in 0..=3 {
                    let rows = instances(count, name, note);
                    let known = agents(outside);
                    let labels: Vec<_> = (rows.iter().map(|i| i.key.1.clone()))
                        .chain(known.iter().map(|a| a.name.to_string()))
                        .map(|name| -> &'static str { format!("label {name}").leak() })
                        .collect();
                    page.update(w, |page, cx| {
                        (page.instances, page.agents, page.past) = (rows, known, past);
                        cx.notify();
                    });
                    let height = Scene::height(width, outside);
                    w.simulate_resize(size(px(width), px(height)));
                    w.run_until_parked();
                    let tree = w.update(|w, cx| {
                        w.draw(cx).clear(cx);
                        w.debug_a11y_tree_json().expect("accessibility tree")
                    });
                    let case = format!("{count} {name:.12} and {outside} at {width}");

                    let shown: Vec<(&str, Bounds<Pixels>)> = (labels.iter())
                        .filter_map(|name| Some((*name, w.debug_bounds(name)?)))
                        .collect();
                    if width == 1060. && outside == 1 {
                        let (_, label) = shown.last().expect("Claude Code");
                        let wide = shaped(w, INTERFACE, "Claude Code");
                        let text = f32::from(label.size.width) - 20.;
                        assert!((text - wide).abs() < 1., "{case}: {text} of {wide}");
                    }
                    let expected = match width >= 620. {
                        true => count.min(5) + outside,
                        false => 0,
                    };
                    assert_eq!(shown.len(), expected, "{case}");
                    for (i, (name, a)) in shown.iter().enumerate() {
                        let inside = a.left() >= px(0.)
                            && a.top() >= px(0.)
                            && a.right() <= px(width)
                            && a.bottom() <= px(height + 0.5);
                        assert!(inside, "{case}: {name:.20} at {a:?}");
                        for (other, b) in &shown[i + 1..] {
                            assert!(!a.intersects(b), "{case}: {name:.20} covers {other:.20}");
                        }
                    }

                    let dump: serde_json::Value = serde_json::from_str(&tree).unwrap();
                    let nodes = dump["nodes"].as_object().unwrap().values();
                    let named: Vec<_> = nodes.filter(|n| n["aria"]["label"].is_string()).collect();
                    assert_eq!(named.len(), 1, "{case}: {named:?}");
                    assert_eq!(named[0]["aria"]["role"], "Image");
                    let about = named[0]["aria"]["label"].as_str().unwrap();
                    assert_eq!(about.contains(" more."), count > 5, "{about}");
                    checked += 1;
                }
            }
        }
    }
    println!("{checked} pictures: no label covers another");
}
