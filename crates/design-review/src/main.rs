//! All scenarios are generated in memory. There is no product adapter here.
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    Disableable, Icon, Selectable, Sizable, alert::Alert, button::Button, empty::Empty,
    live_region::LiveRegion, tag::Tag,
};
use gpui_kit::{
    AnyView, App, Context, Entity, FontWeight, IntoElement, Render, Role, Window, div, prelude::*,
    px, rgb, uniform_list,
};
use std::{cell::RefCell, rc::Rc};
use workspace_ui::{
    Workspace, launch,
    theme::{self, palette},
};

const TITLE: &str = "Opsmaru Design Review · Synthetic data";
const LABEL: &str = "SAMPLE DATA";
mod actions;
mod agents;
mod artwork;
mod creation;
mod history;
mod map;
mod omacus;
mod panel;
mod parts;
mod projects;
mod requests;
mod sample;
mod settings;
mod setup;
mod shell;
mod waiting;
use sample::{SCENARIOS, SCENES, Scenario, sample};
const NODES: [(&str, &str); 3] = [
    (
        "Gateway",
        "Accepts the local read request and checks the selected identity.",
    ),
    (
        "Runtime",
        "Reports service health for the selected installation.",
    ),
    (
        "Workspace",
        "Shows the last authorized snapshot and its freshness.",
    ),
];
const ROWS: usize = 50_000;

/// A page of the toolbar whose scenes are all in one file, which nobody else
/// changes. `scene` gives the name of each and the keys that reach it.
struct Scenes {
    title: &'static str,
    scene: fn(usize) -> Option<(&'static str, &'static str)>,
    show: fn(usize, &mut Window, &mut App) -> AnyView,
}

const PAGES: [Scenes; 5] = [
    Scenes {
        title: "Requests",
        scene: requests::scene,
        show: |scene, window, cx| {
            cx.new(|cx| requests::Requests::new(scene, window, cx))
                .into()
        },
    },
    Scenes {
        title: "Projects",
        scene: projects::scene,
        show: projects::show,
    },
    Scenes {
        title: "Actions",
        scene: history::scene,
        show: history::show,
    },
    Scenes {
        title: "Waiting",
        scene: waiting::scene,
        show: waiting::show,
    },
    Scenes {
        title: "Menu bar",
        scene: panel::scene,
        show: panel::show,
    },
];

/// The scenes of an open instance: its readings, then the statuses that offer
/// no action.
fn scenes() -> usize {
    SCENES.len() + actions::STATUSES.len()
}

fn scene_name(scene: usize) -> &'static str {
    match SCENES.get(scene) {
        Some((name, _)) => name,
        None => actions::STATUSES[scene - SCENES.len()].0,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Status,
    Omacus,
    Setup,
    Map,
    Graph,
    Logs,
    Gallery,
    Terminal,
    Artwork,
    Settings,
    /// One of `PAGES`.
    Scenes(usize),
}

struct Review {
    workspace: Entity<Workspace>,
    actions: Rc<RefCell<actions::Rehearsal>>,
    creation: creation::Shared,
    /// Omacus has its own workspace, so that neither product shows the other's
    /// pages, and its own scenarios.
    omacus: Entity<Workspace>,
    situation: usize,
    /// The first run has a new workspace for each scene.
    first_run: Entity<Workspace>,
    first_scene: usize,
    settings: settings::Scene,
    settings_scene: usize,
    /// The open one of `PAGES`. Only while it shows, because a card takes the
    /// focus.
    shown: Option<AnyView>,
    /// The scene of each of `PAGES`.
    scenes: [usize; PAGES.len()],
    map: Entity<map::Review>,
    history: Option<observation::Access>,
    page: Page,
    scenario: usize,
    /// The open instance and the scene it shows. **Next scenario** changes
    /// the scene while there is one.
    instance: Option<observation::InstanceKey>,
    scene: usize,
    shell: Entity<shell::Shell>,
    artwork: Entity<artwork::Artwork>,
    node: usize,
    errors: bool,
    pinned: bool,
    parts: Entity<parts::Parts>,
}

fn button(
    label: &'static str,
    selected: Option<bool>,
    p: theme::Palette,
    handler: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    div().debug_selector(|| label.to_string()).child(
        Button::new(label)
            .small()
            .label(label)
            .when_some(selected, |b, active| {
                b.selected(active)
                    .toggled(active)
                    .when(active, |b| b.icon(IconName::Check))
            })
            // Kit draws a selected button's border over the solid part of its
            // focus ring. Keep it, as on other buttons.
            .focus_visible(move |style| style.border_color(rgb(p.focus)))
            .on_click(handler),
    )
}

/// The name of a scene of the first run: `setup` first, then `agents`.
fn first_scene(scene: usize) -> Option<&'static str> {
    match scene.checked_sub(setup::SCENES.len()) {
        None => Some(setup::SCENES[scene].0),
        Some(scene) => agents::scene(scene).map(|(name, _)| name),
    }
}

/// A workspace that shows one scene of the first run.
fn first_run(scene: usize, window: &mut Window, cx: &mut Context<Review>) -> Entity<Workspace> {
    let connecting = Rc::new(std::cell::Cell::new(false));
    let connect = connecting.clone();
    let view = cx.new(|cx| {
        let mut view = Workspace::new(sample(Scenario::Missing).observation, window, cx);
        view.embed();
        view.use_clock(sample::clock);
        view.bind(window, cx, |_, _| {});
        view.offer_instances(move || connect.set(true), |_| {}, cx);
        match scene.checked_sub(setup::SCENES.len()) {
            None => view.offer_setup(setup::host(setup::SCENES[scene].1), window, cx),
            Some(scene) => agents::show(scene, &mut view, window, cx),
        }
        view
    });
    cx.observe(&view, move |_, view, cx| {
        if connecting.take() {
            let update = agents::update(Some(observation::InstanceState::Connecting));
            view.update(cx, |view, cx| view.receive(update, cx));
        }
    })
    .detach();
    view
}

impl Review {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Mirror the adapter's interest signal. Deliver the fixture after the
        // workspace update, so opening history uses the production navigation.
        let requested = Rc::new(std::cell::Cell::new(None));
        let interest = requested.clone();
        // The adapter would ask Macus here. The review shows that step.
        let connecting = Rc::new(std::cell::Cell::new(false));
        let connect = connecting.clone();
        // Wherever the focus is, and on the page that shows Find only.
        let review = cx.weak_entity();
        gpui_kit::App::on_action(cx, move |_: &workspace_ui::titlebar::Find, cx| {
            _ = review.update(cx, |this, cx| match this.page {
                Page::Gallery => this.parts.update(cx, |parts, cx| parts.find(cx)),
                _ => cx.propagate(),
            });
        });
        // The adapter would start or stop reading an instance here.
        let chosen = Rc::new(RefCell::new(None));
        let (choose, select) = (chosen.clone(), chosen.clone());
        let actions = actions::Shared::default();
        let (visits, own, news) = (actions.clone(), actions.clone(), actions.clone());
        let details = actions.clone();
        let creation = creation::Shared::default();
        let (form, made) = (creation.clone(), creation.clone());
        // Both before Macus, which takes the focus.
        let shell = cx.new(|cx| shell::Shell::new(true, window, cx));
        let omacus = cx.new(|cx| {
            let first = omacus::sample(omacus::SCENARIOS[0].1);
            let mut view = Workspace::new(first.observation, window, cx);
            view.embed();
            view.bind(window, cx, |_, _| {});
            view
        });
        let first_run = first_run(0, window, cx);
        let settings = settings::Scene::new(0, window, cx);
        let workspace = cx.new(|cx| {
            let mut view = Workspace::new(sample(SCENARIOS[0].1).observation, window, cx);
            view.embed();
            view.use_clock(sample::clock);
            view.bind(window, cx, move |visible, page| {
                interest.set(visible.then_some(page))
            });
            view.offer_instances(
                move || connect.set(true),
                move |instance| {
                    visits.borrow_mut().leave();
                    *choose.borrow_mut() = Some(instance)
                },
                cx,
            );
            let select = move |instance| {
                details.borrow_mut().leave();
                *select.borrow_mut() = Some(instance)
            };
            view.offer_details(select, cx);
            actions::offer(&own, &mut view, cx);
            creation::offer(&form, &mut view, cx);
            shell::offer(&shell::Stage::default(), &mut view, cx);
            view.offer_agents(agents::host(agents::Scene::Both), window, cx);
            view
        });
        cx.observe(&workspace, move |this, _, cx| {
            let opened = requested.take();
            if opened == Some(observation::Page::History) {
                this.history.get_or_insert_with(|| sample::history(ROWS));
            }
            let connect = connecting.take();
            if connect {
                let enrolling = |s: &(_, Scenario)| s.1 == Scenario::Enrolling;
                this.scenario = SCENARIOS.iter().position(enrolling).unwrap();
                cx.notify();
            }
            let chosen = chosen.borrow_mut().take();
            let chose = chosen.is_some();
            if let Some(instance) = chosen {
                this.instance = instance;
                this.scene = 0;
                cx.notify();
            }
            if connect || chose || opened.is_some() {
                this.publish(cx);
            }
        })
        .detach();
        cx.observe_in(&workspace, window, move |_, view, window, cx| {
            actions::pass(&news, &view, window, cx);
            creation::pass(&made, &view, window, cx);
            // The toolbar names what the form shows.
            cx.notify();
        })
        .detach();
        let review = Self {
            workspace,
            actions,
            creation,
            omacus,
            situation: 0,
            first_run,
            first_scene: 0,
            settings,
            settings_scene: 0,
            shown: None,
            scenes: [0; PAGES.len()],
            map: cx.new(|cx| map::Review::new(px(0.), window, cx)),
            history: None,
            page: Page::Status,
            scenario: 0,
            instance: None,
            scene: 0,
            shell,
            artwork: cx.new(|_| artwork::Artwork::new()),
            node: 0,
            errors: false,
            pinned: false,
            parts: cx.new(|cx| parts::Parts::new(window, cx)),
        };
        // The list is there from the start, as after a moment in the app.
        review.publish(cx);
        review
    }

    fn publish(&self, cx: &mut Context<Self>) {
        let scenario = SCENARIOS[self.scenario].1;
        let mut update = sample(scenario);
        if let Some(instance) = &self.instance {
            let scene = SCENES.get(self.scene).map_or(sample::Scene::Live, |s| s.1);
            let status = match self.scene.checked_sub(SCENES.len()) {
                Some(scene) => Some(actions::STATUSES[scene].1),
                None => self.actions.borrow().status(instance),
            };
            let made = self.creation.borrow().made(instance);
            update.opened = Some(match (made, status) {
                (Some(made), status) => {
                    let status = status.unwrap_or(&made.status).to_owned();
                    let mut rows = sample::instance_rows();
                    rows.push(made);
                    sample::opened_among(rows, scene, instance, Some(&status))
                }
                (None, Some(status)) => sample::opened_as(scene, instance, Some(status)),
                (None, None) => sample::opened(scene, instance),
            });
        }
        self.creation.borrow_mut().follow(&mut update);
        self.actions.borrow_mut().follow(&mut update);
        if let Some(history) = &self.history {
            update.access = Some(observation::Access {
                source: sample::source(scenario),
                ..history.clone()
            });
        }
        self.workspace
            .update(cx, |view, cx| view.receive(update, cx));
    }

    fn next(&mut self, _: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.page == Page::Terminal {
            self.shell.update(cx, |shell, cx| shell.next(window, cx));
        } else if self.page == Page::Map {
            self.map.update(cx, |map, cx| map.next(cx));
        } else if self.page == Page::Artwork {
            self.artwork.update(cx, |artwork, cx| artwork.next(cx));
        } else if self.page == Page::Omacus {
            self.situation = (self.situation + 1) % omacus::SCENARIOS.len();
            let update = omacus::sample(omacus::SCENARIOS[self.situation].1);
            self.omacus.update(cx, |view, cx| view.receive(update, cx));
        } else if self.page == Page::Setup {
            let next = self.first_scene + 1;
            self.first_scene = first_scene(next).map_or(0, |_| next);
            self.first_run = first_run(self.first_scene, window, cx);
        } else if self.page == Page::Settings {
            let next = self.settings_scene + 1;
            self.settings_scene = settings::scene(next).map_or(0, |_| next);
            self.settings = settings::Scene::new(self.settings_scene, window, cx);
        } else if let Page::Scenes(page) = self.page {
            let next = self.scenes[page] + 1;
            self.scenes[page] = (PAGES[page].scene)(next).map_or(0, |_| next);
            self.shown = Some((PAGES[page].show)(self.scenes[page], window, cx));
        } else {
            // An action under way ends first.
            if self.actions.borrow_mut().advance() || self.creation.borrow_mut().advance() {
            } else if self.instance.is_some() {
                self.scene = (self.scene + 1) % scenes();
            } else {
                self.scenario = (self.scenario + 1) % SCENARIOS.len();
            }
            self.publish(cx);
        }
        cx.notify();
    }

    fn gallery(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let mut tags = div().flex().gap(px(theme::GAP));
        for (label, pair, icon) in [
            ("Current", p.current, IconName::CircleCheck),
            ("Connecting", p.live, IconName::Info),
            ("Stale", p.stale, IconName::ClockAlert),
            ("Denied", p.denied, IconName::CircleX),
        ] {
            let fill = rgb(pair.fill).into();
            tags = tags.child(
                div().id(label).role(Role::Label).aria_label(label).child(
                    Tag::custom(fill, rgb(pair.text).into(), fill)
                        .rounded_full()
                        .text_size(px(theme::SMALL))
                        .gap_1()
                        .child(Icon::new(icon).small())
                        .child(label),
                ),
            );
        }
        div()
            .id("gallery")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(theme::GUTTER))
            .gap(px(theme::GAP))
            .child(
                div()
                    .id("gallery-title")
                    .role(Role::Heading)
                    .aria_level(1)
                    .aria_label("Component gallery")
                    .text_size(px(theme::TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Component gallery"),
            )
            .child(
                div()
                    .text_color(rgb(p.secondary))
                    .child("Hover, hold or use Tab and Enter to try the sample pin."),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(theme::GAP))
                    .child(button(
                        "Pin sample",
                        Some(self.pinned),
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.pinned = !this.pinned;
                            cx.notify();
                        }),
                    ))
                    .child(
                        Button::new("disabled")
                            .small()
                            .label("Unavailable")
                            .bg(rgb(p.sidebar))
                            .text_color(rgb(p.secondary))
                            .disabled(true),
                    )
                    .child(
                        div()
                            .id("pin-state")
                            .role(Role::Status)
                            .aria_label(if self.pinned {
                                "Sample pinned"
                            } else {
                                "Sample unpinned"
                            })
                            .child(if self.pinned { "Pinned" } else { "Unpinned" }),
                    ),
            )
            .child(
                div()
                    .text_size(px(theme::HEADING))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Status and feedback"),
            )
            .child(tags)
            .child(
                Alert::new("interrupted", "Showing the last verified status.")
                    .title("Connection lost"),
            )
            .child(
                div()
                    .id("empty-results")
                    .role(Role::Status)
                    .aria_label("No matching requests")
                    .child(Empty::new().child("No matching requests")),
            )
            .child(self.parts.clone())
    }

    fn graph(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let mut flow = div().flex().gap_3().items_center();
        for (i, (title, _)) in NODES.iter().enumerate() {
            if i > 0 {
                flow = flow.child("→");
            }
            flow = flow.child(button(
                title,
                Some(i == self.node),
                p,
                cx.listener(move |this, _, _, cx| {
                    this.node = i;
                    cx.notify();
                }),
            ));
        }
        let (name, detail) = NODES[self.node];
        div()
            .flex()
            .flex_col()
            .gap_6()
            .p_8()
            .child(
                div()
                    .text_size(px(theme::TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Observation flow"),
            )
            .child(flow)
            .child(
                div()
                    .child(
                        LiveRegion::new("inspector", format!("{name}. {detail}"))
                            .absolute()
                            .size_0()
                            .overflow_hidden(),
                    )
                    .bg(rgb(p.surface))
                    .rounded(px(theme::CARD_RADIUS))
                    .p_5()
                    .child(
                        div()
                            .text_size(px(theme::HEADING))
                            .font_weight(FontWeight::SEMIBOLD)
                            .mb_2()
                            .child(name),
                    )
                    .child(detail),
            )
    }

    fn logs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // Every tenth request fails. Map visible indices directly without scanning the log.
        let p = palette(cx);
        let errors = self.errors;
        let count = if errors { ROWS / 10 } else { ROWS };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .p_5()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(button(
                        "Errors only",
                        Some(errors),
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.errors = !this.errors;
                            cx.notify();
                        }),
                    ))
                    .child(LiveRegion::new("count", format!("{count} sample requests"))),
            )
            .child(
                uniform_list(
                    if errors { "errors" } else { "requests" },
                    count,
                    move |range, _, _| {
                        range
                            .map(|index| {
                                let id = if errors { (index + 1) * 10 } else { index + 1 };
                                let (code, color) = if id.is_multiple_of(10) {
                                    ("503", p.denied.text)
                                } else {
                                    ("200", p.current.text)
                                };
                                div()
                                    .id(("request", id))
                                    .role(Role::Group)
                                    .aria_label(format!(
                                        "Request {id}, GET /runtime, status {code}"
                                    ))
                                    .h(px(30.))
                                    .px_3()
                                    .flex()
                                    .items_center()
                                    .gap_5()
                                    .bg(rgb(if id % 2 == 0 { p.surface } else { p.canvas }))
                                    .child(format!("#{id:05}"))
                                    .child(div().text_color(rgb(color)).child(code))
                                    .child("GET /runtime")
                            })
                            .collect()
                    },
                )
                .flex_1(),
            )
    }
}

impl Render for Review {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let mut bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .px_4()
            .py_3()
            .bg(rgb(p.sidebar))
            .text_color(rgb(p.text))
            .text_sm()
            .child(
                div()
                    .id("sample")
                    .debug_selector(|| "sample-banner".into())
                    .role(Role::Status)
                    .aria_label(LABEL)
                    .mr_3()
                    .text_color(rgb(p.text))
                    .child(LABEL),
            );
        let pages = [
            ("Status", Page::Status),
            ("Omacus", Page::Omacus),
            ("Setup", Page::Setup),
            ("Map", Page::Map),
            ("Graph", Page::Graph),
            ("Logs", Page::Logs),
            ("Gallery", Page::Gallery),
            ("Terminal", Page::Terminal),
            ("Artwork", Page::Artwork),
            ("Settings", Page::Settings),
        ];
        let more = (PAGES.iter().enumerate()).map(|(i, page)| (page.title, Page::Scenes(i)));
        for (title, page) in pages.into_iter().chain(more) {
            bar = bar.child(button(
                title,
                Some(self.page == page),
                p,
                cx.listener(move |this, _, window, cx| {
                    this.page = page;
                    this.shown = None;
                    if let Page::Scenes(page) = page {
                        this.shown = Some((PAGES[page].show)(this.scenes[page], window, cx));
                    }
                    cx.notify();
                }),
            ));
        }
        let name = match self.page {
            Page::Status if let Some(name) = self.creation.borrow().scene() => Some(name),
            Page::Status if self.instance.is_some() => Some(scene_name(self.scene)),
            Page::Status => Some(SCENARIOS[self.scenario].0),
            Page::Omacus => Some(omacus::SCENARIOS[self.situation].0),
            Page::Setup => first_scene(self.first_scene),
            Page::Map => Some(self.map.read(cx).scene()),
            Page::Terminal => Some(self.shell.read(cx).scene()),
            Page::Artwork => Some(self.artwork.read(cx).scene()),
            Page::Settings => settings::scene(self.settings_scene).map(|(name, _)| name),
            Page::Scenes(page) => (PAGES[page].scene)(self.scenes[page]).map(|(name, _)| name),
            _ => None,
        };
        if let Some(name) = name {
            bar = bar
                .child(div().flex_1())
                .child(
                    div()
                        .id("scenario")
                        .role(Role::Status)
                        .aria_label(name)
                        .child(name),
                )
                .child(button("Next scenario", None, p, cx.listener(Self::next)));
        }
        let content = match self.page {
            Page::Status => self.workspace.clone().into_any_element(),
            Page::Omacus => self.omacus.clone().into_any_element(),
            Page::Setup => self.first_run.clone().into_any_element(),
            Page::Map => self.map.clone().into_any_element(),
            Page::Terminal => self.shell.clone().into_any_element(),
            Page::Artwork => self.artwork.clone().into_any_element(),
            Page::Settings => self.settings.view.clone().into_any_element(),
            Page::Scenes(_) => div()
                .size_full()
                .children(self.shown.clone())
                .into_any_element(),
            Page::Graph => self.graph(cx).into_any_element(),
            Page::Logs => self.logs(cx).into_any_element(),
            Page::Gallery => self.gallery(cx).into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .when(
                !matches!(
                    self.page,
                    Page::Status | Page::Omacus | Page::Setup | Page::Terminal | Page::Scenes(_)
                ),
                |s| s.bg(rgb(p.canvas)),
            )
            .text_color(rgb(p.text))
            .child(bar)
            .child(div().flex().flex_1().min_h_0().child(content))
    }
}

fn main() {
    launch(
        "com.upmaru.opsmaru.design-review",
        TITLE,
        workspace_ui::WindowLayout::Toolbar,
        workspace_ui::WINDOW,
        |w, cx| {
            terminal::init(cx);
            cx.new(|cx| Review::new(w, cx))
        },
    );
}

#[cfg(all(test, debug_assertions))]
#[path = "../../workspace-ui/tests/ring/mod.rs"]
#[allow(dead_code)] // The workspace tests also read fills.
mod ring;

// GPUI records button bounds only in debug builds with test support.
#[cfg(all(test, debug_assertions))]
mod interactions {
    use super::{LABEL, Review};
    use gpui_kit::component::{Theme, ThemeMode};
    use gpui_kit::{TestAppContext, VisualTestContext, prelude::*};

    fn labels(window: &mut VisualTestContext) -> String {
        window.run_until_parked();
        let tree = window.update(|w, app| {
            w.draw(app).clear(app);
            w.debug_a11y_tree_json().expect("accessibility tree")
        });
        assert!(tree.contains(LABEL), "missing sample data warning");
        tree
    }

    fn open_review(cx: &mut TestAppContext) -> &mut VisualTestContext {
        cx.update(|cx| {
            workspace_ui::initialize(cx);
            terminal::init(cx);
        });
        let (_, window) = cx.add_window_view(|w, cx| {
            let review = cx.new(|cx| Review::new(w, cx));
            let layout = workspace_ui::WindowLayout::Toolbar;
            let desktop = cx.new(|cx| workspace_ui::Desktop::new(review, layout, w, cx));
            // Dialogs open in the root, as in the app.
            gpui_kit::base::Root::new(desktop, w, cx)
        });
        window.simulate_accessibility_activation();
        let status = labels(window);
        assert!(status.contains("Healthy") && status.contains("Macus is ready"));
        window
    }

    fn click(window: &mut VisualTestContext, button: &'static str) -> String {
        let center = window.debug_bounds(button).expect(button).center();
        window.simulate_click(center, Default::default());
        labels(window)
    }

    #[gpui_kit::test]
    fn the_gallery_shows_the_shared_parts_of_macus(cx: &mut TestAppContext) {
        let window = open_review(cx);
        // Nothing has the focus, and another page is open.
        press(window, "secondary-k");
        // Tall enough for the whole gallery.
        window.simulate_resize(gpui_kit::size(gpui_kit::px(960.), gpui_kit::px(2600.)));
        let gallery = click(window, "Gallery");
        for label in super::parts::labels() {
            assert!(gallery.contains(&format!("\"{label}\"")), "{label}");
        }
        assert!(gallery.contains("Nothing pressed yet"));
        for (control, said) in [
            ("find", "Pressed: Find"),
            ("back", "Pressed: Back"),
            ("open-task", "Pressed: Open task"),
            ("try-again", "Pressed: Try again"),
            // It is disabled.
            ("stop", "Pressed: Try again"),
        ] {
            assert!(click(window, control).contains(said), "{control}");
        }
        assert!(window.debug_bounds("small-panel").is_some());
        click(window, "panel-close");
        assert!(window.debug_bounds("small-panel").is_none());
    }

    #[gpui_kit::test]
    fn the_gallery_works_by_keyboard(cx: &mut TestAppContext) {
        let window = open_review(cx);
        window.simulate_resize(gpui_kit::size(gpui_kit::px(960.), gpui_kit::px(2600.)));
        let gallery = click(window, "Gallery");
        let keys = if cfg!(target_os = "macos") {
            "Meta+K"
        } else {
            "Control+K"
        };
        assert!(gallery.contains(keys), "{gallery}");
        assert!(press(window, "secondary-k").contains("Pressed: Find"));

        // The panel takes the focus when it opens, and gives it back.
        click(window, "panel-close");
        for leave in ["enter", "escape"] {
            press(window, "enter");
            assert!(window.debug_bounds("small-panel").is_some(), "{leave}");
            press(window, leave);
            assert!(window.debug_bounds("small-panel").is_none(), "{leave}");
        }
    }

    #[gpui_kit::test]
    fn gallery_preserves_interactive_state_and_sample_label(cx: &mut TestAppContext) {
        let window = open_review(cx);
        let gallery = click(window, "Gallery");
        for label in [
            "Component gallery",
            "Sample unpinned",
            "Unavailable",
            "Current",
            "Connecting",
            "Stale",
            "Denied",
            "Connection lost",
            "No matching requests",
        ] {
            assert!(gallery.contains(label), "{label}");
        }
        let center = window.debug_bounds("Pin sample").unwrap().center();
        window.simulate_mouse_move(center, None, Default::default());
        window.simulate_mouse_down(center, gpui_kit::MouseButton::Left, Default::default());
        assert!(labels(window).contains("Sample unpinned"));
        window.simulate_mouse_up(center, gpui_kit::MouseButton::Left, Default::default());
        assert!(labels(window).contains("Sample pinned"));
        click(window, "Graph");
        assert!(click(window, "Gallery").contains("Sample pinned"));
        assert!(click(window, "Pin sample").contains("Sample unpinned"));
    }

    /// The pages in the toolbar.
    const TABS: usize = 10 + super::PAGES.len();

    /// Focus the first control after the toolbar. Kit mouse clicks preserve
    /// focus, so traverse the three appearance choices and the page tabs.
    fn focus_first_control(window: &mut VisualTestContext) {
        window.update(|w, cx| {
            w.blur(cx);
            for _ in 0..(3 + TABS + 1) {
                w.focus_next(cx);
            }
        });
        window.run_until_parked();
    }

    fn press(window: &mut VisualTestContext, key: &str) -> String {
        use gpui_kit::{KeyDownEvent, KeyUpEvent, Keystroke};
        let keystroke =
            window.update(|_, cx| Keystroke::parse_with_os(key, cx.platform_info().os).unwrap());
        window.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        window.simulate_event(KeyUpEvent { keystroke });
        labels(window)
    }

    #[gpui_kit::test]
    fn next_scenario_keeps_focus_while_history_comes_and_goes(cx: &mut TestAppContext) {
        use super::{SCENARIOS, sample::source};
        use observation::AccessSource::*;
        let window = open_review(cx);
        assert!(click(window, "go-history").contains("Filter requests"));
        focus_first_control(window);
        let button = window.update(|w, cx| w.focused(cx)).unwrap();
        for step in 1..=SCENARIOS.len() {
            let (name, scenario) = SCENARIOS[step % SCENARIOS.len()];
            let tree = press(window, "space");
            let shown = matches!(source(scenario), Saved | CatchingUp | Live);
            assert_eq!(tree.contains("Filter requests"), shown, "{name}");
            window.update(|w, _| assert!(button.is_focused(w), "{name}"));
        }
    }

    #[gpui_kit::test]
    fn keyboard_pin_survives_appearance_changes(cx: &mut TestAppContext) {
        let window = open_review(cx);
        assert!(click(window, "Gallery").contains("Sample unpinned"));
        focus_first_control(window);
        assert!(press(window, "space").contains("Sample pinned"));
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let tree = appearance(window, mode);
            assert!(tree.contains("Component gallery") && tree.contains("Sample pinned"));
        }
    }

    fn appearance(window: &mut VisualTestContext, mode: ThemeMode) -> String {
        let group = window.debug_bounds("appearance-buttons").unwrap();
        let mut center = group.center();
        if mode == ThemeMode::Dark {
            center.x += group.size.width / 3.;
        }
        window.simulate_click(center, Default::default());
        let tree = labels(window);
        window.update(|_, cx| assert_eq!(Theme::global(cx).mode, mode));
        tree
    }

    #[gpui_kit::test]
    fn workspace_keeps_its_header_below_the_review_toolbar(cx: &mut TestAppContext) {
        let window = open_review(cx);
        for page in ["go-now", "project-default", "go-history"] {
            let tree = click(window, page);
            // Only headings have a level.
            assert_eq!(tree.matches(r#""level": 1"#).count(), 1, "{page}: {tree}");
            let mut bounds = |id| window.debug_bounds(id).expect(id);
            let (selector, banner) = (bounds("appearance-buttons"), bounds("sample-banner"));
            let (header, sidebar) = (bounds("title-bar"), bounds("workspace-sidebar"));
            assert!(selector.bottom() <= banner.top() && banner.bottom() <= header.top());
            assert_eq!(header.top(), sidebar.top());
            // The toolbar above holds the window buttons, so none lie here.
            let first = bounds("go-now").top() - sidebar.top();
            assert!(first < gpui_kit::px(20.), "{first}");
        }
    }

    #[gpui_kit::test]
    fn every_scene_of_the_map(cx: &mut TestAppContext) {
        use super::map::{SCENES, Scene::*};
        let window = open_review(cx);
        window.simulate_resize(gpui_kit::size(gpui_kit::px(800.), gpui_kit::px(540.)));
        let mut tree = click(window, "Map");
        for (name, scene) in SCENES {
            assert!(tree.contains(&format!(r#""label": "{name}""#)), "{name}");
            assert!(tree.contains("Map of agents"), "{name}");
            let has = |text: &str| tree.contains(text);
            let instances = matches!(scene, Live | Inside | Making | Fewer | LastKnown);
            assert_eq!(has("sample-engine, instance"), instances, "{name}");
            assert_eq!(has("Goose, agent"), scene == Inside, "{name}");
            assert_eq!(has("240 more, instances"), scene == Many, "{name}");
            assert_eq!(has("Connect to workloads to see"), scene == NoAccess);
            tree = click(window, "Next scenario");
        }
    }

    /// Now in every scenario: its heading, the state beside This Mac, the title
    /// above the list, and whether it offers to connect and has rows.
    #[gpui_kit::test]
    fn every_scenario_on_now(cx: &mut TestAppContext) {
        use super::{SCENARIOS, sample::Scenario::*};
        let window = open_review(cx);
        // As wide as the smallest window. The rows below the picture are in view.
        window.simulate_resize(gpui_kit::size(gpui_kit::px(800.), gpui_kit::px(1100.)));
        for (name, scenario) in SCENARIOS {
            let (heading, word) = match scenario {
                Starting => ("Macus is starting", "Starting"),
                Interrupted | Offline => ("Macus isn’t answering", "Not answering"),
                Missing => ("Macus isn’t set up here", "Not set up"),
                Unavailable => ("This build can’t look for Macus", "Not available"),
                Incompatible => ("This app can’t read this version of Macus", "Wrong version"),
                Outdated => ("Macus needs an update", "Update needed"),
                Denied => ("Macus refused access", "No access"),
                Empty => ("Nothing here yet", "Ready"),
                _ => ("Macus is ready", "Ready"),
            };
            // The title of the list or of what stands in its place, and whether
            // the page offers to connect and has rows.
            let (title, button, rows) = match scenario {
                Healthy | Recovered | Many => (Some("Instances"), false, true),
                // The time follows, in the zone of the computer.
                Interrupted => (Some("Last known at "), false, true),
                Upgrading | Closed => (Some("Last known"), false, true),
                Unenrolled => (Some("Not connected to workloads"), true, false),
                Enrolling => (Some("Connecting to workloads"), true, false),
                DockerOnly => (Some("Could not connect to workloads"), true, false),
                Untrusted => (Some("Access to workloads was removed"), true, false),
                _ => (None, false, false),
            };
            let device = match cfg!(target_os = "macos") {
                true => "This Mac",
                false => "This device",
            };
            for mode in [ThemeMode::Dark, ThemeMode::Light] {
                let tree = appearance(window, mode);
                let label = |text: &str| tree.contains(&format!(r#""label": "{text}""#));
                let state = format!("{device}, {word}");
                assert!(
                    label(name) && label(heading) && label(&state),
                    "{name}: {tree}"
                );
                let shown = title.is_none_or(|t| tree.contains(&format!(r#""label": "{t}"#)));
                assert!(shown, "{name}: {tree}");
                assert_eq!(label("Connect to workloads"), button, "{name}");
                assert_eq!(tree.contains("sample-web, default, "), rows, "{name}");
                let banner = window.debug_bounds("sample-banner").unwrap();
                let now = window.debug_bounds("situation").unwrap();
                assert!(banner.bottom() <= now.top(), "{name}");
            }
            click(window, "Next scenario");
        }
        assert!(click(window, "Graph").contains("Accepts the local read request"));
        assert!(click(window, "Runtime").contains("Reports service health"));
        assert!(appearance(window, ThemeMode::Dark).contains("Reports service health"));
        assert!(click(window, "Status").contains("Healthy"));
    }

    #[gpui_kit::test]
    fn connect_moves_to_the_connecting_scenario(cx: &mut TestAppContext) {
        let window = open_review(cx);
        let mut tree = labels(window);
        for name in ["Unenrolled", "DockerOnly", "Untrusted"] {
            for _ in super::SCENARIOS {
                if tree.contains(name) {
                    break;
                }
                tree = click(window, "Next scenario");
            }
            assert!(tree.contains(name), "{name}");
            tree = click(window, "connect-workloads");
            assert!(
                tree.contains("Enrolling") && tree.contains("Connecting to workloads"),
                "{name}: {tree}"
            );
        }
    }

    #[gpui_kit::test]
    fn every_scene_of_an_open_instance(cx: &mut TestAppContext) {
        use super::{SCENES, sample::Scene::*};
        let window = open_review(cx);
        click(window, "project-default");
        click(window, "instance-cell-3-0");
        let mut tree = click(window, "open-instance");
        for (name, scene) in SCENES {
            let (title, rows) = match scene {
                Live | Agents => ("processes, live", true),
                Many | ManyAgents => ("processes, live. The rest are not listed.", true),
                Waiting => ("Waiting for the first reading", false),
                NotRunning => ("The instance is not running", false),
                Gone => ("This instance no longer exists", false),
                NoShell => ("Macus cannot read the processes", false),
                BadName => ("This instance cannot be watched", false),
                LastAgents | AgentSilent | Closed | TooLarge | Busy | Interrupted
                | Incompatible => ("Last known processes", true),
            };
            let agents = match scene {
                Live | Many => Some("No known agents"),
                Agents | ManyAgents => Some("Agents"),
                LastAgents => Some("Last known agents"),
                _ => None,
            };
            let label = |text: &str| tree.contains(&format!(r#""label": "{text}""#));
            // The note begins with its title. The number ends with it.
            let said = [format!(r#""label": "{title}. "#), format!(r#" {title}""#)];
            let said = said.iter().any(|said| tree.contains(said));
            assert!(label(name) && said, "{name}: {tree}");
            // The heading has this name as well, unless nothing runs there.
            let named = tree.matches(r#""label": "Processes""#).count();
            let heading = usize::from(name != "Gone");
            assert_eq!(named, heading + usize::from(rows), "{name}");
            for heading in ["No known agents", "Last known agents"] {
                assert_eq!(label(heading), agents == Some(heading), "{name}");
            }
            // The table has this name in both states.
            let table = agents.is_some_and(|agents| agents != "No known agents");
            // So have the group in the sidebar and one scene.
            let others = 1 + usize::from(name == "Agents");
            let agents = tree.matches(r#""label": "Agents""#).count();
            assert_eq!(agents > others, table, "{name}");
            if matches!(scene, Agents | LastAgents) {
                // The age does not depend on the day of the review.
                assert!(label("6 agents") && label("1 d 0 h"), "{name}: {tree}");
                assert!(tree.contains("OpenCode in /srv/token=hidden value"));
                assert!(!tree.contains("example-six"));
            }
            tree = click(window, "Next scenario");
        }
        // Only a running instance has processes.
        for _ in super::actions::STATUSES {
            assert!(tree.contains("The instance is not running"), "{tree}");
            tree = click(window, "Next scenario");
        }
        // The scenes repeat, and the list keeps its own scenario.
        assert!(tree.contains("processes, live"));
        let list = click(window, "back");
        assert!(list.contains("Healthy") && list.contains("Live list"));
    }

    #[gpui_kit::test]
    fn statuses_without_an_action_follow_the_scenes(cx: &mut TestAppContext) {
        let window = open_review(cx);
        click(window, "project-default");
        click(window, "instance-cell-3-0");
        let mut tree = click(window, "open-instance");
        for _ in super::SCENES {
            tree = click(window, "Next scenario");
        }
        for ((name, _), why) in super::actions::STATUSES.into_iter().zip([
            "The instance is paused. Use incus resume first.",
            "Incus reports an error. Use incus info to see it.",
            "The instance is changing.",
            "This app does not know this status.",
        ]) {
            assert!(tree.contains(name) && tree.contains(why), "{name}: {tree}");
            assert!(window.debug_bounds("action-stop").is_none());
            tree = click(window, "Next scenario");
        }
        assert!(tree.contains("processes, live"));
        assert!(window.debug_bounds("action-stop").is_some());
    }

    #[gpui_kit::test]
    fn a_stopped_sample_shows_no_processes(cx: &mut TestAppContext) {
        let window = open_review(cx);
        click(window, "project-default");
        click(window, "instance-cell-3-0");
        assert!(click(window, "open-instance").contains("processes, live"));
        window.update(|_, cx| cx.set_reduce_motion(true));
        // It runs again after the second action.
        for (action, title, runs) in [
            ("action-stop", "sample-web was stopped", false),
            ("action-start", "sample-web was started", true),
        ] {
            click(window, action);
            click(window, "action-confirm");
            let ended = click(window, "Next scenario");
            assert!(ended.contains(title), "{ended}");
            assert_eq!(ended.contains("processes, live"), runs, "{ended}");
            assert_eq!(ended.contains("The instance is not running"), !runs);
        }
    }

    #[gpui_kit::test]
    fn every_result_can_be_reached(cx: &mut TestAppContext) {
        let window = open_review(cx);
        click(window, "project-default");
        click(window, "instance-cell-3-0");
        click(window, "open-instance");
        // Kit fades dialogs, and the clock of a test stands still.
        window.update(|_, cx| cx.set_reduce_motion(true));
        for (name, title) in super::actions::RESULTS.into_iter().zip([
            "sample-web was restarted",
            "sample-web did not shut down in 60 seconds",
            "Incus could not restart sample-web",
            "Unknown whether sample-web was restarted",
            "Unknown whether sample-web was restarted",
            "Macus refused to restart sample-web",
            "Macus refused to restart sample-web",
            "sample-web was not restarted",
            "sample-web was not restarted",
        ]) {
            let asked = click(window, "action-restart");
            assert!(asked.contains("Restart sample-web?"), "{name}: {asked}");
            let running = click(window, "action-confirm");
            assert!(running.contains("Restarting sample-web"), "{name}");
            let ended = click(window, "Next scenario");
            assert!(ended.contains(title), "{name}: {ended}");
        }
    }

    #[gpui_kit::test]
    fn a_creation_can_be_rehearsed(cx: &mut TestAppContext) {
        use super::creation::{FORMS, RESULTS, STAGES};
        let window = open_review(cx);
        click(window, "project-default");
        let mut tree = click(window, "create-instance");
        // What the form can show, and back to the first.
        let shows = [
            "24.5 GiB are free in Macus.",
            "Checking Macus…",
            "The app could not check Macus.",
            "2 CPUs and 2GiB of memory, from your default profile.",
            "sample-projects (disk), limits.processes",
            "This Mac cannot run virtual machines inside Macus.",
            "Macus has 3 GiB of free space. This instance needs 5 GiB.",
            "Your default profile has no root disk",
        ];
        for (name, text) in FORMS.into_iter().zip(shows) {
            assert!(tree.contains(name) && tree.contains(text), "{name}: {tree}");
            tree = click(window, "Next scenario");
        }
        for (name, title) in RESULTS.into_iter().zip([
            "debian was created and started",
            "debian-2 was created but did not start",
            "debian-3 was not created",
            "debian-3 was not created",
            "Creating debian-3 failed",
            "debian-3 exists",
            "Macus does not show debian-4",
            "It is not known whether debian-4 was created",
            "Macus refused to create debian-4",
            "debian-4 was not created",
            "debian-4 was not created",
            "debian-4 was not created",
            "debian-4 was not created",
        ]) {
            let mut tree = click(window, "create-send");
            for step in STAGES {
                if tree.contains(title) {
                    break;
                }
                assert!(tree.contains(step), "{name} {step}: {tree}");
                tree = click(window, "Next scenario");
            }
            assert!(tree.contains(title), "{name}: {tree}");
            // Refused or not sent, and the form is still there.
            if window.debug_bounds("create-send").is_none() {
                click(window, "create-instance");
            }
        }
        // What was made can be opened.
        click(window, "create-cancel");
        click(window, "instance-cell-1-0");
        let tree = click(window, "open-instance");
        assert!(tree.contains("The instance is not running"), "{tree}");
        assert!(tree.contains("Start debian-2 in project default"));
    }

    #[gpui_kit::test]
    fn history_shows_full_gateway_times_and_loss_markers_at_both_sizes(cx: &mut TestAppContext) {
        for (width, height) in [(960., 640.), (800., 540.)] {
            let window = open_review(cx);
            window.simulate_resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)));
            labels(window);
            let top = click(window, "go-history");
            assert!(top.contains("Live history · 50000 requests"));
            // The newest request is at the top, the oldest rows at the end.
            assert!(top.contains("2026-11-23T10:08:19.990Z") && !top.contains("T10:00:00.000Z"));
            window.simulate_keystrokes("tab tab end");
            let history = labels(window);
            for label in [
                "2026-11-23T10:00:00.000Z",
                "2026-11-23T10:00:00.040Z",
                "3 dropped before this was recorded",
                "Sequence gap: 2 before this was recorded",
                "3 dropped before this was recorded · Sequence gap: 2",
            ] {
                assert!(history.contains(label), "{label} at {width}");
            }
            // Rows 2, 3 and 4 follow lost records.
            assert_eq!(
                history
                    .matches("Records lost before this was recorded")
                    .count(),
                3
            );
        }
    }

    #[gpui_kit::test]
    fn history_uses_the_shared_filter_and_selection_in_both_appearances(cx: &mut TestAppContext) {
        let window = open_review(cx);
        window.simulate_resize(gpui_kit::size(gpui_kit::px(800.), gpui_kit::px(540.)));
        labels(window);
        assert!(click(window, "go-history").contains("Live history · 50000 requests"));
        window.simulate_keystrokes("p o s t");
        assert!(labels(window).contains("5000 requests"));
        window.simulate_keystrokes("down");
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let tree = appearance(window, mode);
            for label in [
                "SAMPLE DATA",
                "5000 requests",
                "Selected 1",
                "/sample-instances/49991",
                "post",
            ] {
                assert!(tree.contains(label), "{label}");
            }
        }
        for source in [
            "Catching up with local history",
            "Saved history",
            "Live history",
        ] {
            let tree = click(window, "Next scenario");
            assert!(tree.contains(source) && tree.contains("Selected 1"));
        }
        let blocked = click(window, "Next scenario");
        assert!(blocked.contains("Cannot verify local history"));
        assert!(!blocked.contains("post") && !blocked.contains("/sample-instances/"));
        window.simulate_keystrokes("escape");
        assert!(labels(window).contains("Not set up"));
    }

    /// Tab through the review's own buttons and measure each rendered focus
    /// ring, selected or not. The workspace tests cover the shared controls.
    #[test]
    fn every_review_button_shows_a_whole_ring() {
        use super::{Page, ring};
        use gpui_kit::{HeadlessAppContext, Hsla, Keystroke, NoopTextSystem, base::Root, px, rgb};
        use std::{collections::BTreeSet, sync::Arc};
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
            .open_window(gpui_kit::size(px(960.), px(640.)), |w, cx| {
                let review = cx.new(|cx| Review::new(w, cx));
                let layout = workspace_ui::WindowLayout::Toolbar;
                let desktop =
                    cx.new(|cx| workspace_ui::Desktop::new(review.clone(), layout, w, cx));
                views = Some((review, desktop.clone()));
                cx.new(|cx| Root::new(desktop, w, cx))
            })
            .expect("headless window")
            .into();
        app.simulate_window_scale_factor_change(window, ring::SCALE);
        let (review, desktop) = views.unwrap();
        // Kit's ring: the border in the focus color and a band around it.
        let kit = ring::Ring {
            width: 1.,
            radii: [workspace_ui::theme::CONTROL_RADIUS; 4],
            band: 3.,
        };
        for choice in [workspace_ui::Choice::Light, workspace_ui::Choice::Dark] {
            // The pages in the toolbar, and what each page adds.
            for (page, pinned, buttons) in [
                (Page::Status, false, TABS + 1),
                (Page::Omacus, false, TABS + 1),
                (Page::Setup, false, TABS + 1),
                (Page::Map, false, TABS + 1),
                (Page::Graph, false, TABS + 3),
                (Page::Logs, false, TABS + 1),
                (Page::Gallery, false, TABS + 1),
                (Page::Gallery, true, TABS + 1),
                // Next scenario and the user. The others have the ring of the
                // app.
                (Page::Terminal, false, TABS + 2),
                (Page::Artwork, false, TABS + 1),
            ] {
                app.update_window(window, |_, w, cx| {
                    desktop.update(cx, |d, cx| d.choose(choice, w, cx));
                    review.update(cx, |view, cx| {
                        (view.page, view.pinned, view.errors) = (page, pinned, page == Page::Logs);
                        cx.notify();
                    });
                    w.blur(cx);
                })
                .unwrap();
                let mut found = BTreeSet::new();
                // More presses than any page has controls.
                for _ in 0..TABS + 13 {
                    app.run_until_parked();
                    app.update_window(window, |_, w, cx| {
                        w.draw(cx).clear(cx);
                        w.dispatch_keystroke(Keystroke::parse("tab").unwrap(), cx);
                        w.draw(cx).clear(cx);
                    })
                    .unwrap();
                    let focus = app.update(|cx| super::palette(cx).focus);
                    let solid = app
                        .update_window(window, |_, w, _| {
                            let color = Hsla::from(rgb(focus));
                            let line = |q: &gpui_kit::Quad| q.border_widths.top.as_f32();
                            w.painted_quads()
                                .into_iter()
                                .filter(|q| q.border_color == color && line(q) == ring::SCALE)
                                .map(|q| q.bounds.map(|v| px(v.as_f32() / ring::SCALE)))
                                .reduce(|a, b| a.union(&b))
                        })
                        .unwrap();
                    // The shared controls draw a 2 px ring, or none here.
                    let Some(area) = solid else { continue };
                    let frame = ring::Frame::capture(&mut app, window);
                    if let Err(wrong) = frame.measure(area, kit, focus) {
                        panic!("{choice:?} {area:?}: {wrong}");
                    }
                    found.insert(format!("{:?}", area.origin));
                }
                assert_eq!(found.len(), buttons, "{choice:?}: {found:?}");
            }
        }
    }

    #[gpui_kit::test]
    fn every_scene_of_a_shell(cx: &mut TestAppContext) {
        use super::shell::{SCENES, Scene::*};
        let window = open_review(cx);
        for (width, height) in [(960., 640.), (800., 540.)] {
            window.simulate_resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)));
            labels(window);
            click(window, "Terminal");
            for (name, scene) in SCENES {
                let title = match scene {
                    Ready | BadUser => "No shell open",
                    Opening => "Opening a shell as root",
                    Open | WholeScreen | Bell | Behind => "Shell open as root",
                    Paused => "The instance is paused",
                    NotRunning | NotCurrent => "No shell can open now",
                    NoShell | NoSu | AgentSilent | Busy | NotOpened => "The shell did not open",
                    Ended | Status | Stopped | Gone | TimeLimit | Closed | Lost => "Shell ended",
                };
                let shown = match title {
                    "Shell open as root" => Some("shell open as root"),
                    "The instance is paused" => Some("paused"),
                    "Shell ended" => Some("shell ended"),
                    _ => None,
                };
                for mode in [ThemeMode::Dark, ThemeMode::Light] {
                    let tree = appearance(window, mode);
                    for text in [name, title] {
                        assert!(
                            tree.contains(&format!(r#""label": "{text}""#)),
                            "{name}: {text}"
                        );
                    }
                    match shown.map(|s| format!("Terminal, sample-web, {s}")) {
                        Some(label) => assert!(tree.contains(&label), "{name}: {label}"),
                        None => assert!(!tree.contains("Terminal, sample-web"), "{name}"),
                    }
                    let open = matches!(title.split(' ').next(), Some("Opening"))
                        || matches!(shown, Some("shell open as root" | "paused"));
                    // An element that is gone keeps no bounds.
                    let button = window.debug_bounds("open-shell");
                    assert_eq!(button.is_none(), open, "{name}");
                    let right = button.map_or(gpui_kit::px(0.), |b| b.right());
                    assert!(right <= gpui_kit::px(width), "{name}");
                }
                // A button that cannot open anything changes nothing.
                if matches!(scene, NotRunning | NotCurrent | Stopped | Gone | BadUser) {
                    assert!(click(window, "open-shell").contains(name), "{name}");
                }
                click(window, "Next scenario");
            }
        }
    }

    /// The tab in an instance that the reviewer opens from the list.
    #[gpui_kit::test]
    fn an_open_instance_has_the_terminal(cx: &mut TestAppContext) {
        let window = open_review(cx);
        click(window, "project-default");
        click(window, "instance-cell-3-0");
        click(window, "open-instance");
        click(window, "tab-Terminal");
        let tree = click(window, "open-shell");
        assert!(tree.contains("Terminal, sample-web, shell open as root"));
        window.simulate_input("x");
        labels(window);
        let tree = click(window, "back");
        assert!(tree.contains("End the shell in sample-web?"));
        click(window, "shell-end");
        assert!(labels(window).contains("Live list"));
    }

    #[gpui_kit::test]
    fn typed_text_goes_nowhere(cx: &mut TestAppContext) {
        let window = open_review(cx);
        click(window, "Terminal");
        let before = click(window, "open-shell");
        assert!(before.contains("ShellOpen") && before.contains("What you type goes nowhere."));
        let item = gpui_kit::ClipboardItem::new_string("marked-sample".into());
        window.update(|_, cx| cx.write_to_clipboard(item));
        window.simulate_input("marked-sample");
        window.simulate_keystrokes("enter cmd-v ctrl-c up");
        let after = labels(window);
        assert!(!after.contains("marked-sample"), "{after}");
        let nodes = |tree: &str| tree[tree.find("\"nodes\"").unwrap()..].to_owned();
        assert_eq!(nodes(&before), nodes(&after));
        // A new shell starts empty, also after a whole-screen program.
        let next = click(window, "Next scenario");
        assert!(next.contains("sample-monitor") && !next.contains("goes nowhere"));
    }

    #[gpui_kit::test]
    fn the_bell_marks_the_state_and_is_said_once(cx: &mut TestAppContext) {
        let window = open_review(cx);
        click(window, "Terminal");
        for _ in 0..4 {
            click(window, "Next scenario");
        }
        let marked = |window: &mut VisualTestContext| {
            let color = window.update(|_, cx| super::palette(cx).selection);
            let state = window.debug_bounds("shell-head").unwrap();
            window.update(|w, _| {
                let color = gpui_kit::Background::from(gpui_kit::rgb(color));
                let scale = w.scale_factor();
                w.painted_quads().iter().any(|quad| {
                    let top = quad.bounds.origin.y.as_f32() / scale;
                    let ours =
                        quad.background == color && (top - f32::from(state.top())).abs() < 1.;
                    // It stays within the round corners of the panel. GPUI draws
                    // it in parts, and a square one starts beside the corner.
                    let round = workspace_ui::theme::CARD_RADIUS - 1.;
                    let corner = quad.corner_radii.top_left.as_f32() / scale;
                    let shown = quad.bounds.intersect(&quad.content_mask.bounds);
                    let inside = shown.left().as_f32() / scale - f32::from(state.left());
                    assert!(!ours || corner >= round || inside >= round, "{quad:?}");
                    ours
                })
            })
        };
        let tree = labels(window);
        assert!(
            tree.contains("ShellBell") && tree.contains(r#""Bell""#),
            "{tree}"
        );
        assert!(marked(window));
        window
            .executor()
            .advance_clock(std::time::Duration::from_secs(1));
        // The words stay, so nothing is said twice.
        assert!(labels(window).contains(r#""Bell""#));
        assert!(!marked(window));
    }

    /// The terminal has its own copy, because it does not know the shared theme.
    #[gpui_kit::test]
    fn the_terminal_has_the_colors_of_the_page(cx: &mut TestAppContext) {
        use terminal::colors::{DARK, LIGHT};
        let window = open_review(cx);
        for (mode, colors) in [(ThemeMode::Light, LIGHT), (ThemeMode::Dark, DARK)] {
            appearance(window, mode);
            let p = window.update(|_, cx| super::palette(cx));
            let ours = (colors.background, colors.foreground, colors.selection);
            assert_eq!(ours, (p.canvas, p.text, p.selection));
        }
    }

    #[gpui_kit::test]
    fn every_setup_scene_can_be_reached(cx: &mut TestAppContext) {
        use super::setup::{SCENES, Scene::*};
        use gpui_kit::{px, size};
        for (width, height) in [(960., 640.), (800., 540.)] {
            let window = open_review(cx);
            window.simulate_resize(size(px(width), px(height)));
            labels(window);
            click(window, "Setup");
            let mut pages = std::collections::BTreeSet::new();
            for (name, scene, keys) in SCENES {
                let heading = match scene {
                    Welcome | Moved | Checking => "A safe place for your agents",
                    Review | Existing | Changed => "Set up Macus",
                    Homebrew | Other => "Macus is already set up",
                    Missing => "The copy of Macus that was set up is missing",
                    Impossible => "Macus cannot be set up yet",
                    Incompatible => "This version of Macus does not fit the app",
                    Unclear => "This Mac could not be checked",
                    Refused => "Setup could not start",
                    Silent => "Setup has not reported anything yet",
                    Downloading | Stalled | Unpacking => "Downloading Linux",
                    FirstBoot => "Starting Linux",
                    SecondRun => "Starting the Macus services",
                    DownloadFailed | BootFailed => "Setup failed",
                    Interrupted => "Setup was interrupted",
                    Ready => "Macus is running",
                };
                let at = format!("{name} at {width}");
                for key in keys.split_whitespace() {
                    press(window, key);
                }
                for mode in [ThemeMode::Dark, ThemeMode::Light] {
                    let tree = appearance(window, mode);
                    for text in [name, heading] {
                        let label = format!(r#""label": "{text}""#);
                        assert!(tree.contains(&label), "{at}: {text}: {tree}");
                    }
                    // The first run has the window to itself.
                    assert!(window.debug_bounds("workspace-sidebar").is_none(), "{at}");
                    if mode == ThemeMode::Light {
                        let said = tree.lines().filter(|line| line.contains(r#""label""#));
                        let said: String = said.filter(|line| !line.contains(name)).collect();
                        assert!(pages.insert(said), "{at} is shown twice");
                    }
                }
                let next = window.debug_bounds("Next scenario").unwrap();
                assert!(next.right() <= px(width), "{at}");
                let banner = window.debug_bounds("sample-banner").unwrap();
                let page = window.debug_bounds("setup").unwrap();
                assert!(banner.bottom() <= page.top(), "{at}");
                assert!(page.size.height > px(300.), "{at}: {page:?}");
                click(window, "Next scenario");
            }
            // Connect is next. The other pages keep their own scenes.
            assert!(labels(window).contains("ConnectNotConnected"));
            assert!(click(window, "Status").contains("Healthy"));
            assert!(click(window, "Terminal").contains("No shell open"));
        }
    }

    #[gpui_kit::test]
    fn every_scene_of_the_artwork_can_be_reached(cx: &mut TestAppContext) {
        use super::artwork::SCENES;
        let window = open_review(cx);
        let mut tree = click(window, "Artwork");
        for (name, _) in SCENES {
            assert!(tree.contains(name), "{name}");
            // Tiles stand beside their own text. Every other scene is one image
            // that says what it shows.
            let image = tree.contains(r#""Image""#) && tree.contains("icture of");
            assert_eq!(image, !name.starts_with("Tiles"), "{name}: {tree}");
            tree = click(window, "Next scenario");
        }
        assert!(tree.contains(SCENES[0].0), "after the last comes the first");
    }

    #[gpui_kit::test]
    fn every_scene_of_a_request_can_be_reached(cx: &mut TestAppContext) {
        let window = open_review(cx);
        window.simulate_resize(gpui_kit::size(gpui_kit::px(1300.), gpui_kit::px(1000.)));
        // It shows nothing before its page opens.
        assert!(window.debug_bounds("request-card").is_none());
        click(window, "Requests");
        for (name, _) in (0..).map_while(super::requests::scene) {
            assert!(labels(window).contains(&format!("\"{name}\"")), "{name}");
            assert!(window.debug_bounds("request-card").is_some(), "{name}");
            if name == "RequestAbovePanel" {
                // The second step is in the window.
                let tree = click(window, "request-third");
                assert!(tree.contains("Make this the new normal?"));
                click(window, "request-approve");
                assert!(labels(window).contains("The card is closed."));
            }
            click(window, "Next scenario");
        }
        assert!(labels(window).contains("\"RequestOpen\""));
        click(window, "Status");
        assert!(window.debug_bounds("request-card").is_none());
    }

    /// Also that no two scenes share a name, whichever file they are in.
    #[gpui_kit::test]
    fn every_scene_of_the_other_pages_opens_by_name(cx: &mut TestAppContext) {
        let window = open_review(cx);
        let mut names = std::collections::BTreeSet::new();
        for page in &super::PAGES {
            let mut tree = click(window, page.title);
            for (name, _) in (0..).map_while(page.scene) {
                assert!(names.insert(name), "{name} is there twice");
                assert!(tree.contains(&format!("\"{name}\"")), "{name}");
                tree = click(window, "Next scenario");
            }
            let first = (page.scene)(0).expect(page.title).0;
            assert!(tree.contains(&format!("\"{first}\"")), "after the last");
        }
    }

    #[gpui_kit::test]
    fn every_scene_of_settings_can_be_reached(cx: &mut TestAppContext) {
        use super::settings;
        use gpui_kit::{px, size};
        for width in [960., 800.] {
            let window = open_review(cx);
            window.simulate_resize(size(px(width), px(640.)));
            labels(window);
            let mut tree = click(window, "Settings");
            for (name, _) in (0..).map_while(settings::scene) {
                assert!(tree.contains(name), "{name} at {width}");
                for tab in ["General", "Agents", "This Mac"] {
                    assert!(tree.contains(tab), "{tab} in {name}");
                }
                tree = click(window, "Next scenario");
            }
            assert!(tree.contains("Appearance: System"), "the first comes again");
        }
    }

    #[gpui_kit::test]
    fn every_scene_of_connect_and_ready_can_be_reached(cx: &mut TestAppContext) {
        use super::{agents, setup};
        use gpui_kit::{px, size};
        for (width, height) in [(960., 640.), (800., 540.)] {
            let window = open_review(cx);
            window.simulate_resize(size(px(width), px(height)));
            labels(window);
            click(window, "Setup");
            for _ in setup::SCENES {
                click(window, "Next scenario");
            }
            let mut pages = std::collections::BTreeSet::new();
            let mut scenes = 0;
            while let Some((name, keys)) = agents::scene(scenes) {
                let at = format!("{name} at {width}");
                let (page, heading) = match name {
                    "ReadyFirst" => ("ready", "It’s yours. Let someone in."),
                    _ if name.starts_with("Ready") => ("ready", "Connect an agent"),
                    _ => ("connect", "Let the app in"),
                };
                for key in keys.split_whitespace() {
                    press(window, key);
                }
                for mode in [ThemeMode::Dark, ThemeMode::Light] {
                    let tree = appearance(window, mode);
                    for text in [name, heading] {
                        let label = format!(r#""label": "{text}""#);
                        assert!(tree.contains(&label), "{at}: {text}: {tree}");
                    }
                    // Outside the first run the page stands beside the sidebar.
                    let sidebar = window.debug_bounds("workspace-sidebar").is_some();
                    let first = page == "connect" || name == "ReadyFirst";
                    assert_eq!(sidebar, !first, "{at}");
                    if mode == ThemeMode::Light {
                        let said = tree.lines().filter(|line| line.contains(r#""label""#));
                        let said: String = said.filter(|line| !line.contains(name)).collect();
                        assert!(pages.insert(said), "{at} is shown twice");
                    }
                }
                let next = window.debug_bounds("Next scenario").unwrap();
                assert!(next.right() <= px(width), "{at}");
                let banner = window.debug_bounds("sample-banner").unwrap();
                let page = window.debug_bounds(page).unwrap();
                assert!(banner.bottom() <= page.top(), "{at}");
                assert!(page.size.height > px(300.), "{at}: {page:?}");
                click(window, "Next scenario");
                scenes += 1;
            }
            assert_eq!(scenes, agents::CONNECT.len() + agents::SCENES.len());
            // Around to the first one.
            assert!(labels(window).contains("SetupWelcome"));
        }
    }

    #[gpui_kit::test]
    fn connect_and_ready_follow_each_other(cx: &mut TestAppContext) {
        let window = open_review(cx);
        click(window, "Setup");
        for _ in super::setup::SCENES {
            click(window, "Next scenario");
        }
        press(window, "tab");
        assert!(press(window, "enter").contains("Connecting"));
    }

    #[gpui_kit::test]
    fn every_omacus_situation_can_be_reached(cx: &mut TestAppContext) {
        use super::omacus::{SCENARIOS, Scenario::*};
        use gpui_kit::{px, size};
        let window = open_review(cx);
        for (width, height) in [(960., 640.), (800., 540.), (480., 320.)] {
            window.simulate_resize(size(px(width), px(height)));
            labels(window);
            let mut tree = click(window, "Omacus");
            for (name, scenario) in SCENARIOS {
                let (heading, state) = match scenario {
                    Ready | LongHost => ("Omacus is ready", "Ready"),
                    Starting => ("Omacus is starting", "Starting"),
                    Failed => ("Omacus can't reach ExOS", "Failed"),
                    Connecting => ("Connecting to Omacus", "Connecting"),
                    Checking => ("Checking Omacus again", "Connecting"),
                    Lost | LostEarlier => ("Omacus isn't answering", "Not answering"),
                    NotRunning => ("Omacus isn't running", "Offline"),
                    NoResponse => ("Omacus isn't responding", "Offline"),
                    NotSetUp => ("Omacus isn't set up", "Not set up"),
                    NotOwner => ("No access to Omacus", "No access"),
                    NotVerified => ("Omacus can't be verified", "Not verified"),
                    Version => ("Omacus and this app don't match", "Incompatible"),
                    Unreadable => ("Omacus sent an unreadable reply", "Incompatible"),
                    Unchecked => ("This build can't connect to Omacus", "Not checked"),
                };
                let at = format!("{name} at {width}");
                for mode in [ThemeMode::Dark, ThemeMode::Light] {
                    // It also checks the label.
                    tree = appearance(window, mode);
                    let label = |text: &str| tree.contains(&format!(r#""label": "{text}""#));
                    let device = format!("This computer, {state}");
                    assert!(
                        label(name) && label(heading) && label(&device),
                        "{at}: {tree}"
                    );
                    let verified = matches!(
                        scenario,
                        Ready | LongHost | Starting | Failed | Checking | Lost | LostEarlier
                    );
                    assert_eq!(tree.contains("exos-sample-"), verified, "{at}");
                    // The 23rd or the 24th, by the time zone of the computer.
                    let day = tree.contains(" November 2026 at ");
                    assert_eq!(day, scenario == LostEarlier, "{at}");
                    for macus in ["Instances", "History", "Cedar Lab"] {
                        assert!(!tree.contains(macus), "{at}: {macus}");
                    }
                }
                let banner = window.debug_bounds("sample-banner").unwrap();
                let shown = window.debug_bounds("workspace-sidebar").unwrap();
                assert!(
                    banner.bottom() <= shown.top() && banner.right() <= px(width),
                    "{at}"
                );
                assert!(shown.size.height > px(100.), "{at}: {shown:?}");
                let next = window.debug_bounds("Next scenario").unwrap();
                assert!(next.right() <= px(width), "{at}");
                tree = click(window, "Next scenario");
            }
            // Macus keeps its own scenario.
            assert!(tree.contains("Omacus is ready"));
            let macus = click(window, "Status");
            assert!(macus.contains("Healthy") && !macus.contains("exos-sample-"));
        }
    }

    #[gpui_kit::test]
    fn graph_selection_replaces_the_inspector(cx: &mut TestAppContext) {
        let window = open_review(cx);
        assert!(click(window, "Graph").contains("Accepts the local read request"));
        let runtime = click(window, "Runtime");
        assert!(runtime.contains("Reports service health"));
        assert!(!runtime.contains("Accepts the local read request"));
        assert!(click(window, "Workspace").contains("Shows the last authorized snapshot"));
        assert!(click(window, "Status").contains("Macus is ready"));
    }

    #[gpui_kit::test]
    fn errors_only_filters_and_restores_requests(cx: &mut TestAppContext) {
        let window = open_review(cx);
        let all = click(window, "Logs");
        assert!(all.contains("50000 sample requests"));
        assert!(all.contains("Request 1, GET /runtime, status 200"));
        let errors = click(window, "Errors only");
        assert!(errors.contains("5000 sample requests"));
        assert!(errors.contains("Request 10, GET /runtime, status 503"));
        assert!(!errors.contains("status 200"));
        let restored = click(window, "Errors only");
        assert!(restored.contains("50000 sample requests"));
        assert!(restored.contains("Request 1, GET /runtime, status 200"));
    }
}
