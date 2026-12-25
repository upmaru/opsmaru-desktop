//! Draws the visible rows and takes the keyboard and the pointer.
use crate::{
    access,
    colors::{Colors, DARK, LIGHT},
    content::Content,
    engine::{Screen, Session, Shape, Size, Spot, Unit},
    glyphs::{Glyphs, base},
    input::{Composed, Input},
    keys::{self, Key, Scroll},
    paste::Paste,
    question::{self, Choice, Dismiss, Question},
};
use gpui_kit::{component::ActiveTheme, prelude::*, *};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

pub const FONT: &str = "JetBrains Mono";
pub const FONT_SIZE: Pixels = px(13.);
pub const LINE: Pixels = px(18.);
/// Between the text and the focus ring.
const PADDING: Pixels = px(4.);
/// How strongly the last output of an ended shell is drawn.
pub const ENDED: f32 = 0.7;
/// A bell is passed on at most this often.
const BELL: Duration = Duration::from_secs(1);

/// Every state has this context. Only a terminal that takes the keyboard also
/// has the second, so that Tab and Escape work as usual in an ended one.
const CONTEXT: &str = "Terminal";
const TYPING: &str = "Terminal TerminalInput";

gpui_kit::actions!(
    terminal,
    [
        Copy,
        PasteText,
        SelectAll,
        ClearScrollback,
        Leave,
        LeaveBack
    ]
);

/// Adds the terminal's own keys. Kit binds some for the whole window. In the
/// terminal they are input. Call it after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    let here = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("ctrl-tab", Leave, here),
        KeyBinding::new("ctrl-shift-tab", LeaveBack, here),
        KeyBinding::new("cmd-c", Copy, here),
        KeyBinding::new("cmd-v", PasteText, here),
        KeyBinding::new("cmd-a", SelectAll, here),
        KeyBinding::new("cmd-k", ClearScrollback, here),
        KeyBinding::new("escape", Dismiss, Some(question::CONTEXT)),
    ]);
    let context = KeyBindingContextPredicate::parse("Terminal && TerminalInput");
    let context = Rc::new(context.expect("two names"));
    let input: Vec<_> = keys::taken()
        .map(|key| {
            let none = Box::new(NoAction {});
            KeyBinding::load(&key, none, Some(context.clone()), false, None, cx)
                .expect("the keys are written here and tested")
        })
        .collect();
    cx.bind_keys(input);
}

/// Whether the shell takes input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Open,
    /// What is typed meanwhile is dropped.
    Paused,
    /// The last output stays and can be read and copied.
    Ended,
}

/// What the host has to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Send this to the program.
    Input(Content),
    /// Tell the program its size. The first one comes with the first drawing.
    Resized(Size),
    /// The program rang. At most one each second.
    Bell,
}

/// What was drawn last, for the pointer, the input method and assistive
/// technology.
#[derive(Clone, Default)]
pub struct Drawn {
    pub screen: Screen,
    pub bounds: Bounds<Pixels>,
    pub cell: gpui_kit::Size<Pixels>,
    pub scale: f32,
}

pub struct Terminal {
    session: Session,
    focus: FocusHandle,
    name: SharedString,
    state: State,
    size: Option<Size>,
    /// Whether the owner typed or pasted.
    used: bool,
    pub(crate) composed: Option<Composed>,
    /// Asked before pasting, with the focus of the whole question and of the
    /// button that changes nothing.
    question: Option<Question>,
    asking: (FocusHandle, FocusHandle),
    /// Turned the wheel by less than a line.
    turned: Pixels,
    dragging: bool,
    rang: Option<Instant>,
    pub(crate) drawn: Rc<RefCell<Drawn>>,
    glyphs: Rc<RefCell<Glyphs>>,
    _changes: Task<()>,
    _blur: Subscription,
}

impl EventEmitter<Event> for Terminal {}

impl Focusable for Terminal {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Terminal {
    /// `name` is what assistive technology says, such as
    /// "Terminal, web, shell open as root".
    pub fn new(
        session: Session,
        name: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let changes = session.clone();
        let focus = cx.focus_handle().tab_stop(true);
        Self {
            _changes: cx.spawn(async move |this, cx| {
                while changes.changed().await {
                    if this.update(cx, Self::changed).is_err() {
                        break;
                    }
                }
            }),
            // Text that was not accepted belongs to nobody.
            _blur: cx.on_blur(&focus, window, |this, _, cx| this.compose(None, cx)),
            session,
            focus,
            name: name.into(),
            state: State::Open,
            size: None,
            used: false,
            composed: None,
            question: None,
            asking: (cx.focus_handle(), cx.focus_handle().tab_stop(true)),
            turned: Pixels::ZERO,
            dragging: false,
            rang: None,
            drawn: Rc::default(),
            glyphs: Rc::default(),
        }
    }

    /// Changes whether it takes input, and its name for assistive technology.
    pub fn set_state(
        &mut self,
        state: State,
        name: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.name = name.into();
        self.state = state;
        if state != State::Open {
            self.composed = None;
            self.answer(Choice::Close, window, cx);
        }
        cx.notify();
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// Whether the owner typed or pasted into this shell.
    pub fn used(&self) -> bool {
        self.used
    }

    /// Where the cursor was drawn last in the window.
    pub fn caret(&self) -> Option<Bounds<Pixels>> {
        let drawn = self.drawn.borrow();
        let cursor = drawn.screen.cursor?;
        let at = place(drawn.bounds, drawn.cell, cursor.column, cursor.row);
        Some(Bounds::new(at, drawn.cell))
    }

    /// Draws written output of a session without a program.
    pub fn show(&mut self, output: &[u8], cx: &mut Context<Self>) {
        self.session.show(output);
        self.changed(cx);
    }

    /// Whether input goes to the program now.
    fn takes_input(&self) -> bool {
        self.state == State::Open && self.question.is_none()
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let quiet = self.rang.is_none_or(|last| now - last >= BELL);
        if self.session.take_bell() && quiet {
            self.rang = Some(now);
            cx.emit(Event::Bell);
        }
        cx.notify();
    }

    /// Typed or pasted.
    fn send(&mut self, content: Content, cx: &mut Context<Self>) {
        if !self.takes_input() {
            return;
        }
        self.used = true;
        self.session.with(|engine| {
            engine.clear_selection();
            engine.scroll_to_end();
        });
        cx.emit(Event::Input(content));
        cx.notify();
    }

    /// Text from the keyboard layout, or accepted from an input method.
    pub(crate) fn accept(&mut self, text: &str, cx: &mut Context<Self>) {
        self.composed = None;
        if !text.is_empty() {
            self.send(Content::new(text), cx);
        }
        cx.notify();
    }

    pub(crate) fn compose(&mut self, composed: Option<Composed>, cx: &mut Context<Self>) {
        self.composed = composed.filter(|_| self.takes_input());
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.modifiers.platform {
            // GPUI would type the text of Command with Return, Tab or Space
            // when it is held.
            if key.key_char.is_some() {
                cx.stop_propagation();
            }
            return;
        }
        // An input method owns the keyboard while it composes.
        if self.composed.is_some() {
            return cx.stop_propagation();
        }
        let application = self.session.with(|engine| engine.application_cursor());
        match keys::read(key, application) {
            // Keys work as on the rest of the page.
            Key::Send(_) if self.state == State::Ended => return,
            Key::Send(content) => self.send(content, cx),
            Key::Scroll(scroll) => {
                self.session.with(|engine| {
                    let page = engine.size().rows as i32 - 1;
                    match scroll {
                        Scroll::PageUp => engine.scroll(page),
                        Scroll::PageDown => engine.scroll(-page),
                        Scroll::Top => engine.scroll_to_start(),
                        Scroll::Bottom => engine.scroll_to_end(),
                    }
                });
                cx.notify();
            }
            Key::Other => return,
        }
        cx.stop_propagation();
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = self.session.with(|engine| engine.selected()) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.takes_input() {
            return;
        }
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        let one_block = self.session.with(|engine| engine.bracketed_paste());
        let question = match Paste::new(&text) {
            Ok(paste) if paste.is_empty() => return,
            Ok(paste) if one_block || !paste.has_break() => {
                return self.send(paste.content(one_block), cx);
            }
            Ok(paste) => Question::Paste(paste),
            Err(_) => Question::TooLong,
        };
        self.composed = None;
        self.question = Some(question);
        window.focus(&self.asking.1, cx);
        cx.notify();
    }

    fn answer(&mut self, choice: Choice, window: &mut Window, cx: &mut Context<Self>) {
        let Some(question) = self.question.take() else {
            return;
        };
        window.focus(&self.focus, cx);
        if let (Choice::Paste, Question::Paste(paste)) = (choice, question) {
            let one_block = self.session.with(|engine| engine.bracketed_paste());
            self.send(paste.content(one_block), cx);
        }
        cx.notify();
    }

    fn select_all(&mut self, cx: &mut Context<Self>) {
        self.session.with(|engine| engine.select_all());
        cx.notify();
    }

    fn clear_scrollback(&mut self, cx: &mut Context<Self>) {
        self.session.with(|engine| engine.clear_scrollback());
        cx.notify();
    }

    /// The cell at a place in the window, or the closest one.
    fn spot(&self, at: Point<Pixels>) -> Option<Spot> {
        let drawn = self.drawn.borrow();
        let size = self.size?;
        let inside = at - drawn.bounds.origin;
        let x = (inside.x / drawn.cell.width).max(0.);
        let row = (inside.y / drawn.cell.height).max(0.) as usize;
        let column = (x as usize).min(size.columns - 1);
        Some(Spot {
            column,
            row: row.min(size.rows - 1),
            right: x - column as f32 >= 0.5,
        })
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let Some(spot) = self.spot(event.position) else {
            return;
        };
        let unit = match event.click_count {
            2 => Unit::Word,
            3.. => Unit::Line,
            _ => Unit::Character,
        };
        self.session.with(|engine| engine.select(spot, unit));
        self.dragging = true;
        cx.notify();
    }

    fn drag(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(spot) = self.spot(at).filter(|_| self.dragging) else {
            return;
        };
        let bounds = self.drawn.borrow().bounds;
        self.session.with(|engine| {
            // Each movement outside shows one more line.
            if at.y < bounds.top() {
                engine.scroll(1);
            } else if at.y > bounds.bottom() {
                engine.scroll(-1);
            }
            engine.extend(spot);
        });
        cx.notify();
    }

    fn wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let turn = event.delta.pixel_delta(LINE).y;
        // Nothing is left over from another gesture or direction.
        if event.touch_phase == TouchPhase::Started || turn * f32::from(self.turned) < px(0.) {
            self.turned = Pixels::ZERO;
        }
        self.turned += turn;
        let lines = (self.turned / LINE).trunc() as i32;
        self.turned -= LINE * lines as f32;
        if lines == 0 {
            return;
        }
        let (whole, application, rows) = self.session.with(|engine| {
            let whole = engine.alternate_screen();
            if !whole {
                engine.scroll(lines);
            }
            (whole, engine.application_cursor(), engine.size().rows)
        });
        // A program that uses the whole screen has no scrollback.
        if whole && self.takes_input() {
            let arrow = match (application, lines > 0) {
                (true, true) => "\x1bOA",
                (true, false) => "\x1bOB",
                (false, true) => "\x1b[A",
                (false, false) => "\x1b[B",
            };
            let count = (lines.unsigned_abs() as usize).min(rows);
            cx.emit(Event::Input(Content::new(arrow.repeat(count))));
        }
        cx.notify();
    }

    fn resized(&mut self, size: Size, cx: &mut Context<Self>) {
        if self.size != Some(size) {
            self.size = Some(size);
            cx.emit(Event::Resized(size));
        }
    }
}

/// Where a cell starts.
pub fn place(
    bounds: Bounds<Pixels>,
    cell: gpui_kit::Size<Pixels>,
    column: usize,
    row: usize,
) -> Point<Pixels> {
    bounds.origin + point(cell.width * column as f32, cell.height * row as f32)
}

fn terminal_font() -> Font {
    let mut font = font(FONT);
    // Two characters must never become one shape across cells.
    font.features = FontFeatures::disable_ligatures();
    font
}

fn run(len: usize, color: Hsla, underline: Option<UnderlineStyle>) -> TextRun {
    TextRun {
        len,
        font: terminal_font(),
        color,
        background_color: None,
        underline,
        strikethrough: None,
    }
}

pub fn shape(text: String, window: &Window) -> Arc<LineLayout> {
    let run = run(text.len(), Hsla::default(), None);
    window
        .text_system()
        .layout_line(text, FONT_SIZE, &[run], None)
}

/// The size of a cell. Its width is a whole number of the screen's pixels, so
/// that each glyph is rasterized once.
fn cell(window: &Window) -> gpui_kit::Size<Pixels> {
    let text = window.text_system();
    let id = text.resolve_font(&terminal_font());
    let width = text.ch_advance(id, FONT_SIZE).unwrap_or(px(8.));
    let scale = window.scale_factor();
    size((width * scale).round() / scale, LINE)
}

/// How many cells fit. None while the page has no room yet, because a program
/// would redraw for a size that nobody sees.
fn fit(room: gpui_kit::Size<Pixels>, cell: gpui_kit::Size<Pixels>) -> Option<Size> {
    let fits = |room: Pixels, one: Pixels| ((room / one).floor() as usize).min(1000);
    let size = Size {
        columns: fits(room.width, cell.width),
        rows: fits(room.height, cell.height),
    };
    (size.columns >= 2 && size.rows >= 2).then_some(size)
}

struct Prepared {
    quads: Vec<PaintQuad>,
    /// Text being composed, and where it stands.
    composed: Option<(Point<Pixels>, ShapedLine)>,
}

fn prepare(
    drawn: &mut Drawn,
    colors: &Colors,
    composed: Option<&str>,
    active: bool,
    window: &Window,
) -> Prepared {
    let (bounds, size) = (drawn.bounds, drawn.cell);
    let wide = |cells: usize| gpui_kit::size(size.width * cells as f32, size.height);
    let mut quads = vec![];
    for (y, row) in drawn.screen.rows.iter().enumerate() {
        let mut x = 0;
        while x < row.len() {
            // One background for as many cells as share it.
            let color = row[x].bg;
            let end = x + row[x..].iter().take_while(|c| c.bg == color).count();
            if let Some(color) = color {
                let area = Bounds::new(place(bounds, size, x, y), wide(end - x));
                quads.push(fill(area, rgb(color)));
            }
            x = end;
        }
    }
    let Some(cursor) = drawn.screen.cursor else {
        return Prepared {
            quads,
            composed: None,
        };
    };
    let origin = place(bounds, size, cursor.column, cursor.row);
    if let Some(text) = composed.filter(|t| !t.is_empty()) {
        let line = UnderlineStyle {
            thickness: px(1.),
            color: None,
            wavy: false,
        };
        let run = run(text.len(), rgb(colors.foreground).into(), Some(line));
        let line = window
            .text_system()
            .shape_line(text.to_owned().into(), FONT_SIZE, &[run], None);
        return Prepared {
            quads,
            composed: Some((origin, line)),
        };
    }
    let color = rgb(colors.cursor);
    let under = &mut drawn.screen.rows[cursor.row][cursor.column];
    let area = Bounds::new(origin, wide(1 + under.wide as usize));
    quads.push(match cursor.shape {
        _ if !active => outline(area, color, BorderStyle::Solid),
        Shape::Block => {
            under.fg = colors.background;
            fill(area, color)
        }
        Shape::Bar => fill(
            Bounds::new(origin, gpui_kit::size(px(2.), size.height)),
            color,
        ),
        Shape::Line => fill(
            Bounds::new(
                origin + point(px(0.), size.height - px(2.)),
                gpui_kit::size(area.size.width, px(2.)),
            ),
            color,
        ),
    });
    Prepared {
        quads,
        composed: None,
    }
}

impl Terminal {
    fn grid(
        &self,
        colors: Colors,
        active: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (view, session, drawn) = (cx.entity(), self.session.clone(), self.drawn.clone());
        let (focus, glyphs, painted) = (self.focus.clone(), self.glyphs.clone(), drawn.clone());
        let composed = self.composed.as_ref().map(|c| c.text.clone());
        let (takes_input, ended) = (self.takes_input(), self.state == State::Ended);
        let input = view.clone();
        canvas(
            move |bounds, window, cx| {
                let cell = cell(window);
                let size = fit(bounds.size, cell);
                session.seen();
                let mut screen = session.with(|engine| {
                    engine.set_colors(colors);
                    if let Some(size) = size.filter(|size| engine.size() != *size) {
                        engine.resize(size);
                    }
                    engine.screen()
                });
                if ended {
                    screen.cursor = None;
                }
                let mut now = Drawn {
                    screen,
                    bounds,
                    cell,
                    scale: window.scale_factor(),
                };
                let prepared = prepare(&mut now, &colors, composed.as_deref(), active, window);
                *drawn.borrow_mut() = now;
                if let Some(size) = size {
                    view.update(cx, |view, cx| view.resized(size, cx));
                }
                prepared
            },
            move |bounds, prepared, window, cx| {
                if takes_input {
                    window.handle_input(&focus, Input(input.clone()), cx);
                }
                // On the window, because a drag may leave the terminal.
                let drag = input.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() && event.pressed_button == Some(MouseButton::Left) {
                        drag.update(cx, |view, cx| view.drag(event.position, cx));
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase.bubble() && event.button == MouseButton::Left {
                        input.update(cx, |view, _| view.dragging = false);
                    }
                });
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    for quad in prepared.quads {
                        window.paint_quad(quad);
                    }
                    let drawn = painted.borrow();
                    let (cell, base) = (drawn.cell, base(window));
                    let mut glyphs = glyphs.borrow_mut();
                    let rows = &drawn.screen.rows;
                    let mut pass = glyphs.begin(rows.iter().map(Vec::len).sum());
                    for (y, row) in rows.iter().enumerate() {
                        for (x, c) in row.iter().enumerate() {
                            let at = place(bounds, cell, x, y);
                            glyphs.paint(c, at, cell.width, base, &mut pass, window);
                        }
                    }
                    if pass.left > 0 {
                        window.request_animation_frame();
                    }
                    if let Some((origin, line)) = prepared.composed {
                        window.paint_quad(fill(
                            Bounds::new(origin, size(line.width, LINE)),
                            rgb(colors.background),
                        ));
                        let _ = line.paint(origin, LINE, TextAlign::Left, None, window, cx);
                    }
                });
            },
        )
        .size_full()
    }
}

impl Render for Terminal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = if cx.theme().is_dark() { DARK } else { LIGHT };
        let focused = self.focus.is_focused(window);
        let read = self.drawn.clone();
        let ring = focused && window.last_input_was_keyboard();
        let context = if self.state == State::Ended {
            CONTEXT
        } else {
            TYPING
        };
        let grid = self.grid(colors, focused && self.takes_input(), cx);
        let screen = div()
            .id("terminal")
            .debug_selector(|| "terminal".into())
            .size_full()
            .p(PADDING)
            .role(Role::Terminal)
            .aria_label(self.name.clone())
            .aria_description("Press Control-Tab to leave the terminal")
            .key_context(context)
            .track_focus(&self.focus)
            .cursor_text()
            .on_action(cx.listener(|_, _: &Leave, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &LeaveBack, window, cx| window.focus_prev(cx)))
            .on_action(cx.listener(|this, _: &Copy, _, cx| this.copy(cx)))
            .on_action(cx.listener(|this, _: &PasteText, window, cx| this.paste(window, cx)))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| this.select_all(cx)))
            .on_action(cx.listener(|this, _: &ClearScrollback, _, cx| this.clear_scrollback(cx)))
            .on_key_down(cx.listener(|this, event, _, cx| this.key(event, cx)))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_scroll(cx.listener(|this, event, _, cx| this.wheel(event, cx)))
            .when(self.state == State::Ended, |d| d.opacity(ENDED))
            .child(grid)
            .a11y_synthetic_children(move |builder| access::describe(builder, &read.borrow()));
        let question = self.question.as_ref().map(|question| {
            let view = cx.entity();
            let choose = move |choice, window: &mut Window, cx: &mut App| {
                view.update(cx, |view, cx| view.answer(choice, window, cx));
            };
            question.render(&self.asking.0, &self.asking.1, choose, cx)
        });
        div()
            .relative()
            .size_full()
            .bg(rgb(colors.background))
            .child(screen)
            .when(ring, |d| {
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(px(8.))
                        .border_2()
                        .border_color(cx.theme().ring),
                )
            })
            .children(question)
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
