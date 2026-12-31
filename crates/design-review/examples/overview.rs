//! Opt-in, offline rendering through GPUI's platform renderer. No screen capture.
#[path = "../src/actions.rs"]
#[allow(dead_code)] // The rehearsal itself needs the review.
mod actions;
#[path = "../src/agents.rs"]
mod agents;
#[path = "../src/creation.rs"]
#[allow(dead_code)] // The rehearsal itself needs the review.
mod creation;
#[path = "../src/omacus.rs"]
mod omacus;
#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/setup.rs"]
mod setup;
#[path = "../src/shell.rs"]
mod shell;

use gpui_kit::{
    AnyWindowHandle, Context, Entity, HeadlessAppContext, IntoElement, KeyUpEvent, Keystroke,
    MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput, PlatformTextSystem, Render, Window,
    div, prelude::*, px, rgb, size,
};
use observation::{
    Event, Health, InstanceState, Instances, Observation, PROTOCOL, Product, Snapshot, Update,
};
use std::{
    future::ready,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};
use workspace_ui::{
    Choice, Desktop, Installation, Location, Registration, WindowLayout, Workspace, project_card,
    theme,
};

struct Preview(Entity<Desktop<Workspace>>, Product);

impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette(cx);
        let label = div().absolute();
        let label = match self.1 {
            // Beside the place of the window buttons, which are not drawn here.
            Product::Macus => label.left(px(96.)).top(px(18.)),
            // Before the selector, where the header of Now is empty at every
            // width.
            Product::Omacus => label.right(px(296.)).top(px(18.)),
        };
        div().size_full().relative().child(self.0.clone()).child(
            label
                .text_size(px(12.))
                .text_color(rgb(p.text))
                .child("SAMPLE DATA"),
        )
    }
}

/// The state before the first response, which no review scenario shows.
fn connecting() -> Update {
    let mut observation = Observation::new(Product::Macus, "Sample installation");
    observation.begin();
    Update {
        observation,
        detail: String::new(),
        restricted: false,
        access: None,
        instances: None,
        opened: None,
    }
}

/// The keys that reach each frame from the one before it. The first project is
/// `default`.
const FRAMES: [(&str, &str); 3] = [
    ("now", ""),
    ("project", "down down down enter"),
    ("history", "home down down enter"),
];

/// The project with the longest name, above that of Docker, two agents and
/// This Mac.
const LONGEST: (&str, &str) = ("longest", "end up up up up enter");

/// Names far longer than any page can show on one line, which must wrap or
/// shorten without covering their neighbors.
fn long_names() -> Update {
    let mut observation = Observation::new(
        Product::Macus,
        "Sample installation for the workshop on the second floor ".repeat(3),
    );
    let generation = observation.begin();
    observation.apply(
        &generation,
        Event::Authenticated(Snapshot {
            principal: "sample-owner".into(),
            target: "sample-host-with-a-long-name-".repeat(6) + "07",
            protocol: PROTOCOL,
            health: Health::Ready,
            access_history: true,
        }),
    );
    let mut rows = sample::instance_rows();
    for row in &mut rows[..2] {
        row.project = "sample-project-with-a-long-name-".repeat(6)[..63].into();
        row.name = "sample-instance-with-a-long-name-".repeat(6);
        row.kind = "sample-type-with-a-long-name-".repeat(6);
        row.status = "Sample status with a long name ".repeat(6);
        row.image = Some("Sample image with a long name ".repeat(6));
    }
    Update {
        observation,
        detail: String::new(),
        restricted: false,
        access: None,
        instances: Some(Instances {
            state: InstanceState::Current,
            rows: rows.into_iter().map(Arc::new).collect(),
            more: false,
            making: None,
        }),
        opened: None,
    }
}

/// Where the app runs, which Now warns about. The check runs only when asked.
fn installation() -> Installation {
    Installation {
        location: Location::OutsideApplications,
        inspect: Some(Rc::new(|| Box::pin(ready(Registration::None)))),
    }
}

/// The Tab stops of each page, in order. A new control in a title bar needs its
/// name here, and every scene still reaches the control that it means.
const NOW: &[&str] = &["sidebar", "Create instance", "Find", "instances", "agents"];
/// The list, and the details beside it once an instance is selected.
const PROJECT: &[&str] = &[
    "sidebar",
    "Create instance",
    "Icons",
    "List",
    "Find",
    "instances",
    "Terminal",
    "Open",
    "Start or Restart",
    "Stop",
];
/// The process table comes after the agents, if the instance has any.
const INSTANCE: &[&str] = &[
    "Back",
    "tabs",
    "Start or Restart",
    "Stop",
    "Find",
    "first list",
];

/// One headless window with the workspace.
struct Stage {
    app: HeadlessAppContext,
    window: AnyWindowHandle,
    workspace: Entity<Workspace>,
    desktop: Entity<Desktop<Workspace>>,
}

impl Stage {
    fn open(
        text: Arc<dyn PlatformTextSystem>,
        (width, height): (u32, u32),
        first: Update,
        installation: Option<Installation>,
    ) -> Self {
        let mut app = HeadlessAppContext::with_platform(
            text,
            Arc::new(workspace_ui::assets::Source),
            gpui_kit::platform::current_headless_renderer,
        );
        app.update(|cx| {
            workspace_ui::initialize(cx);
            // The clock stands still here, and a dialog would never fade in.
            cx.set_reduce_motion(true);
        });
        let mut views = None;
        let product = first.observation.product();
        let window = app
            .open_window(size(px(width as f32), px(height as f32)), |window, cx| {
                let workspace = cx.new(|cx| {
                    let mut view = Workspace::new(first.observation.clone(), window, cx);
                    view.bind(window, cx, |_, _| {});
                    view.offer_instances(|| {}, |_| {}, cx);
                    // One confirmation at a time, and always the first.
                    view.offer_actions(|_, _| 1, |_| {}, || {}, cx);
                    let forms = std::cell::Cell::new(0);
                    let open = move || {
                        forms.set(forms.get() + 1);
                        forms.get()
                    };
                    view.offer_creation(open, || {}, || {}, |_, _| {}, cx);
                    // The tabs. `shells` shows the second one.
                    view.offer_shell(|_, _, _| None, cx);
                    view.use_clock(sample::clock);
                    if let Some(installation) = installation {
                        view.present(installation, cx);
                    }
                    if product == Product::Macus {
                        view.offer_try_again(|| {}, cx);
                        view.offer_agents(agents::host(agents::Scene::Both), window, cx);
                    }
                    view.receive(first, cx);
                    view
                });
                let desktop =
                    cx.new(|cx| Desktop::new(workspace.clone(), WindowLayout::Sidebar, window, cx));
                views = Some((workspace, desktop.clone()));
                let preview = cx.new(|_| Preview(desktop, product));
                cx.new(|cx| gpui_kit::base::Root::new(preview, window, cx))
            })
            .expect("Headless window")
            .into();
        let (workspace, desktop) = views.unwrap();
        let mut stage = Self {
            app,
            window,
            workspace,
            desktop,
        };
        // Which agents have access is known only after this.
        stage.press("");
        stage
    }

    /// Lay out the page before each key, because scrolling needs its height.
    fn press(&mut self, keys: &'static str) {
        let keys = keys
            .split_whitespace()
            .map(|key| Some(Keystroke::parse(key).expect("Known key")));
        for key in keys.chain([None]) {
            self.app
                .update_window(self.window, |_, w, cx| {
                    w.draw(cx).clear(cx);
                    if let Some(keystroke) = key {
                        w.dispatch_keystroke(keystroke.clone(), cx);
                        // A button acts when the key is released.
                        let up = KeyUpEvent { keystroke };
                        w.dispatch_event(PlatformInput::KeyUp(up), cx);
                    }
                })
                .unwrap();
            self.app.run_until_parked();
        }
    }

    /// Go with Tab from one stop of a page to another, in either direction.
    fn reach(&mut self, stops: &[&str], from: &str, to: &str) {
        let place = |name: &str| {
            let found = stops.iter().position(|stop| *stop == name);
            found.unwrap_or_else(|| panic!("No Tab stop {name}"))
        };
        let (from, to) = (place(from), place(to));
        let key = if from < to { "tab" } else { "shift-tab" };
        for _ in 0..from.abs_diff(to) {
            self.press(key);
        }
    }

    /// One press of the pointer, at this place in the window.
    fn click(&mut self, x: f32, y: f32) {
        let (position, button) = (gpui_kit::point(px(x), px(y)), MouseButton::Left);
        self.press("");
        self.app
            .update_window(self.window, |_, w, cx| {
                let down = MouseDownEvent {
                    position,
                    button,
                    click_count: 1,
                    ..Default::default()
                };
                w.dispatch_event(PlatformInput::MouseDown(down), cx);
                let up = MouseUpEvent {
                    position,
                    button,
                    click_count: 1,
                    ..Default::default()
                };
                w.dispatch_event(PlatformInput::MouseUp(up), cx);
            })
            .unwrap();
        self.press("");
    }

    /// From Now to the page of a project of `sample::instance_rows`, with the
    /// focus on its tiles.
    fn project(&mut self, name: &str) {
        self.press(match name {
            "default" => "down down down enter",
            "sample-project" => "down down down down enter",
            // That of Docker is the last one.
            _ => "down down down down down enter",
        });
        // Only `default` can get a new instance.
        let can = |stop: &&str| name == "default" || *stop != "Create instance";
        let stops: Vec<_> = PROJECT.iter().copied().filter(can).collect();
        self.reach(&stops, "sidebar", "instances");
    }

    /// The same, then its instance in this row of the whole list.
    fn instance(&mut self, rows: &[observation::Instance], row: usize) {
        let project = &rows[row].project;
        self.project(project);
        let first = rows.iter().position(|row| row.project == *project);
        self.press("home");
        for _ in first.unwrap()..row {
            self.press("right");
        }
    }

    fn activate(&mut self) {
        self.app
            .update_window(self.window, |_, w, _| w.activate_window())
            .unwrap();
        self.app.run_until_parked();
    }

    fn receive(&mut self, update: Update) {
        let workspace = &self.workspace;
        self.app
            .update(|cx| workspace.update(cx, |view, cx| view.receive(update, cx)));
    }

    fn create(&mut self, state: observation::Creations) {
        let workspace = &self.workspace;
        self.app
            .update_window(self.window, |_, w, cx| {
                workspace.update(cx, |view, cx| view.receive_creations(state, w, cx))
            })
            .unwrap();
    }

    fn act(&mut self, actions: observation::Actions) {
        let workspace = &self.workspace;
        self.app
            .update_window(self.window, |_, w, cx| {
                workspace.update(cx, |view, cx| view.receive_actions(actions, w, cx))
            })
            .unwrap();
    }

    /// Both appearances of what the window shows now.
    fn save(&mut self, out: &Path, name: &str) {
        for (label, choice) in [("light", Choice::Light), ("dark", Choice::Dark)] {
            let desktop = &self.desktop;
            self.app
                .update_window(self.window, |_, w, cx| {
                    desktop.update(cx, |d, cx| d.choose(choice, w, cx))
                })
                .unwrap();
            self.app.run_until_parked();
            self.app
                .update_window(self.window, |_, w, cx| w.draw(cx).clear(cx))
                .unwrap();
            self.app
                .capture_screenshot(self.window)
                .expect("GPUI renderer")
                .save(out.join(format!("{name}-{label}.png")))
                .expect("Write synthetic frame");
        }
    }
}

/// The smallest window, the default one, and the size of the approved design.
const SIZES: [(u32, u32); 3] = [(800, 540), (960, 640), (1280, 820)];

/// The small panel on Now, from the picture and from both lists. The first is
/// the one of the approved design.
fn looks(out: &Path, text: &Arc<dyn PlatformTextSystem>) {
    use sample::Scenario::{Healthy, Interrupted};
    // The instance at the left of the ring, in each size.
    let left = [(367., 262.), (407., 309.), (555., 230.)];
    for ((width, height), (x, y)) in SIZES.into_iter().zip(left) {
        let open = |update| Stage::open(text.clone(), (width, height), update, None);
        let mut stage = open(sample::sample(Healthy));
        stage.click(x, y);
        stage.save(out, &format!("Look-picture-{width}"));
        for (name, list, keys) in [
            ("instance", "instances", "enter"),
            ("agent", "agents", "enter"),
            // Where the button of the instance leads.
            ("project", "instances", "enter enter"),
        ] {
            let mut stage = open(sample::sample(Healthy));
            // GPUI reports a change of focus only in an active window.
            stage.activate();
            stage.reach(NOW, "sidebar", list);
            stage.press(keys);
            stage.press("");
            stage.save(out, &format!("Look-{name}-{width}"));
        }
        let mut stage = open(sample::sample(Healthy));
        stage.receive(sample::sample(Interrupted));
        stage.click(x, y + if width == 1280 { 0. } else { 44. });
        stage.save(out, &format!("Look-lost-{width}"));
        let mut stage = open(long_names());
        stage.activate();
        stage.reach(NOW, "sidebar", "instances");
        stage.press("enter");
        stage.press("");
        stage.save(out, &format!("Look-long-{width}"));
    }
}

/// Open an instance as the owner does, by keyboard, and show each scene. The
/// container and the virtual machine also show the details of a process.
fn instances(out: &Path, text: &Arc<dyn PlatformTextSystem>) {
    use sample::{SCENES, Scenario, Scene};
    let rows = sample::instance_rows();
    let find = |name: &str| {
        let found = |row: &observation::Instance| row.project == "default" && row.name == name;
        rows.iter().position(found).unwrap()
    };
    let (web, vm) = (find("sample-web"), find("sample-vm"));
    let update = |opened| Update {
        opened,
        ..sample::sample(Scenario::Healthy)
    };
    for (width, height) in SIZES {
        let open = |row: usize| {
            let first = update(None);
            let mut stage = Stage::open(text.clone(), (width, height), first, None);
            stage.press("");
            stage.instance(&rows, row);
            stage
        };
        let mut stage = open(web);
        stage.save(out, &format!("Instance-selected-{width}"));
        // The same one in the list, and back.
        stage.reach(PROJECT, "instances", "List");
        stage.press("enter");
        stage.save(out, &format!("Instance-listed-{width}"));
        stage.reach(PROJECT, "List", "Icons");
        stage.press("enter");
        stage.reach(PROJECT, "Icons", "instances");
        stage.press("enter");
        let key = rows[web].key();
        // Only a virtual machine has an agent, so that scene comes later.
        let container = |scene: &(_, Scene)| scene.1 != Scene::AgentSilent;
        for (name, scene) in SCENES.into_iter().filter(container) {
            stage.receive(update(Some(sample::opened(scene, &key))));
            stage.press("");
            stage.save(out, &format!("Instance-{name}-{width}"));
        }
        stage.receive(update(Some(sample::opened(Scene::Live, &key))));
        // The process with the longest command line.
        stage.reach(INSTANCE, "Back", "first list");
        stage.press("down down down down down down down");
        stage.save(out, &format!("Instance-details-{width}"));
        stage.press("tab enter");
        stage.save(out, &format!("Instance-values-{width}"));

        // The last agent by keyboard, then its process in the tree.
        let mut stage = open(web);
        stage.press("enter");
        stage.receive(update(Some(sample::opened(Scene::Agents, &key))));
        // GPUI reports a change of focus, which scrolls the page, only in an
        // active window.
        stage.activate();
        stage.reach(INSTANCE, "Back", "first list");
        stage.press("down down");
        stage.save(out, &format!("Instance-agent-selected-{width}"));
        stage.press("end");
        stage.save(out, &format!("Instance-agent-last-{width}"));
        stage.press("up up up enter");
        stage.save(out, &format!("Instance-agent-process-{width}"));

        let mut stage = open(vm);
        stage.press("enter");
        for (name, scene) in [
            ("VirtualMachine", Scene::Live),
            ("AgentSilent", Scene::AgentSilent),
        ] {
            stage.receive(update(Some(sample::opened(scene, &rows[vm].key()))));
            stage.press("");
            stage.save(out, &format!("Instance-{name}-{width}"));
        }

        // Every name and value is far too long.
        let list = long_names();
        let rows: Vec<_> = (list.instances.iter())
            .flat_map(|list| list.rows.iter().map(|row| (**row).clone()))
            .collect();
        let mut stage = Stage::open(text.clone(), (width, height), list, None);
        stage.press("");
        stage.instance(&rows, 0);
        stage.press("enter");
        let key = rows[0].key();
        stage.receive(Update {
            opened: Some(sample::opened_among(rows, Scene::Agents, &key, None)),
            ..long_names()
        });
        stage.press("");
        stage.save(out, &format!("Instance-long-names-{width}"));
    }
}

/// The details beside the tiles in each state, and beside the list.
fn panel_frames(out: &Path, text: &Arc<dyn PlatformTextSystem>) {
    use observation::{Action, Actions, Ask, AskState, Run};
    use sample::{Scenario, Scene};
    let rows = sample::instance_rows();
    let find = |name: &str| {
        let found = |row: &observation::Instance| row.project == "default" && row.name == name;
        rows.iter().position(found).unwrap()
    };
    let web = find("sample-web");
    let (vm, build) = (find("sample-vm"), find("sample-build"));
    let update = |opened| Update {
        opened,
        ..sample::sample(Scenario::Healthy)
    };
    for (width, height) in SIZES {
        // Selected by keyboard, with this reading.
        let open = |row: usize, scene| {
            let mut stage = Stage::open(text.clone(), (width, height), update(None), None);
            stage.press("");
            stage.instance(&rows, row);
            let mut update = update(Some(sample::opened(scene, &rows[row].key())));
            if scene == Scene::Gone {
                let list = update.instances.as_mut().unwrap();
                let left = list.rows.iter().filter(|r| r.key() != rows[row].key());
                list.rows = left.cloned().collect();
            }
            stage.receive(update);
            stage.press("");
            stage
        };
        let save = |stage: &mut Stage, name: &str| {
            stage.press("");
            stage.save(out, &format!("Panel-{name}-{width}"));
        };
        for (name, row, scene) in [
            ("waiting", web, Scene::Waiting),
            ("container", web, Scene::Live),
            ("machine", vm, Scene::Agents),
            ("stopped", build, Scene::NotRunning),
            ("not-current", web, Scene::Interrupted),
            ("silent", vm, Scene::AgentSilent),
            ("gone", web, Scene::Gone),
        ] {
            save(&mut open(row, scene), name);
        }

        let mut stage = open(web, Scene::Live);
        let mut lost = update(Some(sample::opened(Scene::Interrupted, &rows[web].key())));
        let list = lost.instances.as_mut().unwrap();
        list.state = InstanceState::NotCurrent(observation::Outdated::Interrupted);
        stage.receive(lost);
        save(&mut stage, "list-not-current");

        let subject = || actions::subject(&rows[web]).ok().unwrap();
        let run = |outcome| Actions {
            ask: None,
            run: Some(Run {
                key: rows[web].key(),
                action: Action::Stop,
                subject: subject(),
                left: false,
                elsewhere: false,
                outcome,
            }),
        };
        let mut stage = open(web, Scene::Live);
        stage.reach(PROJECT, "instances", "Stop");
        stage.press("enter");
        stage.act(Actions {
            ask: Some(Ask {
                id: 1,
                key: rows[web].key(),
                action: Action::Stop,
                state: AskState::Ready(subject()),
                subject: None,
            }),
            run: None,
        });
        save(&mut stage, "confirmation");
        let mut stage = open(web, Scene::Live);
        stage.act(run(None));
        save(&mut stage, "under-way");
        for name in ["Failed", "OutOfTime"] {
            stage.act(run(Some(actions::result(name))));
            save(&mut stage, name);
        }

        let mut stage = open(web, Scene::Live);
        stage.reach(PROJECT, "instances", "List");
        stage.press("enter");
        save(&mut stage, "beside-list");
    }
}

/// The buttons and reasons, each confirmation, an action under way and each
/// result.
fn action_frames(out: &Path, text: &Arc<dyn PlatformTextSystem>) {
    use observation::{Action, Actions, Ask, AskState, Blocked, Outcome, Outdated, Run};
    use sample::{Scenario, Scene};
    let rows = sample::instance_rows();
    let find = |project: &str, name: &str| {
        let found = |row: &observation::Instance| row.project == project && row.name == name;
        rows.iter().position(found).unwrap()
    };
    let web = find("default", "sample-web");
    let build = find("default", "sample-build");
    let desktop = find("sample-project", "sample-desktop");
    let update = |opened| Update {
        opened,
        ..sample::sample(Scenario::Healthy)
    };
    // The list and the open instance agree on its status.
    let with = |row: usize, status: &str, current: bool| {
        let opened = sample::opened_as(Scene::Live, &rows[row].key(), Some(status));
        let mut update = update(Some(opened));
        if !current {
            let list = update.instances.as_mut().unwrap();
            list.state = InstanceState::NotCurrent(Outdated::Interrupted);
        }
        update
    };
    let ask = |row: usize, action, state| Actions {
        ask: Some(Ask {
            id: 1,
            key: rows[row].key(),
            action,
            state,
            subject: None,
        }),
        run: None,
    };
    let run = |row: usize, action, outcome| Actions {
        ask: None,
        run: Some(Run {
            key: rows[row].key(),
            action,
            subject: actions::subject(&rows[web]).ok().unwrap(),
            left: false,
            elsewhere: false,
            outcome,
        }),
    };
    for (width, height) in SIZES {
        let open = |row: usize| {
            let mut stage = Stage::open(text.clone(), (width, height), update(None), None);
            stage.press("");
            stage.instance(&rows, row);
            stage.press("enter");
            stage.receive(with(row, &rows[row].status, true));
            stage.press("");
            stage
        };
        let save = |stage: &mut Stage, name: &str| {
            stage.press("");
            stage.save(out, &format!("Action-{name}-{width}"));
        };

        let mut stage = open(web);
        for (name, status) in actions::STATUSES {
            stage.receive(with(web, status, true));
            save(&mut stage, name);
        }
        stage.receive(with(web, "Running", false));
        save(&mut stage, "NotCurrent");
        let engine = find("macus-containers", "sample-engine");
        save(&mut open(engine), "Docker");

        let ready = |row: usize| AskState::Ready(actions::subject(&rows[row]).ok().unwrap());
        for (name, row, action, state) in [
            ("ask-checking", web, Action::Stop, AskState::Checking),
            ("ask-stop", web, Action::Stop, ready(web)),
            ("ask-restart", web, Action::Restart, ready(web)),
            ("ask-saved", build, Action::Start, ready(build)),
            ("ask-temporary", desktop, Action::Start, ready(desktop)),
            (
                "ask-refused",
                web,
                Action::Stop,
                AskState::Blocked(Blocked::Temporary),
            ),
            (
                "ask-replaced",
                web,
                Action::Restart,
                AskState::Blocked(Blocked::Replaced),
            ),
        ] {
            let mut stage = open(row);
            let button = match action {
                Action::Stop => "Stop",
                _ => "Start or Restart",
            };
            stage.reach(INSTANCE, "Back", button);
            stage.press("enter");
            stage.act(ask(row, action, state));
            save(&mut stage, name);
        }

        let mut stage = open(web);
        stage.act(run(web, Action::Stop, None));
        save(&mut stage, "under-way");
        for name in actions::RESULTS {
            stage.act(run(web, Action::Restart, Some(actions::result(name))));
            save(&mut stage, name);
        }
        for (name, action) in [
            ("force-stop", Action::Stop),
            ("force-restart", Action::Restart),
        ] {
            let mut stage = open(web);
            let late = Outcome::OutOfTime { force: true };
            stage.act(run(web, action, Some(late.clone())));
            // The line with the result has the button, at the start of the page.
            stage.reach(INSTANCE, "Back", "Find");
            stage.press("tab enter");
            stage.act(Actions {
                run: run(web, action, Some(late)).run,
                ..ask(web, action.forced().unwrap(), ready(web))
            });
            save(&mut stage, name);
        }

        // On the page with the list.
        let mut stage = open(web);
        stage.act(run(web, Action::Stop, None));
        // The second one closes the details, which would say it.
        stage.press("escape");
        stage.receive(update(None));
        stage.press("escape");
        save(&mut stage, "list-under-way");
        let failed = actions::result("Failed");
        stage.act(run(web, Action::Stop, Some(failed)));
        save(&mut stage, "list-Failed");
        let mut before = run(web, Action::Stop, Some(actions::result("UnknownAccepted")));
        before.run.as_mut().unwrap().elsewhere = true;
        stage.act(before);
        // Only Now shows what became of it in another installation.
        stage.reach(PROJECT, "instances", "sidebar");
        stage.press("home enter");
        save(&mut stage, "list-elsewhere");
    }
}

/// The form with each reason, the steps of a creation and each result.
fn creation_frames(out: &Path, text: &Arc<dyn PlatformTextSystem>) {
    use creation::{FORMS, RESULTS, STAGES};
    use observation::{
        CreationOutcome, CreationStage, Creations, Image, InstanceKind, InstanceName, Order,
        Outdated,
    };
    use sample::{Scenario, Scene};
    let list = || sample::sample(Scenario::Healthy);
    let current = list().instances.unwrap();
    let form = |name: &str| {
        let mut state = Creations::default();
        state.open(1);
        if let Some(facts) = creation::facts(name) {
            state.checked(facts);
        }
        state
    };
    let order = |kind| Order {
        name: InstanceName::new("debian").unwrap(),
        kind,
        image: Image::Debian,
    };
    let sent = |kind| {
        let mut state = form("FormReady");
        assert!(state.send(1, order(kind), &current));
        state
    };
    // The list and what is being made agree.
    let with = |state: &Creations, made: bool| {
        let mut update = list();
        let list = update.instances.as_mut().unwrap();
        list.making = state.making();
        if made {
            let mut rows: Vec<_> = list.rows.iter().cloned().collect();
            rows.insert(0, Arc::new(new_instance("Running")));
            list.rows = rows.into_iter().collect();
        }
        update
    };
    for (width, height) in SIZES {
        let page = |update: Update| {
            let mut stage = Stage::open(text.clone(), (width, height), list(), None);
            stage.press("down down down enter");
            stage.receive(update);
            stage.press("");
            stage
        };
        // The form starts on its name.
        let open = || {
            let mut stage = page(list());
            stage.reach(PROJECT, "sidebar", "Create instance");
            stage.press("enter");
            stage.create(form("FormReady"));
            stage.press("");
            stage
        };
        let save = |stage: &mut Stage, name: &str| {
            stage.press("");
            stage.save(out, &format!("Create-{name}-{width}"));
        };
        let mut stage = page(list());
        stage.reach(PROJECT, "sidebar", "Create instance");
        save(&mut stage, "button");
        save(&mut page(sample::sample(Scenario::Empty)), "first");

        for name in FORMS {
            let mut stage = open();
            stage.create(form(name));
            save(&mut stage, name);
            if matches!(name, "FormLimits" | "FormExtras" | "FormNoSpace") {
                stage.press("tab right");
                save(&mut stage, &format!("{name}-machine"));
            }
        }
        // To the last of the images, and the buttons.
        let mut stage = open();
        stage.press("tab tab right right");
        save(&mut stage, "alpine");
        stage.press("tab tab");
        save(&mut stage, "button-focus");
        for (name, keys) in [
            ("name-capital", "D e b"),
            ("name-taken", "s a m p l e - w e b"),
            ("name-empty", "backspace"),
        ] {
            let mut stage = open();
            stage.press(match cfg!(target_os = "macos") {
                true => "cmd-a",
                false => "ctrl-a",
            });
            stage.press(keys);
            save(&mut stage, name);
        }
        for (name, state) in [
            (
                "not-current",
                InstanceState::NotCurrent(Outdated::Interrupted),
            ),
            ("no-access", InstanceState::Removed),
        ] {
            let mut stage = open();
            let mut update = list();
            update.instances.as_mut().unwrap().state = state;
            stage.receive(update);
            save(&mut stage, name);
        }

        for name in STAGES.into_iter().chain(["FindingOut"]) {
            let mut stage = open();
            let mut state = sent(InstanceKind::Container);
            // In the app, the click comes first.
            stage.press("tab tab tab tab enter");
            state.advance(creation::stage(name));
            stage.create(state.clone());
            stage.receive(with(&state, false));
            save(&mut stage, name);
            if name == "Downloading" {
                // A second one has to wait.
                state.open(2);
                state.checked(creation::facts("FormReady").unwrap());
                stage.press("enter");
                stage.create(state);
                save(&mut stage, "busy");
            }
        }
        let ended = |kind, outcome: CreationOutcome| {
            let mut state = sent(kind);
            if !matches!(
                outcome,
                CreationOutcome::NotSent(_) | CreationOutcome::Refused(_)
            ) {
                state.advance(CreationStage::Creating);
            }
            state.finish(outcome);
            state
        };
        for name in RESULTS {
            let mut stage = open();
            stage.press("tab tab tab tab enter");
            let state = ended(InstanceKind::Container, creation::result(name));
            let made = matches!(name, "Done" | "NotStarted" | "Exists" | "MadeByAnother");
            stage.receive(with(&state, made));
            stage.create(state);
            save(&mut stage, name);
        }
        let mut stage = page(list());
        stage.create(ended(InstanceKind::Machine, CreationOutcome::Done));
        stage.receive(with(&Creations::default(), true));
        save(&mut stage, "machine-Done");
        // The first request may still arrive.
        let mut stage = page(list());
        stage.create(ended(InstanceKind::Container, CreationOutcome::NotFound));
        // The line with the result has **Back to the form**.
        stage.reach(PROJECT, "sidebar", "Find");
        stage.press("tab enter");
        stage.create(form("FormReady"));
        save(&mut stage, "late");
        let mut stage = page(list());
        let mut away = sent(InstanceKind::Container);
        away.move_away(true);
        stage.create(away);
        save(&mut stage, "elsewhere");

        // The page of the new instance while it is being made.
        let mut stage = page(list());
        let mut state = sent(InstanceKind::Container);
        state.advance(CreationStage::Creating);
        stage.create(state.clone());
        let new = new_instance("Stopped");
        stage.receive(with(&state, true));
        let mut update = with(&state, true);
        stage.reach(PROJECT, "sidebar", "instances");
        stage.press("home enter");
        update.opened = Some(sample::opened_among(
            vec![new.clone()],
            Scene::Live,
            &new.key(),
            Some("Stopped"),
        ));
        stage.receive(update);
        save(&mut stage, "unfinished");
    }
}

/// What the form makes.
fn new_instance(status: &str) -> observation::Instance {
    observation::Instance {
        project: "default".into(),
        name: "debian".into(),
        kind: "container".into(),
        status: status.into(),
        image: Some("Debian 13".into()),
    }
}

/// Every state of a shell, then the questions before pasting lines, before
/// leaving and before quitting from Ready, and last a card over the terminal.
fn shells(out: &Path, text: &Arc<dyn PlatformTextSystem>) {
    for (width, height) in SIZES {
        let mut app = HeadlessAppContext::with_platform(
            text.clone(),
            Arc::new(workspace_ui::assets::Source),
            gpui_kit::platform::current_headless_renderer,
        );
        app.update(|cx| {
            workspace_ui::initialize(cx);
            terminal::init(cx);
            // The clock stands still here, and a dialog would never fade in.
            cx.set_reduce_motion(true);
        });
        let mut views = None;
        let window: AnyWindowHandle = app
            .open_window(size(px(width as f32), px(height as f32)), |window, cx| {
                let shell = cx.new(|cx| shell::Shell::new(false, window, cx));
                let workspace = shell.read(cx).workspace.clone();
                let desktop =
                    cx.new(|cx| Desktop::new(workspace, WindowLayout::Sidebar, window, cx));
                views = Some((shell, desktop.clone()));
                let preview = cx.new(|_| Preview(desktop, Product::Macus));
                cx.new(|cx| gpui_kit::base::Root::new(preview, window, cx))
            })
            .expect("Headless window")
            .into();
        let (shell, desktop) = views.unwrap();
        // New characters are drawn over a few updates.
        let draw = |app: &mut HeadlessAppContext| {
            for _ in 0..12 {
                app.run_until_parked();
                app.update_window(window, |_, w, cx| {
                    w.refresh();
                    w.draw(cx).clear(cx);
                })
                .unwrap();
            }
        };
        let save = |app: &mut HeadlessAppContext, name: &str| {
            for (label, choice) in [("light", Choice::Light), ("dark", Choice::Dark)] {
                app.update_window(window, |_, w, cx| {
                    desktop.update(cx, |d, cx| d.choose(choice, w, cx))
                })
                .unwrap();
                draw(app);
                app.capture_screenshot(window)
                    .expect("GPUI renderer")
                    .save(out.join(format!("{name}-{width}-{label}.png")))
                    .expect("Write synthetic frame");
            }
        };
        let next = |app: &mut HeadlessAppContext| {
            app.update_window(window, |_, w, cx| {
                shell.update(cx, |shell, cx| shell.next(w, cx));
            })
            .unwrap();
            draw(app);
        };
        let press = |app: &mut HeadlessAppContext, key: &'static str| {
            let key = Keystroke::parse(key).unwrap();
            app.update_window(window, move |_, w, cx| {
                w.dispatch_keystroke(key, cx);
            })
            .unwrap();
            draw(app);
        };
        for (name, _) in shell::SCENES {
            save(&mut app, name);
            next(&mut app);
        }
        next(&mut app);
        next(&mut app);
        app.update_window(window, |_, w, cx| {
            let lines = "sample-one --first\nsample-two --second\nsample-three\n";
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(lines.into()));
            shell.update(cx, |shell, cx| shell.focus_terminal(w, cx));
            w.draw(cx).clear(cx);
        })
        .unwrap();
        press(&mut app, "cmd-v");
        save(&mut app, "ShellPaste");
        press(&mut app, "escape");
        press(&mut app, "a");
        press(&mut app, "cmd-[");
        save(&mut app, "ShellLeave");
        // The same question, asked over the page that connects an agent.
        press(&mut app, "escape");
        app.update_window(window, |_, w, cx| {
            let workspace = shell.read(cx).workspace.clone();
            workspace.update(cx, |view, cx| {
                view.offer_agents(agents::host(agents::Scene::LookOnly), w, cx);
                view.connect_agent(w, cx);
            });
        })
        .unwrap();
        draw(&mut app);
        app.update_window(window, |_, w, cx| {
            let workspace = shell.read(cx).workspace.clone();
            assert!(!workspace.update(cx, |view, cx| view.may_quit(w, cx)));
        })
        .unwrap();
        save(&mut app, "ShellQuitOverReady");
        // Back in the terminal, with the card of the + over it.
        press(&mut app, "escape");
        press(&mut app, "cmd-[");
        app.update_window(window, |_, w, cx| {
            let workspace = shell.read(cx).workspace.clone();
            workspace.update(cx, |view, cx| {
                let host = project_card::Host {
                    send: Rc::new(|_| Box::pin(ready(project_card::Outcome::NotSent))),
                    check: Rc::new(|_| Box::pin(ready(project_card::Outcome::NotSent))),
                    confirms: true,
                };
                view.offer_project_cards(host, |_, _, _| {}, cx);
                assert!(view.rehearse_project_card(None, w, cx));
            });
        })
        .unwrap();
        save(&mut app, "ShellProjectCard");
    }
}

/// Every page of the first run, then two with all steps shown.
fn first_run(out: &Path, text: &Arc<dyn PlatformTextSystem>) {
    use setup::Scene;
    for (width, height) in SIZES {
        for (name, scene, keys) in setup::SCENES {
            let first = sample::sample(sample::Scenario::Missing);
            let mut stage = Stage::open(text.clone(), (width, height), first, None);
            let workspace = stage.workspace.clone();
            stage
                .app
                .update_window(stage.window, |_, w, cx| {
                    let host = setup::host(scene);
                    workspace.update(cx, |view, cx| view.offer_setup(host, w, cx))
                })
                .unwrap();
            stage.press(keys);
            stage.save(out, &format!("{name}-{width}"));
            if width == 800 && matches!(scene, Scene::Downloading | Scene::FirstBoot) {
                stage.press("tab enter");
                stage.save(out, &format!("{name}-steps-{width}"));
            }
        }
    }
}

/// Every state of Connect and Ready, then the end of the longest ones.
fn after_setup(out: &Path, text: &Arc<dyn PlatformTextSystem>) {
    for (width, height) in SIZES {
        for (index, (name, keys)) in (0..).map_while(agents::scene).enumerate() {
            let first = sample::sample(sample::Scenario::Missing);
            let mut stage = Stage::open(text.clone(), (width, height), first, None);
            let workspace = stage.workspace.clone();
            stage
                .app
                .update_window(stage.window, |_, w, cx| {
                    workspace.update(cx, |view, cx| agents::show(index, view, w, cx))
                })
                .unwrap();
            stage.press(keys);
            stage.save(out, &format!("{name}-{width}"));
            if width == 800 && matches!(name, "ReadyLookOnly" | "ReadyCopied" | "ReadyLongPath") {
                stage.press("end");
                stage.save(out, &format!("{name}-end-{width}"));
            }
        }
    }
}

/// Now in every situation, also in a narrow tile. The last keys show what does
/// not fit there at first.
fn now(out: &Path, text: &Arc<dyn PlatformTextSystem>) {
    for (width, height) in SIZES.into_iter().chain([(480, 320)]) {
        for (name, scenario) in omacus::SCENARIOS {
            let first = omacus::sample(scenario);
            let mut stage = Stage::open(text.clone(), (width, height), first, None);
            stage.press("");
            stage.save(out, &format!("Omacus-{name}-{width}"));
            if width == 480 && matches!(name, "Lost" | "LostEarlier" | "LongHost") {
                stage.press("end");
                stage.save(out, &format!("Omacus-{name}-end-{width}"));
            }
        }
    }
}

fn main() {
    let out = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("Pass a new directory for the synthetic PNGs"),
    );
    std::fs::create_dir(&out).expect("Output directory must be new");
    // `Omacus`, `Look`, `Panel`, `Instance`, `Action`, `Create`, `Shell`,
    // `Setup`, `Agents` or a scenario of Macus.
    // Everything without a name.
    let only = std::env::args().nth(2);
    let wanted = |name: &str| only.as_ref().is_none_or(|only| only == name);
    let text = gpui_kit::platform::current_platform(true).text_system();
    if wanted("Omacus") {
        now(&out, &text);
    }
    if wanted("Look") {
        looks(&out, &text);
    }
    if wanted("Panel") {
        panel_frames(&out, &text);
    }
    if wanted("Instance") {
        instances(&out, &text);
    }
    if wanted("Action") {
        action_frames(&out, &text);
    }
    if wanted("Create") {
        creation_frames(&out, &text);
    }
    if wanted("Shell") {
        shells(&out, &text);
    }
    if wanted("Setup") {
        first_run(&out, &text);
    }
    if wanted("Agents") {
        after_setup(&out, &text);
    }
    use sample::Scenario::*;
    let states = sample::SCENARIOS
        .map(|(name, scenario)| (name, Some(scenario)))
        .into_iter()
        .chain([("Connecting", None), ("LongNames", None)])
        .filter(|(name, _)| wanted(name));
    for (name, scenario) in states {
        let long = name == "LongNames";
        let update = || match scenario {
            Some(scenario) => sample::sample(scenario),
            None if long => long_names(),
            None => connecting(),
        };
        // Now shows every state. These also show the other pages.
        let every_page = long
            || matches!(
                scenario,
                Some(Healthy | Interrupted | Upgrading | Closed | Empty | Many)
            );
        let mut frames = FRAMES[..if every_page { 3 } else { 1 }].to_vec();
        if scenario == Some(Many) {
            frames.insert(2, LONGEST);
        }
        for (width, height) in SIZES {
            let installation = long.then(installation);
            // The connection was there before it was lost, so the app has read
            // which agents have access.
            let lost = scenario == Some(Interrupted);
            let first = if lost {
                sample::sample(Healthy)
            } else {
                update()
            };
            let mut stage = Stage::open(text.clone(), (width, height), first, installation);
            if lost {
                stage.press("");
                stage.receive(update());
            }
            for &(page, keys) in &frames {
                stage.press(keys);
                // The workspace keeps the data of these pages only while open.
                if page != "now" {
                    let mut update = update();
                    if page == "history" {
                        update.access = Some(observation::Access {
                            source: sample::source(scenario.unwrap_or(Healthy)),
                            ..sample::history(1000)
                        });
                    }
                    stage.receive(update);
                }
                stage.press("");
                stage.save(&out, &format!("{name}-{page}-{width}"));
            }
        }
    }
}
