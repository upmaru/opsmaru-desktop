//! The drawings of the approved design, with invented instances and agents.
//! No page of the app shows them yet.
use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, Render, Window, div, prelude::*, px, rgb,
};
use workspace_ui::{
    scene::{Agent, Instance, Kind, Pose, Scene, Setup, State, Step, Tile},
    theme::{self, palette},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Show {
    Quiet,
    Working,
    Starting,
    LastKnown,
    /// So many instances.
    Count(usize),
    States,
    Setup(Step),
    Tiles,
    TilesLastKnown,
}

/// The name of each scene in the review and in the rendered files.
pub const SCENES: [(&str, Show); 16] = [
    ("Quiet", Show::Quiet),
    ("Working", Show::Working),
    ("Starting", Show::Starting),
    ("LastKnown", Show::LastKnown),
    ("NoInstances", Show::Count(0)),
    ("OneInstance", Show::Count(1)),
    ("ThreeInstances", Show::Count(3)),
    ("FiveInstances", Show::Count(5)),
    ("SixInstances", Show::Count(6)),
    ("ManyInstances", Show::Count(17)),
    ("EveryState", Show::States),
    ("Welcome", Show::Setup(Step::Welcome)),
    ("SettingUp", Show::Setup(Step::SettingUp)),
    ("Ready", Show::Setup(Step::Ready)),
    ("Tiles", Show::Tiles),
    ("TilesLastKnown", Show::TilesLastKnown),
];

fn instance(name: impl Into<String>, kind: Kind, state: State, note: &'static str) -> Instance {
    Instance {
        key: ("default".into(), name.into()),
        kind,
        state,
        note: note.into(),
    }
}

fn agent(name: &'static str, note: &'static str) -> Agent {
    Agent {
        name: name.into(),
        note: note.into(),
    }
}

fn instances(show: Show) -> Vec<Instance> {
    use Kind::*;
    let note = |live, past| match show {
        Show::LastKnown => past,
        _ => live,
    };
    let running = note("Running", "Running at 10:48");
    match show {
        Show::Count(count) => {
            let mut rows: Vec<_> = (0..count)
                .map(|i| match i % 4 {
                    2 => instance(format!("vm-{i}"), Machine, State::Running, "Running"),
                    3 => instance(format!("job-{i}"), Container, State::Stopped, "Stopped"),
                    _ => instance(format!("web-{i}"), Container, State::Running, "Running"),
                })
                .collect();
            // As with a list where most are stopped. The running ones come first.
            if count == 17 {
                for row in rows.iter_mut().take(14) {
                    row.state = State::Stopped;
                    row.note = "Stopped".into();
                }
            }
            rows
        }
        Show::States => vec![
            instance("api", Machine, State::Working, "In use"),
            instance("cache", Container, State::Stopped, "Stopped"),
            instance("build", Machine, State::Creating, "Being created"),
            instance("docs", Machine, State::Unconfirmed, "Stop not confirmed"),
            instance("legacy", Container, State::Other, "Frozen"),
        ],
        _ => {
            let web = match show {
                Show::Quiet => (State::Running, "Running"),
                _ => (State::Working, note("In use", "Running at 10:48")),
            };
            let docs = match show {
                Show::Quiet => (State::Running, "Running"),
                _ => (
                    State::Unconfirmed,
                    note("Stop not confirmed", "Running at 10:48"),
                ),
            };
            vec![
                instance("web-build", Container, web.0, web.1),
                instance("postgres", Container, State::Running, running),
                instance("dev-box", Machine, State::Running, running),
                instance("docs-site", Container, docs.0, docs.1),
            ]
        }
    }
}

fn agents(show: Show) -> Vec<Agent> {
    let known = [
        agent("Claude Code", "Changes"),
        agent("Codex", "Look only"),
        agent("Other agents", "Look only"),
    ];
    let count = match show {
        Show::Count(0) => 0,
        Show::Count(1) => 1,
        Show::Count(17) | Show::States => 3,
        _ => 2,
    };
    known.into_iter().take(count).collect()
}

const TILES: [(Kind, State, &str); 11] = [
    (Kind::Container, State::Running, "Running"),
    (Kind::Container, State::Working, "Working"),
    (Kind::Container, State::Stopped, "Stopped"),
    (Kind::Container, State::Creating, "Being created"),
    (Kind::Container, State::Unconfirmed, "Not confirmed"),
    (Kind::Machine, State::Running, "Running"),
    (Kind::Machine, State::Working, "Working"),
    (Kind::Machine, State::Stopped, "Stopped"),
    (Kind::Machine, State::Creating, "Being created"),
    (Kind::Machine, State::Unconfirmed, "Not confirmed"),
    (Kind::Other, State::Running, "Unknown type"),
];

fn tiles(past: bool) -> AnyElement {
    let tile = |(kind, state, note): (Kind, State, &'static str)| {
        div()
            .flex()
            .flex_col()
            .items_center()
            .child(Tile::new(kind, state).last_known(past))
            .child(note)
    };
    div()
        .flex()
        .flex_wrap()
        .gap(px(theme::GAP))
        .children(TILES.map(tile))
        .into_any_element()
}

/// How many agents a scene shows, which its height depends on.
pub fn agent_count(show: Show) -> usize {
    agents(show).len()
}

/// The picture alone. A scene fills its parent.
pub fn picture(show: Show) -> AnyElement {
    let pose = match show {
        Show::Starting => Pose::Think,
        Show::LastKnown => Pose::Rest,
        _ => Pose::Awake,
    };
    match show {
        Show::Setup(step) => Setup::new("artwork", step).into_any_element(),
        Show::Tiles => tiles(false),
        Show::TilesLastKnown => tiles(true),
        _ => Scene::new("artwork", instances(show), agents(show))
            .pose(pose)
            .last_known(show == Show::LastKnown)
            .into_any_element(),
    }
}

/// The same facts as text, as a page would give them.
fn facts(show: Show, cx: &App) -> Option<impl IntoElement> {
    if matches!(show, Show::Setup(_) | Show::Tiles | Show::TilesLastKnown) {
        return None;
    }
    let instances = instances(show)
        .into_iter()
        .map(|i| (i.key.1.into(), i.note));
    let rows = instances.chain(agents(show).into_iter().map(|a| (a.name, a.note)));
    let list = div()
        .id("artwork-facts")
        .flex()
        .flex_wrap()
        .gap_x(px(theme::GUTTER))
        .max_h(px(64.))
        .overflow_y_scroll()
        .text_size(px(theme::SMALL))
        .text_color(rgb(palette(cx).secondary))
        .children(rows.map(|(name, note)| {
            let name = div().font_weight(FontWeight::SEMIBOLD).child(name);
            div().flex().gap_1().child(name).child(note)
        }));
    Some(list)
}

pub struct Artwork(usize);

impl Artwork {
    pub fn new() -> Self {
        Self(0)
    }

    pub fn scene(&self) -> &'static str {
        SCENES[self.0].0
    }

    pub fn next(&mut self, cx: &mut Context<Self>) {
        self.0 = (self.0 + 1) % SCENES.len();
        cx.notify();
    }
}

impl Render for Artwork {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let show = SCENES[self.0].1;
        // Give a scene the height it can use, as a page would.
        let height = match show {
            Show::Setup(_) => Setup::SIZE[1],
            Show::Tiles | Show::TilesLastKnown => f32::MAX,
            _ => {
                let width = f32::from(window.viewport_size().width) - 2. * theme::GUTTER;
                Scene::height(width, agent_count(show))
            }
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .p(px(theme::GUTTER))
            .gap(px(theme::GAP))
            .bg(rgb(palette(cx).canvas))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .max_h(px(height))
                    .child(picture(show)),
            )
            .children(facts(show, cx))
    }
}
