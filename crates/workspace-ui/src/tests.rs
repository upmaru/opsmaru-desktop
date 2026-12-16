use super::Workspace;
use gpui_kit::{TestAppContext, VisualTestContext};
use observation::{Event, Health, Observation, PROTOCOL, Product, Snapshot};

fn observe(event: Event) -> Observation {
    let mut obs = Observation::new(Product::Macus, "Test installation");
    let generation = obs.begin();
    assert!(obs.apply(&generation, event));
    obs
}

fn tree(cx: &mut VisualTestContext) -> String {
    cx.run_until_parked();
    cx.update(|window, app| {
        window.draw(app).clear(app);
        window.debug_a11y_tree_json().expect("accessibility tree")
    })
}

#[gpui_kit::test]
fn startup_diagnostics(cx: &mut TestAppContext) {
    cx.update(super::initialize);
    for (obs, label) in [
        (
            Observation::new(Product::Omacus, "Default"),
            "Adapter unavailable",
        ),
        (observe(Event::Missing), "Setup required"),
        (observe(Event::Offline), "Offline"),
        (observe(Event::Denied), "Access denied"),
        (observe(Event::Incompatible), "Incompatible version"),
    ] {
        let (_, window) = cx.add_window_view(|w, cx| Workspace::new(obs, w, cx));
        window.simulate_accessibility_activation();
        let labels = tree(window);
        assert!(
            labels.contains(&format!(
                "{label}. Service health: Unknown. Freshness: Unavailable."
            )),
            "{labels}"
        );
        assert!(labels.contains("Unverified"));
        assert!(!labels.contains("Sign in"));
    }
}

#[gpui_kit::test]
fn keyboard_selection_survives_status_refresh(cx: &mut TestAppContext) {
    cx.update(super::initialize);
    let status = |health| {
        observe(Event::Authenticated(Snapshot {
            principal: "owner".into(),
            target: "Host A".into(),
            protocol: PROTOCOL,
            health,
            access_history: false,
        }))
    };
    let (view, window) =
        cx.add_window_view(|w, cx| Workspace::new(status(Health::Starting), w, cx));
    window.simulate_accessibility_activation();
    let overview = tree(window);
    assert!(
        overview.contains("Overview") && overview.contains("Target: Host A"),
        "{overview}"
    );
    window.simulate_keystrokes("down");
    let labels = tree(window);
    assert!(
        labels.contains("Status only") && !labels.contains("VM controls"),
        "{labels}"
    );
    assert!(labels.contains("Connection") && labels.contains("TabList"));
    view.update(window, |v, cx| v.replace(status(Health::Ready), cx));
    let updated = tree(window);
    assert!(updated.contains("Connected. Service health: Ready. Freshness: Current."));
    window.update(|w, app| {
        assert_eq!(view.read(app).page, 1);
        assert!(view.read(app).focus[1].is_focused(w));
    });
    view.update(window, |v, cx| v.replace(observe(Event::Denied), cx));
    let denied = tree(window);
    assert!(denied.contains("Access denied") && !denied.contains("Host A"));
    window.simulate_keystrokes("up");
    window.update(|w, app| assert!(view.read(app).focus[0].is_focused(w)));
}

#[gpui_kit::test]
fn access_page_filters_saved_rows_and_clears_on_denial(cx: &mut TestAppContext) {
    cx.update(super::initialize);
    use observation::{Access, Update};
    let (view, window) = cx.add_window_view(|w, cx| {
        let mut view = Workspace::new(observe(Event::Offline), w, cx);
        view.bind(w, cx, |_, _| {});
        view
    });
    window.simulate_accessibility_activation();
    assert!(tree(window).contains("Access history"));
    window.simulate_keystrokes("up");
    view.update(window, |v, cx| {
        v.receive(
            Update {
                observation: observe(Event::Offline),
                detail: String::new(),
                access: Some(Access {
                    label: "Saved history",
                    rows: vec![
                        ("a".into(), "GET /instances".into()),
                        ("b".into(), "POST /images".into()),
                    ]
                    .into(),
                }),
            },
            cx,
        )
    });
    let saved = tree(window);
    assert!(
        saved.contains("Saved history · 2 requests") && saved.contains("GET /instances"),
        "{saved}"
    );
    window.simulate_keystrokes("z z");
    assert!(tree(window).contains("0 requests"));
    for arrow in ["up", "down"] {
        window.simulate_keystrokes(arrow);
        let empty = tree(window);
        assert!(
            empty.contains("Filter · zz") && empty.contains("0 requests"),
            "{arrow}"
        );
    }
    window.simulate_keystrokes("escape");
    assert!(tree(window).contains("Saved history · 2 requests"));
    window.simulate_keystrokes("p o s t");
    let filtered = tree(window);
    assert!(
        filtered.contains("POST /images") && !filtered.contains("GET /instances"),
        "{filtered}"
    );
    window.simulate_keystrokes("down");
    view.update(window, |v, cx| {
        v.receive(
            Update {
                observation: observe(Event::Denied),
                detail: "Authorization refused".into(),
                access: None,
            },
            cx,
        )
    });
    let denied = tree(window);
    assert!(!denied.contains("/images") && !denied.contains("Filter · post"));
    assert!(denied.contains("Authorization refused"));
}
