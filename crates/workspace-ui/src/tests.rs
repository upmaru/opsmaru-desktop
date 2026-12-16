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
