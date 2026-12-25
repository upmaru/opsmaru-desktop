//! Draws the visible rows and takes the keyboard.
use crate::{
    colors::Colors,
    engine::{Screen, Session, Size},
    glyphs::{self, Glyphs, Pass},
    keys::{self, Key, Scroll},
};
use gpui_kit::{
    accesskit::{Node, NodeId, Rect, TextDirection, TextPosition, TextSelection},
    *,
};
use std::{cell::RefCell, ops::Range, rc::Rc, sync::Arc};

pub const CONTEXT: &str = "Terminal";
pub const FONT: &str = "JetBrains Mono";
pub const FONT_SIZE: Pixels = px(13.);
pub const LINE: Pixels = px(18.);

gpui_kit::actions!(terminal, [Copy, Leave, LeaveBack]);

/// Kit binds some keys for the whole window. In the terminal they are input.
pub fn init(cx: &mut App) {
    let here = Some(CONTEXT);
    let mut bindings = vec![
        KeyBinding::new("ctrl-tab", Leave, here),
        KeyBinding::new("ctrl-shift-tab", LeaveBack, here),
        KeyBinding::new("cmd-c", Copy, here),
    ];
    for key in [
        "tab",
        "shift-tab",
        "escape",
        "enter",
        "ctrl-c",
        "ctrl-v",
        "ctrl-a",
        "ctrl-z",
    ] {
        bindings.push(KeyBinding::new(key, NoAction {}, here));
    }
    cx.bind_keys(bindings);
}

/// What was drawn last, for the input method and assistive technology.
#[derive(Clone, Default)]
pub struct Drawn {
    pub screen: Screen,
    pub bounds: Bounds<Pixels>,
    pub cell: gpui_kit::Size<Pixels>,
    pub scale: f32,
}

type Send = Rc<dyn Fn(&[u8])>;

pub struct Terminal {
    session: Session,
    focus: FocusHandle,
    name: SharedString,
    colors: Colors,
    /// Text an input method is still composing, with its selection in UTF-16.
    marked: Option<(String, Range<usize>)>,
    send: Send,
    pub drawn: Rc<RefCell<Drawn>>,
    glyphs: Rc<RefCell<Glyphs>>,
    pub copies: usize,
    pub frames: usize,
    _changes: Task<()>,
}

impl Terminal {
    pub fn new(
        session: Session,
        name: impl Into<SharedString>,
        colors: Colors,
        send: impl Fn(&[u8]) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let changes = session.clone();
        Self {
            session,
            focus: cx.focus_handle().tab_stop(true),
            name: name.into(),
            colors,
            marked: None,
            send: Rc::new(send),
            drawn: Rc::default(),
            glyphs: Rc::default(),
            copies: 0,
            frames: 0,
            _changes: cx.spawn(async move |this, cx| {
                while changes.changed().await {
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            }),
        }
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    pub fn marked(&self) -> Option<&str> {
        self.marked.as_ref().map(|(text, _)| text.as_str())
    }

    fn type_bytes(&mut self, bytes: &[u8], cx: &mut Context<Self>) {
        self.session.engine.lock().scroll_to_end();
        (self.send)(bytes);
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        // An input method owns the keyboard while it composes.
        if self.marked.is_some() {
            return;
        }
        let application = self.session.engine.lock().application_cursor();
        match keys::read(&event.keystroke, application) {
            Key::Send(bytes) => self.type_bytes(&bytes, cx),
            Key::Scroll(scroll) => {
                let mut engine = self.session.engine.lock();
                let page = engine.size().rows as i32 - 1;
                match scroll {
                    Scroll::PageUp => engine.scroll(page),
                    Scroll::PageDown => engine.scroll(-page),
                    Scroll::Top => engine.scroll(i32::MAX / 2),
                    Scroll::Bottom => engine.scroll_to_end(),
                }
                drop(engine);
                cx.notify();
            }
            Key::Other => return,
        }
        cx.stop_propagation();
    }
}

/// Where a cell starts.
fn place(
    bounds: Bounds<Pixels>,
    cell: gpui_kit::Size<Pixels>,
    column: usize,
    row: usize,
) -> Point<Pixels> {
    bounds.origin + point(cell.width * column as f32, cell.height * row as f32)
}

struct Prepared {
    quads: Vec<PaintQuad>,
    marked: Option<(Point<Pixels>, ShapedLine)>,
}

fn terminal_font() -> Font {
    let mut font = font(FONT);
    // Two characters must never become one shape across cells.
    font.features = FontFeatures::disable_ligatures();
    font
}

pub(crate) fn shape(
    text: String,
    color: u32,
    underline: Option<UnderlineStyle>,
    window: &Window,
) -> Arc<LineLayout> {
    let run = TextRun {
        len: text.len(),
        font: terminal_font(),
        color: rgb(color).into(),
        background_color: None,
        underline,
        strikethrough: None,
    };
    window
        .text_system()
        .layout_line(text, FONT_SIZE, &[run], None)
}

fn prepare(
    drawn: &Drawn,
    colors: &Colors,
    marked: Option<&str>,
    focused: bool,
    window: &Window,
) -> Prepared {
    let Drawn {
        screen,
        bounds,
        cell,
        ..
    } = drawn;
    let (bounds, size) = (*bounds, *cell);
    let mut quads = vec![fill(bounds, rgb(colors.background))];
    let mut composed = None;
    for (y, row) in screen.rows.iter().enumerate() {
        let mut x = 0;
        while x < row.len() {
            // One background for as many cells as share it.
            let color = row[x].bg;
            let end = x + row[x..].iter().take_while(|c| c.bg == color).count();
            if let Some(color) = color {
                let area = Bounds::new(
                    place(bounds, size, x, y),
                    gpui_kit::size(size.width * (end - x) as f32, size.height),
                );
                quads.push(fill(area, rgb(color)));
            }
            x = end;
        }
    }
    if let Some((x, y)) = screen.cursor {
        let origin = place(bounds, size, x, y);
        if let Some(text) = marked.filter(|t| !t.is_empty()) {
            let run = TextRun {
                len: text.len(),
                font: terminal_font(),
                color: rgb(colors.foreground).into(),
                background_color: None,
                underline: Some(UnderlineStyle {
                    thickness: px(1.),
                    color: None,
                    wavy: false,
                }),
                strikethrough: None,
            };
            let line =
                window
                    .text_system()
                    .shape_line(text.to_owned().into(), FONT_SIZE, &[run], None);
            composed = Some((origin, line));
        } else if focused {
            quads.push(fill(
                Bounds::new(origin, gpui_kit::size(px(2.), size.height)),
                rgb(colors.cursor),
            ));
        } else {
            quads.push(outline(
                Bounds::new(origin, size),
                rgb(colors.cursor),
                BorderStyle::Solid,
            ));
        }
    }
    Prepared {
        quads,
        marked: composed,
    }
}

/// The visible lines as text runs, and the cursor as an empty selection.
fn describe(builder: &mut A11ySubtreeBuilder, drawn: &Drawn) {
    let Drawn {
        screen,
        bounds,
        cell,
        scale,
    } = drawn;
    let mut caret = None;
    let ids: Vec<NodeId> = (0..screen.rows.len())
        .map(|y| builder.synthetic_node_id(("row", y)))
        .collect();
    for (y, row) in screen.rows.iter().enumerate() {
        let used = row
            .iter()
            .rposition(|c| c.c != ' ' || c.combining.is_some())
            .map_or(0, |i| i + 1);
        // The cursor may stand after the last character.
        let at = screen.cursor.filter(|c| c.1 == y).map(|c| c.0);
        let used = used.max(at.unwrap_or(0));
        let (mut value, mut lengths, mut positions, mut widths, mut words) =
            (String::new(), vec![], vec![], vec![], vec![]);
        let mut in_word = false;
        for (x, c) in row[..used].iter().enumerate() {
            if at == Some(x) {
                caret = Some(TextPosition {
                    node: ids[y],
                    character_index: lengths.len(),
                });
            }
            if c.spacer {
                continue;
            }
            let start = value.len();
            value.push(c.c);
            value.extend(c.combining.iter().flatten());
            if !c.c.is_whitespace() && !in_word && lengths.len() < 256 {
                words.push(lengths.len() as u8);
            }
            in_word = !c.c.is_whitespace();
            lengths.push((value.len() - start) as u8);
            positions.push(f32::from(cell.width) * x as f32 * scale);
            widths.push(f32::from(cell.width) * (1 + c.wide as usize) as f32 * scale);
        }
        if at == Some(used) {
            caret = Some(TextPosition {
                node: ids[y],
                character_index: lengths.len(),
            });
        }
        value.push('\n');
        lengths.push(1);
        positions.push(f32::from(cell.width) * used as f32 * scale);
        widths.push(0.);
        let mut node = Node::new(Role::TextRun);
        let area = Bounds::new(
            place(*bounds, *cell, 0, y),
            gpui_kit::size(bounds.size.width, cell.height),
        );
        let [x0, y0, x1, y1] = [area.left(), area.top(), area.right(), area.bottom()]
            .map(|v| f64::from(f32::from(v) * scale));
        node.set_bounds(Rect { x0, y0, x1, y1 });
        node.set_value(value);
        node.set_character_lengths(lengths);
        node.set_character_positions(positions);
        node.set_character_widths(widths);
        node.set_word_starts(words);
        // Without it a line has no rectangle to outline.
        node.set_text_direction(TextDirection::LeftToRight);
        builder.push_child(ids[y], node);
    }
    if let Some(caret) = caret {
        builder.parent_node().set_text_selection(TextSelection {
            anchor: caret,
            focus: caret,
        });
    }
    builder.parent_node().set_read_only();
}

impl Render for Terminal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.frames += 1;
        let (view, session, drawn) = (cx.entity(), self.session.clone(), self.drawn.clone());
        let (colors, focus) = (self.colors, self.focus.clone());
        let marked = self.marked().map(str::to_owned);
        let focused = self.focus.is_focused(window);
        let (read, painted) = (self.drawn.clone(), self.drawn.clone());
        let glyphs = self.glyphs.clone();
        div()
            .id("terminal")
            .debug_selector(|| "terminal".into())
            .size_full()
            .role(Role::Terminal)
            .aria_label(format!("Terminal, {}, shell open as root", self.name))
            .aria_description("Press Control-Tab to leave the terminal")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &Leave, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &LeaveBack, window, cx| window.focus_prev(cx)))
            .on_action(cx.listener(|this, _: &Copy, _, _| this.copies += 1))
            .on_key_down(cx.listener(|this, event, _, cx| this.key(event, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| window.focus(&this.focus, cx)),
            )
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                let lines = (event.delta.pixel_delta(LINE).y / LINE).round() as i32;
                this.session.engine.lock().scroll(lines);
                cx.notify();
            }))
            .child(
                canvas(
                    move |bounds, window, _| {
                        let id = window.text_system().resolve_font(&terminal_font());
                        let width = window
                            .text_system()
                            .ch_advance(id, FONT_SIZE)
                            .unwrap_or(px(8.));
                        // Whole pixels, so that a glyph is rasterized once.
                        let scale = window.scale_factor();
                        let width = (width * scale).round() / scale;
                        let fits = |room: Pixels, one: Pixels| {
                            ((room / one).floor() as usize).clamp(2, 1000)
                        };
                        let size = Size {
                            columns: fits(bounds.size.width, width),
                            rows: fits(bounds.size.height, LINE),
                        };
                        session.take_dirty();
                        let screen = {
                            let mut engine = session.engine.lock();
                            if engine.size() != size {
                                engine.resize(size);
                            }
                            engine.screen()
                        };
                        let now = Drawn {
                            screen,
                            bounds,
                            cell: gpui_kit::size(width, LINE),
                            scale: window.scale_factor(),
                        };
                        let prepared = prepare(&now, &colors, marked.as_deref(), focused, window);
                        *drawn.borrow_mut() = now;
                        prepared
                    },
                    move |bounds, prepared, window, cx| {
                        window.handle_input(&focus, Input(view), cx);
                        window.with_content_mask(Some(ContentMask { bounds }), |window| {
                            for quad in prepared.quads {
                                window.paint_quad(quad);
                            }
                            let drawn = painted.borrow();
                            let (cell, mut pass) = (drawn.cell, Pass::new());
                            let base = glyphs::base(window);
                            let mut glyphs = glyphs.borrow_mut();
                            for (y, row) in drawn.screen.rows.iter().enumerate() {
                                for (x, c) in row.iter().enumerate() {
                                    let at = place(bounds, cell, x, y);
                                    glyphs.paint(c, at, cell.width, base, &mut pass, window);
                                }
                            }
                            if pass.left > 0 {
                                window.request_animation_frame();
                            }
                            if let Some((origin, line)) = prepared.marked {
                                window.paint_quad(fill(
                                    Bounds::new(origin, gpui_kit::size(line.width, LINE)),
                                    rgb(colors.background),
                                ));
                                let _ = line.paint(origin, LINE, TextAlign::Left, None, window, cx);
                            }
                        });
                    },
                )
                .size_full(),
            )
            .a11y_synthetic_children(move |builder| describe(builder, &read.borrow()))
    }
}

/// GPUI's own handler offers accents when a key is held. Here it repeats.
struct Input(Entity<Terminal>);

impl InputHandler for Input {
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        cx: &mut App,
    ) -> Option<UTF16Selection> {
        let range = self
            .0
            .read(cx)
            .marked
            .as_ref()
            .map_or(0..0, |m| m.1.clone());
        Some(UTF16Selection {
            range,
            reversed: false,
        })
    }

    fn marked_text_range(&mut self, _: &mut Window, cx: &mut App) -> Option<Range<usize>> {
        self.0
            .read(cx)
            .marked()
            .map(|t| 0..t.encode_utf16().count())
    }

    /// Only text being composed. What the program shows is not offered.
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        cx: &mut App,
    ) -> Option<String> {
        let units: Vec<u16> = self.0.read(cx).marked()?.encode_utf16().collect();
        String::from_utf16(units.get(range)?).ok()
    }

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut App,
    ) {
        self.0.update(cx, |view, cx| {
            view.marked = None;
            view.type_bytes(text.as_bytes(), cx);
        });
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut App,
    ) {
        self.0.update(cx, |view, cx| {
            let end = text.encode_utf16().count();
            view.marked =
                (!text.is_empty()).then(|| (text.to_owned(), selected.unwrap_or(end..end)));
            cx.notify();
        });
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |view, cx| {
            view.marked = None;
            cx.notify();
        });
    }

    /// Paste has its own rules, so it never arrives as typed text.
    fn paste(&mut self, _: ClipboardItem, _: &mut Window, _: &mut App) {}

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Bounds<Pixels>> {
        let view = self.0.read(cx);
        let drawn = view.drawn.borrow();
        let (x, y) = drawn.screen.cursor?;
        let mut origin = place(drawn.bounds, drawn.cell, x, y);
        if let Some(text) = view.marked() {
            let units: Vec<u16> = text.encode_utf16().take(range.start).collect();
            let before = String::from_utf16_lossy(&units);
            origin.x += shape(before, 0, None, window).width;
        }
        Some(Bounds::new(origin, drawn.cell))
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<usize> {
        None
    }

    fn apple_press_and_hold_enabled(&mut self) -> bool {
        false
    }
}
