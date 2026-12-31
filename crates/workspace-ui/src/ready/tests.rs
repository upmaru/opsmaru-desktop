use super::*;
use crate::tests::{activate, tree};
use gpui_kit::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext, base::Root, px, size};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    future::poll_fn,
    task::{Poll, Waker},
    time::{Duration, UNIX_EPOCH},
};

const DAY: u64 = 86_400;

thread_local! {
    static NOW: Cell<u64> = const { Cell::new(0) };
}

fn clock() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(NOW.get())
}

/// Replies that arrive when the test sends them.
struct Line<T>(Rc<RefCell<(VecDeque<T>, Option<Waker>)>>);

impl<T> Clone for Line<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: 'static> Line<T> {
    fn new() -> Self {
        Self(Rc::new(RefCell::new((VecDeque::new(), None))))
    }

    fn send(&self, value: T) {
        let mut line = self.0.borrow_mut();
        line.0.push_back(value);
        if let Some(waker) = line.1.take() {
            waker.wake();
        }
    }

    fn next(&self) -> Later<T> {
        let line = self.clone();
        Box::pin(poll_fn(move |cx| {
            let mut line = line.0.borrow_mut();
            line.1 = Some(cx.waker().clone());
            line.0.pop_front().map_or(Poll::Pending, Poll::Ready)
        }))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    List,
    Add(Agent, Access),
    Remove(Agent),
}
use Access::*;
use Agent::*;
use Call::*;

/// The product's side, with what the page asked of it.
struct Product {
    lists: Line<Result<Grants, Trouble>>,
    adds: Line<Result<Grant, Trouble>>,
    removes: Line<Result<(), Trouble>>,
    calls: Rc<RefCell<Vec<Call>>>,
    location: Rc<Cell<Location>>,
    command: Rc<Cell<bool>>,
}

impl Product {
    fn new() -> Self {
        Self {
            lists: Line::new(),
            adds: Line::new(),
            removes: Line::new(),
            calls: Default::default(),
            location: Rc::new(Cell::new(Location::System)),
            command: Rc::new(Cell::new(true)),
        }
    }

    fn host(&self) -> Host {
        let record = |calls: &Rc<RefCell<Vec<Call>>>| {
            let calls = calls.clone();
            move |call| calls.borrow_mut().push(call)
        };
        let [listed, added, removed] = [(); 3].map(|_| Rc::new(record(&self.calls)));
        let (lists, adds, removes) = (self.lists.clone(), self.adds.clone(), self.removes.clone());
        let (location, command) = (self.location.clone(), self.command.clone());
        Host {
            location: Rc::new(move || location.get()),
            command: Rc::new(move |agent| command.get().then(|| text(agent))),
            list: Rc::new(move || {
                let (record, next) = (listed.clone(), lists.next());
                Box::pin(async move {
                    record(List);
                    next.await
                })
            }),
            add: Rc::new(move |agent, access| {
                let (record, next) = (added.clone(), adds.next());
                Box::pin(async move {
                    record(Add(agent, access));
                    next.await
                })
            }),
            remove: Rc::new(move |agent| {
                let (record, next) = (removed.clone(), removes.next());
                Box::pin(async move {
                    record(Remove(agent));
                    next.await
                })
            }),
        }
    }
}

/// As long as the real one, so that it takes as many lines.
fn text(agent: Agent) -> String {
    let agent = format!("{agent:?}").to_lowercase();
    format!(
        "{agent} mcp add --scope user macus -- /Applications/Macus.app/Contents/Helpers/macus \
         mcp --token-file /Users/sample/.tama/incus-mac/clients/{agent}.token"
    )
}

struct App<'a> {
    product: Product,
    ready: Entity<Ready>,
    done: Rc<Cell<usize>>,
    w: &'a mut VisualTestContext,
}

fn token(access: Access) -> Grant {
    Grant {
        access,
        expires: UNIX_EPOCH + Duration::from_secs(90 * DAY),
        active: true,
        in_file: true,
    }
}

fn loose(access: Access) -> Grant {
    Grant {
        in_file: false,
        ..token(access)
    }
}

fn grants(grants: &[(Agent, Grant)]) -> Result<Grants, Trouble> {
    Ok(grants.iter().copied().collect())
}

impl<'a> App<'a> {
    /// The page, still waiting for the first list.
    fn asking(cx: &'a mut TestAppContext, product: Product) -> Self {
        let mut app = Self::closed(cx, product);
        app.open(false);
        app
    }

    /// Before the owner opens the page.
    fn closed(cx: &'a mut TestAppContext, product: Product) -> Self {
        NOW.set(0);
        cx.update(crate::initialize);
        let host = product.host();
        let done = Rc::new(Cell::new(0));
        let mut view = None;
        let finished = done.clone();
        let (_, w) = cx.add_window_view(|w, cx| {
            let ready = cx.new(|cx| Ready::new(host, clock, cx));
            cx.subscribe(&ready, move |_, _, _: &Done, _| {
                finished.set(finished.get() + 1)
            })
            .detach();
            view = Some(ready.clone());
            Root::new(ready, w, cx)
        });
        w.simulate_accessibility_activation();
        w.update(|w, _| w.activate_window());
        w.simulate_resize(size(px(800.), px(900.)));
        w.run_until_parked();
        // Nothing runs before the page opens.
        assert!(product.calls.borrow().is_empty());
        Self {
            product,
            ready: view.unwrap(),
            done,
            w,
        }
    }

    fn look(&mut self) {
        self.ready.update(self.w, |ready, cx| ready.look(cx));
        self.w.run_until_parked();
    }

    /// What every page can know.
    fn latest(&mut self) -> Known {
        self.ready
            .read_with(self.w, |ready, _| ready.latest().clone())
    }

    fn with(cx: &'a mut TestAppContext, tokens: &[(Agent, Grant)]) -> Self {
        let mut app = Self::asking(cx, Product::new());
        app.list(grants(tokens));
        assert_eq!(app.calls(), [List]);
        app
    }

    fn open(&mut self, first: bool) {
        let ready = self.ready.clone();
        self.w.update(|w, cx| {
            ready.update(cx, |ready, cx| ready.open(first, Agent::ClaudeCode, w, cx))
        });
        self.w.run_until_parked();
    }

    fn leave(&mut self) {
        self.ready.update(self.w, |ready, _| ready.leave());
        self.w.run_until_parked();
    }

    /// What was asked since the last look.
    fn calls(&mut self) -> Vec<Call> {
        self.w.run_until_parked();
        std::mem::take(&mut *self.product.calls.borrow_mut())
    }

    fn list(&mut self, result: Result<Grants, Trouble>) {
        self.product.lists.send(result);
        self.w.run_until_parked();
    }

    fn added(&mut self, result: Result<Grant, Trouble>) {
        self.product.adds.send(result);
        self.w.run_until_parked();
    }

    fn removed(&mut self, result: Result<(), Trouble>) {
        self.product.removes.send(result);
        self.w.run_until_parked();
    }

    fn nodes(&mut self) -> Vec<serde_json::Value> {
        let dump: serde_json::Value = serde_json::from_str(&tree(self.w)).unwrap();
        let nodes = dump["nodes"].as_object().unwrap();
        nodes.values().map(|node| node["aria"].clone()).collect()
    }

    /// Labels of everything with this role.
    fn all(&mut self, role: &str) -> Vec<String> {
        let nodes = self.nodes().into_iter();
        let nodes = nodes.filter(|node| node["role"] == role);
        let mut labels: Vec<_> = nodes
            .map(|node| node["label"].as_str().unwrap_or_default().to_owned())
            .collect();
        labels.sort();
        labels
    }

    fn says(&mut self, text: &str) -> bool {
        self.nodes()
            .iter()
            .any(|node| node["label"].as_str().is_some_and(|l| l.contains(text)))
    }

    fn standing(&mut self) -> String {
        let headings = self.all("Heading");
        let titles = [
            "No access yet",
            "Can only look",
            "Can make changes",
            "Cannot connect",
            "Access has ended",
            "Access not known",
        ];
        let mut found = titles.iter().filter(|t| headings.contains(&t.to_string()));
        let standing = found.next().expect("a standing").to_string();
        assert_eq!(found.next(), None);
        standing
    }

    fn announced(&mut self) -> String {
        let live = self.all("Status");
        assert_eq!(live.len(), 1, "{live:?}");
        live[0].clone()
    }

    /// Whether the switch is on, by its state for assistive technology.
    fn on(&mut self) -> bool {
        let nodes = self.nodes().into_iter();
        let switches: Vec<_> = nodes.filter(|node| node["role"] == "Switch").collect();
        assert_eq!(switches.len(), 1);
        match switches[0]["toggled"].as_str() {
            Some("True") => true,
            Some("False") => false,
            _ => panic!("{}", switches[0]),
        }
    }

    fn click(&mut self, id: &'static str) {
        tree(self.w);
        let bounds = self.w.debug_bounds(id).unwrap_or_else(|| panic!("{id}"));
        let at = gpui_kit::point(bounds.left() + px(8.), bounds.center().y);
        self.w.simulate_click(at, Default::default());
        self.w.run_until_parked();
    }

    fn shows(&mut self, id: &'static str) -> bool {
        tree(self.w);
        self.w.debug_bounds(id).is_some()
    }

    fn choose(&mut self, agent: Agent) {
        self.click(["agent-0", "agent-1", "agent-2"][agent as usize]);
    }

    fn focused(&mut self, pick: fn(&Ready) -> &FocusHandle) -> bool {
        tree(self.w);
        let ready = self.ready.clone();
        self.w
            .update(|w, cx| pick(ready.read(cx)).contains_focused(w, cx))
    }

    fn focus(&mut self, pick: fn(&Ready) -> &FocusHandle) {
        let ready = self.ready.clone();
        self.w.update(|w, cx| {
            let handle = pick(ready.read(cx)).clone();
            w.focus(&handle, cx)
        });
        tree(self.w);
    }

    fn focus_switch(&mut self) {
        self.focus(|ready| &ready.remove);
        self.w.update(|w, cx| w.focus_next(cx));
        assert!(self.focused(|ready| &ready.switch));
    }

    fn clipboard(&mut self) -> Option<String> {
        self.w
            .update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()))
    }
}

#[gpui_kit::test]
fn the_first_copy_issues_one_token_that_can_only_look(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[]);
    assert_eq!(app.standing(), "No access yet");
    assert!(!app.on());
    // A double press is one press, at each step.
    app.click("copy-command");
    app.click("copy-command");
    assert_eq!(app.calls(), [List]);
    app.list(grants(&[]));
    app.click("copy-command");
    app.click("allow-changes");
    assert_eq!(app.calls(), [Add(ClaudeCode, LookOnly)]);
    // Not before the product reported the token.
    assert_eq!(app.clipboard(), None);
    assert_eq!(app.standing(), "No access yet");
    assert_eq!(app.announced(), "Checking the access.");
    app.added(Ok(token(LookOnly)));
    assert_eq!(app.clipboard(), Some(text(ClaudeCode)));
    assert_eq!(app.standing(), "Can only look");
    assert_eq!(
        app.announced(),
        "Command copied. Claude Code now has access and can only look."
    );
    assert!(app.calls().is_empty());

    // Copying again issues nothing.
    app.click("copy-command");
    app.list(grants(&[(ClaudeCode, token(LookOnly))]));
    assert_eq!(app.calls(), [List]);
    assert_eq!(
        app.announced(),
        "Command copied. Claude Code already had access and can only look."
    );
}

#[gpui_kit::test]
fn the_switch_chooses_the_first_access_of_one_agent(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[]);
    app.click("allow-changes");
    assert!(app.on());
    assert!(app.calls().is_empty());
    for other in [Codex, Other] {
        app.choose(other);
        assert!(!app.on(), "{other:?}");
    }
    app.choose(ClaudeCode);
    assert!(app.on());
    app.click("copy-command");
    app.list(grants(&[]));
    assert_eq!(app.calls(), [List, Add(ClaudeCode, Changes)]);
    app.added(Ok(token(Changes)));
    assert_eq!(app.standing(), "Can make changes");

    // The choice was for that token. The next one can only look again.
    app.click("remove-access");
    app.removed(Ok(()));
    assert_eq!(app.calls(), [Remove(ClaudeCode)]);
    assert_eq!(app.standing(), "No access yet");
    assert!(!app.on());
}

#[gpui_kit::test]
fn the_switch_shows_only_access_that_was_issued(cx: &mut TestAppContext) {
    let both = [(ClaudeCode, token(LookOnly)), (Codex, token(LookOnly))];
    let mut app = App::with(cx, &both);
    app.click("allow-changes");
    assert_eq!(app.calls(), [Add(ClaudeCode, Changes)]);
    // Still the access that holds.
    assert!(!app.on());
    assert_eq!(app.standing(), "Can only look");
    app.click("allow-changes");
    app.click("copy-command");
    app.click("remove-access");
    assert!(app.calls().is_empty());
    app.added(Ok(token(Changes)));
    assert!(app.on());
    assert_eq!(app.standing(), "Can make changes");
    assert_eq!(
        app.announced(),
        "Claude Code can make changes from its next request on."
    );
    // Changing access copies nothing and leaves the others alone.
    assert_eq!(app.clipboard(), None);
    app.choose(Codex);
    assert!(!app.on());
    assert_eq!(app.standing(), "Can only look");
    app.choose(ClaudeCode);
    app.click("allow-changes");
    assert_eq!(app.calls(), [Add(ClaudeCode, LookOnly)]);
    app.added(Ok(token(LookOnly)));
    assert!(!app.on());
}

#[gpui_kit::test]
fn a_change_that_fails_shows_what_holds(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[(ClaudeCode, token(LookOnly))]);
    app.click("allow-changes");
    app.added(Err(Trouble::Unclear));
    assert_eq!(app.calls(), [Add(ClaudeCode, Changes), List]);
    app.list(grants(&[(ClaudeCode, token(LookOnly))]));
    assert!(!app.on());
    let said = app.announced();
    assert!(
        said.starts_with("Macus did not confirm the change."),
        "{said}"
    );
    assert!(app.shows("agent-news"));

    // The new token is there, and the earlier one was not revoked.
    app.click("allow-changes");
    app.added(Err(Trouble::NotRunning));
    app.list(grants(&[
        (ClaudeCode, loose(LookOnly)),
        (ClaudeCode, token(Changes)),
    ]));
    app.calls();
    assert!(app.on());
    assert!(app.says("An earlier token still works. It can only look. Try Again ends it."));
    app.focus(|ready| &ready.repeat);
    activate(app.w, "enter");
    activate(app.w, "enter");
    assert_eq!(app.calls(), [Add(ClaudeCode, Changes)]);
    app.added(Ok(token(Changes)));
    assert!(!app.shows("earlier-token"));
    assert!(app.focused(|ready| &ready.copy));
}

#[gpui_kit::test]
fn a_failed_copy_leaves_the_clipboard_alone(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[]);
    app.click("allow-changes");
    app.click("copy-command");
    app.list(grants(&[]));
    app.added(Err(Trouble::Unclear));
    app.list(grants(&[]));
    assert_eq!(app.calls(), [List, Add(ClaudeCode, Changes), List]);
    assert_eq!(app.clipboard(), None);
    assert_eq!(app.standing(), "No access yet");
    // The owner's choice stays for the next try.
    assert!(app.on());

    // Even the token can be there. Copy then only copies.
    app.click("copy-command");
    app.list(grants(&[]));
    app.added(Err(Trouble::Unclear));
    app.list(grants(&[(ClaudeCode, token(Changes))]));
    app.calls();
    assert_eq!(app.clipboard(), None);
    app.click("copy-command");
    app.list(grants(&[(ClaudeCode, token(Changes))]));
    assert_eq!(app.calls(), [List]);
    assert_eq!(app.clipboard(), Some(text(ClaudeCode)));
}

#[gpui_kit::test]
fn copy_shows_access_that_was_changed_elsewhere(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[(Codex, token(LookOnly))]);
    app.choose(Codex);
    app.click("copy-command");
    app.list(grants(&[(Codex, token(Changes))]));
    assert_eq!(app.calls(), [List]);
    assert!(app.on());
    assert_eq!(app.clipboard(), Some(text(Codex)));
    assert_eq!(
        app.announced(),
        "Command copied. Codex already had access and can make changes."
    );
    // Its wide access was removed elsewhere. Nobody asked for it again.
    app.click("copy-command");
    app.list(grants(&[]));
    assert_eq!(app.calls(), [List, Add(Codex, LookOnly)]);
}

#[gpui_kit::test]
fn ended_access_can_only_look_again(cx: &mut TestAppContext) {
    let revoked = Grant {
        active: false,
        ..token(Changes)
    };
    let mut app = App::with(cx, &[(ClaudeCode, token(Changes)), (Codex, revoked)]);
    app.choose(Codex);
    assert_eq!(app.standing(), "Access has ended");
    assert!(!app.on() && !app.shows("remove-access"));
    app.choose(ClaudeCode);
    assert!(app.on());
    // Its time comes while the page is open.
    NOW.set(90 * DAY);
    app.ready.update(app.w, |_, cx| cx.notify());
    assert_eq!(app.standing(), "Access has ended");
    assert!(!app.on());
    app.click("copy-command");
    app.list(grants(&[(ClaudeCode, token(Changes))]));
    assert_eq!(app.calls(), [List, Add(ClaudeCode, LookOnly)]);
}

#[gpui_kit::test]
fn a_choice_is_for_the_next_token_only(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[]);
    app.click("allow-changes");
    assert!(app.on());
    // Meanwhile the owner gave access in a terminal.
    app.click("copy-command");
    app.list(grants(&[(ClaudeCode, token(LookOnly))]));
    assert_eq!(app.calls(), [List]);
    assert!(!app.on());
    // The next token must not get what was chosen for that one.
    NOW.set(90 * DAY);
    app.ready.update(app.w, |_, cx| cx.notify());
    assert_eq!(app.standing(), "Access has ended");
    assert!(!app.on());
}

#[gpui_kit::test]
fn a_token_outside_the_file_is_shown_and_can_be_ended(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[(ClaudeCode, loose(Changes))]);
    assert_eq!(app.standing(), "Cannot connect");
    assert!(app.says("An earlier token still works. It allows changes."));
    assert!(!app.on());
    app.click("remove-access");
    app.removed(Ok(()));
    assert_eq!(app.standing(), "No access yet");

    let mut app = app;
    app.leave();
    app.open(false);
    app.list(grants(&[(ClaudeCode, loose(Changes))]));
    app.calls();
    app.click("copy-command");
    app.list(grants(&[(ClaudeCode, loose(Changes))]));
    assert_eq!(app.calls(), [List, Add(ClaudeCode, LookOnly)]);
}

#[gpui_kit::test]
fn remove_ends_the_access_of_one_agent(cx: &mut TestAppContext) {
    let both = [(ClaudeCode, token(LookOnly)), (Codex, token(Changes))];
    let mut app = App::with(cx, &both);
    app.choose(Codex);
    app.focus(|ready| &ready.remove);
    activate(app.w, "enter");
    activate(app.w, "enter");
    assert_eq!(app.calls(), [Remove(Codex)]);
    assert_eq!(app.standing(), "Can make changes");
    app.removed(Ok(()));
    assert_eq!(app.standing(), "No access yet");
    assert_eq!(app.announced(), "Codex has no access any more.");
    assert!(app.focused(|ready| &ready.copy));
    app.choose(ClaudeCode);
    assert_eq!(app.standing(), "Can only look");

    // It was removed in a terminal, which is what the owner wanted.
    app.click("remove-access");
    app.removed(Err(Trouble::ServerOutdated));
    app.list(grants(&[]));
    assert_eq!(app.announced(), "Claude Code has no access any more.");
}

#[gpui_kit::test]
fn a_failed_removal_says_so(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[(ClaudeCode, token(Changes))]);
    app.click("remove-access");
    app.removed(Err(Trouble::NotRunning));
    app.list(grants(&[(ClaudeCode, token(Changes))]));
    assert_eq!(app.standing(), "Can make changes");
    assert!(
        app.announced()
            .starts_with("Macus did not confirm the change.")
    );
}

#[gpui_kit::test]
fn unknown_access_shows_no_access_and_no_command(cx: &mut TestAppContext) {
    for (why, part) in [
        (Trouble::NotPackaged, "packaged Macus app"),
        (
            Trouble::HelperOutdated,
            "macus command in this app is too old",
        ),
        (
            Trouble::ServerOutdated,
            "Macus that runs on this Mac is too old",
        ),
        (Trouble::NotRunning, "Check that it is running"),
        (Trouble::Unclear, "no clear answer"),
    ] {
        let mut app = App::asking(cx, Product::new());
        app.list(Err(why));
        assert_eq!(app.standing(), "Access not known");
        assert!(app.announced().contains(part), "{why:?}");
        for id in [
            "copy-command",
            "agent-command",
            "allow-changes",
            "remove-access",
        ] {
            assert!(!app.shows(id), "{id}");
        }
        app.calls();
        app.focus(|ready| &ready.again);
        activate(app.w, "enter");
        activate(app.w, "enter");
        assert_eq!(app.calls(), [List]);
        app.list(grants(&[]));
        assert_eq!(app.standing(), "No access yet");
        assert!(app.announced().starts_with("Claude Code: No access yet."));
        assert!(app.focused(|ready| &ready.copy));
    }
}

#[gpui_kit::test]
fn access_that_cannot_be_read_after_a_change_is_not_guessed(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[(ClaudeCode, token(LookOnly))]);
    app.click("allow-changes");
    app.added(Err(Trouble::NotRunning));
    app.list(Err(Trouble::NotRunning));
    assert_eq!(app.standing(), "Access not known");
    assert!(!app.shows("allow-changes"));
    // The switch had the focus.
    assert!(app.focused(|ready| &ready.again));
}

#[gpui_kit::test]
fn another_tab_can_open_while_a_request_runs(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[]);
    app.click("copy-command");
    app.choose(Codex);
    app.click("copy-command");
    app.click("allow-changes");
    app.list(grants(&[]));
    app.added(Ok(token(LookOnly)));
    assert_eq!(app.calls(), [List, Add(ClaudeCode, LookOnly)]);
    // The press was for Claude Code, and the words say so.
    assert_eq!(app.clipboard(), Some(text(ClaudeCode)));
    assert!(app.announced().contains("Claude Code now has access"));
    assert_eq!(app.standing(), "No access yet");
    assert!(!app.shows("agent-news") && !app.on());
    app.choose(ClaudeCode);
    assert_eq!(app.standing(), "Can only look");
    assert!(app.shows("agent-news"));
}

#[gpui_kit::test]
fn a_late_answer_changes_nothing_after_the_page_is_left(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[]);
    // Left before anything was issued, so nothing is.
    app.click("copy-command");
    app.leave();
    app.list(grants(&[]));
    assert_eq!(app.calls(), [List]);

    // The list that nobody took is still in the line.
    app.product.lists.0.borrow_mut().0.clear();
    app.open(false);
    app.list(grants(&[]));
    app.click("copy-command");
    app.list(grants(&[]));
    assert_eq!(app.calls(), [List, List, Add(ClaudeCode, LookOnly)]);
    app.leave();
    // Back before the answer. The page waits for it and then asks.
    app.open(false);
    assert!(app.calls().is_empty());
    assert!(app.shows("agent-reading-text"));
    app.added(Ok(token(LookOnly)));
    assert_eq!(app.calls(), [List]);
    assert!(app.shows("agent-reading-text"));
    app.list(grants(&[(ClaudeCode, token(LookOnly))]));
    assert_eq!(app.standing(), "Can only look");
    assert_eq!(app.clipboard(), None);
    assert_eq!(app.announced(), "");

    // And away when it comes.
    app.click("allow-changes");
    app.leave();
    app.calls();
    app.added(Ok(token(Changes)));
    assert!(app.calls().is_empty());
    assert_eq!(app.clipboard(), None);

    // Leaving stops no list either, and the next visit uses its answer.
    app.open(false);
    app.leave();
    app.open(false);
    assert_eq!(app.calls(), [List]);
    app.list(grants(&[(ClaudeCode, token(Changes))]));
    assert_eq!(app.standing(), "Can make changes");
    assert!(app.calls().is_empty());
}

#[gpui_kit::test]
fn a_look_answers_a_page_that_opens_meanwhile(cx: &mut TestAppContext) {
    let mut app = App::closed(cx, Product::new());
    app.look();
    app.look();
    assert_eq!(app.calls(), [List]);
    app.open(false);
    assert!(app.shows("agent-reading-text"));
    // Leaving stops nothing, and coming back asks for nothing more.
    app.leave();
    app.open(false);
    assert!(app.calls().is_empty());
    let answer = grants(&[(ClaudeCode, token(LookOnly))]);
    app.list(answer.clone());
    assert_eq!(app.standing(), "Can only look");
    assert_eq!(app.latest(), Known::Grants(answer.unwrap()));
    assert_eq!(app.clipboard(), None);
    assert!(app.calls().is_empty());
    // The page works on from there.
    app.click("allow-changes");
    app.added(Ok(token(Changes)));
    assert_eq!(app.calls(), [Add(ClaudeCode, Changes)]);
}

#[gpui_kit::test]
fn a_failed_look_shows_on_the_page_and_is_not_repeated(cx: &mut TestAppContext) {
    let mut app = App::closed(cx, Product::new());
    app.look();
    app.open(false);
    app.list(Err(Trouble::HelperOutdated));
    assert_eq!(app.standing(), "Access not known");
    assert_eq!(app.latest(), Known::Not(Trouble::HelperOutdated));
    app.look();
    assert_eq!(app.calls(), [List]);
    // Only the owner asks again.
    app.focus(|ready| &ready.again);
    activate(app.w, "enter");
    app.list(grants(&[]));
    assert_eq!(app.calls(), [List]);
    assert_eq!(app.latest(), Known::Grants(Grants::default()));
}

#[gpui_kit::test]
fn nothing_looks_after_the_page_was_open_or_from_a_copy_that_cannot_stay(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[]);
    app.leave();
    app.look();
    assert!(app.calls().is_empty());

    let product = Product::new();
    product.location.set(Location::Translocated);
    let mut app = App::closed(cx, product);
    app.look();
    assert!(app.calls().is_empty());
    assert_eq!(app.latest(), Known::Reading);
}

#[gpui_kit::test]
fn what_the_launch_knows_follows_each_change(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[]);
    let known = |tokens: &[(Agent, Grant)]| Known::Grants(grants(tokens).unwrap());
    app.click("copy-command");
    app.list(grants(&[]));
    // The owner has left when it is confirmed.
    app.leave();
    app.added(Ok(token(LookOnly)));
    assert_eq!(app.latest(), known(&[(ClaudeCode, token(LookOnly))]));

    app.open(false);
    app.list(grants(&[(ClaudeCode, token(LookOnly))]));
    app.click("remove-access");
    app.leave();
    // It may have been removed all the same.
    app.removed(Err(Trouble::NotRunning));
    assert_eq!(app.latest(), Known::Not(Trouble::NotRunning));
}

#[gpui_kit::test]
fn an_answer_about_an_earlier_installation_counts_for_nothing(cx: &mut TestAppContext) {
    let forget = |app: &mut App| app.ready.update(app.w, |ready, _| ready.forget_latest());
    let mut app = App::closed(cx, Product::new());
    app.look();
    app.open(false);
    forget(&mut app);
    app.list(grants(&[(ClaudeCode, token(Changes))]));
    assert_eq!(app.latest(), Known::Reading);
    assert_eq!(app.standing(), "Access not known");

    let mut app = App::with(cx, &[]);
    app.click("copy-command");
    forget(&mut app);
    app.list(grants(&[(Codex, token(Changes))]));
    assert_eq!(app.latest(), Known::Reading);
}

#[gpui_kit::test]
fn an_installation_change_moves_focus_from_the_switch_to_try_again(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[(ClaudeCode, token(LookOnly))]);
    app.focus_switch();
    app.ready.update(app.w, |ready, _| ready.forget_latest());
    assert!(!app.shows("allow-changes"));
    assert!(app.focused(|ready| &ready.again));
    assert_eq!(app.announced(), access::trouble(Trouble::Unclear));
    assert!(app.calls().is_empty());
    activate(app.w, "enter");
    assert_eq!(app.calls(), [List]);
    app.list(grants(&[]));
    assert!(app.focused(|ready| &ready.copy));
}

#[gpui_kit::test]
fn an_installation_change_waits_out_the_old_switch_request(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[(ClaudeCode, token(LookOnly))]);
    app.click("allow-changes");
    assert_eq!(app.calls(), [Add(ClaudeCode, Changes)]);
    app.ready.update(app.w, |ready, _| ready.forget_latest());
    assert!(app.focused(|ready| &ready.again));
    assert_eq!(app.announced(), access::trouble(Trouble::Unclear));
    app.added(Ok(token(Changes)));
    assert_eq!(app.calls(), [List]);
    app.list(grants(&[]));
    assert!(app.focused(|ready| &ready.copy));
    assert!(!app.on());
    assert_eq!(app.announced(), "");
}

#[gpui_kit::test]
fn an_installation_change_leaves_a_closed_page_quiet(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[]);
    app.leave();
    let elsewhere = app.w.update(|w, cx| {
        let elsewhere = cx.focus_handle();
        w.focus(&elsewhere, cx);
        elsewhere
    });
    app.ready.update(app.w, |ready, _| ready.forget_latest());
    assert_eq!(app.announced(), "");
    assert!(app.w.update(|w, _| elsewhere.is_focused(w)));
    assert!(app.calls().is_empty());
}

#[gpui_kit::test]
fn a_copy_that_cannot_stay_gives_no_command(cx: &mut TestAppContext) {
    for location in [Location::OutsideApplications, Location::Translocated] {
        let product = Product::new();
        product.location.set(location);
        let mut app = App::asking(cx, product);
        assert!(app.calls().is_empty());
        assert!(app.says("Move Macus to the Applications folder"));
        app.ready.update(app.w, |ready, _| ready.forget_latest());
        assert_eq!(app.announced(), "");
        assert!(!app.shows("ready-again"));
        for id in ["agents", "copy-command", "agent-command", "allow-changes"] {
            assert!(!app.shows(id), "{id}");
        }
        app.click("ready-done");
        assert_eq!(app.done.get(), 1);
    }
}

#[gpui_kit::test]
fn a_path_that_cannot_be_shown_gives_no_command(cx: &mut TestAppContext) {
    let product = Product::new();
    product.command.set(false);
    let mut app = App::asking(cx, product);
    app.list(grants(&[(ClaudeCode, token(LookOnly))]));
    assert!(app.shows("agent-no-command") && !app.shows("copy-command"));
    assert!(!app.shows("ready-sentence") && !app.shows("agent-ask"));
    assert!(app.shows("remove-access"));
}

#[gpui_kit::test]
fn every_control_has_a_name_a_role_and_a_place(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[(ClaudeCode, token(LookOnly))]);
    // A screen reader starts at the title.
    assert!(app.focused(|ready| &ready.page));
    assert!(app.all("Heading").contains(&"Connect an agent".to_owned()));
    assert_eq!(app.all("TabList"), ["Agent"]);
    assert_eq!(app.all("Tab"), ["Claude Code", "Codex", "Other MCP client"]);
    // The words of the owner's decision, as one name.
    assert_eq!(
        app.all("Switch"),
        [
            "Allow changes. This agent can create, change and stop your containers and virtual machines and run commands in them. Macus does not ask you before each step."
        ]
    );
    assert_eq!(
        app.all("Button"),
        ["Copy the command for Claude Code", "Done", "Remove Access"]
    );
    assert!(app.says("Until "));
    assert!(app.says("List my Macus instances"));
    assert!(app.says("Claude Code 2.1.292 or later"));

    // The tabs, Copy, Remove Access, the switch and Done, in the order of the
    // page.
    let mut order = Vec::new();
    for _ in 0..5 {
        app.w.update(|w, cx| w.focus_next(cx));
        let at = [
            app.focused(|ready| &ready.tabs),
            app.focused(|ready| &ready.copy),
            app.focused(|ready| &ready.remove),
            app.focused(|ready| &ready.switch),
            app.focused(|ready| &ready.done),
        ];
        order.push(at.iter().position(|focused| *focused));
    }
    assert_eq!(order, [0, 1, 2, 3, 4].map(Some));

    // The arrow keys open the tabs, and the space bar turns the switch.
    app.w.update(|w, cx| w.focus_next(cx));
    tree(app.w);
    assert!(app.focused(|ready| &ready.tabs));
    activate(app.w, "right");
    activate(app.w, "enter");
    assert!(app.says("Codex 0.173.0 or later"));
    for _ in 0..2 {
        app.w.update(|w, cx| w.focus_next(cx));
    }
    assert!(app.says("Copy gives access and copies the command."));
    activate(app.w, "space");
    assert!(app.on());
    assert!(app.says("Copy gives access to make changes and copies the command."));
    assert!(app.calls().is_empty());
}

#[gpui_kit::test]
fn the_end_of_the_first_run_opens_the_app(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[]);
    app.leave();
    app.open(true);
    let heading = "It’s yours. Let someone in.";
    assert!(app.all("Heading").contains(&heading.to_owned()));
    assert!(app.says("You can connect more agents later, from the Help menu."));
    assert!(app.all("Button").contains(&"Open Macus".to_owned()));
    app.click("ready-done");
    assert_eq!(app.done.get(), 1);
}

#[test]
fn texts_name_the_day_and_never_more_than_is_known() {
    use jiff::tz::TimeZone;
    let day = crate::access::day(UNIX_EPOCH + Duration::from_secs(90 * DAY), TimeZone::UTC);
    assert_eq!(day.as_deref(), Some("1 April 1970"));
    let far = UNIX_EPOCH + Duration::from_secs(u64::MAX / 4);
    assert_eq!(crate::access::day(far, TimeZone::UTC), None);
}

/// Whether the control and its ring are whole between the strip and the bar.
fn is_whole(app: &mut App, control: &'static str) -> bool {
    let page = app.ready.read_with(app.w, |ready, _| ready.scroll.bounds());
    let control = app.w.debug_bounds(control).unwrap();
    let ring = px(scroll::RING_GAP);
    control.top() - ring >= page.top() && control.bottom() + ring <= page.bottom()
}

#[gpui_kit::test]
fn what_has_the_focus_is_in_view(cx: &mut TestAppContext) {
    // An earlier token makes the page longer.
    let mut app = App::with(
        cx,
        &[(ClaudeCode, token(LookOnly)), (ClaudeCode, loose(Changes))],
    );
    app.w.simulate_resize(size(px(800.), px(420.)));
    app.w.run_until_parked();
    assert!(!is_whole(&mut app, "allow-changes"));
    let order = [
        "agents",
        "copy-command",
        "repeat-access",
        "remove-access",
        "allow-changes",
    ];
    for control in order {
        app.w.simulate_keystrokes("tab");
        app.w.run_until_parked();
        assert!(is_whole(&mut app, control), "{control}");
    }
    // Back up, which scrolls the other way.
    app.w.simulate_keystrokes("end");
    for control in order.iter().rev().skip(1) {
        app.w.simulate_keystrokes("shift-tab");
        app.w.run_until_parked();
        assert!(is_whole(&mut app, control), "{control}");
    }
}

/// Make the window so low that only the upper half of the control shows.
fn cut_through(app: &mut App, control: &'static str) -> Bounds<Pixels> {
    for height in (200..540).rev() {
        app.w.simulate_resize(size(px(800.), px(height as f32)));
        app.w.run_until_parked();
        let page = app.ready.read_with(app.w, |ready, _| ready.scroll.bounds());
        let at = app.w.debug_bounds(control).unwrap();
        if at.center().y >= page.bottom() {
            assert!(at.top() + px(12.) < page.bottom());
            assert!(!is_whole(app, control));
            return at;
        }
    }
    panic!("{control} is never cut");
}

#[gpui_kit::test]
fn a_message_does_not_push_the_pressed_control_out_of_view(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[]);
    let copy = cut_through(&mut app, "copy-command");
    // With the mouse, so that no key moved the page before.
    let at = gpui_kit::point(copy.center().x, copy.top() + px(4.));
    app.w.simulate_click(at, Default::default());
    assert_eq!(app.calls(), [List]);
    app.list(grants(&[]));
    app.added(Ok(token(LookOnly)));
    assert!(app.shows("agent-news"));
    assert!(is_whole(&mut app, "copy-command"));
    // The owner can still scroll away. Nothing pulls the page back.
    app.w.simulate_keystrokes("home");
    app.w.run_until_parked();
    let offset = app
        .ready
        .read_with(app.w, |ready, _| ready.scroll.offset().y);
    assert_eq!(offset, px(0.));
}

#[gpui_kit::test]
fn a_press_of_the_mouse_does_not_move_the_page(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[(ClaudeCode, token(LookOnly))]);
    let switch = cut_through(&mut app, "allow-changes");
    let at = gpui_kit::point(switch.left() + px(12.), switch.top() + px(10.));
    app.w
        .simulate_mouse_down(at, gpui_kit::MouseButton::Left, Default::default());
    app.w.run_until_parked();
    assert!(app.focused(|ready| &ready.switch));
    assert_eq!(app.w.debug_bounds("allow-changes"), Some(switch));
}

const SIZES: [(f32, f32); 4] = [(880., 640.), (1280., 820.), (960., 640.), (800., 540.)];

fn resize(app: &mut App, (width, height): (f32, f32)) {
    app.w.simulate_resize(size(px(width), px(height)));
    tree(app.w);
}

fn hidden(app: &mut App) -> Pixels {
    app.ready
        .read_with(app.w, |ready, _| ready.scroll.max_offset().y)
}

/// The words come first. The picture gets smaller for them, then goes. What
/// does not fit then scrolls, and the buttons stay.
#[gpui_kit::test]
fn the_command_and_the_buttons_stay_in_view(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[]);
    for first in [false, true] {
        app.leave();
        app.open(first);
        app.list(grants(&[]));
        for ((width, height), picture) in SIZES.into_iter().zip([false, true, false, false]) {
            resize(&mut app, (width, height));
            let at = format!("{width} x {height}, first run: {first}");
            let mut place = |id: &'static str| app.w.debug_bounds(id);
            let title = place("ready-title").expect(&at);
            let command = place("command-box").expect(&at);
            let done = place("ready-done").expect(&at);
            let last = if first { "ready-more" } else { "ready-done" };
            assert!(title.top() >= px(crate::theme::HEADER), "{at}");
            assert!(place(last).expect(&at).bottom() <= px(height), "{at}");
            assert!(command.bottom() < done.top(), "{at}");
            for part in [title, command, done] {
                assert!(part.left() >= px(0.) && part.right() <= px(width), "{at}");
                let aside = part.center().x - px(width / 2.);
                assert!(aside.abs() < px(1.), "{at}");
            }
            let shown = place("setup-picture");
            assert_eq!(shown.is_some(), picture, "{at}");
            if let Some(shown) = shown {
                assert!(shown.top() >= px(28.) && shown.bottom() <= title.top());
            }
            // With the real font it also fits in the smallest window.
            assert!(hidden(&mut app) == px(0.) || height == 540., "{at}");
        }
    }
}

/// Beside the sidebar the page is narrower. It is opened as the owner does it,
/// with a real command and an agent that has access.
#[gpui_kit::test]
fn the_page_fits_beside_the_sidebar(cx: &mut TestAppContext) {
    let product = Product::new();
    let mut app = crate::sidebar::tests::App::new(cx, &[("default", "web")]);
    let host = product.host();
    app.act(|view, w, cx| view.offer_agents(host, w, cx));
    app.act(|view, w, cx| view.connect_agent(w, cx));
    // An earlier token gives the card its longest text and most buttons.
    let expires = crate::sidebar::tests::grant(3600).expires;
    let list = [token(LookOnly), loose(Changes)];
    let list = list.map(|grant| (ClaudeCode, Grant { expires, ..grant }));
    for _ in 0..2 {
        product.lists.send(grants(&list));
    }
    app.tree();
    let ready = app.view.read_with(app.w, |view, _| view.ready.clone());
    let ready = ready.unwrap();
    for (width, height) in [(1280., 820.), (960., 640.), (800., 540.)] {
        app.w.simulate_resize(size(px(width), px(height)));
        app.tree();
        let at = format!("{width} x {height}");
        let left = app.area("sidebar-places").right();
        assert!(left >= px(200.), "{at}");
        let middle = (left + px(width)) / 2.;
        for id in ["ready-title", "agents", "command-box", "agent-access"] {
            let part = app.area(id);
            assert!(part.left() >= left + px(16.), "{id} at {at}");
            assert!(part.right() <= px(width - 16.), "{id} at {at}");
            assert!((part.center().x - middle).abs() < px(1.), "{id} at {at}");
        }
        // The whole command, and Copy beside it.
        let (box_, command) = (app.area("command-box"), app.area("agent-command"));
        let copy = app.area("copy-command");
        assert!(command.size.height >= px(60.), "{at}");
        assert!(command.top() >= box_.top() && command.bottom() <= box_.bottom());
        assert!(command.right() <= copy.left() && copy.right() <= box_.right());
        // The buttons of the card stay on it.
        let card = app.area("agent-access");
        for id in ["repeat-access", "remove-access", "allow-changes"] {
            let control = app.area(id);
            assert!(control.left() >= card.left(), "{id} at {at}");
            assert!(control.right() <= card.right(), "{id} at {at}");
        }
        // Each control can be reached, and Done is always there.
        let controls = ready.read_with(app.w, |ready, _| {
            [
                ("copy-command", ready.copy.clone()),
                ("repeat-access", ready.repeat.clone()),
                ("remove-access", ready.remove.clone()),
                ("allow-changes", ready.switch.clone()),
            ]
        });
        for (id, handle) in controls {
            app.w.update(|w, cx| w.focus(&handle, cx));
            app.tree();
            let page = ready.read_with(app.w, |ready, _| ready.scroll.bounds());
            let control = app.area(id);
            assert!(control.top() >= page.top(), "{id} at {at}");
            assert!(control.bottom() <= page.bottom(), "{id} at {at}");
            let done = app.area("ready-done");
            assert!(done.top() >= page.bottom(), "{at}");
            assert!(done.bottom() <= px(height), "{at}");
        }
    }
}

/// What the approved screens measure.
#[gpui_kit::test]
fn the_page_has_the_approved_sizes(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[(ClaudeCode, token(LookOnly))]);
    resize(&mut app, (1280., 820.));
    let mut place = |id: &'static str| app.w.debug_bounds(id).expect(id);
    for id in ["command-box", "agent-access"] {
        assert_eq!(place(id).size.width, px(560.), "{id}");
    }
    assert_eq!(place("agents").size.height, px(32.));
    assert_eq!(place("copy-command").size, size(px(32.), px(32.)));
    assert_eq!(place("ready-done").size.height, px(32.));
    assert_eq!(place("remove-access").size.height, px(32.));
}

/// The owner presses, and what they pressed is still below the pointer when
/// the answer comes.
#[gpui_kit::test]
fn an_answer_does_not_move_the_controls(cx: &mut TestAppContext) {
    let places = |app: &mut App| {
        tree(app.w);
        ["agents", "copy-command", "allow-changes"].map(|id| app.w.debug_bounds(id).unwrap())
    };
    let mut app = App::with(cx, &[]);
    for at in SIZES {
        resize(&mut app, at);
        app.leave();
        app.open(false);
        app.list(grants(&[]));
        app.calls();
        let before = places(&mut app);
        app.click("copy-command");
        assert_eq!(places(&mut app), before, "copying at {at:?}");
        app.list(grants(&[]));
        app.added(Ok(token(LookOnly)));
        assert!(app.shows("agent-news") && app.shows("remove-access"));
        // The font of the tests is wider than the real one, in which each text
        // here has one line. So it may be a line more or less, but no message
        // may push the page down.
        let still = |now: [Bounds<Pixels>; 3], before: [Bounds<Pixels>; 3]| {
            let mut both = now.iter().zip(before);
            both.all(|(now, before)| (now.top() - before.top()).abs() <= px(20.))
        };
        let copied = places(&mut app);
        // The switch is below both the message and the state.
        let above = |[tabs, copy, _]: [Bounds<Pixels>; 3]| [tabs, copy, copy];
        assert!(still(above(copied), above(before)), "copied at {at:?}");

        app.click("allow-changes");
        assert!(app.shows("allow-changing"));
        let changing = places(&mut app);
        assert!(still(changing, copied), "changing at {at:?}");
        app.added(Ok(token(Changes)));
        assert!(app.on() && app.shows("agent-news"));
        assert!(still(places(&mut app), changing), "changed at {at:?}");
    }
}

/// The page explains what does not work without a picture of a Mac that does.
#[gpui_kit::test]
fn the_picture_is_only_there_while_macus_works(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[]);
    resize(&mut app, (1280., 820.));
    assert!(app.shows("setup-picture"));
    app.leave();
    app.open(false);
    app.list(Err(Trouble::NotRunning));
    assert_eq!(app.standing(), "Access not known");
    assert!(!app.shows("setup-picture"));
    // There is nothing to run, so nothing says so.
    assert!(!app.shows("ready-sentence") && !app.shows("command-box"));

    let product = Product::new();
    product.location.set(Location::Translocated);
    let mut app = App::asking(app.w, product);
    resize(&mut app, (1280., 820.));
    assert!(!app.shows("setup-picture"));
}

/// The shared palette has no colors for a command.
#[test]
fn the_command_has_the_colors_of_the_tokens() {
    let tokens = include_str!("../../assets/tokens.json");
    let tokens: serde_json::Value = serde_json::from_str(tokens).unwrap();
    let tokens = tokens["color"]["tokens"].as_array().unwrap();
    let color = |name: &str, mode: &str| {
        let token = tokens.iter().find(|token| token["name"] == name).unwrap();
        let hex = token["value"][mode].as_str().unwrap();
        u32::from_str_radix(&hex[1..], 16).unwrap()
    };
    for (pair, mode) in view::CODE.iter().zip(["light", "dark"]) {
        assert_eq!(pair.text, color("on-code", mode), "{mode}");
        assert_eq!(pair.fill, color("code", mode), "{mode}");
        assert!(crate::theme::contrast(pair.text, pair.fill) >= 7., "{mode}");
    }
}

fn open_question(app: &mut App) -> FocusHandle {
    use gpui_kit::component::{WindowExt, button::Button};
    let keep = app.w.update(|w, cx| {
        let keep = cx.focus_handle().tab_stop(true);
        let button = keep.clone();
        w.open_alert_dialog(cx, move |alert, _, _| {
            alert
                .title("A question")
                .footer(Button::new("keep").label("Keep").track_focus(&button))
        });
        w.focus(&keep, cx);
        keep
    });
    tree(app.w);
    keep
}

#[gpui_kit::test]
fn an_installation_change_waits_for_the_question_to_close(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[(ClaudeCode, token(LookOnly))]);
    app.focus_switch();
    let keep = open_question(&mut app);
    app.ready.update(app.w, |ready, _| ready.forget_latest());
    assert!(app.says("Access not known"));
    assert!(app.w.update(|w, _| keep.is_focused(w)));
    app.w.update(|w, cx| w.close_dialog(cx));
    assert!(app.focused(|ready| &ready.again));
}

/// Quitting can ask about a shell while the page shows.
#[gpui_kit::test]
fn a_late_answer_leaves_the_focus_in_a_question(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[(ClaudeCode, token(LookOnly))]);
    app.click("remove-access");
    app.focus(|ready| &ready.remove);
    let keep = open_question(&mut app);
    app.removed(Err(Trouble::NotRunning));
    app.list(Err(Trouble::NotRunning));
    assert!(app.says("Access not known"));
    assert!(app.w.update(|w, _| keep.is_focused(w)));
    // Then it goes where it would have gone without the question.
    app.w.update(|w, cx| w.close_dialog(cx));
    app.w.run_until_parked();
    assert!(app.focused(|ready| &ready.again));
}

fn show_projects(app: &mut App, projects: [Projects; 3], open: Option<fn(Agent) -> Projects>) {
    app.ready.update(app.w, |ready, cx| {
        ready.replace_route(access::Route::Exos(Rc::new(projects)), open);
        cx.notify();
    });
    app.w.run_until_parked();
}

fn no_projects() -> [Projects; 3] {
    Agent::ALL.map(|_| Projects::Known(vec![]))
}

#[gpui_kit::test]
fn every_tab_tells_what_copy_will_allow_and_what_to_ask(cx: &mut TestAppContext) {
    for access in [LookOnly, Changes] {
        let mut app = App::with(cx, &Agent::ALL.map(|agent| (agent, token(access))));
        for (agent, request) in [
            (
                ClaudeCode,
                "Then start Claude Code and ask: “List my Macus instances”",
            ),
            (Codex, "Then start Codex and ask: “List my Macus instances”"),
            (Other, "Then ask it: “List my Macus instances”"),
        ] {
            app.choose(agent);
            assert!(app.all("Paragraph").contains(&request.to_owned()));
            assert!(app.says("This agent can create, change and stop your containers and virtual machines and run commands in them. Macus does not ask you before each step."));
            assert!(app.says("While this is off, the agent can look at everything and change nothing. That includes the settings of your instances, with any password stored there."));
            assert!(!app.shows("agent-open-project"));
        }
        assert!(app.calls().is_empty());
    }
    let mut app = App::with(cx, &Agent::ALL.map(|agent| (agent, token(Changes))));
    show_projects(&mut app, no_projects(), None);
    for (agent, name) in Agent::ALL
        .into_iter()
        .zip(["Claude Code", "Codex", "your MCP client"])
    {
        app.choose(agent);
        assert!(app.says(&format!("Then start {name} in your repository")));
        assert!(app.says("Ask Macus for a project for this repository"));
        assert!(app.says("In Terminal, review with macus mcp project requests and answer with macus mcp project approve ID or macus mcp project deny ID."));
        assert!(app.says("This agent can ask for projects and for containers in them. You approve each one. It can't change, stop or delete instances or run commands in them."));
        assert!(!app.shows("look-only-text"));
        assert!(!app.says("Can make changes"));
        assert!(!app.says("can create, change"));
        assert!(!app.shows("agent-open-project"));
    }
    show_projects(&mut app, no_projects(), Some(|_| unreachable!()));
    for agent in Agent::ALL {
        app.choose(agent);
        assert!(app.says("Ask Macus for a project for this repository"));
        assert!(!app.says("macus mcp project requests"));
        assert!(!app.shows("agent-open-project"));
    }
    assert!(app.calls().is_empty());
}

#[gpui_kit::test]
fn open_a_project_for_one_agent_or_show_its_command(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &Agent::ALL.map(|agent| (agent, token(LookOnly))));
    show_projects(&mut app, no_projects(), None);
    for (agent, name) in Agent::ALL.into_iter().zip(["claude", "codex", "other"]) {
        app.choose(agent);
        assert!(app.says("While this is off, the agent can only look, and only in the projects that you give it. It sees the names of settings, but no password stored there."));
        assert!(!app.shows("allow-changes-text"));
        assert!(app.says("It can only look, so it sees nothing until you give it a project."));
        assert!(app.says(&format!("macus mcp project open ADDRESS --agent {name}")));
        assert!(!app.shows("agent-open-project"));
    }
    show_projects(
        &mut app,
        no_projects(),
        Some(|agent| {
            assert_eq!(agent, Codex);
            Projects::Known(vec![ProjectAccess::Look("shop".into())])
        }),
    );
    app.choose(Codex);
    for size in SIZES {
        resize(&mut app, size);
        assert!(app.says("Open a project…"));
        assert!(!app.says("macus mcp project open"));
        let button = app.w.debug_bounds("agent-open-project").unwrap();
        assert!(button.bottom() <= px(size.1));
    }
    app.click("agent-open-project");
    assert!(app.says("List my Macus instances in shop"));
    assert!(!app.shows("agent-open-project"));
    app.choose(ClaudeCode);
    assert!(!app.says("shop"));
    assert!(app.shows("agent-open-project"));
    assert!(app.calls().is_empty());
}

#[gpui_kit::test]
fn project_access_needs_confirmation_and_removal_stays_available(cx: &mut TestAppContext) {
    use ProjectAccess::*;
    let mut app = App::with(cx, &[(ClaudeCode, token(LookOnly))]);
    for (state, line) in [
        (
            Projects::AgreementNeeded,
            "only look until you allow changes again",
        ),
        (
            Projects::Withdrawing,
            "confirmed the end of an earlier access",
        ),
        (
            Projects::Unavailable,
            "can’t find out what this agent can do",
        ),
        (
            Projects::Known(vec![Waiting("shop".into())]),
            "isn’t confirmed for shop",
        ),
    ] {
        let mut projects = no_projects();
        projects[0] = state;
        show_projects(&mut app, projects, Some(|_| unreachable!()));
        assert!(app.says(line), "{line}");
        assert!(!app.on());
        assert!(app.shows("remove-access"));
        assert!(!app.shows("agent-open-project"));
        assert!(!app.says("List my Macus instances"));
        assert!(!app.says("Can look in"));
    }
    let mut projects = no_projects();
    projects[0] = Projects::Known(vec![
        Waiting("shop".into()),
        Look("garden".into()),
        Look("park".into()),
    ]);
    show_projects(&mut app, projects, None);
    assert!(app.says("Can look in garden and park."));
    assert!(app.says("isn’t confirmed for shop"));
    assert!(app.says("List my Macus instances in garden"));
    assert!(!app.says("List my Macus instances in shop"));
}

#[gpui_kit::test]
fn now_and_map_follow_the_same_grants_as_ready(cx: &mut TestAppContext) {
    use crate::sidebar::tests::App as Mac;
    use observation::Page;
    let mut app = Mac::new(cx, &[("default", "web")]);
    let direct = app.click("row-agent-0");
    assert!(direct.contains("Can make changes"));
    app.keys("escape");
    app.act(|view, w, cx| view.select(Page::Map, w, cx));
    app.tree();
    assert!(
        app.click("map-item Claude Code")
            .contains("It can create, change and stop every instance and run commands in them.")
    );
    let mut projects = no_projects();
    projects[0] = Projects::Known(vec![
        ProjectAccess::Ask("shop".into()),
        ProjectAccess::WaitingToAsk("garden".into()),
        ProjectAccess::Waiting("park".into()),
    ]);
    for (state, expected) in [
        (
            projects[0].clone(),
            "Can look and ask for containers in shop.",
        ),
        (
            Projects::Unavailable,
            "exOS didn’t answer. Macus can’t find out what this agent can do right now.",
        ),
        (
            Projects::Withdrawing,
            "exOS hasn’t confirmed the end of an earlier access yet.",
        ),
        (
            Projects::AgreementNeeded,
            "This agent can only look until you allow changes again.",
        ),
    ] {
        projects[0] = state;
        app.act(|view, _, cx| view.rehearse_agent_projects(projects.clone(), None, cx));
        let map = app.tree();
        assert!(map.contains(expected), "{expected}");
        assert!(!map.contains("change and stop every instance"));
        app.act(|view, w, cx| view.select(Page::Now, w, cx));
        app.tree();
        let now = app.click("row-agent-0");
        assert!(now.contains(expected), "{expected}");
        assert!(!now.contains("Can make changes"));
        for shown in [map, now] {
            if matches!(projects[0], Projects::Known(_)) {
                assert!(shown.contains("You approve each project and each container."));
                assert!(shown.contains("Can look and ask for containers in shop."));
                assert!(shown.contains("Container requests aren’t confirmed for garden."));
                assert!(shown.contains("Access isn’t confirmed for park."));
            }
        }
        app.keys("escape");
        app.act(|view, w, cx| view.select(Page::Map, w, cx));
        app.tree();
        app.click("map-item Claude Code");
    }
}

/// Read the panels themselves. The same agent's name and status can also be
/// in the sidebar, in a row and in the picture behind the panel.
#[gpui_kit::test]
fn all_three_agents_keep_their_own_words_in_both_panels(cx: &mut TestAppContext) {
    use crate::{sidebar::tests::App as Mac, tests::labels};
    use ProjectAccess::{Ask, Look};
    use observation::Page;
    let mut app = Mac::with(cx, &[("default", "web")], &Agent::ALL);
    app.w.simulate_resize(size(px(1280.), px(1024.)));
    let names = ["Claude Code", "Codex", "Other MCP client"];
    let mut check = |access, projects: Option<[Projects; 3]>, lines: [(&str, &str); 3]| {
        for agent in Agent::ALL {
            let token = Grant {
                access,
                ..crate::sidebar::tests::grant(3600)
            };
            app.grants.borrow_mut().replace(agent, token);
        }
        let exos = projects.is_some();
        // Opening Ready re-reads the three fixture grants. No project data
        // is supplied to either panel except through the workspace.
        app.act(|view, w, cx| {
            view.select(Page::Now, w, cx);
            if let Some(projects) = projects {
                view.rehearse_agent_projects(projects, None, cx);
            }
            view.connect_agent(w, cx);
        });
        app.tree();
        app.click("ready-done");
        for (index, (title, detail)) in lines.into_iter().enumerate() {
            let tree = app.click(&format!("row-agent-{index}"));
            assert!(labels(&tree, "Dialog").contains(&names[index].to_owned()));
            let groups = labels(&tree, "Group");
            assert!(groups.contains(&format!("Access: {title}")), "{title}");
            let expiry = if exos {
                "Current token ends"
            } else {
                "Access ends"
            };
            assert!(
                groups
                    .iter()
                    .any(|line| line.starts_with(&format!("{expiry}: "))),
                "{groups:?}"
            );
            assert!(
                tree.contains(&format!("{title}. {expiry} ")),
                "{title}: {expiry}"
            );
            if exos {
                assert!(!tree.contains("Access ends"));
                assert!(groups.iter().any(|line| line == detail), "{detail}");
            }
            app.keys("escape");
        }
        app.act(|view, w, cx| view.select(Page::Map, w, cx));
        app.tree();
        for (name, (_, detail)) in names.into_iter().zip(lines) {
            let tree = app.click(&format!("map-item {name}"));
            assert!(labels(&tree, "Heading").contains(&name.to_owned()));
            let facts = labels(&tree, "Paragraph");
            let expiry = if exos {
                "The current token ends"
            } else {
                "Access ends"
            };
            assert!(
                facts
                    .iter()
                    .any(|line| line.starts_with(&format!("{detail} {expiry} "))),
                "{name}: {detail}"
            );
            app.keys("escape");
        }
    };
    check(
        Changes,
        None,
        [(
            "Can make changes",
            "It can create, change and stop every instance and run commands in them.",
        ); 3],
    );
    check(
        LookOnly,
        None,
        [(
            "Can only look",
            "It can look at every instance and change nothing.",
        ); 3],
    );
    check(
        LookOnly,
        Some([
            Projects::Known(vec![]),
            Projects::Known(vec![Look("garden".into())]),
            Projects::Known(vec![
                Look("shop".into()),
                Look("web".into()),
                Look("api".into()),
            ]),
        ]),
        [
            ("No projects yet", "No projects yet."),
            ("Can only look", "Can look in garden."),
            ("Can only look", "Can look in shop and 2 more."),
        ],
    );
    check(
        Changes,
        Some([
            Projects::Known(vec![Ask("garden".into())]),
            Projects::Known(vec![Look("shop".into())]),
            Projects::Known(vec![]),
        ]),
        [
            (
                "Can ask",
                "Can look and ask for containers in garden. You approve each project and each container.",
            ),
            (
                "Can ask",
                "Can look in shop. You approve each project and each container.",
            ),
            (
                "Can ask",
                "No projects yet. You approve each project and each container.",
            ),
        ],
    );
}

#[gpui_kit::test]
fn an_old_changes_token_needs_fresh_agreement(cx: &mut TestAppContext) {
    let old = [(ClaudeCode, token(Changes)), (Codex, token(Changes))];
    let mut app = App::with(cx, &old);
    let mut projects = no_projects();
    projects[0] = Projects::AgreementNeeded;
    show_projects(&mut app, projects, None);
    let needs_agreement = |app: &mut App| {
        assert!(!app.on());
        assert!(app.says("This agent can only look until you allow changes again."));
        assert!(!app.says("Ask Macus for a project"));
    };
    needs_agreement(&mut app);
    app.choose(Codex);
    assert!(app.on());
    app.choose(ClaudeCode);

    // Refreshing the token list and a failed renewal both leave the
    // earlier scope in the file. Neither counts as a new agreement.
    app.click("copy-command");
    app.list(grants(&old));
    assert_eq!(app.calls(), [List]);
    needs_agreement(&mut app);
    app.click("allow-changes");
    assert_eq!(app.calls(), [Add(ClaudeCode, Changes)]);
    app.added(Err(Trouble::Unclear));
    assert_eq!(app.calls(), [List]);
    app.list(grants(&old));
    needs_agreement(&mut app);

    app.click("allow-changes");
    assert_eq!(app.calls(), [Add(ClaudeCode, Changes)]);
    needs_agreement(&mut app);
    app.added(Ok(token(Changes)));
    assert!(app.on());
    assert!(!app.says("Agreement needed"));
    assert!(app.says("Ask Macus for a project for this repository"));
}

#[gpui_kit::test]
fn retrying_an_earlier_token_does_not_renew_agreement(cx: &mut TestAppContext) {
    let old = [(ClaudeCode, token(Changes)), (ClaudeCode, loose(Changes))];
    let mut app = App::with(cx, &old);
    let mut projects = no_projects();
    projects[0] = Projects::AgreementNeeded;
    show_projects(&mut app, projects, None);
    app.click("repeat-access");
    assert_eq!(app.calls(), [Add(ClaudeCode, LookOnly)]);
    app.added(Ok(token(LookOnly)));
    assert!(!app.on());
    assert!(app.says("This agent can only look until you allow changes again."));
}

fn need_agreement(app: &mut App) {
    show_projects(app, Agent::ALL.map(|_| Projects::AgreementNeeded), None);
}

#[gpui_kit::test]
fn a_late_renewal_belongs_to_the_agent_even_after_done(cx: &mut TestAppContext) {
    let old = [(ClaudeCode, token(Changes)), (Codex, token(Changes))];
    let mut app = App::with(cx, &old);
    need_agreement(&mut app);
    app.choose(Codex);
    app.click("allow-changes");
    assert_eq!(app.calls(), [Add(Codex, Changes)]);
    app.choose(ClaudeCode);
    app.click("ready-done");
    assert_eq!(app.done.get(), 1);
    app.leave();
    app.added(Ok(token(Changes)));
    assert!(app.calls().is_empty());
    app.ready.read_with(app.w, |ready, _| {
        assert!(!ready.open && ready.news.is_none() && ready.said.is_empty());
        assert_eq!(
            ready.route.words(Codex).projects,
            Some(&Projects::Known(vec![]))
        );
    });
    app.open(false);
    app.list(grants(&old));
    assert!(!app.on());
    app.choose(Codex);
    assert!(app.on());
    assert!(app.says("Ask Macus for a project for this repository"));
    assert!(!app.shows("agent-news"));
    assert_eq!(app.clipboard(), None);
}

#[gpui_kit::test]
fn a_late_first_issue_renews_without_copying_on_the_next_visit(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[]);
    need_agreement(&mut app);
    app.click("allow-changes");
    app.click("copy-command");
    app.list(grants(&[]));
    assert_eq!(app.calls(), [List, Add(ClaudeCode, Changes)]);
    app.leave();
    app.open(false);
    app.added(Ok(token(Changes)));
    assert_eq!(app.calls(), [List]);
    app.list(grants(&[(ClaudeCode, token(Changes))]));
    assert!(app.on());
    assert_eq!(app.clipboard(), None);
    assert_eq!(app.announced(), "");
    assert!(!app.shows("agent-news"));
}

#[gpui_kit::test]
fn only_a_working_changes_token_in_the_file_renews_after_done(cx: &mut TestAppContext) {
    let old = [(ClaudeCode, token(Changes))];
    for answer in [
        Err(Trouble::Unclear),
        Ok(token(LookOnly)),
        Ok(loose(Changes)),
        Ok(Grant {
            active: false,
            ..token(Changes)
        }),
        Ok(Grant {
            expires: UNIX_EPOCH,
            ..token(Changes)
        }),
    ] {
        let mut app = App::with(cx, &old);
        need_agreement(&mut app);
        app.click("allow-changes");
        assert_eq!(app.calls(), [Add(ClaudeCode, Changes)]);
        app.leave();
        app.added(answer);
        assert!(app.calls().is_empty());
        app.open(false);
        app.list(grants(&old));
        assert!(!app.on(), "{answer:?}");
        assert!(app.says("only look until you allow changes again"));
    }
}

#[gpui_kit::test]
fn a_replacement_route_or_installation_does_not_inherit_consent(cx: &mut TestAppContext) {
    for new_installation in [false, true] {
        let mut app = App::with(cx, &[(ClaudeCode, token(LookOnly))]);
        need_agreement(&mut app);
        app.click("allow-changes");
        assert_eq!(app.calls(), [Add(ClaudeCode, Changes)]);
        app.leave();
        if new_installation {
            app.ready.update(app.w, |ready, _| ready.forget_latest());
        }
        need_agreement(&mut app);
        app.added(Ok(token(Changes)));
        assert!(app.calls().is_empty());
        if new_installation {
            assert_eq!(app.latest(), Known::Reading);
        } else {
            assert_eq!(app.latest(), Known::Not(Trouble::Unclear));
        }
        app.open(false);
        app.list(grants(&[(ClaudeCode, token(Changes))]));
        assert!(!app.on());
    }
}

#[gpui_kit::test]
fn a_replaced_route_cancels_the_choice_and_copy_in_progress(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[]);
    app.click("allow-changes");
    app.click("copy-command");
    need_agreement(&mut app);
    app.list(grants(&[]));
    assert_eq!(app.calls(), [List, List]);
    app.list(grants(&[]));
    assert!(!app.on());
    assert_eq!(app.clipboard(), None);
    assert_eq!(app.announced(), "");
}

#[gpui_kit::test]
fn a_late_removal_cannot_erase_the_next_routes_projects(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[(ClaudeCode, token(LookOnly))]);
    show_projects(&mut app, no_projects(), None);
    app.click("remove-access");
    assert_eq!(app.calls(), [Remove(ClaudeCode)]);
    app.leave();
    let next = Projects::Known(vec![ProjectAccess::Look("garden".into())]);
    show_projects(&mut app, Agent::ALL.map(|_| next.clone()), None);
    app.removed(Ok(()));
    assert!(app.calls().is_empty());
    app.ready.read_with(app.w, |ready, _| {
        assert_eq!(ready.route.words(ClaudeCode).projects, Some(&next));
    });
}

#[gpui_kit::test]
fn a_late_removal_withdraws_only_the_removed_agents_projects(cx: &mut TestAppContext) {
    let mut app = App::with(
        cx,
        &[(ClaudeCode, token(LookOnly)), (Codex, token(LookOnly))],
    );
    let project = Projects::Known(vec![ProjectAccess::Look("shop".into())]);
    show_projects(&mut app, Agent::ALL.map(|_| project.clone()), None);
    app.click("remove-access");
    assert_eq!(app.calls(), [Remove(ClaudeCode)]);
    app.leave();
    app.removed(Ok(()));
    assert!(app.calls().is_empty());
    app.ready.read_with(app.w, |ready, _| {
        assert_eq!(
            ready.route.words(ClaudeCode).projects,
            Some(&Projects::Withdrawing)
        );
        assert_eq!(ready.route.words(Codex).projects, Some(&project));
        assert!(!ready.open && ready.news.is_none() && ready.said.is_empty());
    });
}

#[gpui_kit::test]
fn removing_and_reissuing_a_token_cannot_confirm_project_access(cx: &mut TestAppContext) {
    let waiting = "confirmed the end of an earlier access";
    for (before, expected) in [
        (
            Projects::Known(vec![ProjectAccess::Look("shop".into())]),
            waiting,
        ),
        (
            Projects::Known(vec![ProjectAccess::Waiting("shop".into())]),
            waiting,
        ),
        (Projects::Withdrawing, waiting),
        (
            Projects::Unavailable,
            "can’t find out what this agent can do",
        ),
    ] {
        let mut app = App::with(cx, &[(ClaudeCode, token(LookOnly))]);
        let mut all = no_projects();
        all[0] = before;
        show_projects(&mut app, all, Some(|_| unreachable!()));
        app.click("remove-access");
        app.removed(Ok(()));
        assert!(app.says(expected), "{expected}");
        assert!(!app.says("has no access any more"));
        assert_eq!(app.announced(), "No token remains for Claude Code.");
        assert!(!app.says("Can look in shop"));
        assert!(!app.shows("agent-open-project"));
        app.click("copy-command");
        app.list(grants(&[]));
        app.added(Ok(token(LookOnly)));
        assert!(app.says(expected));
        assert!(!app.says("Can look in shop"));
        assert!(!app.shows("agent-open-project"));
        assert!(app.shows("remove-access"));
        show_projects(&mut app, no_projects(), Some(|_| unreachable!()));
        assert!(app.shows("agent-open-project"));
    }
}

#[gpui_kit::test]
fn a_downgrade_or_a_confirmed_removal_withdraws_projects(cx: &mut TestAppContext) {
    for remove in [false, true] {
        let mut app = App::with(cx, &[(ClaudeCode, token(Changes))]);
        let mut all = no_projects();
        all[0] = Projects::Known(vec![ProjectAccess::Ask("shop".into())]);
        show_projects(&mut app, all, None);
        if remove {
            app.click("remove-access");
            app.removed(Err(Trouble::NotRunning));
            app.list(grants(&[]));
        } else {
            app.click("allow-changes");
            app.added(Ok(token(LookOnly)));
        }
        assert!(app.says("confirmed the end of an earlier access"));
        assert!(!app.says("Can look in shop"));
    }
}

#[gpui_kit::test]
fn a_same_access_renewal_keeps_the_confirmed_project(cx: &mut TestAppContext) {
    let mut app = App::with(
        cx,
        &[(ClaudeCode, token(Changes)), (ClaudeCode, loose(LookOnly))],
    );
    let mut all = no_projects();
    all[0] = Projects::Known(vec![ProjectAccess::Ask("shop".into())]);
    show_projects(&mut app, all, None);
    app.click("repeat-access");
    assert_eq!(app.calls(), [Add(ClaudeCode, Changes)]);
    app.added(Ok(token(Changes)));
    assert!(app.says("Can look and ask for containers in shop."));
}

#[gpui_kit::test]
fn ready_names_the_current_token_on_the_project_route(cx: &mut TestAppContext) {
    for before in [
        Projects::Known(vec![ProjectAccess::Look("shop".into())]),
        Projects::Withdrawing,
        Projects::Unavailable,
    ] {
        let mut app = App::with(cx, &[(ClaudeCode, token(LookOnly))]);
        assert!(app.says("Until "));
        let mut all = no_projects();
        all[0] = before;
        show_projects(&mut app, all, None);
        assert!(app.says("Current token ends "));
        assert!(!app.says("Until "));
        app.click("copy-command");
        app.list(Err(Trouble::NotRunning));
        app.click("ready-again");
        app.list(grants(&[(ClaudeCode, token(LookOnly))]));
        assert!(app.announced().contains("Current token ends "));
    }
}

#[gpui_kit::test]
fn a_later_list_can_confirm_a_downgrade_after_an_error_or_a_new_visit(cx: &mut TestAppContext) {
    for leave in [false, true] {
        let mut app = App::with(cx, &[(ClaudeCode, token(Changes))]);
        let mut all = no_projects();
        all[0] = Projects::Known(vec![ProjectAccess::Ask("shop".into())]);
        show_projects(&mut app, all, None);
        app.click("allow-changes");
        assert_eq!(app.calls(), [Add(ClaudeCode, LookOnly)]);
        if leave {
            app.leave();
            app.added(Err(Trouble::NotRunning));
            assert!(app.calls().is_empty());
            app.open(false);
        } else {
            app.added(Err(Trouble::NotRunning));
            assert_eq!(app.calls(), [List]);
            app.list(Err(Trouble::NotRunning));
            app.click("ready-again");
        }
        assert_eq!(app.calls(), [List]);
        app.list(grants(&[(ClaudeCode, token(LookOnly))]));
        assert!(app.says("confirmed the end of an earlier access"));
        assert!(!app.says("Can look in shop"));
    }
}

#[gpui_kit::test]
fn a_list_for_one_agent_reconciles_every_current_token(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &Agent::ALL.map(|agent| (agent, token(Changes))));
    let project = Projects::Known(vec![ProjectAccess::Ask("shop".into())]);
    show_projects(&mut app, Agent::ALL.map(|_| project.clone()), None);
    app.click("copy-command");
    app.list(grants(&[
        (ClaudeCode, token(Changes)),
        (Codex, token(LookOnly)),
    ]));
    app.ready.read_with(app.w, |ready, _| {
        assert_eq!(ready.route.words(ClaudeCode).projects, Some(&project));
        for agent in [Codex, Agent::Other] {
            assert_eq!(
                ready.route.words(agent).projects,
                Some(&Projects::Withdrawing)
            );
        }
    });
}

#[gpui_kit::test]
fn a_failed_downgrade_with_an_unchanged_token_keeps_the_project(cx: &mut TestAppContext) {
    let mut app = App::with(cx, &[(ClaudeCode, token(Changes))]);
    let mut all = no_projects();
    all[0] = Projects::Known(vec![ProjectAccess::Ask("shop".into())]);
    show_projects(&mut app, all, None);
    app.click("allow-changes");
    app.added(Err(Trouble::NotRunning));
    app.list(Err(Trouble::NotRunning));
    app.click("ready-again");
    app.list(grants(&[(ClaudeCode, token(Changes))]));
    assert!(app.says("Can look and ask for containers in shop."));
}

#[gpui_kit::test]
fn the_launch_list_does_not_count_an_earlier_token_as_current(cx: &mut TestAppContext) {
    let mut app = App::closed(cx, Product::new());
    let project = Projects::Known(vec![ProjectAccess::Look("shop".into())]);
    show_projects(&mut app, Agent::ALL.map(|_| project.clone()), None);
    app.look();
    app.list(grants(&[
        (ClaudeCode, token(LookOnly)),
        (Codex, loose(Changes)),
    ]));
    app.ready.read_with(app.w, |ready, _| {
        assert_eq!(ready.route.words(ClaudeCode).projects, Some(&project));
        for agent in [Codex, Agent::Other] {
            assert_eq!(
                ready.route.words(agent).projects,
                Some(&Projects::Withdrawing)
            );
        }
    });
}

#[gpui_kit::test]
fn removing_a_token_does_not_imply_look_access_or_renew_agreement(cx: &mut TestAppContext) {
    for next in [LookOnly, Changes] {
        let mut app = App::with(cx, &[(ClaudeCode, token(LookOnly))]);
        need_agreement(&mut app);
        assert!(app.says("This agent can only look until you allow changes again."));
        app.click("remove-access");
        app.removed(Ok(()));
        assert_eq!(app.calls(), [Remove(ClaudeCode)]);
        assert_eq!(app.announced(), "No token remains for Claude Code.");
        assert!(!app.says("This agent can only look until you allow changes again."));
        assert!(app.says("This agent needs a token and your agreement to ask for projects."));
        assert!(!app.says("Ask Macus for a project"));
        assert!(!app.on());
        if next == Changes {
            app.click("allow-changes");
        }
        app.click("copy-command");
        app.list(grants(&[]));
        assert_eq!(app.calls(), [List, Add(ClaudeCode, next)]);
        assert!(!app.says("This agent can only look until you allow changes again."));
        assert!(app.says("This agent needs a token and your agreement to ask for projects."));
        app.added(Ok(token(next)));
        assert_eq!(app.on(), next == Changes);
        assert_eq!(app.says("Agreement needed"), next == LookOnly);
        assert_eq!(app.says("Ask Macus for a project"), next == Changes);
        assert_eq!(app.announced(), "Command copied.");
    }
}
