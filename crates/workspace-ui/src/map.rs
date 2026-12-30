//! A map that the owner can drag and zoom, with cards and the lines between
//! them. A page creates it, gives it the [`Facts`] it has and listens for
//! [`MapEvent`]. It works only while it is drawn: new facts wait until then,
//! and nothing on it moves by itself.
mod agents;
mod camera;
mod canvas;
mod graph;
mod layout;
mod page;

use crate::{
    icons,
    theme::{self, Material, Palette, palette},
};
use camera::{Camera, MARGIN, STEP};
use canvas::{Curve, Lane};
use gpui_kit::{
    AccessibleAction, AnyElement, App, BorderStyle, Bounds, BoxShadow, Context, Div, Edges, Entity,
    EventEmitter, FocusHandle, Focusable, FontWeight, HitboxBehavior, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels, Point, Render,
    Rgba, Role, ScrollDelta, ScrollEvent, Size, Subscription, Window, accesskit, canvas as drawing,
    component::{FocusableExt, Icon, Theme, button::Button},
    container_query, div, point,
    prelude::*,
    px, rgb, rgba, size,
};
use graph::{Graph, Item, Line, Place};
use layout::{CARD, Layout, card};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

pub use agents::{Facts, Found, FoundAgent};
pub use graph::ItemId;
pub(crate) use page::MapPage;

/// What floats over the map keeps this distance from the edges, as in the
/// approved design.
const EDGE: Pixels = px(20.);
const EDGE_BOTTOM: Pixels = px(18.);
const PILL: Pixels = px(34.);
/// Below the page's title bar.
const LEGEND_TOP: Pixels = px(12.);
const NOTE_GAP: Pixels = px(8.);
const FACTS: Pixels = px(330.);
/// Until the open card has been measured.
const FACTS_HEIGHT: Pixels = px(168.);
/// `radius-xl`: what floats.
const FLOATING_RADIUS: f32 = 18.;
const CARD_CORNER: f32 = 14.;
/// The pointer may move this far during a click.
const CLICK: f64 = 4.;
/// How far the focus ring reaches beyond its card.
const RING: Pixels = px(5.);
/// One press of Shift and an arrow.
const PAN: Pixels = px(80.);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapEvent {
    /// The owner wants to see this item on its own page. An agent inside an
    /// instance is there too, and [`ItemId::More`] is a project.
    Open(ItemId),
}

struct Drag {
    from: Point<Pixels>,
    pan: Point<Pixels>,
    /// Far enough that it is not a click.
    moved: bool,
}

/// What happened last, for the live region of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum News {
    /// The owner moved or closed a card. A screen reader reads the item it is
    /// on, so nothing else speaks.
    Nothing,
    /// The words about the whole map are new.
    Note,
    /// The owner opened a card, or the facts of the open one changed.
    Card,
}

/// A line, with its ends as they are on the map.
struct Wire {
    from: Point<Pixels>,
    to: Point<Pixels>,
    lane: Option<Lane>,
    line: Line,
    /// The items it belongs to. A line to a frame belongs to every member.
    ends: Vec<usize>,
}

pub struct Map {
    facts: Option<Facts>,
    agent_route: crate::access::Route,
    graph: Rc<Graph>,
    layout: Layout,
    /// The middle of each item of the graph.
    places: Vec<Point<Pixels>>,
    wires: Vec<Wire>,
    camera: Camera,
    /// The owner moved or zoomed the map, so it no longer follows the window.
    moved: bool,
    /// Fit the map when it is drawn. Not after every change, because then the
    /// items would move.
    fit_due: bool,
    /// Bring the cursor into view when the map is drawn, after fitting it.
    show_due: bool,
    /// The item at the cursor went away, so the cursor is at another one, which
    /// may be out of view. It comes into view as soon as the focus ring shows.
    /// Not once the owner has moved, zoomed or fitted the map since.
    strayed: bool,
    size: Size<Pixels>,
    header: Pixels,
    focus: FocusHandle,
    controls: [FocusHandle; 3],
    open: FocusHandle,
    /// Where the keyboard is.
    cursor: ItemId,
    selected: Option<ItemId>,
    news: News,
    drag: Option<Drag>,
    /// Where the map is in the window, as last drawn.
    origin: Rc<Cell<Point<Pixels>>>,
    /// The size of the open card, as last drawn.
    facts_size: Size<Pixels>,
    /// The card of the selected item was opened and may cover the item. Not
    /// once the owner has moved the map since.
    reveal_due: bool,
    _focused: Subscription,
    #[cfg(test)]
    settled: usize,
}

impl EventEmitter<MapEvent> for Map {}

impl Focusable for Map {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Map {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle().tab_stop(true);
        let focused = cx.on_focus(&focus, window, |map, window, cx| {
            // Tab came here, so show where the keyboard is.
            if window.last_input_was_keyboard() {
                map.show_cursor();
                cx.notify();
            }
        });
        Self {
            facts: None,
            agent_route: Default::default(),
            graph: Rc::default(),
            layout: Layout::default(),
            places: vec![],
            wires: vec![],
            camera: Camera::default(),
            moved: false,
            fit_due: true,
            show_due: false,
            strayed: false,
            size: Size::default(),
            header: px(0.),
            focus,
            controls: [(); 3].map(|()| cx.focus_handle().tab_stop(true)),
            open: cx.focus_handle().tab_stop(true),
            cursor: ItemId::Host,
            selected: None,
            news: News::Nothing,
            drag: None,
            origin: Rc::default(),
            facts_size: size(FACTS, FACTS_HEIGHT),
            reveal_due: false,
            _focused: focused,
            #[cfg(test)]
            settled: 0,
        }
    }

    /// The page's title and tools lie over this much of the top.
    pub fn below(mut self, header: Pixels) -> Self {
        self.header = header;
        self
    }

    /// Show these facts from the next frame on. What was there stays where it
    /// is.
    pub fn receive(&mut self, facts: Facts, cx: &mut Context<Self>) {
        self.facts = Some(facts);
        cx.notify();
    }

    /// Arrange everything anew and show all of it. For when the owner comes
    /// back to the map, because items keep their places while it is open.
    pub fn tidy(&mut self, cx: &mut Context<Self>) {
        // Facts that still wait would be added below the older ones.
        self.settle();
        self.layout = Layout::default();
        self.moved = false;
        self.drag = None;
        self.selected = None;
        self.news = News::Note;
        self.place();
        self.fit_due = true;
        cx.notify();
    }

    /// Everything on the map that can have the focus now.
    fn focus_handles(&self) -> Vec<FocusHandle> {
        let open = self.selected.is_some().then_some(&self.open);
        let all = [&self.focus].into_iter().chain(&self.controls).chain(open);
        all.cloned().collect()
    }

    /// The item whose card is open.
    pub fn selected(&self) -> Option<&ItemId> {
        self.selected.as_ref()
    }

    /// Open the card of an item and bring the item into view, or close it.
    pub fn select(&mut self, id: Option<ItemId>, cx: &mut Context<Self>) {
        self.settle();
        self.selected = id.filter(|id| self.index(id).is_some());
        self.news = News::Nothing;
        if let Some(id) = self.selected.clone() {
            self.news = News::Card;
            self.cursor = id;
            self.show_cursor();
        }
        cx.notify();
    }

    /// Show the newest facts. This is the only place that builds the graph.
    fn settle(&mut self) {
        let Some(facts) = self.facts.take() else {
            return;
        };
        #[cfg(test)]
        {
            self.settled += 1;
        }
        let graph = facts.graph_for(&self.agent_route);
        if graph == *self.graph {
            return;
        }
        let parent = self.index(&self.cursor).and_then(|i| {
            let item = &self.graph.items[i];
            match &item.place {
                Place::Member(of) | Place::Inside(of) => Some(of.clone()),
                _ => None,
            }
        });
        let agents = |graph: &Graph| graph.items.iter().any(|i| i.place == Place::Source);
        let first_agents = agents(&graph) && !agents(&self.graph);
        let words = self.words();
        let note = graph.note != self.graph.note;
        self.graph = Rc::new(graph);
        if self.place() {
            self.moved = false;
            self.fit_due = true;
        }
        // The column of agents would start out of view.
        self.fit_due |= first_agents && !self.moved;
        if self.index(&self.cursor).is_none() {
            let parent = parent.filter(|id| self.index(id).is_some());
            self.cursor = parent.unwrap_or(ItemId::Host);
            self.strayed = true;
        }
        if let Some(id) = &self.selected
            && self.index(id).is_none()
        {
            self.selected = None;
        }
        // What is new for the whole map comes before the open card.
        let open = self.words();
        if note && self.graph.note.is_some() {
            self.news = News::Note;
        } else if open.is_some() && open != words {
            self.news = News::Card;
        } else if note || (open.is_none() && self.news == News::Card) {
            self.news = News::Nothing;
        }
    }

    /// True if the instances were all placed anew.
    fn place(&mut self) -> bool {
        let anew = self.layout.arrange(&self.graph);
        let places = self.graph.items.iter();
        self.places = places
            .map(|item| self.layout.center(&item.id).unwrap_or_default())
            .collect();
        self.wires = self.connect();
        anew
    }

    fn connect(&self) -> Vec<Wire> {
        let index: HashMap<_, _> = self
            .graph
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| (&item.id, i))
            .collect();
        let half = point(CARD.width / 2., px(0.));
        let mut wires = vec![];
        let mut frames: Vec<Option<usize>> = vec![None; self.layout.blocks().len()];
        for link in &self.graph.links {
            let (Some(&from), Some(&to)) = (index.get(&link.from), index.get(&link.to)) else {
                continue;
            };
            let (start, end) = (self.places[from] + half, self.places[to] - half);
            let block = |i: usize| {
                let blocks = self.layout.blocks().iter().enumerate();
                blocks
                    .filter(|(_, block)| block.framed)
                    .find(|(_, block)| block.bounds().contains(&self.places[i]))
            };
            let mut wire = Wire {
                from: start,
                to: end,
                lane: None,
                line: link.line,
                ends: vec![from, to],
            };
            match &self.graph.items[to].place {
                Place::Member(_) => {
                    if let Some((at, block)) = block(to) {
                        // One line goes to the whole frame. A card in it shows
                        // its own state.
                        if let Some(shared) = frames[at] {
                            let shared: &mut Wire = &mut wires[shared];
                            shared.ends.push(to);
                            continue;
                        }
                        frames[at] = Some(wires.len());
                        wire.to = block.bounds().left_center();
                        if !matches!(wire.line, Line::LastKnown) {
                            wire.line = Line::Contains;
                        }
                    }
                }
                Place::Inside(_) => {
                    if let Some((_, block)) = block(from) {
                        let gap = px(16.);
                        let edge = block.bounds().right();
                        if start.x + gap < edge {
                            wire.lane = Some(Lane {
                                y: block.lane(self.places[from]),
                                from: start.x + gap,
                                to: edge,
                            });
                        }
                    }
                }
                _ => {}
            }
            wires.push(wire);
        }
        wires
    }

    fn index(&self, id: &ItemId) -> Option<usize> {
        self.graph.items.iter().position(|item| item.id == *id)
    }

    fn item(&self, id: &ItemId) -> Option<&Item> {
        self.graph.items.iter().find(|item| item.id == *id)
    }

    /// The open card in words.
    fn words(&self) -> Option<String> {
        let item = self.item(self.selected.as_ref()?)?;
        Some(format!(
            "{}. {}. {}",
            item.name, item.badge.text, item.detail
        ))
    }

    // The view

    /// The part that no control covers.
    fn clear(&self) -> Bounds<Pixels> {
        let mut top = self.header + LEGEND_TOP + PILL;
        if self.graph.note.is_some() && !self.graph.links.is_empty() {
            top += NOTE_GAP + PILL;
        }
        let covered = Edges {
            top,
            bottom: EDGE_BOTTOM + PILL,
            ..Edges::default()
        };
        camera::inside(self.size, covered)
    }

    fn fit_view(&mut self) {
        self.fit_due = false;
        self.camera = Camera::fit(self.layout.bounds(), self.clear());
    }

    fn show_cursor(&mut self) {
        self.strayed = false;
        if self.fit_due {
            self.show_due = true;
            return;
        }
        let Some(place) = self.index(&self.cursor).map(|i| self.places[i]) else {
            return;
        };
        let cover = self.selected.as_ref().map(|_| {
            let corner = point(
                self.size.width - EDGE_BOTTOM,
                self.size.height - EDGE_BOTTOM,
            );
            let facts = self.facts_size;
            Bounds::new(corner - point(facts.width, facts.height), facts)
        });
        self.reveal_due = cover.is_some();
        let before = self.camera;
        // The bottom row of controls is only on the left, so items may stand
        // beside it, as before anything was moved.
        self.camera.reveal(place, self.clear(), cover);
        self.moved |= self.camera != before;
    }

    fn zoom_to(&mut self, zoom: f32, fixed: Point<Pixels>, cx: &mut Context<Self>) {
        self.camera.zoom_to(zoom, fixed);
        self.keep_in_view(cx);
    }

    fn zoom_by(&mut self, factor: f32, cx: &mut Context<Self>) {
        let middle = point(self.size.width / 2., self.size.height / 2.);
        self.zoom_to(self.camera.zoom * factor, middle, cx);
    }

    fn pan_by(&mut self, by: Point<Pixels>, cx: &mut Context<Self>) {
        self.camera.pan += by;
        self.keep_in_view(cx);
    }

    fn keep_in_view(&mut self, cx: &mut Context<Self>) {
        self.camera.keep(self.layout.bounds(), self.size);
        self.moved = true;
        self.reveal_due = false;
        self.strayed = false;
        cx.notify();
    }

    fn fit(&mut self, cx: &mut Context<Self>) {
        self.moved = false;
        self.strayed = false;
        self.fit_view();
        cx.notify();
    }

    // The pointer

    fn press(&mut self, event: &MouseDownEvent, _: &mut Window, _: &mut Context<Self>) {
        self.drag = Some(Drag {
            from: event.position,
            pan: self.camera.pan,
            moved: false,
        });
    }

    fn drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(drag) = &mut self.drag else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            // The button was released where this window could not see it.
            self.drag = None;
            cx.notify();
            return;
        }
        let by = event.position - drag.from;
        drag.moved |= by.magnitude() > CLICK;
        if drag.moved {
            self.camera.pan = drag.pan + by;
            self.keep_in_view(cx);
        }
    }

    fn release(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        cx.notify();
        if drag.moved {
            return;
        }
        let at = event.position - self.origin.get();
        let hit = |center: &Point<Pixels>| self.camera.bounds(card(*center)).contains(&at);
        let hit = self.places.iter().position(hit);
        self.select(hit.map(|i| self.graph.items[i].id.clone()), cx);
    }

    fn scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let fixed = event.position - self.origin.get();
        // A trackpad moves the map. A wheel, which can only turn, zooms it.
        let zooms = event.modifiers.secondary(cx);
        let factor = match event.delta {
            ScrollDelta::Pixels(by) if zooms => (by.y.as_f32() / 300.).exp(),
            ScrollDelta::Pixels(by) => return self.pan_by(by, cx),
            ScrollDelta::Lines(by) => STEP.powf(by.y / 3.),
        };
        self.zoom_to(self.camera.zoom * factor, fixed, cx);
    }

    fn pinch(&mut self, event: &PinchEvent, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let fixed = event.position - self.origin.get();
        self.zoom_to(self.camera.zoom * (1. + event.delta), fixed, cx);
    }

    // The keyboard

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (key, modifiers) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
        if modifiers.alt || (modifiers.control && !modifiers.secondary(cx)) {
            return;
        }
        let on_map = self.focus.is_focused(window);
        let plain = !modifiers.modified();
        // A key that is held must not open the item it has just selected.
        if event.is_held && matches!(key, "enter" | "space") {
            return cx.stop_propagation();
        }
        let by = match key {
            "left" => point(-1., 0.),
            "right" => point(1., 0.),
            "up" => point(0., -1.),
            "down" => point(0., 1.),
            _ => Point::default(),
        };
        match key {
            "+" | "=" => self.zoom_by(STEP, cx),
            "-" => self.zoom_by(1. / STEP, cx),
            "0" => self.fit(cx),
            "escape" if plain && self.selected.is_some() => {
                self.select(None, cx);
                // The button that may have had the focus is gone.
                window.focus(&self.focus, cx);
            }
            "left" | "right" | "up" | "down" if on_map && modifiers.shift => {
                self.pan_by(point(PAN * -by.x, PAN * -by.y), cx);
            }
            "left" | "right" | "up" | "down" if on_map && plain => {
                let next = self.beside(by);
                self.go_to(next, cx);
            }
            "home" if on_map && plain => self.go_to(Some(0), cx),
            "end" if on_map && plain => self.go_to(self.places.len().checked_sub(1), cx),
            "enter" if on_map && plain && self.selected.as_ref() == Some(&self.cursor) => {
                self.act(cx);
            }
            "enter" if on_map && plain => self.select(Some(self.cursor.clone()), cx),
            "space" if on_map && plain => {
                let open = self.selected.as_ref() == Some(&self.cursor);
                self.select((!open).then(|| self.cursor.clone()), cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Without an item further on, the cursor stays and comes into view, in
    /// case the owner had moved the map away from it.
    fn go_to(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        if let Some(item) = index.and_then(|i| self.graph.items.get(i)) {
            self.cursor = item.id.clone();
            // An open card follows, so that the facts can be read in one go.
            if self.selected.is_some() {
                self.selected = Some(self.cursor.clone());
            }
            self.news = News::Nothing;
        }
        self.show_cursor();
        cx.notify();
    }

    /// The nearest item in this direction. Up and down stay in the column
    /// while they can. Left and right follow a line if no card is beside.
    fn beside(&self, by: Point<f32>) -> Option<usize> {
        let from = self.index(&self.cursor)?;
        let here = self.places[from];
        let steps = self.places.iter().enumerate().filter_map(|(i, place)| {
            let step = (*place - here).map(|length| length.as_f32());
            let along = step.x * by.x + step.y * by.y;
            let aside = (step.x * by.y).abs() + (step.y * by.x).abs();
            (along > 1.).then_some((i, along, aside))
        });
        let steps: Vec<_> = steps.collect();
        let least = |cost: &dyn Fn(f32, f32) -> f32, near: &dyn Fn(usize, f32) -> bool| {
            let near = steps.iter().filter(|(i, _, aside)| near(*i, *aside));
            near.min_by(|a, b| cost(a.1, a.2).total_cmp(&cost(b.1, b.2)))
                .map(|(i, ..)| *i)
        };
        if by.x == 0. {
            let half = CARD.width.as_f32() / 2.;
            let column = |i: usize| std::mem::discriminant(&self.graph.items[i].place);
            return least(&|along, _| along, &|_, aside| aside < half).or_else(|| {
                // Such as from a wide frame to a narrow one below it.
                least(&|along, aside| along + aside * 2., &|i, _| {
                    column(i) == column(from)
                })
            });
        }
        let half = CARD.height.as_f32() / 2.;
        let id = &self.graph.items[from].id;
        let linked: HashSet<_> = self
            .graph
            .links
            .iter()
            .filter_map(|link| match id {
                id if link.from == *id => Some(&link.to),
                id if link.to == *id => Some(&link.from),
                _ => None,
            })
            .collect();
        let joined = |i: usize| linked.contains(&self.graph.items[i].id);
        // In a frame, the card beside comes before the project far left.
        let framed = self.layout.block(id).filter(|block| block.framed);
        let framed = framed.map(|block| block.bounds());
        let in_frame = |i: usize| framed.is_some_and(|frame| frame.contains(&self.places[i]));
        least(&|along, _| along, &|i, aside| aside < half && in_frame(i))
            .or_else(|| least(&|along, aside| aside * 2. + along, &|i, _| joined(i)))
            .or_else(|| least(&|along, aside| along + aside * 2., &|_, _| true))
    }

    /// The button of the open card.
    fn act(&mut self, cx: &mut Context<Self>) {
        let item = self.selected.as_ref().and_then(|id| self.item(id));
        if let Some(item) = item.filter(|item| item.action.is_some()) {
            cx.emit(MapEvent::Open(item.id.clone()));
        }
    }

    // Drawing

    fn draw(
        &mut self,
        view: Size<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let resized = self.size != view;
        self.size = view;
        if self.fit_due || (resized && !self.moved) {
            self.fit_view();
        }
        self.show_due |= self.strayed && self.shows_ring(window);
        if std::mem::take(&mut self.show_due) {
            self.show_cursor();
        }
        let p = palette(cx);
        let window_a11y = window.is_a11y_active();
        let seen = Bounds::new(Point::default(), view);
        let mut items = vec![];
        for i in 0..self.places.len() {
            let place = self.camera.bounds(card(self.places[i]));
            let visible = place.dilate(px(8.)).intersects(&seen);
            // Off the screen only a screen reader needs it.
            if visible || window_a11y {
                items.push(self.card(i, place, visible, window, cx));
            }
        }
        let legend = self.legend(p);
        let notes = self.graph.note.clone().map(|note| {
            let top = self.header + LEGEND_TOP;
            let below = legend.is_some() as u8 as f32;
            pill(p)
                .id("map-note")
                .debug_selector(|| "map-note".into())
                .role(Role::Label)
                .aria_label(note.text.clone())
                .absolute()
                .left(EDGE)
                .top(top + (PILL + NOTE_GAP) * below)
                .max_w(view.width - EDGE * 2.)
                .px_4()
                .gap(px(6.))
                .child(
                    Icon::new(note.icon)
                        .size(px(16.))
                        .flex_shrink_0()
                        .text_color(rgb(note.tone.text(p))),
                )
                .child(div().truncate().child(note.text))
        });
        let facts = self.facts_card(window, cx);
        let zoom = self.zoom_controls(window, cx);
        div()
            .relative()
            .size_full()
            .child(self.drawing(seen, p, window, cx))
            .children(items)
            .child(self.connections())
            .children(legend)
            .children(notes)
            .children(facts)
            .child(zoom)
    }

    /// Whether the card at the cursor has the focus ring.
    fn shows_ring(&self, window: &Window) -> bool {
        self.focus.is_focused(window) && window.last_input_was_keyboard()
    }

    /// The dots, frames and lines. It also follows the pointer, which may
    /// leave the map while it drags.
    fn drawing(
        &self,
        seen: Bounds<Pixels>,
        p: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let camera = self.camera;
        // An arrow has almost the color of the focus ring, so it ends before it.
        let ring = self.index(&self.cursor).filter(|_| self.shows_ring(window));
        let ring = ring.map(|i| self.places[i] - point(CARD.width / 2., px(0.)));
        let before = |to| match ring == Some(to) {
            true => camera.at(to) - point(RING + px(2.), px(0.)),
            false => camera.at(to),
        };
        let selected = self.selected.as_ref().and_then(|id| self.index(id));
        let solid = cx.try_global::<Material>() == Some(&Material::Contrast);
        let curves = self.wires.iter().map(|wire| Curve {
            from: camera.at(wire.from),
            to: before(wire.to),
            lane: wire.lane.map(|lane| {
                let from = camera.at(point(lane.from, lane.y));
                let to = camera.at(point(lane.to, lane.y));
                Lane {
                    y: from.y,
                    from: from.x,
                    to: to.x,
                }
            }),
            line: wire.line,
            on: selected.is_some_and(|i| wire.ends.contains(&i)),
        });
        let mut curves: Vec<_> = curves.filter(|c| c.bounds().intersects(&seen)).collect();
        // The lines of the selected item lie above the others, and an arrow of
        // one that works above one that does not.
        curves.sort_by_key(|curve| (curve.on, curve.line != Line::NotWorking));
        let frames = self.layout.blocks().iter().filter(|block| block.framed);
        let frames: Vec<_> = frames
            .map(|block| camera.bounds(block.bounds()))
            .filter(|frame| frame.intersects(&seen))
            .collect();
        let origin = self.origin.clone();
        let map = cx.entity();
        drawing(
            move |bounds, window, _| {
                origin.set(bounds.origin);
                window.insert_hitbox(bounds, HitboxBehavior::Normal)
            },
            move |bounds, hitbox, window, _| {
                canvas::dots(bounds, camera, p, window);
                for frame in frames {
                    window.paint_quad(gpui_kit::quad(
                        frame + bounds.origin,
                        px(FLOATING_RADIUS * camera.zoom),
                        rgb(p.sidebar),
                        px(1.),
                        rgb(p.divider),
                        BorderStyle::Solid,
                    ));
                }
                for mut curve in curves {
                    curve.from += bounds.origin;
                    curve.to += bounds.origin;
                    if let Some(lane) = &mut curve.lane {
                        lane.y += bounds.origin.y;
                        lane.from += bounds.origin.x;
                        lane.to += bounds.origin.x;
                    }
                    canvas::line(&curve, camera.zoom, solid, p, window);
                }
                // `on_pinch` would ignore a pinch after a key press until the
                // pointer moves.
                let pinched = map.clone();
                window.on_mouse_event(move |event: &PinchEvent, phase, window, cx| {
                    if phase.bubble() && hitbox.is_hovered_at(event.position, window) {
                        pinched.update(cx, |map, cx| map.pinch(event, cx));
                    }
                });
                let dragged = map.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.capture() && dragged.read(cx).drag.is_some() {
                        dragged.update(cx, |map, cx| map.drag(event, cx));
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase.capture() && map.read(cx).drag.is_some() {
                        map.update(cx, |map, cx| map.release(event, cx));
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }

    fn card(
        &self,
        index: usize,
        place: Bounds<Pixels>,
        visible: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let item = &self.graph.items[index];
        let on = self.selected.as_ref() == Some(&item.id);
        let here = self.cursor == item.id;
        let p = palette(cx);
        let (id, map) = (item.id.clone(), cx.entity());
        let base = div()
            .id(("map-item", index))
            .absolute()
            .left(place.left())
            .top(place.top())
            .w(place.size.width)
            .h(place.size.height)
            .role(Role::Button)
            .aria_label(item.spoken())
            .aria_expanded(on)
            .aria_position_in_set(index + 1)
            .aria_size_of_set(self.graph.items.len())
            .when(here, |s| s.aria_active_descendant())
            .on_a11y_action(AccessibleAction::Click, move |_, _, cx| {
                map.update(cx, |map, cx| {
                    let open = map.selected.as_ref() == Some(&id);
                    map.select((!open).then(|| id.clone()), cx);
                });
            });
        if !visible {
            return base.into_any_element();
        }
        let zoom = self.camera.zoom;
        let scaled = |length: f32| px(length * zoom);
        let tone = item.tone.text(p);
        let ring = here && self.shows_ring(window);
        base.debug_selector(|| format!("map-item {}", item.name))
            .flex()
            .items_center()
            .gap(scaled(10.))
            .px(scaled(12.))
            .rounded(scaled(CARD_CORNER))
            .border_1()
            .border_color(rgb(if on || item.dashed { tone } else { p.divider }))
            .when(item.dashed, |s| s.border_dashed())
            .bg(rgb(match on {
                true => theme::over(faint(tone, 0.09), p.surface),
                false if item.old => p.sidebar,
                false => p.surface,
            }))
            .when(item.old && !on, |s| s.text_color(rgb(p.secondary)))
            .hover(|s| s.border_color(rgb(tone)))
            .shadow(lifted(on.then_some((tone, scaled(1.5))), scaled(1.)))
            .child(
                Icon::new(item.icon)
                    .size(scaled(18.))
                    .flex_shrink_0()
                    .text_color(rgb(tone)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(scaled(theme::CONTROL))
                            .line_height(scaled(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(item.name.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(scaled(theme::SMALL))
                            .line_height(scaled(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(if on { p.text } else { p.secondary }))
                            .child(item.line.clone()),
                    ),
            )
            .children(ring.then(|| {
                div()
                    .debug_selector(|| "map-ring".into())
                    .absolute()
                    .inset(-RING)
                    .rounded(scaled(CARD_CORNER) + px(4.))
                    .border_2()
                    .border_color(rgb(p.focus))
            }))
            .into_any_element()
    }

    /// Each connection as a sentence, after all items. Nothing is drawn.
    fn connections(&self) -> impl IntoElement + use<> {
        let graph = self.graph.clone();
        div()
            .id("map-connections")
            .absolute()
            .size_0()
            .role(Role::List)
            .aria_label("Connections")
            .a11y_synthetic_children(move |children| {
                for (i, link) in graph.links.iter().enumerate() {
                    let mut node = accesskit::Node::new(Role::ListItem);
                    let state = match link.line {
                        Line::Allowed | Line::Contains => "",
                        Line::Making => " It is being created.",
                        Line::LastKnown => " Last known.",
                        Line::NotWorking => " Not working.",
                    };
                    node.set_label(format!("{}{state}", link.spoken));
                    node.set_position_in_set(i + 1);
                    node.set_size_of_set(graph.links.len());
                    let id = children.synthetic_node_id(i);
                    children.push_child(id, node);
                }
            })
    }

    fn legend(&self, p: Palette) -> Option<impl IntoElement + use<>> {
        let shown = |line: &Line| self.graph.links.iter().any(|link| link.line == *line);
        let lines: Vec<_> = Line::ALL.into_iter().filter(shown).collect();
        if lines.is_empty() {
            return None;
        }
        let names: Vec<_> = lines.iter().map(|line| line.label()).collect();
        let entry = |line: Line| {
            let color = rgb(line.color(p));
            let dash = |width: f32| div().h(px(2.5)).w(px(width)).bg(color);
            let sample = div().flex().justify_between().w(px(18.)).flex_shrink_0();
            let sample = match line.dashed() {
                true => sample.child(dash(7.)).child(dash(7.)),
                false => sample.child(dash(18.)),
            };
            let label = div().whitespace_nowrap().child(line.label());
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(sample)
                .child(label)
        };
        Some(
            pill(p)
                .id("map-legend")
                .debug_selector(|| "map-legend".into())
                .role(Role::Group)
                .aria_label(format!("Kinds of lines: {}", names.join(", ")))
                .absolute()
                .left(EDGE)
                .top(self.header + LEGEND_TOP)
                .px_4()
                .gap_4()
                .children(lines.into_iter().map(entry)),
        )
    }

    fn zoom_controls(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = palette(cx);
        let percent = format!("{}%", (self.camera.zoom * 100.).round());
        let button = |i: usize,
                      id: &'static str,
                      label: String,
                      press: fn(&mut Self, &mut Context<Self>)| {
            let ring = theme::focus_ring(&self.controls[i], window, cx);
            div()
                .id(id)
                .debug_selector(|| id.into())
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .h(px(theme::ROW))
                .rounded_full()
                .role(Role::Button)
                .aria_label(label)
                .track_focus(&self.controls[i])
                .hover(|s| s.bg(rgb(p.hover)))
                .children(ring.map(|ring| ring.rounded_full()))
                .on_click(cx.listener(move |map, _, _, cx| press(map, cx)))
        };
        pill(p)
            .id("map-zoom")
            .debug_selector(|| "map-zoom".into())
            .absolute()
            .left(EDGE)
            .bottom(EDGE_BOTTOM)
            .px(px(1.))
            .child(
                button(0, "map-zoom-out", "Zoom out".into(), |map, cx| {
                    map.zoom_by(1. / STEP, cx)
                })
                .w(px(34.))
                .child(Icon::new(icons::ZOOM_OUT).size(px(16.))),
            )
            .child(
                button(1, "map-fit", format!("Fit the map, {percent}"), Self::fit)
                    .w(px(52.))
                    .child(percent),
            )
            .child(
                button(2, "map-zoom-in", "Zoom in".into(), |map, cx| {
                    map.zoom_by(STEP, cx)
                })
                .w(px(34.))
                .child(Icon::new(icons::ZOOM_IN).size(px(16.))),
            )
    }

    /// The facts about the selected item, and what can be done with it.
    fn facts_card(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let item = self.selected.as_ref().and_then(|id| self.item(id))?;
        let p = palette(cx);
        let dark = Theme::global(cx).mode.is_dark();
        let badge = &item.badge;
        let status = div()
            .flex()
            .items_center()
            .gap_1()
            .flex_shrink_0()
            .max_w(px(180.))
            .h(px(22.))
            .px_2()
            .rounded(px(4.))
            .bg(rgb(badge.tone.fill(p)))
            .text_color(rgb(badge.tone.text(p)))
            .text_size(px(theme::SMALL))
            .font_weight(FontWeight::MEDIUM)
            .child(Icon::new(badge.icon).size(px(14.)).flex_shrink_0())
            .child(div().truncate().child(badge.text.clone()));
        let button = item.action.map(|action| {
            div()
                .debug_selector(|| "map-open".into())
                .relative()
                .flex_shrink_0()
                .child(
                    Button::new("map-open")
                        .outline()
                        .h(px(theme::ROW))
                        .label(action)
                        .track_focus(&self.open)
                        .focus_ring(false)
                        .on_click(cx.listener(|map, _, _, cx| map.act(cx))),
                )
                .children(theme::focus_ring(&self.open, window, cx))
        });
        let highest = (self.clear().size.height - MARGIN).max(px(120.));
        Some(
            div()
                .id("map-facts")
                .debug_selector(|| "map-facts".into())
                .role(Role::Group)
                .aria_label(item.name.clone())
                .absolute()
                .right(EDGE_BOTTOM)
                .bottom(EDGE_BOTTOM)
                .w(FACTS.min(self.size.width - EDGE_BOTTOM * 2.))
                .max_h(highest)
                .p_4()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(10.))
                .border_1()
                .border_color(rgb(p.divider))
                .rounded(px(FLOATING_RADIUS))
                .bg(rgb(p.surface))
                .shadow(raised(dark))
                .occlude()
                .child(self.measure(cx))
                .child(
                    div()
                        .id("map-facts-text")
                        .w_full()
                        .min_h_0()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(
                            div()
                                .flex()
                                .items_start()
                                .gap_2()
                                .child(
                                    div()
                                        .id("map-facts-title")
                                        .role(Role::Heading)
                                        .aria_level(2)
                                        .aria_label(item.name.clone())
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(16.))
                                        .line_height(px(21.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(item.name.clone()),
                                )
                                .child(status),
                        )
                        .child(
                            div()
                                .id("map-facts-detail")
                                .role(Role::Paragraph)
                                .aria_label(item.detail.clone())
                                .line_height(px(20.))
                                .child(item.detail.clone()),
                        ),
                )
                .children(button),
        )
    }

    /// Moves the map if the card that was opened turns out to cover its item.
    fn measure(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (known, map) = (self.facts_size, cx.entity());
        let measure = move |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
            if bounds.size == known {
                return;
            }
            window.on_next_frame(move |_, cx| {
                map.update(cx, |map, cx| {
                    map.facts_size = bounds.size;
                    if map.reveal_due {
                        map.show_cursor();
                        cx.notify();
                    }
                });
            });
        };
        drawing(measure, |_, _, _, _| {}).absolute().inset_0()
    }

    /// What the live region of the page says: a card when it opens and while
    /// its facts change, and what there is to know about the whole map when
    /// that is new. Not the way through the map.
    pub fn said(&mut self) -> String {
        self.settle();
        match (self.news, &self.graph.note) {
            (News::Card, _) => self.words().unwrap_or_default(),
            (News::Note, Some(note)) => format!("{}.", note.text),
            _ => String::new(),
        }
    }
}

impl Render for Map {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let map: Entity<Self> = cx.entity();
        let grabbed = self.drag.as_ref().is_some_and(|drag| drag.moved);
        self.settle();
        if self.selected.is_none() && self.open.is_focused(window) {
            // The item is gone, and its card with the button.
            window.focus(&self.focus, cx);
        }
        div()
            .id("map")
            .debug_selector(|| "map".into())
            .role(Role::Group)
            .aria_label("Map of agents")
            .aria_description(
                "Arrow keys go to the next item. Enter shows its facts, and Enter again opens it. Escape closes the facts. Plus and minus zoom, and 0 fits the map.",
            )
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(p.canvas))
            .text_color(rgb(p.text))
            .text_size(px(theme::CONTROL))
            .map(|s| match grabbed {
                true => s.cursor_grabbing(),
                false => s.cursor_grab(),
            })
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_scroll(cx.listener(Self::scroll))
            .on_key_down(cx.listener(Self::key))
            .child(container_query(move |size, window, cx| {
                map.update(cx, |map, cx| map.draw(size, window, cx))
            }))
    }
}

/// What the legend, the note and the zoom buttons have in common. Solid,
/// because GPUI cannot blur what is behind it in the window.
fn pill(p: Palette) -> Div {
    div()
        .flex()
        .items_center()
        .h(PILL)
        .rounded_full()
        .border_1()
        .border_color(rgb(p.divider))
        .bg(rgb(p.surface))
        .text_size(px(13.))
        .line_height(px(20.))
        .font_weight(FontWeight::MEDIUM)
        .shadow(vec![shadow(1., 2., 0x1b2a5714)])
        .occlude()
        .cursor_default()
}

fn faint(color: u32, alpha: f32) -> Rgba {
    Rgba {
        a: alpha,
        ..rgb(color)
    }
}

fn shadow(down: f32, blur: f32, color: u32) -> BoxShadow {
    BoxShadow::new(px(0.), px(down), rgba(color).into()).blur_radius(px(blur))
}

/// Below a card, with a ring around it if it is selected.
fn lifted(ring: Option<(u32, Pixels)>, scale: Pixels) -> Vec<BoxShadow> {
    let mut shadows = vec![shadow(2. * scale.as_f32(), 6. * scale.as_f32(), 0x1b2a5714)];
    if let Some((color, width)) = ring {
        let ring = BoxShadow::new(px(0.), px(0.), rgb(color).into());
        shadows.push(ring.spread_radius(width));
    }
    shadows
}

/// `shadow-raised`
fn raised(dark: bool) -> Vec<BoxShadow> {
    match dark {
        true => vec![shadow(1., 2., 0x00000066), shadow(16., 40., 0x00000080)],
        false => vec![shadow(1., 2., 0x1b2a5714), shadow(12., 32., 0x1b2a571f)],
    }
}

#[cfg(test)]
#[path = "map/tests.rs"]
mod tests;
