//! Now as the owner meets it: what each situation shows, in the sidebar, by
//! keyboard and to assistive technology.
use super::{
    Place, Situation,
    tests::{after, instant, local, rows, status},
};
use crate::{
    Choice, Desktop, WindowLayout, Workspace, palette,
    tests::activate,
    theme::{self, DesktopTheme},
};
use gpui_kit::{
    AppContext, AssetSource, Bounds, Entity, Hsla, Pixels, TestAppContext, VisualTestContext,
    WindowVisibility, px, rgb, size,
};
use observation::{Event, Health, Observation, PROTOCOL, Page, Product, Reason, Snapshot};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

type Window<'a> = &'a mut VisualTestContext;
type Opened<'a> = (Entity<Desktop<Workspace>>, Entity<Workspace>, Window<'a>);

/// Opens Omacus at 15:30 on 24 December, with an adapter, as Linux does.
fn open(obs: Observation, cx: &mut TestAppContext) -> Opened<'_> {
    cx.update(crate::initialize);
    let mut workspace = None;
    let mut desktop = None;
    let (_, w) = cx.add_window_view(|w, cx| {
        let view = cx.new(|cx| {
            let mut view = Workspace::new(obs, w, cx);
            view.now.clock = Rc::new(|| local(24, 15, 30));
            view.bind(w, cx, |_, _| {});
            view
        });
        workspace = Some(view.clone());
        let view = cx.new(|cx| Desktop::new(view, WindowLayout::Sidebar, w, cx));
        desktop = Some(view.clone());
        gpui_kit::base::Root::new(view, w, cx)
    });
    w.simulate_accessibility_activation();
    w.simulate_resize(size(px(960.), px(640.)));
    (desktop.unwrap(), workspace.unwrap(), w)
}

fn status_of(host: &str) -> Event {
    Event::Authenticated(Snapshot {
        principal: "omacus-owner".into(),
        target: host.into(),
        protocol: PROTOCOL,
        health: Health::Ready,
        access_history: false,
    })
}

struct Node {
    role: String,
    label: String,
    level: Option<u64>,
}

fn nodes(w: Window) -> Vec<Node> {
    let tree = crate::tests::tree(w);
    let dump: serde_json::Value = serde_json::from_str(&tree).unwrap();
    let nodes = dump["nodes"].as_object().unwrap().values();
    nodes
        .map(|n| {
            let text = |key: &str| n["aria"][key].as_str().unwrap_or_default().to_owned();
            Node {
                role: text("role"),
                label: text("label"),
                level: n["aria"]["level"].as_u64(),
            }
        })
        .collect()
}

fn labels(nodes: &[Node], role: &str) -> Vec<String> {
    let found = nodes.iter().filter(|n| n.role == role);
    found.map(|n| n.label.clone()).collect()
}

fn bounds(w: Window, id: &'static str) -> Bounds<Pixels> {
    w.debug_bounds(id).expect(id)
}

/// Ends an attempt with `event` at the given minute after 14:00.
fn next(view: &Entity<Workspace>, w: Window, event: Event, minute: i8) {
    view.update(w, |v, cx| {
        let mut obs = v.observation.clone();
        let generation = obs.begin();
        assert!(obs.apply_at(&generation, event, instant(&local(24, 14, minute))));
        v.replace(obs, cx);
    });
    crate::tests::tree(w);
}

/// Looks only at the nodes. The dump starts with the time it was made, which
/// can look like the time of a loss.
fn shown(w: Window, text: &str) -> bool {
    let tree = crate::tests::tree(w);
    tree[tree.find("\"nodes\"").unwrap()..].contains(text)
}

fn said(view: &Entity<Workspace>, w: Window) -> String {
    crate::tests::tree(w);
    w.update(|_, cx| view.read(cx).now.said())
}

#[gpui_kit::test]
fn every_situation_shows_its_words_and_only_its_facts(cx: &mut TestAppContext) {
    let (desktop, view, w) = open(Observation::new(Product::Omacus, "Default"), cx);
    for choice in [Choice::Light, Choice::Dark] {
        desktop.update_in(w, |d, w, cx| d.choose(choice, w, cx));
        for (obs, heading, sentence, word) in rows() {
            let at = format!("{choice:?} {heading}");
            let retained = matches!(heading, "Omacus isn't answering" | "Checking Omacus again");
            let current = matches!(word, "Ready" | "Starting" | "Failed");
            view.update(w, |v, cx| v.replace(obs, cx));
            let nodes = nodes(w);
            let titles: Vec<_> = nodes
                .iter()
                .filter(|n| n.role == "Heading" && n.level == Some(1))
                .map(|n| n.label.as_str())
                .collect();
            assert_eq!(titles, [heading], "{at}");
            assert_eq!(labels(&nodes, "Paragraph"), [sentence], "{at}");

            let groups = labels(&nodes, "Group");
            let device = format!("This computer, {word}");
            assert!(groups.contains(&device), "{at}: {groups:?}");
            let host = "ExOS host: exos-example-1".to_owned();
            assert_eq!(
                groups.contains(&host),
                current || retained,
                "{at}: {groups:?}"
            );
            assert_eq!(
                groups.contains(&"Status: Ready".into()),
                retained,
                "{at}: {groups:?}"
            );
            let subheadings = labels(&nodes, "Heading");
            assert_eq!(subheadings.contains(&"Last known".into()), retained, "{at}");
            let shown = w.debug_bounds("ExOS host").is_some();
            assert_eq!(shown, current || retained, "{at}");
            // Nothing the client cannot know, and nothing to press but the
            // open page and the selector.
            let buttons = labels(&nodes, "Button");
            assert_eq!(buttons, ["Now", "System", "Light", "Dark"], "{at}");
            for node in &nodes {
                for word in ["Workspace", "Freshness", "Installation", "scope"] {
                    let shown = node.label.contains(word) && node.role != "Navigation";
                    assert!(!shown, "{at}: {}", node.label);
                }
            }
        }
    }
}

/// Each status color stands beside its word, and a failed service is red
/// although the connection to it works.
#[gpui_kit::test]
fn one_color_covers_the_connection_and_the_health(cx: &mut TestAppContext) {
    use gpui_kit::component::ThemeMode;
    cx.update(crate::initialize);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        cx.update(|cx| theme::apply(cx, mode, None));
        let p = cx.update(|cx| palette(cx));
        for (obs, heading, _, word) in rows() {
            let expected = match word {
                "Ready" => p.current.into(),
                "Starting" | "Connecting" => p.live.into(),
                "Not answering" => p.stale.into(),
                "Not set up" | "Not checked" => super::Tone::neutral(p),
                _ => p.denied.into(),
            };
            let (tone, icon) = Situation::of(&obs).look(p);
            assert!(tone == expected, "{mode:?} {heading}");
            let path = icon.path();
            let source = crate::assets::Source;
            assert!(source.load(&path).unwrap().is_some(), "{heading}: {path}");
        }
    }
}

#[gpui_kit::test]
fn a_failed_service_shows_no_healthy_color(cx: &mut TestAppContext) {
    let (desktop, view, w) = open(after(vec![status(Health::Failed)]), cx);
    let colors = |w: Window| {
        crate::tests::tree(w);
        w.update(|w, cx| {
            let p = palette(cx);
            let healthy = [p.current.text, p.current.fill].map(|c| Hsla::from(rgb(c)));
            let quads = w.painted_quads();
            let fills = quads.iter().filter_map(|q| q.background.as_solid());
            fills.filter(|c| healthy.contains(c)).count()
        })
    };
    for choice in [Choice::Light, Choice::Dark] {
        desktop.update_in(w, |d, w, cx| d.choose(choice, w, cx));
        assert_eq!(colors(w), 0);
        // Macus shows green in the same window, so the test can see it.
        view.update(w, |v, cx| {
            let mut roster = observation::Roster::default();
            roster.complete(vec![crate::sidebar::tests::instance("default", "db")]);
            v.offer_instances(|| {}, |_| {}, cx);
            let update = observation::Update {
                observation: crate::sidebar::tests::live(),
                detail: String::new(),
                restricted: false,
                access: None,
                instances: Some(roster.snapshot()),
                opened: None,
            };
            v.receive(update, cx);
        });
        assert!(colors(w) > 0, "an instance that runs is green");
        view.update(w, |v, cx| {
            v.replace(after(vec![status(Health::Failed)]), cx)
        });
    }
}

#[gpui_kit::test]
fn a_host_stays_only_as_long_as_it_is_verified(cx: &mut TestAppContext) {
    let (_, view, w) = open(after(vec![status(Health::Ready)]), cx);
    assert!(shown(w, "exos-example-1"));
    for end in [
        || Event::Ended(Reason::NotOwner),
        || Event::Ended(Reason::NotVerified),
        || Event::Ended(Reason::Version),
        || Event::Ended(Reason::Reply),
        || Event::Missing,
    ] {
        next(&view, w, status(Health::Ready), 0);
        next(&view, w, Event::Ended(Reason::NoResponse), 1);
        assert!(shown(w, "exos-example-1") && shown(w, "14:01"));
        next(&view, w, end(), 2);
        for gone in ["exos-example-1", "14:0", "Last known", "Status: "] {
            assert!(!shown(w, gone), "{gone}");
        }
    }
    // The adapter starts over when the host changes, then connects to it.
    next(&view, w, status(Health::Ready), 3);
    let update = |obs: Observation, w: Window| view.update(w, |v, cx| v.replace(obs, cx));
    let mut other = view.read_with(w, |v, _| v.observation.clone());
    other.cancel();
    let generation = other.begin();
    update(other.clone(), w);
    assert!(!shown(w, "exos-example"));
    other.apply(&generation, status_of("exos-example-2"));
    update(other, w);
    assert!(shown(w, "exos-example-2") && !shown(w, "exos-example-1"));
}

/// What a new situation says, once, and what says nothing.
#[gpui_kit::test]
fn a_change_is_announced_once(cx: &mut TestAppContext) {
    let (desktop, view, w) = open(after(vec![status(Health::Ready)]), cx);
    let ready = "Omacus is ready. The service can reach ExOS.";
    assert_eq!(said(&view, w), ready);
    let regions = labels(&nodes(w), "Status");
    assert_eq!(regions, [ready], "one live region reads it");

    // The owner is at the selector when the service fails.
    let selector = desktop.read_with(w, |d, _| d.focus[1].clone());
    w.update(|w, cx| w.focus(&selector, cx));
    next(&view, w, status(Health::Failed), 1);
    let failed = "Omacus can't reach ExOS. The service is running but can't serve requests. \
                  Its log has the reason.";
    assert_eq!(said(&view, w), failed);
    assert!(w.update(|w, _| selector.is_focused(w)));

    // A repeat and a new appearance change nothing.
    next(&view, w, status(Health::Failed), 2);
    for choice in [Choice::Dark, Choice::Light] {
        desktop.update_in(w, |d, w, cx| d.choose(choice, w, cx));
        assert_eq!(said(&view, w), failed);
    }

    // Nor do failed retries, which keep the first time of loss.
    next(&view, w, Event::Ended(Reason::NoResponse), 3);
    let lost = "Omacus isn't answering. The connection was lost at 14:03. This is the last \
                known status, and the app keeps trying.";
    assert_eq!(said(&view, w), lost);
    for minute in [4, 5] {
        view.update(w, |v, cx| {
            let mut obs = v.observation.clone();
            obs.begin();
            v.replace(obs, cx);
        });
        assert_eq!(said(&view, w), lost);
        next(&view, w, Event::Ended(Reason::NotRunning), minute);
        assert_eq!(said(&view, w), lost);
    }
    assert!(w.update(|w, _| selector.is_focused(w)));
}

/// Every text the live region had, in order.
fn listen(view: &Entity<Workspace>, w: Window) -> Rc<RefCell<Vec<String>>> {
    let heard = Rc::new(RefCell::new(vec![said(view, w)]));
    let record = heard.clone();
    w.update(|_, cx| {
        cx.observe(view, move |view, cx| {
            let text = view.read(cx).now.said();
            if record.borrow().last() != Some(&text) {
                record.borrow_mut().push(text);
            }
        })
        .detach()
    });
    heard
}

fn wait(w: Window, millis: u64) {
    w.executor().advance_clock(Duration::from_millis(millis));
    crate::tests::tree(w);
}

#[gpui_kit::test]
fn a_quick_recheck_is_not_announced(cx: &mut TestAppContext) {
    let (_, view, w) = open(after(vec![status(Health::Ready)]), cx);
    let heard = listen(&view, w);
    let ready = heard.borrow()[0].clone();
    let checking = "Checking Omacus again. This is the last known status.";
    let heading = |w: Window| bounds(w, "situation");

    // The window comes back and the service answers at once.
    w.simulate_visibility_change(WindowVisibility::Hidden);
    next(&view, w, Event::Rechecking, 1);
    wait(w, 5_000);
    w.simulate_visibility_change(WindowVisibility::Visible);
    heading(w);
    let page = nodes(w);
    assert!(page.iter().any(|n| n.label == "Checking Omacus again"));
    wait(w, 900);
    next(&view, w, status(Health::Ready), 1);
    wait(w, 5_000);
    assert_eq!(*heard.borrow(), std::slice::from_ref(&ready));

    // A slow answer is worth a word, and so is its end.
    next(&view, w, Event::Rechecking, 2);
    wait(w, 900);
    assert_eq!(heard.borrow().len(), 1);
    wait(w, 200);
    assert_eq!(said(&view, w), checking);
    next(&view, w, status(Health::Ready), 2);
    assert_eq!(said(&view, w), ready);

    // Another status within the second is announced, without the recheck.
    next(&view, w, Event::Rechecking, 3);
    next(&view, w, status(Health::Starting), 3);
    assert!(said(&view, w).starts_with("Omacus is starting."));
    wait(w, 5_000);
    assert!(said(&view, w).starts_with("Omacus is starting."));
    let count = heard.borrow().iter().filter(|t| *t == checking).count();
    assert!(count <= 1, "{:?}", heard.borrow());
}

#[gpui_kit::test]
fn a_time_of_loss_gains_its_date_in_silence(cx: &mut TestAppContext) {
    let (_, view, w) = open(after(vec![status(Health::Ready)]), cx);
    let now = Rc::new(RefCell::new(local(24, 23, 58)));
    let clock = now.clone();
    view.update(w, |v, _| {
        v.now.clock = Rc::new(move || clock.borrow().clone())
    });
    next(&view, w, Event::Ended(Reason::NoResponse), 2);
    let announced = said(&view, w);
    assert!(shown(w, "lost at 14:02."));
    *now.borrow_mut() = local(24, 23, 59);
    wait(w, 60_000);
    assert!(shown(w, "lost at 14:02."));
    *now.borrow_mut() = local(25, 0, 0);
    wait(w, 60_000);
    assert_eq!(
        labels(&nodes(w), "Paragraph"),
        ["The connection was lost on 24 December 2026 at 14:02. \
          This is the last known status, and the app keeps trying."]
    );
    assert_eq!(said(&view, w), announced);
    // The next night needs no new date, and an answer ends the watch.
    *now.borrow_mut() = local(26, 0, 0);
    wait(w, 60_000);
    assert_eq!(said(&view, w), announced);
    next(&view, w, status(Health::Ready), 3);
    assert!(view.read_with(w, |v, _| v.now.day.is_none()));
}

/// A place that a later change might add.
const HISTORY: &[Place] = &[Place {
    page: Page::History,
    supported: |snapshot| snapshot.access_history,
}];

fn offers(places: bool) -> Event {
    let Event::Authenticated(mut snapshot) = status(Health::Ready) else {
        unreachable!()
    };
    snapshot.access_history = places;
    Event::Authenticated(snapshot)
}

#[gpui_kit::test]
fn a_place_is_listed_only_while_the_service_supports_it(cx: &mut TestAppContext) {
    let (_, view, w) = open(Observation::new(Product::Omacus, "Default"), cx);
    let listed = |w: Window| {
        let buttons = labels(&nodes(w), "Button");
        let pages = buttons
            .into_iter()
            .filter(|b| !["System", "Light", "Dark"].contains(&&**b));
        pages.collect::<Vec<_>>()
    };
    // Omacus lists none today, whatever a service says.
    next(&view, w, offers(true), 0);
    assert_eq!(listed(w), ["Now"]);

    view.update(w, |v, cx| {
        v.now.places = HISTORY;
        cx.notify();
    });
    assert_eq!(listed(w), ["Now", "Access history"]);
    next(&view, w, offers(false), 1);
    assert_eq!(listed(w), ["Now"]);
    next(&view, w, offers(true), 2);
    next(&view, w, Event::Ended(Reason::NoResponse), 3);
    assert_eq!(listed(w), ["Now", "Access history"], "kept while stale");
    // A build without an adapter reads nothing.
    let bound = view.update(w, |v, cx| {
        cx.notify();
        v.observe.take()
    });
    assert_eq!(listed(w), ["Now"]);
    view.update(w, |v, _| v.observe = bound);

    for (end, open) in [
        (Event::Ended(Reason::NotOwner), true),
        (Event::Ended(Reason::NotVerified), false),
        (offers(false), true),
    ] {
        next(&view, w, Event::Ended(Reason::NotOwner), 4);
        next(&view, w, offers(true), 5);
        // With one more entry, the arrows move between the two.
        w.update(|w, cx| {
            let now = view.read(cx).focus(Page::Now).clone();
            w.focus(&now, cx);
        });
        crate::tests::tree(w);
        w.simulate_keystrokes("down");
        let place = view.read_with(w, |v, _| v.focus(Page::History).clone());
        assert!(w.update(|w, _| place.is_focused(w)));
        if !open {
            // It has focus although Now is open.
            view.update_in(w, |v, w, cx| v.select(Page::Now, w, cx));
            w.update(|w, cx| w.focus(&place, cx));
            crate::tests::tree(w);
        }
        next(&view, w, end, 6);
        assert_eq!(listed(w), ["Now"]);
        w.update(|w, cx| {
            let v = view.read(cx);
            assert_eq!(v.page, Page::Now);
            assert!(v.focus(Page::Now).is_focused(w));
        });
        let why = "History is unavailable for this installation. Showing Now.";
        assert!(crate::tests::tree(w).contains(why));
        let text = said(&view, w);
        assert_eq!(text.matches(why).count(), 1, "{text}");
    }
    // The explanation leaves once the place is back.
    next(&view, w, offers(true), 7);
    assert!(!crate::tests::tree(w).contains("unavailable"));
}

const LONG: &str = "exos-0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\
                    0123456789abcdef0123456789abcdef0123456789abcdef01234567890";

fn paints_ring(w: Window) -> Option<Bounds<Pixels>> {
    crate::tests::tree(w);
    w.update(|w, cx| {
        let focus = Hsla::from(rgb(palette(cx).focus));
        let quads = w.painted_quads().into_iter();
        quads
            .filter(|q| q.border_color == focus && q.border_widths.top.as_f32() == 4.)
            .map(|q| q.bounds.map(|v| px(v.as_f32() / 2.)))
            .reduce(|a, b| a.union(&b))
    })
}

#[gpui_kit::test]
fn the_keyboard_reaches_everything(cx: &mut TestAppContext) {
    let mut obs = Observation::new(Product::Omacus, "Default");
    let generation = obs.begin();
    obs.apply_at(&generation, status_of(LONG), instant(&local(24, 14, 0)));
    let (desktop, view, w) = open(obs, cx);
    let now = view.read_with(w, |v, _| v.focus(Page::Now).clone());
    let selector = desktop.read_with(w, |d, _| d.focus.clone());
    let focused = |w: Window| {
        let stops = std::iter::once(&now).chain(&selector);
        w.update(|w, _| {
            stops
                .enumerate()
                .filter(|(_, h)| h.is_focused(w))
                .map(|(i, _)| i)
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(focused(w), [0], "focus starts on Now");
    for width in [960., 480.] {
        w.simulate_resize(size(px(width), px(320.)));
        for stop in [1, 2, 3, 0] {
            w.simulate_keystrokes("tab");
            assert_eq!(focused(w), [stop], "{width}");
            // `tests/focus.rs` checks the ring of each control.
            if stop == 0 {
                assert!(paints_ring(w).is_some(), "{width}");
            }
        }
        for stop in [3, 2, 1, 0] {
            w.simulate_keystrokes("shift-tab");
            assert_eq!(focused(w), [stop], "{width}");
        }
        for key in ["up", "down", "enter", "space"] {
            activate(w, key);
            assert_eq!(focused(w), [0], "{key}");
            assert_eq!(view.read_with(w, |v, _| v.page), Page::Now, "{key}");
        }
    }
    // Everything that does not fit can be scrolled to.
    w.simulate_resize(size(px(480.), px(200.)));
    let offset = |w: Window| {
        crate::tests::tree(w);
        view.read_with(w, |v, _| v.scroll.offset().y)
    };
    let top = offset(w);
    assert_eq!(top, px(0.));
    w.simulate_keystrokes("end");
    let end = offset(w);
    assert!(end < top);
    assert!(bounds(w, "ExOS host").bottom() <= px(200.));
    w.simulate_keystrokes("home");
    assert_eq!(offset(w), top);
    w.simulate_keystrokes("pagedown");
    assert!(offset(w) < top);
    w.simulate_keystrokes("pageup");
    assert_eq!(offset(w), top);
    w.simulate_resize(size(px(480.), px(120.)));
    w.simulate_keystrokes("end");
    assert!(offset(w) < end);
}

#[gpui_kit::test]
fn a_narrow_window_folds_the_sidebar(cx: &mut TestAppContext) {
    let mut obs = Observation::new(Product::Omacus, "Default");
    let generation = obs.begin();
    assert_eq!(LONG.len(), 128);
    obs.apply_at(&generation, status_of(LONG), instant(&local(24, 14, 0)));
    let (desktop, view, w) = open(obs, cx);
    desktop.update_in(w, |d, w, cx| d.choose(Choice::Dark, w, cx));
    let dark = w.update(|_, cx| palette(cx));
    next(&view, w, Event::Ended(Reason::NoResponse), 2);
    let now = view.read_with(w, |v, _| v.focus(Page::Now).clone());
    let text = said(&view, w);
    for (width, height) in [
        (960., 640.),
        (480., 320.),
        (640., 480.),
        (639., 480.),
        (800., 540.),
        (480., 320.),
    ] {
        let at = format!("{width} × {height}");
        w.simulate_resize(size(px(width), px(height)));
        let nodes = nodes(w);
        let folded = width < 640.;
        let side = if folded { 56. } else { theme::SIDEBAR };
        assert_eq!(
            bounds(w, "workspace-sidebar").size,
            size(px(side), px(height)),
            "{at}"
        );

        // The same names whether folded or not, and the product only once.
        for (role, name) in [
            ("Heading", "Omacus"),
            ("Button", "Now"),
            ("Group", "This computer, Not answering"),
            ("Group", "Appearance"),
        ] {
            let count = nodes
                .iter()
                .filter(|n| n.role == role && n.label == name)
                .count();
            assert_eq!(count, 1, "{at}: {name}");
        }
        assert!(nodes.iter().any(|n| n.label.ends_with(LONG)), "{at}");
        assert!(w.update(|w, _| now.is_focused(w)), "{at}: focus stays");
        assert!(
            w.update(|_, cx| palette(cx)) == dark,
            "{at}: appearance stays"
        );
        assert_eq!(said(&view, w), text, "{at}: folding says nothing");

        // Nothing overlaps, and nothing is wider than the window.
        let selector = bounds(w, "appearance-buttons");
        assert!(
            selector.left() >= px(side) && selector.right() <= px(width),
            "{at}"
        );
        let mut above = selector.bottom();
        for id in ["situation", "explanation", "ExOS host", "Status"] {
            let part = bounds(w, id);
            assert!(part.top() >= above, "{at}: {id} {part:?}");
            assert!(
                part.left() >= px(side) && part.right() <= px(width),
                "{at}: {id}"
            );
            above = part.bottom();
        }
        let page = bounds(w, "Now");
        let device = bounds(w, "local-device");
        assert!(bounds(w, "sidebar-brand").bottom() <= page.top(), "{at}");
        assert!(
            page.bottom() <= device.top() && device.bottom() <= px(height),
            "{at}"
        );
        assert!(page.left() >= px(0.) && page.right() <= px(side), "{at}");
        w.simulate_keystrokes("end");
        crate::tests::tree(w);
        assert!(bounds(w, "Status").bottom() <= px(height), "{at}");
        w.simulate_keystrokes("home");
    }
}

/// Omacus is the product that follows a desktop theme. A new one changes the
/// colors of Now and nothing else.
#[gpui_kit::test]
fn a_desktop_theme_changes_only_the_colors_of_now(cx: &mut TestAppContext) {
    use gpui_kit::component::ThemeMode;
    let (_, view, w) = open(after(vec![status_of(LONG)]), cx);
    next(&view, w, Event::Ended(Reason::NoResponse), 2);
    let told = Rc::new(Cell::new(0));
    let count = told.clone();
    view.update_in(w, |v, w, cx| {
        v.bind(w, cx, move |_, _| count.set(count.get() + 1))
    });
    w.simulate_resize(size(px(480.), px(320.)));
    crate::tests::tree(w);
    w.simulate_keystrokes("end");
    let text = said(&view, w);
    assert!(text.starts_with("Omacus isn't answering"), "{text}");
    let offset = view.read_with(w, |v, _| v.scroll.offset());
    assert!(offset.y < px(0.), "Now must scroll");
    let asked = told.get();
    for (mode, background, text_color, accent) in [
        (ThemeMode::Dark, 0x101418, 0xe8ecf0, 0x90b8f0),
        (ThemeMode::Light, 0xfdfcfa, 0x0c0a08, 0x1c4c9c),
    ] {
        w.update(|_, cx| {
            let theme = DesktopTheme {
                mode: Some(mode),
                background: Some(background),
                text: Some(text_color),
                accent: Some(accent),
            };
            theme::supply(cx, theme)
        });
        assert_eq!(said(&view, w), text, "{mode:?}");
        w.update(|w, cx| {
            let shown = palette(cx);
            assert_eq!((shown.canvas, shown.text), (background, text_color));
            let view = view.read(cx);
            assert!(view.focus(Page::Now).is_focused(w), "{mode:?}");
            assert_eq!(view.scroll.offset(), offset, "{mode:?}");
        });
    }
    // The adapter was not told anything, so its connection stays.
    assert_eq!(told.get(), asked);
}

/// Without labels, each icon says its name when pointed at. It appears at once
/// rather than fading in.
#[gpui_kit::test]
fn folded_icons_have_tooltips(cx: &mut TestAppContext) {
    let (_, _, w) = open(after(vec![status(Health::Failed)]), cx);
    for (id, tip) in [
        ("sidebar-brand", "tip: Omacus"),
        ("Now", "tip: Now"),
        ("local-device", "tip: This computer, Failed"),
    ] {
        for (width, shown) in [(480., true), (960., false)] {
            w.simulate_resize(size(px(width), px(320.)));
            crate::tests::tree(w);
            let at = bounds(w, id).center();
            w.simulate_mouse_move(at, None, Default::default());
            wait(w, 600);
            assert_eq!(w.debug_bounds(tip).is_some(), shown, "{tip} at {width}");
            w.simulate_mouse_move(
                gpui_kit::point(px(470.), px(310.)),
                None,
                Default::default(),
            );
            wait(w, 600);
        }
    }
}
