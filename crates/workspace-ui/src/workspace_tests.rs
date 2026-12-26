//! Going from page to page, and what the adapter learns of it.
use crate::{
    Workspace,
    tests::{activate, observe, sample_row, tree},
};
use gpui_kit::TestAppContext;
use observation::{Event, Health, Observation, PROTOCOL, Page, Product, Snapshot};

#[gpui_kit::test]
fn keyboard_selection_survives_status_refresh(cx: &mut TestAppContext) {
    cx.update(crate::initialize);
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
    assert!(
        labels.contains("Local workspace, Connection, Host A") && labels.contains("Navigation")
    );
    view.update(window, |v, cx| {
        v.receive(
            observation::Update {
                observation: status(Health::Ready),
                detail: "Upgrade · verifying · Instance access closed".into(),
                access: None,
                instances: None,
                opened: None,
            },
            cx,
        )
    });
    let updated = tree(window);
    assert!(updated.contains("Instance access closed"));
    assert!(updated.contains("Connected. Service health: Ready. Freshness: Current."));
    window.update(|w, app| {
        assert_eq!(view.read(app).page, Page::Connection);
        assert!(view.read(app).focus(Page::Connection).is_focused(w));
    });
    view.update(window, |v, cx| v.replace(observe(Event::Denied), cx));
    let denied = tree(window);
    assert!(denied.contains("Access denied") && !denied.contains("Host A"));
    assert!(!denied.contains("Instance access closed") && !denied.contains("Status only"));
    window.simulate_keystrokes("up");
    window.update(|w, app| assert!(view.read(app).focus(Page::Overview).is_focused(w)));
}

#[gpui_kit::test]
fn kit_navigation_and_capability_removal(cx: &mut TestAppContext) {
    use observation::{Access, Update};
    use std::{cell::RefCell, rc::Rc};
    cx.update(crate::initialize);
    let calls = Rc::new(RefCell::new(vec![]));
    let record = calls.clone();
    let (view, w) = cx.add_window_view(|w, cx| {
        let mut workspace = Workspace::new(observe(Event::Offline), w, cx);
        workspace.bind(w, cx, move |visible, history| {
            record.borrow_mut().push((visible, history))
        });
        workspace
    });
    w.simulate_accessibility_activation();
    assert!(tree(w).contains("Access history"));
    for (page, key) in [(Page::Connection, "enter"), (Page::History, "space")] {
        w.update(|w, cx| w.focus_next(cx));
        w.update(|w, cx| assert!(view.read(cx).focus(page).is_focused(w)));
        activate(w, key);
        w.update(|_, cx| assert_eq!(view.read(cx).page, page));
    }
    view.update(w, |v, cx| {
        v.receive(
            Update {
                observation: observe(Event::Offline),
                detail: String::new(),
                access: Some(Access {
                    source: observation::AccessSource::Saved,
                    context: Default::default(),
                    rows: vec![sample_row("a", "GET", "/prior")].into(),
                }),
                instances: None,
                opened: None,
            },
            cx,
        )
    });
    assert!(tree(w).contains("/prior"));
    view.update(w, |v, cx| {
        v.replace(Observation::new(Product::Omacus, "Other"), cx)
    });
    let labels = tree(w);
    assert!(
        labels.contains("History is unavailable") && labels.contains("Showing Now."),
        "{labels}"
    );
    assert!(!labels.contains("Access history") && !labels.contains("/prior"));
    assert_eq!(calls.borrow().last(), Some(&(false, Page::Now)));
    w.update(|w, cx| {
        assert!(view.read(cx).focus(Page::Now).is_focused(w));
        assert!(view.read(cx).history.blocked());
    });
    activate(w, "enter");
    assert!(!tree(w).contains("History is unavailable"));
    w.update(|_, cx| assert_eq!(view.read(cx).page, Page::Now));
}

/// An adapter learns only whether its own product is on screen.
#[gpui_kit::test]
fn an_omacus_adapter_follows_the_window(cx: &mut TestAppContext) {
    use gpui_kit::WindowVisibility;
    use std::{cell::RefCell, rc::Rc};
    cx.update(crate::initialize);
    let calls = Rc::new(RefCell::new(vec![]));
    let record = calls.clone();
    let (view, w) = cx.add_window_view(|w, cx| {
        let mut view = Workspace::new(Observation::new(Product::Omacus, "Default"), w, cx);
        view.bind(w, cx, move |visible, _| record.borrow_mut().push(visible));
        view
    });
    assert_eq!(*calls.borrow(), [true]);
    for (visibility, shown) in [
        (WindowVisibility::Hidden, false),
        (WindowVisibility::Visible, true),
    ] {
        w.simulate_visibility_change(visibility);
        w.run_until_parked();
        assert_eq!(calls.borrow().last(), Some(&shown));
    }
    view.update(w, |v, cx| {
        v.replace(Observation::new(Product::Macus, "Other"), cx)
    });
    assert_eq!(calls.borrow().last(), Some(&false));
}
