//! The engine, its fixed answers and a copy of the screen to draw.
use crate::{
    colors::Colors,
    guard::{Guard, Strings},
};
use alacritty_terminal::{
    Term,
    event::{Event, EventListener},
    grid::{Dimensions, Scroll},
    sync::FairMutex,
    term::{Config, Osc52, TermMode, cell::Flags},
    vte::ansi::{self, CursorShape, Processor, Timeout as _},
};
use std::{
    fmt,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel},
    },
    time::Instant,
};

pub const SCROLLBACK: usize = 5_000;
/// Answers waiting to be sent. A program that only asks loses the rest.
const MAX_ANSWERS: usize = 64 * 1024;
/// Bytes read under one lock, so that the window never waits long.
const SLICE: usize = 16 * 1024;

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

#[derive(Default)]
struct Outbox {
    answers: Vec<u8>,
    bells: usize,
    /// Events that would need an answer or an action the app does not give.
    refused: usize,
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
                out.bells += 1;
                return;
            }
            Event::MouseCursorDirty | Event::CursorBlinkingChange | Event::Wakeup => return,
            Event::Title(_)
            | Event::ResetTitle
            | Event::ClipboardStore(..)
            | Event::ClipboardLoad(..)
            | Event::TextAreaSizeRequest(_)
            | Event::Exit
            | Event::ChildExit(_) => {
                out.refused += 1;
                return;
            }
        };
        if out.answers.len() + answer.len() <= MAX_ANSWERS {
            out.answers.extend_from_slice(answer.as_bytes());
        }
    }
}

/// One cell as it is drawn.
#[derive(Clone, PartialEq, Debug)]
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

/// The visible rows.
#[derive(Clone, Default)]
pub struct Screen {
    pub rows: Vec<Vec<Cell>>,
    /// Column and row, if the cursor is on screen and shown.
    pub cursor: Option<(usize, usize)>,
    pub scrolled: usize,
}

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

pub struct Engine {
    term: Term<Listener>,
    processor: Processor,
    strings: Strings,
    outbox: Listener,
}

impl fmt::Debug for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Engine(..)")
    }
}

impl Engine {
    pub fn new(size: Size, colors: Colors) -> Self {
        let outbox = Listener::default();
        outbox.0.lock().unwrap().colors = colors;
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
        }
    }

    pub fn advance(&mut self, bytes: &[u8]) {
        let (processor, mut guard) = (&mut self.processor, Guard(&mut self.term));
        self.strings
            .pass(bytes, |part| processor.advance(&mut guard, part));
    }

    /// When a program that holds back its drawing has to be shown anyway.
    fn deadline(&self) -> Option<Instant> {
        let sync = self.processor.sync_timeout();
        sync.pending_timeout().then(|| sync.sync_timeout())?
    }

    fn release(&mut self) {
        self.processor.stop_sync(&mut Guard(&mut self.term));
    }

    pub fn resize(&mut self, size: Size) {
        self.term.resize(size);
    }

    pub fn size(&self) -> Size {
        Size {
            columns: self.term.columns(),
            rows: self.term.screen_lines(),
        }
    }

    pub fn set_colors(&mut self, colors: Colors) {
        self.outbox.0.lock().unwrap().colors = colors;
    }

    pub fn scroll(&mut self, lines: i32) {
        self.term.scroll_display(Scroll::Delta(lines));
    }

    pub fn scroll_to_end(&mut self) {
        self.term.scroll_display(Scroll::Bottom);
    }

    pub fn application_cursor(&self) -> bool {
        self.term.mode().contains(TermMode::APP_CURSOR)
    }

    pub fn history(&self) -> usize {
        self.term.grid().history_size()
    }

    pub fn take_answers(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.outbox.0.lock().unwrap().answers)
    }

    pub fn bells(&self) -> usize {
        self.outbox.0.lock().unwrap().bells
    }

    pub fn refused(&self) -> usize {
        self.outbox.0.lock().unwrap().refused
    }

    pub fn screen(&self) -> Screen {
        let colors = self.outbox.0.lock().unwrap().colors;
        let content = self.term.renderable_content();
        let size = self.size();
        let mut rows = vec![Vec::with_capacity(size.columns); size.rows];
        for cell in content.display_iter {
            let row = (cell.point.line.0 + content.display_offset as i32) as usize;
            let flags = cell.flags;
            let mut fg = colors.resolve(cell.fg, flags, content.colors);
            let mut bg = colors.resolve(cell.bg, Flags::empty(), content.colors);
            if flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut fg, &mut bg);
            }
            if flags.contains(Flags::HIDDEN) {
                fg = bg;
            }
            let c = if cell.c.is_control() { ' ' } else { cell.c };
            rows[row].push(Cell {
                c,
                combining: cell.zerowidth().filter(|z| !z.is_empty()).map(Into::into),
                fg,
                bg: (bg != colors.background).then_some(bg),
                wide: flags.contains(Flags::WIDE_CHAR),
                spacer: flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER),
                underline: flags.intersects(Flags::ALL_UNDERLINES),
                strikeout: flags.contains(Flags::STRIKEOUT),
            });
        }
        let cursor = content.cursor;
        let row = cursor.point.line.0 + content.display_offset as i32;
        let shown = cursor.shape != CursorShape::Hidden && (0..size.rows as i32).contains(&row);
        Screen {
            rows,
            cursor: shown.then_some((cursor.point.column.0, row as usize)),
            scrolled: content.display_offset,
        }
    }
}

/// An engine that reads on its own thread.
#[derive(Clone)]
pub struct Session {
    pub engine: Arc<FairMutex<Engine>>,
    dirty: Arc<AtomicBool>,
    changed: async_channel::Receiver<()>,
}

/// Takes output. It waits when the engine is behind, so a connection stops
/// reading and the program waits. Nothing is dropped.
pub type Output = SyncSender<Vec<u8>>;

impl Session {
    /// `answer` gets what the terminal itself has to send to the program.
    pub fn start(engine: Engine, answer: impl Fn(Vec<u8>) + Send + 'static) -> (Self, Output) {
        let (output, input) = sync_channel(4);
        let (notify, changed) = async_channel::bounded(1);
        let session = Self {
            engine: Arc::new(FairMutex::new(engine)),
            dirty: Arc::default(),
            changed,
        };
        let (engine, dirty) = (session.engine.clone(), session.dirty.clone());
        std::thread::Builder::new()
            .name("terminal".into())
            .spawn(move || read(&engine, &dirty, &input, &notify, answer))
            .expect("a thread");
        (session, output)
    }

    /// Waits until there is something new to draw. False when it has ended.
    pub async fn changed(&self) -> bool {
        self.changed.recv().await.is_ok()
    }

    /// Whether anything changed since the last call. The next change notifies.
    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::AcqRel)
    }
}

fn read(
    engine: &FairMutex<Engine>,
    dirty: &AtomicBool,
    input: &Receiver<Vec<u8>>,
    notify: &async_channel::Sender<()>,
    answer: impl Fn(Vec<u8>),
) {
    let mark = || {
        if !dirty.swap(true, Ordering::AcqRel) {
            let _ = notify.try_send(());
        }
    };
    loop {
        let deadline = engine.lock().deadline();
        let bytes = match deadline {
            Some(at) => match input.recv_timeout(at.saturating_duration_since(Instant::now())) {
                Ok(bytes) => bytes,
                Err(RecvTimeoutError::Timeout) => {
                    engine.lock().release();
                    mark();
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            },
            None => match input.recv() {
                Ok(bytes) => bytes,
                Err(_) => return,
            },
        };
        for part in bytes.chunks(SLICE) {
            let answers = {
                let mut engine = engine.lock();
                engine.advance(part);
                engine.take_answers()
            };
            mark();
            if !answers.is_empty() {
                answer(answers);
            }
        }
    }
}

/// Named colors of the engine, for `colors`.
pub(crate) use ansi::{Color, NamedColor, Rgb};
