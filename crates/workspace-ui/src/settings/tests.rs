//! Every fact here is invented. Nothing connects anywhere.
use super::*;
use crate::{
    Desktop, Installation, Location, Registration, WindowLayout,
    connect::Cover,
    instance::tests::{announced, buttons, labels},
    ready::{ConnectAgent, Host},
    setup,
    tests::{activate, observe, tree},
};
use gpui_kit::{
    Action as MenuAction, TestAppContext, VisualTestContext, WindowVisibility,
    component::{Theme, ThemeMode},
};
use observation::{
    Event, Health, InstanceState, Instances, Observation, PROTOCOL, Snapshot, Update,
    pairing::{Access, Grant, Grants},
};
use std::{
    cell::{Cell, RefCell},
    future::{pending, poll_fn, ready},
    rc::Rc,
    task::{Poll, Waker},
    time::{Duration, SystemTime},
};

/// What the host was told and asked for.
#[derive(Default)]
struct Told {
    seen: RefCell<Vec<bool>>,
    connects: Cell<usize>,
    checks: Cell<usize>,
    /// The answer to a check, and who waits for it.
    answer: RefCell<Option<Registration>>,
    waits: RefCell<Option<Waker>>,
}

impl Told {
    fn installation(self: &Rc<Self>) -> Installation {
        let told = self.clone();
        Installation {
            location: Location::System,
            inspect: Some(Rc::new(move || {
                told.checks.set(told.checks.get() + 1);
                let told = told.clone();
                Box::pin(poll_fn(move |cx| match told.answer.take() {
                    Some(answer) => Poll::Ready(answer),
                    None => {
                        told.waits.replace(Some(cx.waker().clone()));
                        Poll::Pending
                    }
                }))
            })),
        }
    }

    fn reply(&self, answer: Registration) {
        self.answer.replace(Some(answer));
        self.waits.take().expect("a check").wake();
    }
}

struct App<'a> {
    view: Option<Entity<Workspace>>,
    told: Rc<Told>,
    w: &'a mut VisualTestContext,
}

fn live(target: &str) -> Observation {
    observe(Event::Authenticated(Snapshot {
        principal: "owner".into(),
        target: target.into(),
        protocol: PROTOCOL,
        health: Health::Ready,
        access_history: true,
    }))
}

fn agents() -> Host {
    // 14 January 2027, at noon in UTC.
    let expires = SystemTime::UNIX_EPOCH + Duration::from_secs(1_799_928_000);
    let grant = Grant {
        access: Access::Changes,
        expires,
        active: true,
        in_file: true,
    };
    let grants: Grants = [(Agent::ClaudeCode, grant)].into_iter().collect();
    Host {
        location: Rc::new(|| Location::System),
        command: Rc::new(|_| Some("sample".into())),
        list: Rc::new(move || Box::pin(ready(Ok(grants.clone())))),
        add: Rc::new(|_, _| Box::pin(pending())),
        remove: Rc::new(|_| Box::pin(pending())),
    }
}

/// A Mac on which Homebrew has set Macus up.
fn homebrew() -> setup::Host {
    setup::Host {
        location: Location::System,
        standing: Default::default(),
        follow: Rc::new(|| Box::pin(pending())),
        check: Rc::new(|| Box::pin(ready(setup::Answer::Homebrew("/sample".into())))),
        start: Rc::new(|_| panic!("nobody asked for setup")),
        diagnostics: Rc::new(|| panic!("nobody asked for a copy")),
        enrolled: Rc::new(|| false),
    }
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        Self::with(cx, true)
    }

    fn with(cx: &'a mut TestAppContext, offers_agents: bool) -> Self {
        cx.update(crate::initialize);
        let told = Rc::<Told>::default();
        let slot = Rc::new(RefCell::new(None));
        let (made, host) = (slot.clone(), told.clone());
        let (_, w) = cx.add_window_view(move |w, cx| {
            let view = cx.new(|cx| {
                let mut view = Workspace::new(live("Host A"), w, cx);
                view.use_clock(|| SystemTime::UNIX_EPOCH + Duration::from_secs(1_799_000_000));
                let (seen, connect) = (host.clone(), host.clone());
                view.present(host.installation(), cx);
                view.offer_instances(
                    move || connect.connects.set(connect.connects.get() + 1),
                    |_| {},
                    cx,
                );
                if offers_agents {
                    view.offer_agents(agents(), w, cx);
                }
                view.offer_settings(move |visible| seen.seen.borrow_mut().push(visible), cx);
                view.bind(w, cx, |_, _| {});
                view
            });
            *made.borrow_mut() = Some(view.clone());
            crate::window_root(view, WindowLayout::Sidebar, w, cx)
        });
        w.simulate_resize(size(px(800.), px(540.)));
        w.simulate_accessibility_activation();
        w.update(|w, _| w.activate_window());
        let view = slot.borrow_mut().take();
        tree(w);
        Self { view, told, w }
    }

    fn view(&self) -> Entity<Workspace> {
        self.view.clone().unwrap()
    }

    fn act(&mut self, act: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
        let view = self.view();
        self.w
            .update(|w, cx| view.update(cx, |view, cx| act(view, w, cx)));
        self.w.run_until_parked();
    }

    /// Every window other than the main one.
    fn others(&mut self) -> Vec<AnyWindowHandle> {
        let main = self.w.update(|w, _| w.window_handle());
        let mut windows = self.w.windows();
        windows.retain(|window| *window != main);
        windows
    }

    /// Settings, which is open.
    fn settings(&mut self) -> VisualTestContext {
        let others = self.others();
        assert_eq!(others.len(), 1, "one window for Settings");
        let mut s = VisualTestContext::from_window(others[0], self.w);
        s.simulate_accessibility_activation();
        tree(&mut s);
        s
    }

    fn open(&mut self, tab: Tab) -> VisualTestContext {
        self.act(|view, _, cx| view.open_settings(Some(tab), cx));
        self.settings()
    }

    fn receive(&mut self, observation: Observation, state: InstanceState) {
        let update = Update {
            observation,
            detail: String::new(),
            access: None,
            instances: Some(Instances {
                state,
                rows: Default::default(),
                more: false,
                making: None,
            }),
            opened: None,
        };
        self.act(|view, _, cx| view.receive(update, cx));
    }

    fn page(&mut self) -> Page {
        self.view().read_with(self.w, |view, _| view.page)
    }
}

fn is_front(w: &mut VisualTestContext) -> bool {
    w.update(|w, cx| cx.active_window() == Some(w.window_handle()))
}

fn bring_forward(w: &mut VisualTestContext) {
    w.update(|w, _| w.activate_window());
    w.run_until_parked();
}

fn offered(w: &mut VisualTestContext, action: &dyn MenuAction) -> bool {
    tree(w);
    w.update(|w, cx| w.is_action_available(action, cx))
}

/// What the menus offer: Settings, both pages, Connect an Agent.
fn menu(w: &mut VisualTestContext) -> [bool; 4] {
    [
        offered(w, &OpenSettings),
        offered(w, &ShowHome),
        offered(w, &ShowHistory),
        offered(w, &ConnectAgent),
    ]
}

fn click(w: &mut VisualTestContext, id: &'static str) {
    tree(w);
    let bounds = w.debug_bounds(id).unwrap_or_else(|| panic!("{id}"));
    w.simulate_click(bounds.center(), Default::default());
    w.run_until_parked();
}

/// What the live regions hold, without the check of the installation.
fn statuses(w: &mut VisualTestContext) -> Vec<String> {
    let mut said = labels(&tree(w), "Status");
    said.retain(|text| !text.is_empty() && !text.starts_with("Location:"));
    said
}

/// What the live regions hold about the check of the installation.
fn checks(w: &mut VisualTestContext) -> Vec<String> {
    let mut said = labels(&tree(w), "Status");
    said.retain(|text| text.starts_with("Location:"));
    said
}

#[gpui_kit::test]
fn there_is_one_window_and_it_opens_on_its_tab(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    assert!(app.others().is_empty());
    app.w.dispatch_action(OpenSettings);
    app.w.run_until_parked();
    let mut s = app.settings();
    s.update(|w, _| {
        assert_eq!(w.viewport_size(), size(px(WIDTH), px(HEIGHT)));
    });
    let shown = tree(&mut s);
    assert_eq!(labels(&shown, "Tab"), ["General", "Agents", "This Mac"]);
    assert_eq!(labels(&shown, "TabPanel"), ["General"]);
    // The focus is on the tab, and the arrows go to the others, around.
    for (key, tab) in [
        ("right", "Agents"),
        ("right", "This Mac"),
        ("right", "General"),
        ("left", "This Mac"),
    ] {
        activate(&mut s, key);
        assert_eq!(labels(&tree(&mut s), "TabPanel"), [tab]);
    }
    // Once more brings it forward as it is, and a tab chooses.
    bring_forward(app.w);
    app.w.dispatch_action(OpenSettings);
    app.w.run_until_parked();
    assert!(is_front(&mut s));
    assert_eq!(labels(&tree(&mut app.settings()), "TabPanel"), ["This Mac"]);
    let mut s = app.open(Tab::Agents);
    assert_eq!(labels(&tree(&mut s), "TabPanel"), ["Agents"]);
    // Twice before the window is there is still one.
    s.update(|w, _| w.remove_window());
    s.run_until_parked();
    app.act(|view, _, cx| {
        view.open_settings(None, cx);
        view.open_settings(Some(Tab::ThisMac), cx);
    });
    assert_eq!(labels(&tree(&mut app.settings()), "TabPanel"), ["This Mac"]);
}

#[gpui_kit::test]
fn tab_reaches_each_control_and_a_long_page_follows(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let mut s = app.open(Tab::ThisMac);
    s.simulate_resize(size(px(600.), px(480.)));
    app.receive(live("Host A"), InstanceState::NotConnected);
    tree(&mut s);
    let page = s.debug_bounds("settings-page").unwrap();
    let inside = |s: &mut VisualTestContext, id: &'static str| {
        tree(s);
        let at = s.debug_bounds(id).unwrap();
        at.top() >= page.top() && at.bottom() <= page.bottom()
    };
    assert!(!inside(&mut s, "check-installation"));
    activate(&mut s, "tab");
    activate(&mut s, "enter");
    assert_eq!(app.told.connects.get(), 1);
    assert!(inside(&mut s, "connect-workloads"));
    activate(&mut s, "tab");
    assert!(inside(&mut s, "check-installation"));
    activate(&mut s, "enter");
    assert_eq!(app.told.checks.get(), 1);
    // Back to the tabs, which are one stop.
    activate(&mut s, "tab");
    activate(&mut s, "left");
    assert_eq!(labels(&tree(&mut s), "TabPanel"), ["Agents"]);
}

#[gpui_kit::test]
fn settings_goes_with_the_main_window_and_not_the_other_way(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let mut s = app.open(Tab::General);
    // The keys close only Settings, which can open again.
    bring_forward(&mut s);
    let keys = if cfg!(target_os = "macos") {
        "cmd-w"
    } else {
        "ctrl-w"
    };
    s.simulate_keystrokes(keys);
    s.run_until_parked();
    assert!(app.others().is_empty());
    app.w.simulate_keystrokes(keys);
    app.w.run_until_parked();
    assert_eq!(app.w.windows().len(), 1);
    app.open(Tab::Agents);
    // Nothing else holds the view in the app.
    let view = app.view.take().unwrap().downgrade();
    app.w.update(|w, _| w.remove_window());
    app.w.run_until_parked();
    assert!(app.w.windows().is_empty());
    assert!(view.upgrade().is_none());
}

#[gpui_kit::test]
fn closing_the_main_window_first_leaves_no_window_on_its_way(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let view = app.view.take().unwrap();
    app.w.update(|w, cx| {
        view.update(cx, |view, cx| view.open_settings(None, cx));
        w.remove_window();
    });
    drop(view);
    app.w.run_until_parked();
    assert!(app.w.windows().is_empty());
}

#[gpui_kit::test]
fn with_the_menu_bar_item_both_windows_stay(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    // As the app does while the item shows: it hides instead.
    app.w
        .update(|w, cx| w.on_window_should_close(cx, |_, _| false));
    let mut s = app.open(Tab::ThisMac);
    assert!(!app.w.simulate_close());
    app.w.simulate_visibility_change(WindowVisibility::Hidden);
    s.simulate_visibility_change(WindowVisibility::Hidden);
    app.w.run_until_parked();
    assert_eq!(app.told.seen.borrow().last(), Some(&false));
    assert_eq!(app.w.windows().len(), 2);
    // Back, with what changed meanwhile.
    app.receive(live("Host B"), InstanceState::Current);
    app.w.simulate_visibility_change(WindowVisibility::Visible);
    s.simulate_visibility_change(WindowVisibility::Visible);
    assert!(tree(&mut s).contains("Host B"));
    assert_eq!(app.told.seen.borrow().last(), Some(&true));
}

#[gpui_kit::test]
fn the_host_hears_when_the_owner_sees_settings(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    assert!(app.told.seen.borrow().is_empty());
    let mut s = app.open(Tab::ThisMac);
    s.simulate_visibility_change(WindowVisibility::Visible);
    s.run_until_parked();
    assert_eq!(app.told.seen.borrow().last(), Some(&true));
    s.update(|w, _| w.remove_window());
    s.run_until_parked();
    assert_eq!(app.told.seen.borrow().last(), Some(&false));
}

#[gpui_kit::test]
fn a_check_goes_on_while_settings_closes(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let mut s = app.open(Tab::ThisMac);
    activate(&mut s, "tab");
    activate(&mut s, "enter");
    assert_eq!(app.told.checks.get(), 1);
    assert!(buttons(&tree(&mut s)).contains(&"Checking installation".into()));
    s.update(|w, _| w.remove_window());
    s.run_until_parked();
    app.told.reply(Registration::Other("/sample/macus".into()));
    app.w.run_until_parked();
    let mut s = app.open(Tab::ThisMac);
    let shown = tree(&mut s);
    assert!(shown.contains("/sample/macus"));
    assert!(buttons(&shown).contains(&"Check installation".into()));
    assert_eq!(app.told.checks.get(), 1);
}

#[gpui_kit::test]
fn a_change_is_announced_once_by_the_window_in_front(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let mut s = app.open(Tab::ThisMac);
    // It says nothing when it opens.
    assert_eq!(announced(&tree(&mut s)), "");
    bring_forward(&mut s);
    app.receive(observe(Event::Offline), InstanceState::Waiting);
    let said = statuses(&mut s);
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(statuses(app.w), [""; 0]);
    // Another window in front is no change.
    bring_forward(app.w);
    assert_eq!(statuses(app.w), [""; 0]);
    assert_eq!(statuses(&mut s), said);
    app.receive(live("Host A"), InstanceState::Current);
    assert_eq!(statuses(app.w).len(), 1);
    assert!(statuses(&mut s).is_empty());
    // The result of a check too, which the Connection page also shows.
    app.act(|view, w, cx| view.select(Page::Connection, w, cx));
    bring_forward(&mut s);
    app.act(|view, _, cx| view.request_check(cx));
    // The owner went on to another tab meanwhile.
    activate(&mut s, "left");
    assert_eq!(labels(&tree(&mut s), "TabPanel"), ["Agents"]);
    app.told.reply(Registration::Current);
    app.w.run_until_parked();
    let result = checks(&mut s);
    assert_eq!(result.len(), 1);
    assert!(!result[0].contains("Checking"), "{result:?}");
    assert!(checks(app.w).is_empty());
}

#[gpui_kit::test]
fn a_denied_page_keeps_its_reason_while_settings_announces_it(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.act(|view, w, cx| view.select(Page::History, w, cx));
    let mut s = app.open(Tab::ThisMac);
    bring_forward(&mut s);
    app.receive(observe(Event::Denied), InstanceState::Waiting);
    assert_eq!(statuses(&mut s).len(), 1);
    assert_eq!(announced(&tree(app.w)), "");
    app.w.update(|w, cx| w.draw(cx).clear(cx));
    let reason = labels(&tree(app.w), "Group");
    assert!(
        reason.iter().any(|text| text.contains("denied")),
        "{reason:?}"
    );
}

#[gpui_kit::test]
fn the_menus_work_in_both_windows_and_not_during_the_first_run(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    assert_eq!(menu(app.w), [true; 4]);
    // The appearance choice is beside the page and not inside it.
    click(app.w, "appearance-buttons");
    assert_eq!(menu(app.w), [true; 4]);
    let mut s = app.open(Tab::General);
    bring_forward(&mut s);
    assert_eq!(menu(&mut s), [true; 4]);
    s.dispatch_action(ShowHistory);
    s.run_until_parked();
    assert_eq!(app.page(), Page::History);
    assert!(is_front(app.w));
    app.w.dispatch_action(ShowHome);
    app.w.run_until_parked();
    assert_eq!(app.page(), Page::Overview);
    // Over the page, only Settings still can do something.
    bring_forward(&mut s);
    s.dispatch_action(ConnectAgent);
    s.run_until_parked();
    assert!(is_front(app.w));
    assert_eq!(menu(app.w), [true, false, false, false]);
    assert_eq!(menu(&mut s), [true, false, false, false]);
    click(app.w, "ready-done");
    assert_eq!(menu(app.w), [true; 4]);
    s.update(|w, _| w.remove_window());
    s.run_until_parked();
    // During setup, and on the pages after it.
    app.act(|view, w, cx| view.offer_setup(homebrew(), w, cx));
    assert_eq!(menu(app.w), [false; 4]);
    app.act(|view, _, cx| view.open_settings(None, cx));
    assert!(app.others().is_empty());
    click(app.w, "get-started");
    click(app.w, "continue");
    let view = app.view();
    assert!(view.read_with(app.w, |view, _| view.cover.is_some()));
    assert_eq!(menu(app.w), [false; 4]);
}

#[gpui_kit::test]
fn a_product_without_agents_has_no_tab_and_no_item(cx: &mut TestAppContext) {
    let mut app = App::with(cx, false);
    assert_eq!(menu(app.w), [true, true, true, false]);
    let mut s = app.open(Tab::Agents);
    let shown = tree(&mut s);
    assert_eq!(labels(&shown, "Tab"), ["General", "This Mac"]);
    assert_eq!(labels(&shown, "TabPanel"), ["General"]);
}

#[gpui_kit::test]
fn one_choice_of_appearance_holds_for_both_windows(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let mut s = app.open(Tab::General);
    assert!(buttons(&tree(&mut s)).contains(&"Appearance: System. Change".into()));
    activate(&mut s, "tab");
    for key in ["enter", "down", "down", "down", "enter"] {
        activate(&mut s, key);
        tree(&mut s);
    }
    s.update(|_, cx| {
        assert_eq!(Choice::now(cx), Choice::Dark);
        assert_eq!(Theme::global(cx).mode, ThemeMode::Dark);
    });
    assert!(buttons(&tree(&mut s)).contains(&"Appearance: Dark. Change".into()));
    // The other way too, and closing Settings changes nothing.
    let desktop = app.view();
    app.w.update(|w, cx| {
        let desktop = cx.new(|cx| Desktop::new(desktop, WindowLayout::Sidebar, w, cx));
        desktop.update(cx, |desktop, cx| desktop.choose(Choice::Light, w, cx));
    });
    app.w.run_until_parked();
    assert!(buttons(&tree(&mut s)).contains(&"Appearance: Light. Change".into()));
    s.update(|w, _| w.remove_window());
    s.run_until_parked();
    app.w
        .update(|_, cx| assert_eq!(Theme::global(cx).mode, ThemeMode::Light));
}

#[gpui_kit::test]
fn agents_show_their_access_and_the_main_window_manages_it(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let mut s = app.open(Tab::Agents);
    // Nothing was read yet, and Settings does not ask.
    let shown = tree(&mut s);
    assert!(shown.contains("Access not known."));
    assert!(buttons(&shown).contains(&"Manage Codex".to_owned()));
    click(&mut s, "manage-codex");
    assert!(is_front(app.w));
    let agent = |app: &mut App| {
        app.view().read_with(app.w, |view, cx| {
            assert!(matches!(view.cover, Some(Cover::Ready(Some(_)))));
            view.ready.as_ref().unwrap().read(cx).agent()
        })
    };
    assert_eq!(agent(&mut app), Agent::Codex);
    let shown = tree(&mut s);
    assert!(shown.contains("Can make changes. Access ends 14 January 2027."));
    assert!(shown.contains("No access yet."));
    // Codex has nothing to manage. Its button opens the same page.
    let offered = buttons(&shown);
    for name in ["Manage Claude Code", "Connect Codex"] {
        assert!(offered.contains(&name.to_owned()), "{offered:?}");
    }
    assert!(!offered.contains(&"Manage Codex".to_owned()));
    // With that page open, another button only chooses the other agent.
    click(&mut s, "manage-claude-code");
    assert_eq!(agent(&mut app), Agent::ClaudeCode);
    click(app.w, "ready-done");
    assert_eq!(app.page(), Page::Overview);
    click(&mut s, "manage-codex");
    assert_eq!(agent(&mut app), Agent::Codex);
    click(app.w, "ready-done");
    click(&mut s, "connect-agent");
    assert_eq!(agent(&mut app), Agent::ClaudeCode);
}

#[gpui_kit::test]
fn this_mac_says_the_state_once_and_keeps_what_was_last_known(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let mut s = app.open(Tab::ThisMac);
    app.receive(live("Host A"), InstanceState::Current);
    let shown = tree(&mut s);
    for fact in [
        "\"State: Ready. ",
        "\"Service health: Ready\"",
        "\"Information: Up to date\"",
        "\"What this app may see: Status and access history\"",
    ] {
        assert_eq!(shown.matches(fact).count(), 1, "{fact}: {shown}");
    }
    assert!(!shown.contains("Macus is ready"));
    let mut lost = live("Host A");
    let generation = lost.begin();
    assert!(lost.apply(&generation, Event::Offline));
    app.receive(lost, InstanceState::Current);
    let shown = tree(&mut s);
    for fact in [
        "Last known health: Ready",
        "Information: Out of date",
        "Host A",
    ] {
        assert!(shown.contains(fact), "{fact}: {shown}");
    }
}

#[gpui_kit::test]
fn this_mac_offers_access_to_workloads_only_when_it_is_known(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let mut s = app.open(Tab::ThisMac);
    let connect = "Connect to workloads".to_owned();
    for (state, title, offered) in [
        (
            InstanceState::NotConnected,
            "Not connected to workloads",
            true,
        ),
        (InstanceState::Connecting, "Connecting", true),
        (InstanceState::Removed, "", true),
        (InstanceState::Current, "Connected to workloads", false),
    ] {
        app.receive(live("Host A"), state);
        let shown = tree(&mut s);
        assert!(shown.contains(title), "{state:?}");
        assert_eq!(buttons(&shown).contains(&connect), offered, "{state:?}");
    }
    // The button had the focus and is gone. The tab has it now.
    app.receive(live("Host A"), InstanceState::NotConnected);
    activate(&mut s, "tab");
    app.receive(live("Host A"), InstanceState::Current);
    activate(&mut s, "left");
    assert_eq!(labels(&tree(&mut s), "TabPanel"), ["Agents"]);
    // The list is read only for the main window.
    activate(&mut s, "right");
    app.w.simulate_visibility_change(WindowVisibility::Hidden);
    app.w.run_until_parked();
    let shown = tree(&mut s);
    assert!(shown.contains("only while its main window shows"));
    assert!(!buttons(&shown).contains(&connect));
}

/// No name is cut off, also without a space to wrap at.
#[gpui_kit::test]
fn a_long_target_wraps_in_the_smallest_window(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let mut s = app.open(Tab::ThisMac);
    s.simulate_resize(size(px(600.), px(480.)));
    tree(&mut s);
    let short = s.debug_bounds("target").unwrap();
    app.receive(live(&"x".repeat(128)), InstanceState::Current);
    tree(&mut s);
    let long = s.debug_bounds("target").unwrap();
    assert!(long.size.height > short.size.height);
    assert_eq!(long.right(), short.right());
}
