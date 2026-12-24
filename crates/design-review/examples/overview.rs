//! Opt-in, offline rendering through GPUI's platform renderer. No screen capture.
#[path = "../src/sample.rs"]
mod sample;

use gpui_kit::{
    Context, Entity, HeadlessAppContext, IntoElement, Keystroke, Render, Window, div, prelude::*,
    px, rgb, size,
};
use observation::{
    Event, Health, InstanceState, Instances, Observation, PROTOCOL, Product, Snapshot, Update,
};
use std::{future::ready, path::PathBuf, rc::Rc, sync::Arc};
use workspace_ui::{
    Choice, Desktop, Installation, Location, Registration, WindowLayout, Workspace, theme,
};

struct Preview(Entity<Desktop<Workspace>>);

impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette(cx);
        div().size_full().relative().child(self.0.clone()).child(
            div()
                .absolute()
                .left(px(20.))
                // Between the pages and the local device, where the sidebar is
                // empty on both platforms.
                .bottom(px(92.))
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
        access: None,
        instances: None,
        opened: None,
    }
}

/// The keys that reach each frame from the one before it. The end of Overview
/// shows the Inspect cards, which stack in the smaller window.
const FRAMES: [(&str, &str); 5] = [
    ("overview", ""),
    ("overview-end", "end"),
    ("instances", "down"),
    ("connection", "down"),
    ("history", "down"),
];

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
        row.project = "sample-project-with-a-long-name-".repeat(6);
        row.name = "sample-instance-with-a-long-name-".repeat(6);
        row.kind = "sample-type-with-a-long-name-".repeat(6);
        row.status = "Sample status with a long name ".repeat(6);
        row.image = Some("Sample image with a long name ".repeat(6));
    }
    Update {
        observation,
        detail: String::new(),
        access: None,
        instances: Some(Instances {
            state: InstanceState::Current,
            rows: rows.into_iter().map(Arc::new).collect(),
            more: false,
        }),
        opened: None,
    }
}

/// Facts for the App installation section. The check runs only when asked.
fn installation() -> Installation {
    Installation {
        location: Location::OutsideApplications,
        inspect: Some(Rc::new(|| Box::pin(ready(Registration::None)))),
    }
}

fn main() {
    let out = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("Pass a new directory for the synthetic PNGs"),
    );
    std::fs::create_dir(&out).expect("Output directory must be new");
    let text = gpui_kit::platform::current_platform(true).text_system();
    use sample::Scenario::*;
    let states = sample::SCENARIOS
        .map(|(name, scenario)| (name, Some(scenario)))
        .into_iter()
        .chain([("Connecting", None), ("LongNames", None)]);
    for (name, scenario) in states {
        let long = name == "LongNames";
        let update = || match scenario {
            Some(scenario) => sample::sample(scenario),
            None if long => long_names(),
            None => connecting(),
        };
        // Overview shows every connection state. These five also show the other
        // pages, and the states of the list need only theirs.
        let every_page = long || matches!(scenario, Some(Healthy | Interrupted | Missing | Denied));
        let frames = if every_page {
            &FRAMES[..]
        } else if scenario.is_some_and(|s| s.list_only()) {
            &FRAMES[2..3]
        } else {
            &FRAMES[..1]
        };
        for (width, height) in [(800, 540), (960, 640)] {
            let mut app = HeadlessAppContext::with_platform(
                text.clone(),
                Arc::new(workspace_ui::assets::Source),
                gpui_kit::platform::current_headless_renderer,
            );
            app.update(workspace_ui::initialize);
            let mut selected = None;
            let first = update();
            let handle = app
                .open_window(size(px(width as f32), px(height as f32)), |window, cx| {
                    let workspace = cx.new(|cx| {
                        let mut view = Workspace::new(first.observation.clone(), window, cx);
                        view.receive(first, cx);
                        view.bind(window, cx, |_, _| {});
                        view.offer_instances(|| {}, cx);
                        if long {
                            view.present(installation(), cx);
                        }
                        view
                    });
                    let desktop = cx.new(|cx| {
                        Desktop::new(workspace.clone(), WindowLayout::Sidebar, window, cx)
                    });
                    selected = Some((workspace, desktop.clone()));
                    let preview = cx.new(|_| Preview(desktop));
                    cx.new(|cx| gpui_kit::base::Root::new(preview, window, cx))
                })
                .expect("Headless window");
            let (workspace, desktop) = selected.unwrap();
            for &(page, keys) in frames {
                // Lay out the page first, because scrolling needs its height.
                app.update_window(handle.into(), |_, w, cx| {
                    w.draw(cx).clear(cx);
                    if !keys.is_empty() {
                        w.dispatch_keystroke(Keystroke::parse(keys).unwrap(), cx);
                    }
                })
                .unwrap();
                // The workspace keeps the data of these pages only while open.
                if matches!(page, "instances" | "history") {
                    let mut update = update();
                    if page == "history" {
                        update.access = Some(observation::Access {
                            source: sample::source(scenario.unwrap_or(Healthy)),
                            ..sample::history(1000)
                        });
                    }
                    app.update(|cx| workspace.update(cx, |view, cx| view.receive(update, cx)));
                }
                for (label, choice) in [("light", Choice::Light), ("dark", Choice::Dark)] {
                    app.update_window(handle.into(), |_, w, cx| {
                        desktop.update(cx, |d, cx| d.choose(choice, w, cx))
                    })
                    .unwrap();
                    app.run_until_parked();
                    app.update_window(handle.into(), |_, w, cx| w.draw(cx).clear(cx))
                        .unwrap();
                    let image = app
                        .capture_screenshot(handle.into())
                        .expect("GPUI renderer");
                    image
                        .save(out.join(format!("{name}-{page}-{width}-{label}.png")))
                        .expect("Write synthetic frame");
                }
            }
        }
    }
}
