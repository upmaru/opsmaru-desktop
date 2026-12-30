//! The picture on Now: which instances and agents are in the ring, where the
//! heading goes, and the dots behind both.
use super::*;
use crate::{
    fonts::INTERFACE,
    scene::{self, Kind, Places, Pose, Scene, Spots},
    status::State,
};
use gpui_kit::{Bounds, ClickEvent, Font, Hsla, Pixels, TextRun, canvas, fill, font, point, size};
use observation::InstanceState;
use std::cell::Cell;

/// The heading and its sentence.
pub(super) const HEADING: [f32; 2] = [26., 31.];
pub(super) const LINE: f32 = 20.;
/// The ring begins below this height of the text beside it, at every width.
const ROOM: f32 = 100.;

/// What Now remembers of the picture while it is open.
#[derive(Default)]
pub(super) struct Ring {
    places: Places,
    /// The list that the places are for. A new one is another allocation.
    rows: Option<InstanceRows>,
}

/// What an instance does, by its status. Only the word below the name says
/// more than whether it runs.
fn drawing(status: &str) -> scene::State {
    match status.trim() {
        "Running" | "Ready" => scene::State::Running,
        "Stopped" | "Starting" | "Stopping" | "Aborting" | "Freezing" | "Frozen" | "Thawed"
        | "Error" => scene::State::Stopped,
        _ => scene::State::Other,
    }
}

/// In a word or two, because a small picture has no room for the sentence that
/// the list has.
fn access(standing: Standing) -> &'static str {
    match standing {
        Standing::HasAccess {
            access: Access::LookOnly,
            ..
        } => "Look only",
        Standing::HasAccess {
            access: Access::Changes,
            ..
        } => "Changes",
        _ => "",
    }
}

impl Ring {
    /// The owner left. Next time running instances get the first places again.
    pub(super) fn forget(&mut self) {
        *self = Self::default();
    }

    pub(super) fn scene(&mut self, facts: &Facts, saying: &Saying) -> Scene {
        let data = facts.instances.as_ref().filter(|_| facts.offers_instances);
        let current = data.is_some_and(|data| data.state == InstanceState::Current);
        // Without a list nobody knows what is gone, so the places wait.
        let known = !saying.rows.is_empty() || facts.is_ready() && current;
        let same = |rows: &InstanceRows| Arc::ptr_eq(rows, &saying.rows);
        if known && !self.rows.as_ref().is_some_and(same) {
            let all = saying.rows.iter();
            let all = all.map(|i| (&*i.project, &*i.name, saying::running(i)));
            self.places.follow(all);
            self.rows = Some(saying.rows.clone());
        }
        let stale = saying.stale.as_deref();
        let making = data.and_then(|data| data.making.as_ref());
        let placed = saying.rows.iter();
        let placed = placed.filter(|i| self.places.has(&i.project, &i.name));
        let instances = placed.map(|instance| {
            let key = instance.key();
            let making = stale.is_none() && making == Some(&key);
            scene::Instance {
                key,
                kind: Kind::of(&instance.kind),
                state: match making {
                    true => scene::State::Creating,
                    false => drawing(&instance.status),
                },
                note: word(instance, making).into(),
            }
        });
        let state = facts.state();
        let past = stale.is_some()
            || facts.observation.stale().is_some()
            || !matches!(state, State::Ready | State::Starting | State::Connecting);
        // The access is from before, and only gray says so in a picture.
        let show = facts.is_ready() || past;
        let agents = facts.agents.iter().filter(|_| show);
        let agents = agents.map(|(agent, standing)| scene::Agent {
            name: agent_name(*agent).into(),
            note: match facts.agent_route.words(*agent) {
                access::Words { projects: None } => access(*standing),
                words => words.standing(*standing),
            }
            .into(),
        });
        let agents = Vec::from_iter(agents);
        let agents_known = !agents.is_empty() || facts.agents_known && facts.is_ready();
        Scene::new("ring", instances.collect(), agents)
            .places(&self.places)
            .total(saying.rows.len())
            .partial(saying.more)
            .known(known, agents_known)
            .last_known(past)
            .since(stale.unwrap_or_default().to_owned())
            .pose(match state {
                State::Ready => Pose::Awake,
                State::Starting => Pose::Think,
                _ => Pose::Rest,
            })
    }
}

/// Whether the heading and its sentence end above the first thing in the ring
/// that is as far to the left.
pub(super) fn fits_beside(saying: &Saying, window: &Window) -> bool {
    let lines = |text: &str, size: f32, weight: FontWeight, width: f32| {
        let run = TextRun {
            len: text.len(),
            font: Font {
                weight,
                ..font(INTERFACE)
            },
            color: Hsla::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let text = SharedString::from(text.to_owned());
        let system = window.text_system();
        let shaped = system.shape_text(text, px(size), &[run], Some(px(width)), None);
        let shaped = shaped.unwrap_or_default();
        shaped
            .iter()
            .map(|l| l.wrap_boundaries().len() + 1)
            .sum::<usize>() as f32
    };
    let heading = lines(saying.heading, HEADING[0], FontWeight::SEMIBOLD, HELLO);
    let sentence = lines(
        &saying.sentence,
        theme::CONTROL,
        FontWeight::NORMAL,
        SENTENCE,
    );
    heading * HEADING[1] + 6. + sentence * LINE <= ROOM
}

/// Where things were laid out, for what is painted behind them.
#[derive(Default)]
pub(super) struct Laid {
    pub(super) picture: Cell<Bounds<Pixels>>,
    pub(super) hello: Cell<Bounds<Pixels>>,
    pub(super) list: Cell<Bounds<Pixels>>,
    pub(super) agents: Cell<Bounds<Pixels>>,
    /// Of everything that the owner can press in the picture.
    pub(super) spots: Spots,
}

/// Notes the bounds of the positioned element around it.
pub(super) fn note(
    laid: &Rc<Laid>,
    part: fn(&Laid) -> &Cell<Bounds<Pixels>>,
) -> impl IntoElement + use<> {
    let laid = laid.clone();
    canvas(move |bounds, _, _| part(&laid).set(bounds), |_, _, _, _| {})
        .absolute()
        .inset_0()
}

const DOTS: f32 = 20.;
/// The dots are whole up to this part of the picture, then they fade out.
const WHOLE: f32 = 0.78;
/// Around text beside the picture they fade out over this distance.
const SOFT: f32 = 14.;

/// How much of a dot shows at this place in the window.
pub(super) fn shade(
    [x, y]: [f32; 2],
    picture: Bounds<Pixels>,
    hello: Option<Bounds<Pixels>>,
) -> f32 {
    let part = (y - f32::from(picture.top())) / f32::from(picture.size.height).max(1.);
    let bottom = ((1. - part) / (1. - WHOLE)).clamp(0., 1.);
    let Some(hello) = hello else {
        // Below text it begins as softly as it ends.
        return bottom * (part / (1. - WHOLE)).clamp(0., 1.);
    };
    let text = Bounds::from_corners(
        point(hello.left() - px(24.), hello.top() - px(24.)),
        point(hello.left() + px(276.), hello.bottom() + px(20.)),
    );
    let [left, top, right, below] =
        [text.left(), text.top(), text.right(), text.bottom()].map(f32::from);
    let out = [(left - x).max(x - right), (top - y).max(y - below)];
    let away = match out.map(|v| v.max(0.)) {
        [0., 0.] => out[0].max(out[1]),
        [x, y] => x.hypot(y),
    };
    let t = ((away + SOFT) / (2. * SOFT)).clamp(0., 1.);
    bottom * t * t * (3. - 2. * t)
}

/// Behind the picture, over the whole width of the page. Beside a heading they
/// begin at the top of the window. They scroll with the page.
pub(super) fn dots(laid: &Rc<Laid>, beside: bool, p: Palette) -> impl IntoElement + use<> {
    let laid = laid.clone();
    let paint = move |page: Bounds<Pixels>, _, window: &mut Window, _: &mut App| {
        let mut picture = laid.picture.get();
        if beside {
            let bottom = picture.bottom();
            picture.origin.y -= px(theme::HEADER);
            picture.size.height = bottom - picture.top();
        }
        let hello = beside.then(|| laid.hello.get());
        let color = Hsla::from(rgb(p.secondary));
        let count = |length: Pixels| (f32::from(length) / DOTS).ceil() as usize;
        window.paint_layer(|window| {
            for row in 0..count(picture.size.height) {
                let y = picture.top() + px((row as f32 + 0.5) * DOTS);
                if y < page.top() || y > page.bottom() {
                    continue;
                }
                for column in 0..count(page.size.width) {
                    let x = page.left() + px((column as f32 + 0.5) * DOTS);
                    let shade = shade([x.into(), y.into()], picture, hello);
                    if shade > 0. {
                        let color = color.opacity(0.3 * shade);
                        let dot = Bounds::centered_at(point(x, y), size(px(2.), px(2.)));
                        window.paint_quad(fill(dot, color).corner_radii(px(1.)));
                    }
                }
            }
        });
    };
    canvas(|_, _, _| {}, paint).absolute().inset_0()
}

impl Now {
    /// From the count of the others in the picture. The first row gets the
    /// focus, at the top of the page.
    pub(super) fn show_list(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let scroll = &self.facts.scroll;
        let above = self.laid.list.get().top() - scroll.bounds().top();
        let y = (scroll.offset().y - above).clamp(-scroll.max_offset().y, px(0.));
        scroll.set_offset(point(px(0.), y));
        self.instance = None;
        window.focus(&self.instances, cx);
        cx.notify();
    }
}

#[cfg(test)]
#[path = "ring_tests.rs"]
mod tests;
