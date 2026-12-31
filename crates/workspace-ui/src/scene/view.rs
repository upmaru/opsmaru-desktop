//! Paints a plan, and puts its labels on top as text.
use super::{
    Agent, Instance, Kind, Places, Pose, State, images,
    images::Images,
    parts::{AGENTS, Part, Slot, agent_road, project},
    plan::{Placed, Plan},
};
use crate::{
    icons,
    theme::{self, Pair, palette},
};
use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, ClickEvent, Corners, ElementId, FontWeight,
    IntoElement, PathBuilder, Pixels, Point, Role, SharedString, Window, assets::IconName, canvas,
    component::Icon, div, point, prelude::*, px, rgb, size,
};
use observation::InstanceKey;
use std::{cell::RefCell, collections::HashMap, rc::Rc};

/// How units become pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Fit {
    /// The middle of the scene.
    pub origin: Point<Pixels>,
    pub scale: f32,
}

impl Fit {
    fn at(&self, [x, y]: [f32; 2]) -> Point<Pixels> {
        self.origin + point(px(x * self.scale), px(y * self.scale))
    }
}

/// The orb is a drawing of its own only from this width. In a smaller scene it
/// grows from its foot to keep it.
pub(super) const SMALLEST_ORB: f32 = 96.;
/// The ball inside its drawing, in units.
pub(super) const BALL: f32 = 140.;

/// Only the drawing knows about the outline. It never becomes an instance,
/// a pointer target, or a reservation in Places.
#[derive(Clone, Copy)]
struct Gate {
    agent: usize,
    name: &'static str,
    heading: &'static str,
    slot: Option<Slot>,
    tone: Pair,
    scale: f32,
}

impl Gate {
    /// The label behind a free place has a fixed height even as the ring
    /// shrinks. Leave it alone and fit only the outline below it.
    fn below(&mut self, area: Bounds<Pixels>, fit: Fit) {
        let Some(slot) = self.slot else { return };
        let [x, y] = slot.at();
        let foot = fit.at(project(x, y, 8.));
        if area.left() <= foot.x && foot.x <= area.right() && area.bottom() < foot.y {
            let room = f32::from(foot.y - area.bottom()) - 4.;
            let height = -project(-30., -30., 60.)[1] * fit.scale;
            self.scale = self.scale.min((room / height).max(0.));
        }
    }

    fn draw(self, placed: &Placed, fit: Fit, window: &mut Window) {
        let at = |[x, y]: [f32; 2]| fit.at(project(x, y, 0.));
        let dash = px(5. * fit.scale);
        let mut stroke = |points: &[Point<Pixels>], closed| {
            let mut line = PathBuilder::stroke(px(1.7 * fit.scale)).dash_array(&[dash, dash]);
            line.add_polygon(points, closed);
            if let Ok(path) = line.build() {
                window.paint_path(path, rgb(self.tone.text));
            }
        };
        if placed.part == Part::AgentRoad(self.agent) {
            stroke(
                &agent_road(self.agent)
                    .into_iter()
                    .map(at)
                    .collect::<Vec<_>>(),
                false,
            );
        }
        let Some(slot) = self.slot else { return };
        let [x, y] = slot.at();
        if placed.part == Part::SlotRoad(slot) {
            stroke(&slot.road().into_iter().map(at).collect::<Vec<_>>(), false);
        }
        if placed.part == Part::Plinth && placed.at == project(x, y, 0.) {
            let level = |height| {
                [[-30., -30.], [30., -30.], [30., 30.], [-30., 30.]]
                    .map(|[a, b]| fit.at(project(x + a * self.scale, y + b * self.scale, height)))
            };
            let (foot, top) = (level(8.), level(8. + 60. * self.scale));
            stroke(&foot, true);
            stroke(&top, true);
            for (a, b) in foot.into_iter().zip(top) {
                stroke(&[a, b], false);
            }
        }
    }
}

fn paint(images: &Images, plan: Vec<Placed>, fit: Fit, gate: Option<Gate>, window: &mut Window) {
    for mut placed in plan {
        if let Part::Orb(_) = placed.part {
            let grown = (SMALLEST_ORB / (BALL * fit.scale)).max(placed.size);
            placed.at[1] -= BALL / 2. * (grown - placed.size);
            placed.size = grown;
        }
        paint_part(images, placed, fit, window);
        if let Some(gate) = gate {
            gate.draw(&placed, fit, window);
        }
    }
}

fn paint_part(images: &Images, placed: Placed, fit: Fit, window: &mut Window) {
    let Placed {
        sheet,
        part,
        at,
        size: grown,
    } = placed;
    let image = images.iter().find(|(s, _)| *s == sheet);
    let (Some((_, image)), Some(([x, y], file))) = (image, images::place(sheet, part)) else {
        debug_assert!(false, "{part:?} is not in {sheet:?}");
        return;
    };
    let [left, top, width, height] = part.area().map(|v| v as f32 * grown);
    let bounds = Bounds::new(
        fit.at([at[0] + left, at[1] + top]),
        size(px(width * fit.scale), px(height * fit.scale)),
    );
    // The whole file lies so that this drawing is inside the bounds.
    let pixel = grown * fit.scale / part.density();
    let [x, y, w, h] = [x, y, file[0], file[1]].map(|v| px(v as f32 * pixel));
    let whole = Bounds::new(bounds.origin - point(x, y), size(w, h));
    // It fails only without room in graphics memory. The page has the text.
    let _ = window.paint_image(bounds, whole, Corners::default(), image.clone(), 0, false);
}

/// A picture that fills its parent, as one image for a screen reader.
fn frame(id: ElementId, about: String, picture: impl IntoElement) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Image)
        .aria_label(about)
        .size_full()
        .overflow_hidden()
        .child(picture)
}

/// Two lines of text and the space around them.
pub(super) const LABEL: f32 = 42.;
/// Below this width names no longer fit in the ring. The page has them.
pub(super) const NAMES: f32 = 620.;
/// How far the scene reaches up and right of its middle, in units.
const UP: f32 = 232.;
const RIGHT: f32 = 400.;

/// How far it reaches left and down, and where the lowest label starts.
fn reach(agents: usize) -> [f32; 3] {
    match agents.min(AGENTS.len()) {
        0 => [RIGHT, 250., 126.],
        n => {
            let [x, y] = AGENTS[n - 1];
            let [_, lowest] = project(x, y, 0.);
            // The first is the farthest left, and its label is wider.
            [518., (lowest + 60.).max(250.), lowest + 40.]
        }
    }
}

/// The pixels below the middle.
fn below(scale: f32, agents: usize, names: bool) -> f32 {
    let [_, down, label] = reach(agents);
    let text = if names { label * scale + LABEL } else { 0. };
    (down * scale).max(text)
}

/// Where the middle is beside a title, as in the approved design: from the
/// left, and from the top.
const BESIDE: [f32; 2] = [620., UP];

/// At its full size, with the ring in one place however many agents there are.
pub(super) fn fit_beside(bounds: Bounds<Pixels>) -> Fit {
    let [x, y] = BESIDE;
    let x = x.min(f32::from(bounds.size.width) - RIGHT);
    Fit {
        origin: bounds.origin + point(px(x), px(y)),
        scale: 1.,
    }
}

/// The largest scene that fits, up to the full size.
pub(super) fn fit(bounds: Bounds<Pixels>, agents: usize) -> Fit {
    let [width, height] = [bounds.size.width, bounds.size.height].map(f32::from);
    let [left, down, label] = reach(agents);
    let names = width >= NAMES;
    let mut scale = (width / (left + RIGHT)).min(height / (UP + down));
    if names {
        scale = scale.min((height - LABEL) / (UP + label));
    }
    let scale = scale.clamp(0.1, 1.);
    // With agents outside the ring, the approved design keeps more room on
    // the left, for the page's title.
    let share = if agents > 0 { 0.72 } else { 0.5 };
    let spare = (width - (left + RIGHT) * scale).max(0.);
    let high = (height - UP * scale - below(scale, agents, names)).max(0.);
    // The room above is for the header, up to what the design has there.
    let top = high.min(50.) + (high - 50.).max(0.) / 2.;
    Fit {
        origin: bounds.origin + point(px(left * scale + spare * share), px(UP * scale + top)),
        scale,
    }
}

/// One thing in the picture that the owner can point at.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Instance(InstanceKey),
    /// By its place in the list that the scene got.
    Agent(usize),
}

/// Where the last drawing had each thing in the window, with its label.
pub type Spots = Rc<RefCell<HashMap<Item, Bounds<Pixels>>>>;

type Pick = Rc<dyn Fn(&Item, &mut Window, &mut App)>;

/// How far a thing reaches to both sides of its place, above and below it, in
/// units.
const REACH: [f32; 3] = [64., 86., 44.];

/// Text beside a drawing. Its size is in pixels and never changes, so only one
/// edge and the room for it are given in units.
#[derive(Clone)]
pub(super) struct Label {
    pub name: SharedString,
    pub note: SharedString,
    /// After the note, and left out where there is no room for all of it. Half
    /// a time says nothing, and the page has it.
    pub since: SharedString,
    pub tone: Option<(IconName, u32)>,
    /// The middle of the upper edge, or of the lower edge.
    pub at: [f32; 2],
    pub above: bool,
    pub room: f32,
    /// What it names, and what a press on it does.
    pub item: Item,
    /// The place of that thing.
    pub foot: [f32; 2],
    pub press: Option<Pick>,
}

impl Label {
    /// Around its text, or shortened to a width.
    fn element(&self, since: bool, width: Option<Pixels>, cx: &App) -> AnyElement {
        let p = palette(cx);
        let line = |text: &SharedString, height: f32| {
            div()
                .min_w_0()
                .truncate()
                .line_height(px(height))
                .child(text.clone())
        };
        let color = self.tone.as_ref().map_or(p.text, |(_, color)| *color);
        let icon = self.tone.as_ref().map(|(icon, _)| *icon);
        let name = self.name.clone();
        let note = match since {
            true => format!("{}{}", self.note, self.since).into(),
            false => self.note.clone(),
        };
        let press = &self.press;
        div()
            .id(SharedString::from(format!("label {:?}", self.item)))
            .debug_selector(move || format!("label {name}"))
            .when_some(press.clone(), |label, press| {
                let item = self.item.clone();
                label
                    .hover(|s| s.bg(rgb(p.hover)))
                    .on_click(move |_, window, cx| press(&item, window, cx))
            })
            .when_some(width, |label, width| label.w(width))
            .flex()
            .flex_col()
            .items_center()
            .px(px(if width.is_some() { 4. } else { 10. }))
            .py(px(4.))
            .rounded(px(10.))
            .bg(rgb(p.surface))
            .text_color(rgb(p.text))
            .text_size(px(theme::SMALL))
            .font_weight(FontWeight::MEDIUM)
            .child(
                line(&self.name, 17.)
                    .max_w_full()
                    .text_size(px(theme::RECORD))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                div()
                    .flex()
                    .max_w_full()
                    .items_center()
                    .gap_1()
                    .text_color(rgb(color))
                    .children(icon.map(|icon| Icon::new(icon).size(px(12.)).flex_shrink_0()))
                    .child(line(&note, 16.)),
            )
            .into_any_element()
    }

    /// Lays it out in its place, and shortens it only without the room.
    fn hang(
        self,
        bounds: Bounds<Pixels>,
        fit: Fit,
        window: &mut Window,
        cx: &mut App,
    ) -> (AnyElement, Bounds<Pixels>) {
        let room = px(self.room * fit.scale);
        let free = size(AvailableSpace::MaxContent, AvailableSpace::MinContent);
        let mut element = self.element(true, None, cx);
        let mut area = element.layout_as_root(free, window, cx);
        if area.width > room {
            // A long name alone does not cost the time.
            let below = Self {
                name: SharedString::default(),
                ..self.clone()
            };
            let mut below = below.element(true, None, cx);
            let since = below.layout_as_root(free, window, cx).width <= room;
            element = self.element(since, None, cx);
            area = element.layout_as_root(free, window, cx);
            if area.width > room {
                element = self.element(since, Some(room), cx);
                area = element.layout_as_root(free, window, cx);
            }
        }
        let at = fit.at(self.at);
        let top = if self.above { at.y - area.height } else { at.y };
        let left = (at.x - area.width / 2.).max(bounds.left());
        let place = Bounds::new(point(left, top), area);
        element.prepaint_at(place.origin, window, cx);
        (element, place)
    }
}

/// Where the count of the others is, in units. The page's list has them.
const REST: [f32; 2] = [318., 205.];

/// The instances and agents of this Mac. It fills its parent, shrinks to fit
/// and never grows beyond its full size. See [`Scene::height`].
#[derive(IntoElement)]
pub struct Scene {
    id: ElementId,
    instances: Vec<Instance>,
    agents: Vec<Agent>,
    places: Option<Places>,
    /// If the list is longer than what was given.
    total: usize,
    /// Whether the app knows the instances, and the agents.
    known: [bool; 2],
    pose: Pose,
    past: bool,
    since: SharedString,
    partial: bool,
    beside: bool,
    more: Option<Press>,
    press: Option<(Spots, Pick)>,
    gate: Option<Gate>,
}

type Press = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

impl Scene {
    /// From lists in the order of the page. Five instances have a place, and a
    /// count stands for the others. The app knows three kinds of agents, and
    /// each has a place.
    pub fn new(id: impl Into<ElementId>, instances: Vec<Instance>, agents: Vec<Agent>) -> Self {
        Self {
            id: id.into(),
            total: instances.len(),
            known: [true; 2],
            instances,
            agents,
            places: None,
            pose: Pose::default(),
            past: false,
            since: SharedString::default(),
            partial: false,
            beside: false,
            more: None,
            press: None,
            gate: None,
        }
    }

    /// The asking agent may be new. Its presence does not imply access.
    pub(crate) fn waiting(
        mut self,
        connected: Option<usize>,
        name: &'static str,
        heading: &'static str,
        container: bool,
        tone: Pair,
    ) -> Self {
        let agent = connected
            .filter(|&index| index < self.agents.len())
            .unwrap_or(self.agents.len());
        let taken = self.taken();
        let slot = Slot::ALL.into_iter().rev().find(|slot| {
            container
                && self.known[0]
                && !self.partial
                && !taken.iter().any(|(occupied, _)| occupied == slot)
        });
        self.gate = Some(Gate {
            agent,
            name,
            heading,
            slot,
            tone,
            scale: 1.,
        });
        self
    }

    pub(crate) fn agent_places(&self) -> usize {
        self.agents.len() + usize::from(self.extra_agent().is_some())
    }

    fn extra_agent(&self) -> Option<Gate> {
        self.gate.filter(|gate| gate.agent == self.agents.len())
    }

    /// The narrowest page with room for a title beside the ring.
    pub const WIDE: f32 = 1000.;
    /// The full width.
    pub const WIDTH: f32 = 1060.;

    /// Its height with a title beside it. Without agents it is not lower, so
    /// what is below stays where it is when the first one gets access.
    pub fn height_beside(agents: usize) -> f32 {
        Self::height(Self::WIDTH, agents.max(2))
    }

    /// It has the full size, and room for a title in its upper left corner.
    /// Only from [`Self::WIDE`] on, with [`Self::height_beside`].
    pub fn beside(mut self, beside: bool) -> Self {
        self.beside = beside;
        self
    }

    /// How many instances there are, if only those with a place were given.
    pub fn total(mut self, total: usize) -> Self {
        self.total = total;
        self
    }

    /// Whether the app knows the instances, and the agents with access. The
    /// description does not count what it does not know.
    pub fn known(mut self, instances: bool, agents: bool) -> Self {
        self.known = [instances, agents];
        self
    }

    /// The count of the others leads to them by pointer. The picture stays one
    /// image without a Tab stop, so the page needs another way.
    pub fn on_more(mut self, press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.more = Some(Box::new(press));
        self
    }

    /// A press on an instance or an agent, or on its label, by pointer. The
    /// scene notes where each of them is. The page needs another way there too.
    pub fn on_press(
        mut self,
        spots: &Spots,
        press: impl Fn(&Item, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.press = Some((spots.clone(), Rc::new(press)));
        self
    }

    /// The places from before, updated with the same list.
    pub fn places(mut self, places: &Places) -> Self {
        self.places = Some(places.clone());
        self
    }

    pub fn pose(mut self, pose: Pose) -> Self {
        self.pose = pose;
        self
    }

    /// Everything is what was last known. The picture is gray and at rest, and
    /// every note about an instance has the mark of old information.
    pub fn last_known(mut self, past: bool) -> Self {
        self.past = past;
        self
    }

    /// When that was, such as " at 10:48". It goes behind the note of every
    /// instance.
    pub fn since(mut self, since: impl Into<SharedString>) -> Self {
        self.since = since.into();
        self
    }

    /// The list is not complete, so the count of the others is a minimum.
    pub fn partial(mut self, partial: bool) -> Self {
        self.partial = partial;
        self
    }

    /// The height at which it takes all of this width.
    pub fn height(width: f32, agents: usize) -> f32 {
        let [left, ..] = reach(agents);
        let scale = (width / (left + RIGHT)).min(1.);
        (UP * scale + below(scale, agents, width >= NAMES)).ceil()
    }

    /// What it shows, for a screen reader.
    pub(crate) fn describe(&self) -> String {
        let count = |n: usize, one: &str, many: &str| match n {
            0 => format!("no {many}"),
            1 => format!("1 {one}"),
            n => format!("{n} {many}"),
        };
        let [instances, agents] = self.known;
        let instances = instances.then(|| count(self.total, "instance", "instances"));
        let with = "agents with access";
        let agents = agents.then(|| count(self.agents.len(), "agent with access", with));
        let counted = Vec::from_iter(instances.into_iter().chain(agents)).join(" and ");
        if counted.is_empty() && self.gate.is_none() {
            return Setup::new("", Step::Welcome).describe().into();
        }
        let start = match self.past {
            true => "Last known picture of",
            false => "Picture of",
        };
        let least = if self.partial { " at least" } else { "" };
        let mut text = if counted.is_empty() {
            "Picture of the ring.".into()
        } else {
            format!("{start}{least} {counted}.")
        };
        if let Some(gate) = self.gate {
            text += &format!(" {}.", gate.heading);
            if gate.slot.is_some() {
                text += " A dashed container waits for you.";
            }
        }
        let taken = self.taken();
        for (_, instance) in &taken {
            text += &format!(" {}: {}{}.", name(instance), instance.note, self.since);
        }
        text.extend(self.rest(taken.len()).map(|rest| format!(" {rest}.")));
        for agent in &self.agents {
            text += &format!(" {}: {}.", agent.name, agent.note);
        }
        text
    }

    fn taken(&self) -> Vec<(Slot, &Instance)> {
        match &self.places {
            Some(places) => places.taken(&self.instances),
            None => {
                let mut places = Places::default();
                places.update(&self.instances);
                places.taken(&self.instances)
            }
        }
    }

    /// The count of the instances without a place.
    fn rest(&self, taken: usize) -> Option<String> {
        let rest = self.total.checked_sub(taken).filter(|n| *n > 0)?;
        let least = if self.partial { "At least " } else { "" };
        Some(format!("{least}{rest} more"))
    }

    pub(super) fn labels(&self, cx: &App) -> Vec<Label> {
        let p = palette(cx);
        let press = self.press.as_ref().map(|(_, press)| press.clone());
        let instances = self.taken().into_iter().map(|(slot, instance)| {
            let [x, y] = slot.at();
            let [x, y] = project(x, y, 0.);
            // The gate is below the place on the left.
            let above = slot == Slot::Left;
            Label {
                name: name(instance),
                note: instance.note.clone(),
                since: self.since.clone(),
                tone: match instance.state {
                    _ if self.past => Some((IconName::ClockAlert, p.stale.text)),
                    State::Working => Some((IconName::Loader, p.live.text)),
                    State::Unconfirmed => Some((IconName::ClockAlert, p.stale.text)),
                    _ => None,
                },
                at: [x, if above { y - 86. } else { y + 44. }],
                above,
                room: match slot {
                    Slot::BackLeft => 148.,
                    Slot::BackRight => 138.,
                    Slot::Left => 146.,
                    Slot::Right => 158.,
                    Slot::FrontRight => 150.,
                },
                item: Item::Instance(instance.key.clone()),
                foot: [x, y],
                press: press.clone(),
            }
        });
        let extra = self.extra_agent().map(|gate| Agent {
            name: gate.name.into(),
            note: "Waiting for you".into(),
        });
        let agents = self
            .agents
            .iter()
            .chain(extra.iter())
            .zip(AGENTS)
            .enumerate();
        let agents = agents.map(|(i, (agent, [x, y]))| {
            let [x, y] = project(x, y, 0.);
            Label {
                name: agent.name.clone(),
                note: agent.note.clone(),
                since: SharedString::default(),
                tone: self
                    .gate
                    .filter(|gate| gate.agent == i)
                    .map(|gate| (icons::ASK, gate.tone.text)),
                at: [x, y + 40.],
                above: false,
                room: 136.,
                item: Item::Agent(i),
                foot: [x, y],
                press: if i < self.agents.len() {
                    press.clone()
                } else {
                    None
                },
            }
        });
        instances.chain(agents).collect()
    }
}

/// The area of a drawing, for the pointer. Its label is on top of it.
fn target(
    item: &Item,
    area: Bounds<Pixels>,
    press: Pick,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let selector = match item {
        Item::Instance((project, name)) => format!("spot-{project}/{name}"),
        Item::Agent(i) => format!("spot-agent-{i}"),
    };
    let item = item.clone();
    let mut target = div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector)
        .size_full()
        .on_click(move |_, window, cx| press(&item, window, cx))
        .into_any_element();
    target.layout_as_root(area.size.map(Into::into), window, cx);
    target.prepaint_at(area.origin, window, cx);
    target
}

/// The name is other people's input.
fn name(instance: &Instance) -> SharedString {
    observation::visible(&instance.key.1).into()
}

impl RenderOnce for Scene {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let more = self.more.take();
        let taken = self.taken();
        let rest = self.rest(taken.len());
        let mut taken: Vec<_> = (taken.into_iter())
            .map(|(slot, instance)| (slot, instance.kind, instance.state))
            .collect();
        let gate = self.gate;
        if let Some(slot) = gate.and_then(|gate| gate.slot) {
            // A bare plinth in the paint plan only, under the dashed outline.
            taken.push((slot, Kind::Other, State::Other));
        }
        let (agents, beside) = (self.agent_places(), self.beside);
        let plan = Plan::scene(&taken, agents, self.pose, self.past);
        let images = images::load(&plan.sheets(), window, cx);
        let labels = self.labels(cx);
        let press = self.press.take();
        let p = palette(cx);
        let about = self.describe();
        let picture = canvas(
            move |bounds, window, cx| {
                let fit = match beside {
                    true => fit_beside(bounds),
                    false => fit(bounds, agents),
                };
                // The labels wait for the picture that they explain.
                let Some(images) = images else {
                    return (fit, None, Vec::new(), None);
                };
                let mut gate = gate;
                let names = bounds.size.width >= px(NAMES);
                let mut drawn = Vec::new();
                let mut spots = HashMap::new();
                if let Some((_, press)) = &press {
                    let [side, up, down] = REACH;
                    for label in labels.iter().filter(|label| label.press.is_some()) {
                        let [x, y] = label.foot;
                        let area = Bounds::from_corners(
                            fit.at([x - side, y - up]),
                            fit.at([x + side, y + down]),
                        );
                        drawn.push(target(&label.item, area, press.clone(), window, cx));
                        spots.insert(label.item.clone(), area);
                    }
                }
                for label in labels.into_iter().filter(|_| names) {
                    let item = label.item.clone();
                    let (label, area) = label.hang(bounds, fit, window, cx);
                    if let Some(gate) = &mut gate {
                        gate.below(area, fit);
                    }
                    drawn.push(label);
                    spots
                        .entry(item)
                        .and_modify(|spot| *spot = spot.union(&area));
                }
                if names
                    && let Some(Gate {
                        slot: Some(slot),
                        tone,
                        ..
                    }) = gate
                {
                    // Never give the outline a name, key or pointer target.
                    let [x, y] = slot.at();
                    let [x, y] = project(x, y, 0.);
                    let above = slot == Slot::Left;
                    let place = fit.at([x, if above { y - 90. } else { y + 44. }]);
                    let mut tag = div()
                        .debug_selector(|| "waiting-outline".into())
                        .flex()
                        .items_center()
                        .gap_1()
                        .px(px(6.))
                        .py(px(4.))
                        .rounded(px(10.))
                        .bg(rgb(tone.fill))
                        .text_color(rgb(tone.text))
                        .text_size(px(theme::SMALL))
                        .whitespace_nowrap()
                        .child(Icon::new(icons::ASK).size(px(12.)))
                        .child("Waiting for you")
                        .into_any_element();
                    let free = size(AvailableSpace::MaxContent, AvailableSpace::MinContent);
                    let area = tag.layout_as_root(free, window, cx);
                    let top = if above {
                        place.y - area.height
                    } else {
                        place.y
                    };
                    let left = place.x - area.width / 2.;
                    if area.width <= px(158. * fit.scale) {
                        tag.prepaint_at(point(left, top), window, cx);
                        drawn.push(tag);
                    }
                }
                if let Some((noted, _)) = &press {
                    noted.replace(spots);
                }
                if let Some(rest) = rest {
                    let mut rest = div()
                        .id("more")
                        .debug_selector(|| "more".into())
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(10.))
                        .bg(rgb(p.surface))
                        .when_some(more, |rest, more| {
                            rest.hover(|s| s.bg(rgb(p.hover))).on_click(more)
                        })
                        .line_height(px(16.))
                        .text_size(px(theme::SMALL))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(p.text))
                        .whitespace_nowrap()
                        .child(rest)
                        .into_any_element();
                    let free = size(AvailableSpace::MaxContent, AvailableSpace::MinContent);
                    let area = rest.layout_as_root(free, window, cx);
                    let left = (fit.at(REST).x - area.width / 2.).min(bounds.right() - area.width);
                    rest.prepaint_at(point(left, fit.at(REST).y), window, cx);
                    drawn.push(rest);
                }
                (fit, Some(images), drawn, gate)
            },
            move |_, (fit, images, labels, gate), window, cx| {
                if let Some(images) = images {
                    paint(&images, plan.0, fit, gate, window);
                }
                for mut label in labels {
                    label.paint(window, cx);
                }
            },
        );
        frame(self.id, about, picture.size_full())
    }
}

/// The three pictures of setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The empty ring.
    Welcome,
    /// What will be there is outlined.
    SettingUp,
    /// Empty places, and the gate.
    Ready,
}

/// The picture of a setup screen. It fills its parent like [`Scene`].
#[derive(IntoElement)]
pub struct Setup {
    id: ElementId,
    step: Step,
}

impl Setup {
    /// The full size.
    pub const SIZE: [f32; 2] = [560., 350.];
    /// The units it shows at that size.
    const UNITS: [f32; 2] = [640., 400.];
    /// Its middle, from the top.
    const DOWN: f32 = 210.;

    pub fn new(id: impl Into<ElementId>, step: Step) -> Self {
        Self {
            id: id.into(),
            step,
        }
    }

    pub(super) fn describe(&self) -> &'static str {
        match self.step {
            Step::Welcome => "Picture of an empty ring with the Upmaru orb.",
            Step::SettingUp => "Picture of the ring with three places in outline.",
            Step::Ready => "Picture of the ring with three empty places and a gate.",
        }
    }
}

impl RenderOnce for Setup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let plan = Plan::setup(self.step);
        let images = images::load(&plan.sheets(), window, cx);
        let about = self.describe().to_owned();
        let picture = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let Some(images) = images else { return };
                let [width, height] = [bounds.size.width, bounds.size.height].map(f32::from);
                let [w, h] = Self::UNITS;
                let scale = (width / w).min(height / h).min(Self::SIZE[0] / w);
                let top = px((height - h * scale) / 2. + Self::DOWN * scale);
                let origin = bounds.origin + point(px(width / 2.), top);
                paint(&images, plan.0, Fit { origin, scale }, None, window);
            },
        );
        frame(self.id, about, picture.size_full())
    }
}

/// The width and height of a [`Tile`].
pub const TILE: [f32; 2] = [136., 156.];

/// One instance in its place. The name and the state are text beside it, so it
/// has no description of its own.
#[derive(IntoElement)]
pub struct Tile {
    kind: Kind,
    state: State,
    past: bool,
    scale: f32,
}

impl Tile {
    /// Where the instance stands, from the upper left corner.
    pub(crate) const FOOT: [f32; 2] = [TILE[0] / 2., 99.];

    pub fn new(kind: Kind, state: State) -> Self {
        Self {
            kind,
            state,
            past: false,
            scale: 1.,
        }
    }

    /// Next to the size of [`TILE`].
    pub(crate) fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// In gray, for what was last known.
    pub fn last_known(mut self, past: bool) -> Self {
        self.past = past;
        self
    }
}

impl RenderOnce for Tile {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let plan = Plan::tile(self.kind, self.state, self.past);
        let images = images::load(&plan.sheets(), window, cx);
        let scale = self.scale;
        let picture = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let Some(images) = images else { return };
                let [x, y] = Self::FOOT.map(|v| px(v * scale));
                let origin = bounds.origin + point(x, y);
                paint(&images, plan.0, Fit { origin, scale }, None, window);
            },
        );
        div()
            .w(px(TILE[0] * scale))
            .h(px(TILE[1] * scale))
            .flex_shrink_0()
            .overflow_hidden()
            .child(picture.size_full())
    }
}

#[cfg(test)]
#[test]
fn waiting_outline_clears_the_label_behind_it() {
    for scale in [1., 0.8, 0.68] {
        let fit = Fit {
            origin: point(px(0.), px(0.)),
            scale,
        };
        let mut gate = Gate {
            agent: 0,
            name: "Agent",
            heading: "Agent is at the gate",
            slot: Some(Slot::FrontRight),
            tone: Pair { text: 0, fill: 0 },
            scale: 1.,
        };
        let [x, y] = Slot::BackRight.at();
        let at = fit.at(project(x, y, -44.));
        let label = Bounds::new(at - point(px(45.), px(0.)), size(px(90.), px(LABEL)));
        gate.below(label, fit);
        let [x, y] = Slot::FrontRight.at();
        let a = 30. * gate.scale;
        let top = fit.at(project(x - a, y - a, 8. + 2. * a));
        assert!(top.y >= label.bottom() + px(3.9));
        assert!(gate.scale > 0.5);
    }
}
