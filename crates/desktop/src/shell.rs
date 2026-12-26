//! Joins the shell of the Macus adapter with the terminal that shows it. Only
//! the Mac has both. Nothing that passes through is kept or logged here.
use async_channel::Receiver;
use gpui_kit::{
    AnyView, App, Context, Entity, FocusHandle, Focusable, Subscription, Task, Window, prelude::*,
};
use macus_observer::{Client, Content, Shell, Untaken};
use observation::{ShellEnd, ShellSize, ShellState};
use std::{
    cell::Cell,
    rc::Rc,
    sync::{Arc, Weak},
};
use terminal::{Engine, Event, Output, Session, Size, State, Terminal};
use workspace_ui::{Console, ShellNews, Workspace};

/// The size of the first shell until it is drawn.
const FIRST: ShellSize = ShellSize {
    columns: 80,
    rows: 24,
};

/// Let the owner open a shell. `open` is told when one opens and when it is
/// gone.
pub fn offer(
    client: Client,
    open: Rc<dyn Fn(bool)>,
    view: &mut Workspace,
    cx: &mut Context<Workspace>,
) {
    // The next shell most likely has the same size.
    let size = Rc::new(Cell::new(FIRST));
    view.offer_shell(
        move |user, window, cx| {
            let shell = client.open_shell(user, size.get())?;
            let (output, states) = (shell.output(), shell.states());
            let (size, open) = (size.clone(), Sign::new(open.clone()));
            Some(Box::new(Joined::new(
                shell, output, states, size, open, window, cx,
            )))
        },
        cx,
    );
}

/// What the terminal needs of a shell. Dropping it ends the shell.
trait Link: Send + Sync + 'static {
    fn send(&self, input: Content) -> Result<(), Untaken>;
    fn resize(&self, size: ShellSize);
}

impl Link for Shell {
    fn send(&self, input: Content) -> Result<(), Untaken> {
        self.send(input)
    }
    fn resize(&self, size: ShellSize) {
        self.resize(size);
    }
}

/// Says that a shell is open, and takes it back when it is gone.
struct Sign {
    show: Rc<dyn Fn(bool)>,
    shown: Cell<bool>,
}

impl Sign {
    fn new(show: Rc<dyn Fn(bool)>) -> Self {
        Self {
            show,
            shown: Cell::default(),
        }
    }
    fn set(&self, open: bool) {
        if self.shown.replace(open) != open {
            (self.show)(open);
        }
    }
}

impl Drop for Sign {
    fn drop(&mut self) {
        self.set(false);
    }
}

/// One shell with its terminal. All of it goes at once.
struct Joined<L: Link> {
    terminal: Entity<Terminal>,
    open: Sign,
    _events: Subscription,
    _states: Task<()>,
    /// Everything else holds it weakly, so the shell ends with this.
    _link: Arc<L>,
}

impl<L: Link> Joined<L> {
    fn new(
        link: L,
        output: Receiver<Content>,
        states: Receiver<ShellState>,
        size: Rc<Cell<ShellSize>>,
        open: Sign,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Self {
        let link = Arc::new(link);
        let ShellSize { columns, rows } = size.get();
        let engine = Engine::new(Size {
            columns: columns.into(),
            rows: rows.into(),
        });
        let answers = Arc::downgrade(&link);
        let (session, sink) = Session::start(engine, move |answer| {
            // An answer that finds no room is lost. Its program asked for it
            // while it did not read.
            let _ = send(&answers, answer);
        });
        // Waits for the engine and for the shell, so never on the UI thread.
        std::thread::Builder::new()
            .name("shell output".into())
            .spawn(move || carry(&output, &sink))
            .expect("a thread");
        let terminal = cx.new(|cx| Terminal::new(session, "Terminal", window, cx));
        let input = Arc::downgrade(&link);
        let events = cx.subscribe_in(&terminal, window, move |view, _, event, window, cx| {
            match event {
                Event::Input(content) => {
                    // The view shows the other reasons as a state.
                    if send(&input, content.clone()) == Err(Untaken::Full) {
                        view.receive_shell(ShellNews::Refused, window, cx);
                    }
                }
                Event::Resized(new) => {
                    let new = cells(*new);
                    size.set(new);
                    if let Some(link) = input.upgrade() {
                        link.resize(new);
                    }
                }
                Event::Bell => view.receive_shell(ShellNews::Bell, window, cx),
            }
        });
        let states = cx.spawn_in(window, async move |view, cx| {
            let mut last = ShellState::Opening;
            loop {
                let next = states.recv().await;
                let state = match (next, last) {
                    (Ok(state), _) => state,
                    (Err(_), ShellState::Ended(_)) => return,
                    // The adapter is gone without a word.
                    (Err(_), ShellState::Opening) => ShellState::Ended(ShellEnd::NotOpened),
                    (Err(_), ShellState::Open { .. }) => ShellState::Ended(ShellEnd::Lost),
                };
                last = state;
                let news = ShellNews::State(state);
                let told = view.update_in(cx, |view, window, cx| {
                    view.receive_shell(news, window, cx);
                });
                if told.is_err() {
                    return;
                }
            }
        });
        Self {
            terminal,
            open,
            _events: events,
            _states: states,
            _link: link,
        }
    }
}

fn send<L: Link>(link: &Weak<L>, content: terminal::Content) -> Result<(), Untaken> {
    let link = link.upgrade().ok_or(Untaken::NotOpen)?;
    link.send(Content::new(content.into_bytes()))
}

/// Give the terminal all output, until no more comes or nothing shows it.
fn carry(output: &Receiver<Content>, sink: &Output) {
    while let Ok(content) = output.recv_blocking() {
        let content = terminal::Content::new(content.into_bytes());
        if sink.send(content).is_err() {
            return;
        }
    }
}

fn cells(size: Size) -> ShellSize {
    let cells = |n: usize| n.try_into().unwrap_or(u16::MAX);
    ShellSize {
        columns: cells(size.columns),
        rows: cells(size.rows),
    }
}

impl<L: Link> Console for Joined<L> {
    fn view(&self) -> AnyView {
        self.terminal.clone().into()
    }
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.terminal.focus_handle(cx)
    }
    fn used(&self, cx: &App) -> bool {
        self.terminal.read(cx).used()
    }
    fn set_state(&self, state: ShellState, name: String, window: &mut Window, cx: &mut App) {
        self.open.set(matches!(state, ShellState::Open { .. }));
        let state = match state {
            ShellState::Opening => return,
            ShellState::Open { paused: false } => State::Open,
            ShellState::Open { paused: true } => State::Paused,
            ShellState::Ended(_) => State::Ended,
        };
        self.terminal
            .update(cx, |view, cx| view.set_state(state, name, window, cx));
    }
}

#[cfg(test)]
#[path = "shell_tests.rs"]
mod tests;
