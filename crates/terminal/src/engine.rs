//! The engine, its fixed answers and a copy of the screen to draw.
use crate::{
    colors::Colors,
    content::Content,
    guard::{Guard, Strings},
};
use alacritty_terminal::{
    Term,
    event::{Event, EventListener},
    grid::{Dimensions, Scroll},
    index::{Column, Line, Point, Side},
    selection::{Selection, SelectionType},
    sync::FairMutex,
    term::{Config, Osc52, TermMode, cell::Flags},
    vte::ansi::{self, ClearMode, Handler, Processor, Timeout as _},
};
use std::{
    fmt,
    sync::{
        Arc, Mutex, Weak,
        atomic::{
            AtomicBool,
            Ordering::{AcqRel, Acquire, Release},
        },
        mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel},
    },
    time::Instant,
};

/// Lines kept above the screen.
pub const SCROLLBACK: usize = 5_000;
/// Answers waiting to be sent. A program that only asks loses the rest.
const MAX_ANSWERS: usize = 64 * 1024;
/// Bytes read under one lock, so that the window never waits long.
const SLICE: usize = 16 * 1024;
/// Bytes that a program can hold back to draw them at once. The engine alone
/// keeps 2 MB and then reads them under one lock.
const MAX_HELD: usize = 128 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Size {
    pub columns: usize,
    pub rows: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.columns
    }
}

/// What the engine asks for while it reads.
#[derive(Default)]
struct Outbox {
    answers: Vec<u8>,
    rang: bool,
    colors: Colors,
}

#[derive(Clone, Default)]
struct Listener(Arc<Mutex<Outbox>>);

impl EventListener for Listener {
    /// Never print an event. Its debug output holds terminal content.
    fn send_event(&self, event: Event) {
        let mut out = self.0.lock().unwrap();
        let answer = match event {
            Event::PtyWrite(text) => text,
            // The theme's color, never one the program chose.
            Event::ColorRequest(index, format) => match out.colors.theme(index) {
                Some(color) => format(color),
                None => return,
            },
            Event::Bell => {
                out.rang = true;
                return;
            }
            Event::MouseCursorDirty | Event::CursorBlinkingChange | Event::Wakeup => return,
            // The guard and the settings keep these from being asked. None of
            // them gets an answer or does anything.
            Event::Title(_)
            | Event::ResetTitle
            | Event::ClipboardStore(..)
            | Event::ClipboardLoad(..)
            | Event::TextAreaSizeRequest(_)
            | Event::Exit
            | Event::ChildExit(_) => return,
        };
        if out.answers.len() + answer.len() <= MAX_ANSWERS {
            out.answers.extend_from_slice(answer.as_bytes());
        }
    }
}

/// One cell as it is drawn.
#[derive(Clone, PartialEq)]
pub struct Cell {
    pub c: char,
    pub combining: Option<Box<[char]>>,
    pub fg: u32,
    pub bg: Option<u32>,
    pub wide: bool,
    /// The second half of a wide character. Nothing is drawn or read here.
    pub spacer: bool,
    pub underline: bool,
    pub strikeout: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Block,
    Bar,
    Line,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cursor {
    pub column: usize,
    pub row: usize,
    pub shape: Shape,
}

/// The visible rows. It has no debug output, because it holds content.
#[derive(Clone, Default)]
pub struct Screen {
    pub rows: Vec<Vec<Cell>>,
    /// If the cursor is on screen and shown.
    pub cursor: Option<Cursor>,
}

#[cfg(test)]
impl Screen {
    /// The text of a row without the empty end.
    pub fn text(&self, row: usize) -> String {
        let text: String = self.rows[row]
            .iter()
            .filter(|c| !c.spacer)
            .flat_map(|c| std::iter::once(c.c).chain(c.combining.iter().flatten().copied()))
            .collect();
        text.trim_end().to_owned()
    }
}

/// A place in the visible rows. A selection starts or ends at one half of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Spot {
    pub column: usize,
    pub row: usize,
    pub right: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit {
    Character,
    Word,
    Line,
}

pub struct Engine {
    term: Term<Listener>,
    processor: Processor,
    strings: Strings,
    outbox: Listener,
    held: usize,
}

impl fmt::Debug for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Engine(..)")
    }
}

impl Engine {
    pub fn new(size: Size) -> Self {
        let outbox = Listener::default();
        let config = Config {
            scrolling_history: SCROLLBACK,
            osc52: Osc52::Disabled,
            ..Config::default()
        };
        Self {
            term: Term::new(config, &size, outbox.clone()),
            processor: Processor::new(),
            strings: Strings::default(),
            outbox,
            held: 0,
        }
    }

    /// Reads output.
    pub fn advance(&mut self, bytes: &[u8]) {
        for part in bytes.chunks(SLICE) {
            let (processor, mut guard) = (&mut self.processor, Guard(&mut self.term));
            self.strings
                .pass(part, |part| processor.advance(&mut guard, part));
            self.held += part.len();
            if self.deadline().is_none() {
                self.held = 0;
            } else if self.held > MAX_HELD {
                self.release();
            }
        }
    }

    /// When a program that holds back its drawing has to be shown anyway.
    fn deadline(&self) -> Option<Instant> {
        let sync = self.processor.sync_timeout();
        sync.pending_timeout().then(|| sync.sync_timeout())?
    }

    fn release(&mut self) {
        self.processor.stop_sync(&mut Guard(&mut self.term));
        self.held = 0;
    }

    /// Rewraps the lines.
    pub(crate) fn resize(&mut self, size: Size) {
        self.term.resize(size);
    }

    pub fn size(&self) -> Size {
        Size {
            columns: self.term.columns(),
            rows: self.term.screen_lines(),
        }
    }

    pub(crate) fn set_colors(&mut self, colors: Colors) {
        self.outbox.0.lock().unwrap().colors = colors;
    }

    /// Up for a positive number.
    pub(crate) fn scroll(&mut self, lines: i32) {
        self.term.scroll_display(Scroll::Delta(lines));
    }

    pub(crate) fn scroll_to_start(&mut self) {
        self.term.scroll_display(Scroll::Top);
    }

    pub(crate) fn scroll_to_end(&mut self) {
        self.term.scroll_display(Scroll::Bottom);
    }

    pub(crate) fn clear_scrollback(&mut self) {
        Handler::clear_screen(&mut self.term, ClearMode::Saved);
    }

    pub(crate) fn application_cursor(&self) -> bool {
        self.term.mode().contains(TermMode::APP_CURSOR)
    }

    pub(crate) fn bracketed_paste(&self) -> bool {
        self.term.mode().contains(TermMode::BRACKETED_PASTE)
    }

    pub(crate) fn alternate_screen(&self) -> bool {
        self.term.mode().contains(TermMode::ALT_SCREEN)
    }

    fn point(&self, spot: Spot) -> (Point, Side) {
        let line = spot.row as i32 - self.term.grid().display_offset() as i32;
        let side = if spot.right { Side::Right } else { Side::Left };
        (Point::new(Line(line), Column(spot.column)), side)
    }

    pub(crate) fn select(&mut self, spot: Spot, unit: Unit) {
        let kind = match unit {
            Unit::Character => SelectionType::Simple,
            Unit::Word => SelectionType::Semantic,
            Unit::Line => SelectionType::Lines,
        };
        let (point, side) = self.point(spot);
        self.term.selection = Some(Selection::new(kind, point, side));
    }

    /// Moves the end of the selection.
    pub(crate) fn extend(&mut self, spot: Spot) {
        let (point, side) = self.point(spot);
        if let Some(selection) = &mut self.term.selection {
            selection.update(point, side);
        }
    }

    pub(crate) fn select_all(&mut self) {
        let start = Point::new(self.term.topmost_line(), Column(0));
        let end = Point::new(self.term.bottommost_line(), self.term.last_column());
        let mut all = Selection::new(SelectionType::Simple, start, Side::Left);
        all.update(end, Side::Right);
        self.term.selection = Some(all);
    }

    pub(crate) fn clear_selection(&mut self) {
        self.term.selection = None;
    }

    /// The selected text, without the empty end of each line. A line's own
    /// break is left out at the end, so that pasting it does not run it.
    pub(crate) fn selected(&self) -> Option<String> {
        let mut range = self.term.selection.as_ref()?.to_range(&self.term)?;
        // The engine reads the line above the selection if this empty cell
        // ends it, and there may be none.
        let last = &self.term.grid()[range.end.line][range.end.column];
        if last.flags.contains(Flags::LEADING_WIDE_CHAR_SPACER) && range.end.column > 0 {
            range.end.column -= 1;
        }
        let text = self.term.bounds_to_string(range.start, range.end);
        let lines: Vec<_> = text.split('\n').map(str::trim_end).collect();
        let text = lines.join("\n").trim_end_matches('\n').to_owned();
        (!text.is_empty()).then_some(text)
    }

    #[cfg(test)]
    pub fn history(&self) -> usize {
        self.term.grid().history_size()
    }

    fn take_answers(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.outbox.0.lock().unwrap().answers)
    }

    fn take_bell(&mut self) -> bool {
        std::mem::take(&mut self.outbox.0.lock().unwrap().rang)
    }

    pub(crate) fn screen(&self) -> Screen {
        let colors = self.outbox.0.lock().unwrap().colors;
        let content = self.term.renderable_content();
        let size = self.size();
        let mut rows = vec![Vec::with_capacity(size.columns); size.rows];
        for cell in content.display_iter {
            let (row, flags) = (
                cell.point.line.0 + content.display_offset as i32,
                cell.flags,
            );
            let wide = flags.contains(Flags::WIDE_CHAR);
            // Both halves of a wide character, if one is selected.
            let selected = content.selection.is_some_and(|s| {
                let other = match cell.point.column.0 {
                    at if wide => at + 1,
                    at if flags.contains(Flags::WIDE_CHAR_SPACER) => at.saturating_sub(1),
                    at => at,
                };
                s.contains(cell.point) || s.contains(Point::new(cell.point.line, Column(other)))
            });
            let mut fg = colors.resolve(cell.fg, flags, content.colors);
            let mut bg = colors.resolve(cell.bg, Flags::empty(), content.colors);
            if flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut fg, &mut bg);
            }
            if selected {
                (fg, bg) = (colors.foreground, colors.selection);
            }
            if flags.contains(Flags::HIDDEN) {
                fg = bg;
            }
            rows[row as usize].push(Cell {
                c: if cell.c.is_control() { ' ' } else { cell.c },
                combining: cell.zerowidth().filter(|z| !z.is_empty()).map(Into::into),
                fg,
                bg: (bg != colors.background).then_some(bg),
                wide,
                spacer: flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER),
                underline: flags.intersects(Flags::ALL_UNDERLINES),
                strikeout: flags.contains(Flags::STRIKEOUT),
            });
        }
        let row = content.cursor.point.line.0 + content.display_offset as i32;
        let shape = match content.cursor.shape {
            ansi::CursorShape::Hidden => None,
            ansi::CursorShape::Beam => Some(Shape::Bar),
            ansi::CursorShape::Underline => Some(Shape::Line),
            ansi::CursorShape::Block | ansi::CursorShape::HollowBlock => Some(Shape::Block),
        };
        Screen {
            rows,
            cursor: shape
                .filter(|_| (0..size.rows as i32).contains(&row))
                .map(|shape| Cursor {
                    column: content.cursor.point.column.0,
                    row: row as usize,
                    shape,
                }),
        }
    }
}

struct Shared {
    engine: FairMutex<Engine>,
    /// Something changed since the last drawing.
    dirty: AtomicBool,
    rang: AtomicBool,
    /// Wakes the reader when nothing shows the text any more.
    reader: Option<SyncSender<Message>>,
}

impl Drop for Shared {
    fn drop(&mut self) {
        if let Some(reader) = &self.reader {
            // A full queue wakes it as well.
            let _ = reader.try_send(None);
        }
    }
}

/// Output, or a reason to look whether to go on.
type Message = Option<Content>;

/// An engine that reads on its own thread. The text is gone when this and the
/// view that shows it are dropped, also while the connection is still open.
#[derive(Clone)]
pub struct Session {
    shared: Arc<Shared>,
    changed: async_channel::Receiver<()>,
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Session(..)")
    }
}

/// Nothing shows the output any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Closed;

impl fmt::Display for Closed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the terminal is closed")
    }
}

impl std::error::Error for Closed {}

/// Takes output for a [`Session`].
#[derive(Clone)]
pub struct Output(Arc<Sender>);

struct Sender {
    queue: SyncSender<Message>,
    /// No more can come.
    ended: Arc<AtomicBool>,
}

impl Drop for Sender {
    fn drop(&mut self) {
        self.ended.store(true, Release);
        let _ = self.queue.try_send(None);
    }
}

impl fmt::Debug for Output {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Output(..)")
    }
}

impl Output {
    /// Waits while the engine is behind, so that a connection stops reading and
    /// the program waits. Nothing is dropped. Never call it on the UI thread.
    pub fn send(&self, output: Content) -> Result<(), Closed> {
        self.0.queue.send(Some(output)).map_err(|_| Closed)
    }
}

impl Session {
    /// `answer` gets what the terminal itself has to send to the program. It is
    /// called on the reading thread.
    pub fn start(engine: Engine, answer: impl Fn(Content) + Send + 'static) -> (Self, Output) {
        let (queue, input) = sync_channel(4);
        let (notify, changed) = async_channel::bounded(1);
        let shared = Arc::new(Shared {
            engine: FairMutex::new(engine),
            dirty: AtomicBool::default(),
            rang: AtomicBool::default(),
            reader: Some(queue.clone()),
        });
        let ended = Arc::<AtomicBool>::default();
        let output = Sender {
            queue,
            ended: ended.clone(),
        };
        let weak = Arc::downgrade(&shared);
        std::thread::Builder::new()
            .name("terminal".into())
            .spawn(move || read(&weak, &input, &ended, &notify, answer))
            .expect("a thread");
        (Self { shared, changed }, Output(Arc::new(output)))
    }

    /// A session without a program and without a thread, for design review.
    /// [`crate::Terminal::show`] draws its output.
    pub fn written(engine: Engine) -> Self {
        let shared = Arc::new(Shared {
            engine: FairMutex::new(engine),
            dirty: AtomicBool::default(),
            rang: AtomicBool::default(),
            reader: None,
        });
        // Nothing else can change it, so there is nothing to wait for.
        let (_, changed) = async_channel::bounded(1);
        Self { shared, changed }
    }

    /// Holds up the reader while `f` runs.
    pub fn with<T>(&self, f: impl FnOnce(&mut Engine) -> T) -> T {
        f(&mut self.shared.engine.lock())
    }

    /// Waits until there is something new to draw or a bell. False when all
    /// output has been read and no more can come.
    pub(crate) async fn changed(&self) -> bool {
        self.changed.recv().await.is_ok()
    }

    /// Call before reading the screen. The next change notifies again.
    pub(crate) fn seen(&self) {
        self.shared.dirty.swap(false, AcqRel);
    }

    pub(crate) fn take_bell(&self) -> bool {
        self.shared.rang.swap(false, AcqRel)
    }

    /// Reads output on this thread. It has no program to answer, and none that
    /// could end what it holds back.
    pub(crate) fn show(&self, output: &[u8]) {
        let mut engine = self.shared.engine.lock();
        engine.advance(output);
        if engine.deadline().is_some() {
            engine.release();
        }
        engine.take_answers();
        self.shared.rang.fetch_or(engine.take_bell(), AcqRel);
    }
}

fn read(
    shared: &Weak<Shared>,
    input: &Receiver<Message>,
    ended: &AtomicBool,
    notify: &async_channel::Sender<()>,
    answer: impl Fn(Content),
) {
    let mark = |flag: &AtomicBool| {
        if !flag.swap(true, AcqRel) {
            // A full channel means that the view is about to look.
            let _ = notify.try_send(());
        }
    };
    // Held output can ask and ring as well, once it is read.
    let work = |session: &Shared, change: &dyn Fn(&mut Engine)| {
        let (answers, rang) = {
            let mut engine = session.engine.lock();
            change(&mut engine);
            (engine.take_answers(), engine.take_bell())
        };
        mark(&session.dirty);
        if rang {
            mark(&session.rang);
        }
        if !answers.is_empty() {
            answer(Content::new(answers));
        }
    };
    // Between two messages only the view keeps the text.
    while let Some(session) = shared.upgrade() {
        let deadline = session.engine.lock().deadline();
        drop(session);
        // Looked at before the queue, or the last output could be missed.
        let last = ended.load(Acquire);
        let next = match deadline.map(|at| at.saturating_duration_since(Instant::now())) {
            // Without waiting, or a program that never pauses is never shown.
            Some(left) if left.is_zero() => Err(RecvTimeoutError::Timeout),
            _ if last => input.try_recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(left) => input.recv_timeout(left),
            None => input.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let bytes = match next {
            Ok(Some(bytes)) => bytes,
            Ok(None) => continue,
            Err(why) => {
                // The rest is shown also when the connection ends first.
                if deadline.is_some()
                    && let Some(session) = shared.upgrade()
                {
                    work(&session, &Engine::release);
                }
                if why == RecvTimeoutError::Disconnected {
                    return;
                }
                continue;
            }
        };
        for part in bytes.bytes().chunks(SLICE) {
            let Some(session) = shared.upgrade() else {
                return;
            };
            work(&session, &|engine| engine.advance(part));
        }
    }
}

/// Named colors of the engine, for `colors`.
pub(crate) use ansi::{Color, NamedColor, Rgb};

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
