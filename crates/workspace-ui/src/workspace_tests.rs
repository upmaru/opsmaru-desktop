//! Going from page to page, and what the adapter learns of it.
use crate::{
    Workspace,
    place::Place,
    sidebar::tests::App,
    tests::{activate, announced, labels, observe, sample_row, tree},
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
    let first = tree(window);
    assert!(
        first.contains("Macus is starting") && first.contains("Navigation"),
        "{first}"
    );
    view.update(window, |v, cx| {
        v.receive(
            observation::Update {
                observation: status(Health::Ready),
                detail: "Upgrade · verifying · Instance access closed".into(),
                restricted: true,
                access: None,
                instances: None,
                opened: None,
            },
            cx,
        )
    });
    let updated = tree(window);
    assert!(updated.contains("Instance access closed"));
    assert!(updated.contains("Macus is ready") && updated.contains("Not everything works"));
    window.update(|w, app| {
        assert_eq!(view.read(app).page, Page::Now);
        assert!(view.read(app).focus(Page::Now).is_focused(w));
    });
    view.update(window, |v, cx| v.replace(observe(Event::Denied), cx));
    let denied = tree(window);
    assert!(!denied.contains("Macus is ready") && !denied.contains("Host A"));
    assert!(!denied.contains("Instance access closed"));
    window.simulate_keystrokes("up");
    window.update(|w, app| assert!(view.read(app).focus(Page::Now).is_focused(w)));
}

#[gpui_kit::test]
fn kit_navigation_and_capability_removal(cx: &mut TestAppContext) {
    use gpui_kit::prelude::*;
    use observation::{Access, Update};
    use std::{cell::RefCell, rc::Rc};
    cx.update(crate::initialize);
    let calls = Rc::new(RefCell::new(vec![]));
    let record = calls.clone();
    let mut slot = None;
    let (_, w) = cx.add_window_view(|w, cx| {
        let view = cx.new(|cx| {
            let mut workspace = Workspace::new(observe(Event::Offline), w, cx);
            workspace.bind(w, cx, move |visible, history| {
                record.borrow_mut().push((visible, history))
            });
            workspace
        });
        slot = Some(view.clone());
        crate::window_root(view, crate::WindowLayout::Sidebar, w, cx)
    });
    let view = slot.unwrap();
    w.simulate_accessibility_activation();
    assert!(tree(w).contains("History"));
    for (page, key) in [
        (Page::Now, "enter"),
        (Page::Map, "enter"),
        (Page::History, "space"),
    ] {
        activate(w, key);
        w.update(|w, cx| {
            assert!(view.read(cx).focus(page).is_focused(w));
            assert_eq!(view.read(cx).page, page);
        });
        // Moving in the sidebar opens nothing.
        activate(w, "down");
        w.update(|_, cx| assert_eq!(view.read(cx).page, page));
    }
    view.update(w, |v, cx| {
        v.receive(
            Update {
                observation: observe(Event::Offline),
                detail: String::new(),
                restricted: false,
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
        assert!(view.read(cx).history.read(cx).blocked());
    });
    activate(w, "enter");
    assert!(!tree(w).contains("History is unavailable"));
    w.update(|_, cx| assert_eq!(view.read(cx).page, Page::Now));
}

/// The frame no longer offers the page that is open. The next observation leads
/// to Now, which says why until the page is back.
#[gpui_kit::test]
fn a_lost_page_is_explained_until_it_is_back(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[("default", "db")]);
    let ready = announced(&app.tree());
    app.act(|view, window, cx| view.select(Page::Map, window, cx));
    // An observation that takes nothing away leaves the page open.
    let shown = app.show();
    assert_eq!(app.place(), Place::Map);
    assert!(labels(&shown, "Button").contains(&"Map".into()));
    assert!(!shown.contains("This page is gone"));

    // Only an adapter has more than Now.
    let adapter = app.view.update(app.w, |view, _| view.observe.take());
    let shown = app.show();
    let gone = "This page is gone. Map is unavailable for this installation. Showing Now.";
    assert_eq!(app.place(), Place::Now);
    assert!(!labels(&shown, "Button").contains(&"Map".into()));
    assert!(labels(&shown, "Group").contains(&gone.into()));
    assert_eq!(announced(&shown), format!("{ready}. {gone}"));
    // It stays while the page is away, and is not said again.
    assert_eq!(announced(&app.show()), announced(&shown));

    app.view.update(app.w, |view, _| view.observe = adapter);
    let shown = app.show();
    assert!(labels(&shown, "Button").contains(&"Map".into()));
    assert!(!shown.contains("This page is gone"));
    assert!(!shown.contains("Map is unavailable"));
    assert_eq!(announced(&shown), ready);
    // Nobody asked to leave Now.
    assert_eq!(app.place(), Place::Now);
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
