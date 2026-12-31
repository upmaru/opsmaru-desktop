//! The small panel on Now: what the list says about one instance or agent, and
//! the way to go on. It opens beside a row or beside a thing in the picture,
//! and reads nothing.
use super::*;
use crate::{
    instances,
    parts::{Fact, FactList, SmallPanel},
    scene::Item,
};
use gpui_kit::{AvailableSpace, Bounds, MouseButton, Pixels, Size, canvas, point, size};

/// What the owner looks at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Thing {
    Instance(InstanceKey),
    Agent(Agent),
}

pub(super) struct Look {
    thing: Thing,
    /// It was opened from the picture, and stands there.
    pictured: bool,
    /// What had the focus before, and gets it again.
    opener: FocusHandle,
    /// The focus was in the panel in the last drawing.
    entered: bool,
}

/// Between the panel and what it is about, as in the approved design.
const GAP: f32 = 4.;
/// Between the panel and the edges of the page.
const EDGE: f32 = 8.;
/// Where the text of a row begins.
const INDENT: f32 = 38.;

/// What the panel says.
struct Says {
    title: SharedString,
    facts: Vec<(&'static str, SharedString)>,
    note: Option<String>,
    go_on: Option<(SharedString, Ask)>,
}

/// Below what it is about, or else above it, or else beside it. It never
/// leaves this part of the window, and covers its thing only without any room.
fn place(
    about: Bounds<Pixels>,
    in_the_middle: bool,
    panel: Size<Pixels>,
    clear: Bounds<Pixels>,
) -> gpui_kit::Point<Pixels> {
    let far = clear.bottom_right() - point(panel.width, panel.height);
    let inside = |at: gpui_kit::Point<Pixels>| at.min(&far).max(&clear.origin);
    let left = match in_the_middle {
        true => about.center().x - panel.width / 2.,
        false => about.left() + px(INDENT),
    };
    let below = about.bottom() + px(GAP);
    if below <= far.y {
        return inside(point(left, below));
    }
    let above = about.top() - px(GAP) - panel.height;
    if above >= clear.top() {
        return inside(point(left, above));
    }
    let top = about.center().y - panel.height / 2.;
    let after = about.right() + px(GAP);
    let before = about.left() - px(GAP) - panel.width;
    inside(match (after <= far.x, before >= clear.left()) {
        (true, _) => point(after, top),
        (false, true) => point(before, top),
        _ => point(left, below),
    })
}

impl Now {
    pub(super) fn look_in_list(
        &mut self,
        thing: Thing,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let opener = match thing {
            Thing::Instance(_) => &self.instances,
            Thing::Agent(_) => &self.agents,
        };
        self.look_at(thing, false, opener.clone(), window, cx);
    }

    pub(super) fn look_in_picture(
        &mut self,
        item: &Item,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let thing = match item {
            Item::Instance(key) => Thing::Instance(key.clone()),
            Item::Agent(at) => match self.facts.agents.get(*at) {
                Some((agent, _)) => Thing::Agent(*agent),
                None => return,
            },
        };
        let opener = window.focused(cx);
        let opener = opener.unwrap_or_else(|| self.facts.entry.clone());
        self.look_at(thing, true, opener, window, cx);
    }

    fn look_at(
        &mut self,
        thing: Thing,
        pictured: bool,
        opener: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // An open question comes first.
        if window.has_active_dialog(cx) {
            return;
        }
        let look = Look {
            thing,
            pictured,
            opener,
            entered: false,
        };
        // The last one is what the owner came for.
        if let Some(focus) = self.look_handles(&look).pop() {
            window.focus(&focus, cx);
            self.look = Some(look);
            cx.notify();
        }
    }

    fn row(&self, key: &InstanceKey) -> Option<Arc<Instance>> {
        let data = self.facts.instances.as_ref()?;
        data.rows.iter().find(|row| row.key() == *key).cloned()
    }

    /// The controls of the panel, or none if what it is about is gone.
    pub(super) fn look_handles(&self, look: &Look) -> Vec<FocusHandle> {
        let (there, goes) = match &look.thing {
            Thing::Instance(key) => (self.row(key).is_some(), true),
            Thing::Agent(agent) => (
                self.facts.agents.iter().any(|(a, _)| a == agent),
                self.facts.can.connect_agent,
            ),
        };
        let handles = [Some(&self.close), goes.then_some(&self.go_on)];
        let handles = handles.into_iter().flatten().filter(|_| there);
        handles.cloned().collect()
    }

    /// Where the others of its kind are.
    pub(super) fn list_of(&self, look: &Look) -> Option<FocusHandle> {
        match look.thing {
            Thing::Instance(_) => {
                let rows = &self.facts.instances.as_ref()?.rows;
                (!rows.is_empty()).then(|| self.instances.clone())
            }
            Thing::Agent(_) => (!self.facts.agents.is_empty()).then(|| self.agents.clone()),
        }
    }

    /// The panel closes when its instance or agent is gone, and when the owner
    /// goes on elsewhere, so that it never covers what has the focus.
    pub(super) fn keep_look(&mut self, window: &Window) {
        let Some(look) = &self.look else { return };
        let gone = self.look_handles(look).is_empty();
        let inside = [&self.close, &self.go_on];
        let inside = inside.iter().any(|handle| handle.is_focused(window));
        if gone || look.entered && !inside {
            self.look = None;
            // The list has the focus now, and can be out of view.
            self.follow |= gone;
        } else if let Some(look) = &mut self.look {
            look.entered = inside;
        }
    }

    /// The opener has the focus again, unless it went away in the meantime.
    fn close_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.look = None;
        let gone = self.all_focus().any(|handle| handle.is_focused(window));
        let handles = self.focus_handles(window, cx);
        if gone && !handles.iter().any(|handle| handle.is_focused(window)) {
            window.focus(&self.facts.entry.clone(), cx);
        }
        cx.notify();
    }

    fn says(&self, thing: &Thing, saying: &Saying) -> Option<Says> {
        // The gray of old data is never the only sign.
        let called = |current: &'static str, now: bool| if now { current } else { "Last known" };
        match thing {
            Thing::Instance(key) => {
                let instance = self.row(key)?;
                let stale = saying.stale.as_deref();
                let making = self.facts.instances.as_ref()?.making.as_ref() == Some(key);
                let status = word(&instance, making && stale.is_none());
                let status = format!("{status}{}", stale.unwrap_or_default());
                let cell = |column| SharedString::from(instances::cell(&instance, column));
                let mut facts = vec![
                    (called("Status", stale.is_none()), status.into()),
                    ("Project", cell(1)),
                    ("Type", cell(2)),
                ];
                if instance.image.is_some() {
                    facts.push(("Image", cell(4)));
                }
                Some(Says {
                    title: cell(0),
                    facts,
                    note: None,
                    go_on: Some((
                        format!("Show in {}", cell(1)).into(),
                        Ask::Go(Place::Details(instance)),
                    )),
                })
            }
            Thing::Agent(agent) => {
                let agents = &self.facts.agents;
                let (_, standing) = *agents.iter().find(|(a, _)| a == agent)?;
                let words = self.facts.agent_route.words(*agent);
                let mut facts = vec![(
                    called("Access", self.facts.is_ready()),
                    words.standing(standing).into(),
                )];
                if let Standing::HasAccess { expires, .. } = standing
                    && let Some(day) = day(expires, TimeZone::system())
                {
                    facts.push((words.expiry(), day.into()));
                }
                let manages = self.facts.can.connect_agent;
                Some(Says {
                    title: agent_name(*agent).into(),
                    facts,
                    note: words.panel(standing),
                    go_on: manages.then(|| ("Manage…".into(), Ask::Agent(*agent))),
                })
            }
        }
    }

    /// Over the whole page, which waits below it. A press beside the panel
    /// only closes it, and the page still scrolls.
    pub(super) fn small_panel(
        &self,
        saying: &Saying,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let look = self.look.as_ref()?;
        let says = self.says(&look.thing, saying)?;
        let p = palette(cx);
        let view = cx.weak_entity();
        let (close, go_on, opener) = (self.close.clone(), self.go_on.clone(), look.opener.clone());
        let (back, before) = (opener.clone(), opener.clone());
        let panel = move || {
            let view = view.clone();
            let (leave, go, before) = (view.clone(), view, before.clone());
            let facts = says.facts.iter();
            let facts = facts.map(|(field, value)| Fact::new(*field, value.clone()));
            let panel = SmallPanel::new(says.title.clone(), &close, &opener, move |window, cx| {
                let _ = leave.update(cx, |view, cx| view.close_look(window, cx));
            })
            .child(FactList::new(facts))
            .children(says.note.as_deref().map(|note| text("panel-note", note, p)));
            match says.go_on.clone() {
                None => panel,
                Some((label, ask)) => panel.button(
                    Action::new("panel-go-on", label, &go_on).on_press(move |_, window, cx| {
                        // The owner can come back from there.
                        before.focus(window, cx);
                        let _ = go.update(cx, |view, cx| {
                            view.close_look(window, cx);
                            cx.emit(ask.clone());
                        });
                    }),
                ),
            }
        };
        let (laid, thing, pictured) = (self.laid.clone(), look.thing.clone(), look.pictured);
        let item = match &thing {
            Thing::Instance(key) => Some(Item::Instance(key.clone())),
            Thing::Agent(agent) => {
                let at = self.facts.agents.iter().position(|(a, _)| a == agent);
                at.map(Item::Agent)
            }
        };
        let at = match &thing {
            Thing::Instance(key) => saying.rows.iter().position(|row| row.key() == *key),
            Thing::Agent(agent) => self.facts.agents.iter().position(|(a, _)| a == agent),
        };
        let about = move || {
            let spot = item.as_ref().filter(|_| pictured);
            if let Some(spot) = spot.and_then(|item| laid.spots.borrow().get(item).copied()) {
                return (spot, true);
            }
            let list = match thing {
                Thing::Instance(_) => laid.list.get(),
                Thing::Agent(_) => laid.agents.get(),
            };
            let top = list.top() + px(TITLE + at.unwrap_or(0) as f32 * ROW);
            let row = Bounds::new(point(list.left(), top), size(list.size.width, px(ROW)));
            (row, false)
        };
        let placed = canvas(
            move |page, window, cx| {
                let clear = Bounds::from_corners(
                    point(page.left() + px(EDGE), page.top() + px(theme::HEADER)),
                    page.bottom_right() - point(px(EDGE), px(EDGE)),
                );
                let mut shown = panel().into_any_element();
                let free = size(AvailableSpace::MaxContent, AvailableSpace::MinContent);
                let mut area = shown.layout_as_root(free, window, cx);
                if area.height > clear.size.height {
                    // Its middle scrolls.
                    let high = div().h(clear.size.height).child(panel());
                    shown = high.into_any_element();
                    area = shown.layout_as_root(free, window, cx);
                }
                let (about, in_the_middle) = about();
                let at = place(about, in_the_middle, area, clear);
                shown.prepaint_at(at, window, cx);
                shown
            },
            |_, mut shown, window, cx| shown.paint(window, cx),
        );
        let beside = cx.listener(move |view, _, window, cx| {
            back.focus(window, cx);
            view.close_look(window, cx);
        });
        Some(
            div()
                .id("beside-panel")
                .absolute()
                .inset_0()
                .block_mouse_except_scroll()
                .on_mouse_down(MouseButton::Left, beside)
                .child(placed.size_full()),
        )
    }
}

#[cfg(test)]
#[path = "look_tests.rs"]
mod tests;
