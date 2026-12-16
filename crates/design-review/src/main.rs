//! All scenarios are generated in memory. There is no product adapter here.
use gpui_kit::{
    Context, Entity, IntoElement, Render, Role, Window, div, prelude::*, px, rgb, uniform_list,
};
use observation::{Event, Health, Observation, PROTOCOL, Product, Snapshot};
use workspace_ui::{Workspace, launch};

const TITLE: &str = "Opsmaru Design Review · Synthetic data";
const LABEL: &str = "SAMPLE DATA";
const SCENARIOS: [&str; 6] = [
    "Healthy",
    "Starting",
    "Disconnected",
    "Denied",
    "Missing",
    "Offline",
];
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

fn sample(index: usize) -> Observation {
    let mut obs = Observation::new(Product::Macus, "Sample installation");
    let generation = obs.begin();
    let event = match index {
        3 => Event::Denied,
        4 => Event::Missing,
        5 => Event::Offline,
        _ => Event::Authenticated(Snapshot {
            principal: "sample-owner".into(),
            target: "Cedar Lab 07".into(),
            health: if index == 1 {
                Health::Starting
            } else {
                Health::Ready
            },
            protocol: PROTOCOL,
            access_history: false,
        }),
    };
    obs.apply(&generation, event);
    if index == 2 {
        obs.apply(&generation, Event::Offline);
    }
    obs
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Status,
    Graph,
    Logs,
}

struct Review {
    workspace: Entity<Workspace>,
    page: Page,
    scenario: usize,
    node: usize,
    errors: bool,
}

fn button(label: &'static str, selected: Option<bool>) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(label)
        .debug_selector(|| label.to_string())
        .role(Role::Button)
        .aria_label(label)
        .when_some(selected, |button, active| {
            button.aria_toggled(if active {
                gpui_kit::Toggled::True
            } else {
                gpui_kit::Toggled::False
            })
        })
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .px_3()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(rgb(if selected == Some(true) {
            0x7cc9ff
        } else {
            0x475871
        }))
        .bg(rgb(if selected == Some(true) {
            0x225ac8
        } else {
            0x24354b
        }))
        .text_color(rgb(0xffffff))
        .hover(|s| s.bg(rgb(0x385f96)))
        .focus_visible(|s| s.border_color(rgb(0xffd666)))
        .child(label)
}

impl Review {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            workspace: cx.new(|cx| Workspace::new(sample(0), window, cx)),
            page: Page::Status,
            scenario: 0,
            node: 0,
            errors: false,
        }
    }

    fn graph(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut flow = div().flex().gap_3().items_center();
        for (i, (title, _)) in NODES.iter().enumerate() {
            if i > 0 {
                flow = flow.child("→");
            }
            flow = flow.child(button(title, Some(i == self.node)).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.node = i;
                    cx.notify();
                },
            )));
        }
        let (name, detail) = NODES[self.node];
        div()
            .flex()
            .flex_col()
            .gap_6()
            .p_8()
            .child(div().text_2xl().child("Observation flow"))
            .child(flow)
            .child(
                div()
                    .id("inspector")
                    .role(Role::Status)
                    .aria_label(format!("{name}. {detail}"))
                    .bg(rgb(0xffffff))
                    .rounded_lg()
                    .p_5()
                    .child(div().text_lg().mb_2().child(name))
                    .child(detail),
            )
    }

    fn logs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // Every tenth request fails. Map visible indices directly without scanning the log.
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
                    .child(button("Errors only", Some(errors)).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.errors = !this.errors;
                            cx.notify();
                        },
                    )))
                    .child(
                        div()
                            .id("count")
                            .role(Role::Status)
                            .aria_label(format!("{count} sample requests"))
                            .child(format!("{count} sample requests")),
                    ),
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
                                    ("503", 0xa43921)
                                } else {
                                    ("200", 0x08694d)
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
                                    .bg(rgb(if id % 2 == 0 { 0xffffff } else { 0xf2f5fa }))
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
        let mut bar = div()
            .flex()
            .items_center()
            .gap_2()
            .px_4()
            .py_3()
            .bg(rgb(0x142237))
            .text_color(rgb(0xffffff))
            .text_sm()
            .child(
                div()
                    .id("sample")
                    .role(Role::Status)
                    .aria_label(LABEL)
                    .mr_3()
                    .text_color(rgb(0xffd666))
                    .child(LABEL),
            );
        for (title, page) in [
            ("Status", Page::Status),
            ("Graph", Page::Graph),
            ("Logs", Page::Logs),
        ] {
            bar = bar.child(button(title, Some(self.page == page)).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.page = page;
                    cx.notify();
                },
            )));
        }
        let content = match self.page {
            Page::Status => {
                bar = bar
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("scenario")
                            .role(Role::Status)
                            .aria_label(SCENARIOS[self.scenario])
                            .child(SCENARIOS[self.scenario]),
                    )
                    .child(button("Next scenario", None).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.scenario = (this.scenario + 1) % SCENARIOS.len();
                            this.workspace
                                .update(cx, |view, cx| view.replace(sample(this.scenario), cx));
                            cx.notify();
                        },
                    )));
                self.workspace.clone().into_any_element()
            }
            Page::Graph => self.graph(cx).into_any_element(),
            Page::Logs => self.logs(cx).into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0xf2f5fa))
            .text_color(rgb(0x18283b))
            .child(bar)
            .child(div().flex().flex_1().min_h_0().child(content))
    }
}

fn main() {
    launch("com.upmaru.opsmaru.design-review", TITLE, |w, cx| {
        cx.new(|cx| Review::new(w, cx))
    });
}

#[cfg(test)]
mod tests {
    use super::{SCENARIOS, sample};
    use observation::Connection::*;

    #[test]
    fn states_are_distinct() {
        assert_eq!(
            std::array::from_fn::<_, { SCENARIOS.len() }, _>(|i| sample(i).connection()),
            [Live, Live, Stale, Denied, Missing, Offline]
        );
        assert!(sample(3).snapshot().is_none());
    }
}

// GPUI records button bounds only in debug builds with test support.
#[cfg(all(test, debug_assertions))]
mod interactions {
    use super::{LABEL, Review};
    use gpui_kit::{TestAppContext, VisualTestContext};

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
        let (_, window) = cx.add_window_view(Review::new);
        window.simulate_accessibility_activation();
        let status = labels(window);
        assert!(status.contains("Healthy") && status.contains("Cedar Lab 07"));
        window
    }

    fn click(window: &mut VisualTestContext, button: &'static str) -> String {
        let center = window.debug_bounds(button).expect(button).center();
        window.simulate_click(center, Default::default());
        labels(window)
    }

    #[gpui_kit::test]
    fn next_scenario_updates_the_workspace(cx: &mut TestAppContext) {
        let window = open_review(cx);
        assert!(click(window, "Next scenario").contains("Service health: Starting"));
        assert!(click(window, "Next scenario").contains("Freshness: Stale"));
        let denied = click(window, "Next scenario");
        assert!(denied.contains("Access denied") && !denied.contains("Cedar Lab 07"));
        assert!(click(window, "Next scenario").contains("Setup required"));
        assert!(click(window, "Next scenario").contains("Offline"));
        let healthy = click(window, "Next scenario");
        assert!(healthy.contains("Healthy") && healthy.contains("Service health: Ready"));
    }

    #[gpui_kit::test]
    fn graph_selection_replaces_the_inspector(cx: &mut TestAppContext) {
        let window = open_review(cx);
        assert!(click(window, "Graph").contains("Accepts the local read request"));
        let runtime = click(window, "Runtime");
        assert!(runtime.contains("Reports service health"));
        assert!(!runtime.contains("Accepts the local read request"));
        assert!(click(window, "Workspace").contains("Shows the last authorized snapshot"));
        assert!(click(window, "Status").contains("Cedar Lab 07"));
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
