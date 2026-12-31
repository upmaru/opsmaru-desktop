//! The instances of a project as pictures, and where the owner is among them.
//! The list shows the same instances and shares that place.
use super::{platform::Platform, *};
use crate::{
    parts::{DetailsPanel, StateLabel},
    rows::Rows,
    scene::{self, Kind, TILE, Tile},
    scroll::bring_into_view,
    status::Meaning,
};
use gpui_kit::{ClickEvent, Div, SharedString, Stateful, WeakEntity, canvas};
use observation::InstanceRows;
use std::{cell::Cell, sync::Arc};

/// Room for the picture with its platform and the outline of the focus.
pub(super) const WIDTH: f32 = 188.;
pub(super) const HEIGHT: f32 = 216.;
/// Between two tiles side by side.
pub(super) const BESIDE: f32 = 2.;
/// Above each row. Nothing of a tile reaches into it.
pub(super) const GAP: f32 = 8.;
/// Where the picture has its origin in a tile, and where in its own area.
pub(super) const ORIGIN: [f32; 2] = [WIDTH / 2., 104.];
const IN_PICTURE: [f32; 2] = [TILE[0] / 2., 99.];
/// From the top of a tile to its name.
pub(super) const NAME: f32 = 164.;
/// The pointer is over a tile, also over its name or state.
const HOVER: &str = "tile";

/// How the page shows its instances. It holds until the app quits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Look {
    #[default]
    Tiles,
    List,
}

/// How many tiles are side by side.
fn columns(width: f32) -> usize {
    (((width + BESIDE) / (WIDTH + BESIDE)).floor() as usize).max(1)
}

/// Where a key leads from this tile.
fn step(key: &str, at: usize, count: usize, columns: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match key {
        "left" => at.saturating_sub(1),
        "right" => (at + 1).min(last),
        "up" => at.checked_sub(columns).unwrap_or(at),
        // The last row can be shorter.
        "down" if at / columns < last / columns => (at + columns).min(last),
        "down" => at,
        "home" => 0,
        "end" => last,
        _ => return None,
    })
}

/// The instance that the keys start from. The owner has selected it, or only
/// got there. It stays the same one when others come and go.
#[derive(Default)]
pub(crate) struct Cursor {
    at: Option<(usize, InstanceKey)>,
    selected: bool,
}

impl Cursor {
    pub(crate) fn at(&self) -> usize {
        self.at.as_ref().map_or(0, |(at, _)| *at)
    }

    pub(crate) fn selected(&self) -> Option<usize> {
        self.at
            .as_ref()
            .filter(|_| self.selected)
            .map(|(at, _)| *at)
    }

    pub(crate) fn go(&mut self, at: usize, rows: &InstanceRows, select: bool) {
        self.at = rows.get(at).map(|row| (at, row.key()));
        self.selected = select && self.at.is_some();
    }

    /// Keep the place, with nothing selected.
    pub(crate) fn let_go(&mut self) {
        self.selected = false;
    }

    /// Find the instance in these rows. If it is gone, no other one is
    /// selected in its place.
    pub(crate) fn settle(&mut self, rows: &InstanceRows) {
        let Some((at, key)) = &self.at else {
            return self.go(0, rows, false);
        };
        // Usually it has not moved.
        if rows.get(*at).is_some_and(|row| row.key() == *key) {
            return;
        }
        let found = rows.iter().position(|row| row.key() == *key);
        let near = (*at).min(rows.len().saturating_sub(1));
        self.go(
            found.unwrap_or(near),
            rows,
            self.selected && found.is_some(),
        );
    }
}

/// The state of an instance as both looks show it.
pub(crate) struct Condition {
    pub(crate) word: String,
    meaning: Meaning,
    picture: scene::State,
    past: bool,
}

impl Condition {
    /// `past` if the list is not current. `making` while this app has the
    /// instance created.
    pub(crate) fn of(instance: &Instance, making: bool, past: bool) -> Self {
        let word = visible(&instance.status);
        let word = match word.trim() {
            "" => "Unknown",
            _ if making && !past => "Creating",
            word => word,
        };
        let meaning = match word {
            _ if past => Meaning::Stale,
            "Running" | "Ready" => Meaning::Healthy,
            "Creating" if making => Meaning::Progress,
            "Starting" | "Stopping" | "Aborting" | "Freezing" | "Thawed" => Meaning::Progress,
            "Error" => Meaning::Failed,
            _ => Meaning::Neutral,
        };
        let picture = match word {
            "Creating" if making => scene::State::Creating,
            "Running" | "Ready" => scene::State::Running,
            "Stopped" => scene::State::Stopped,
            _ => scene::State::Other,
        };
        Self {
            word: word.to_owned(),
            meaning,
            picture,
            past,
        }
    }

    pub(crate) fn spoken(&self) -> String {
        match self.past {
            true => format!("{}, last known", self.word),
            false => self.word.clone(),
        }
    }

    pub(crate) fn label(&self) -> StateLabel {
        StateLabel::new(self.meaning, self.word.clone())
    }

    /// The same where nothing else says that it is not current.
    pub(crate) fn whole_label(&self) -> StateLabel {
        StateLabel::new(self.meaning, self.spoken())
    }
}

/// The tiles as last drawn.
#[derive(Default)]
pub(crate) struct Grid {
    columns: usize,
    /// How much of them is above the top of the page.
    hidden: Rc<Cell<f32>>,
}

impl Grid {
    /// The first instance whose whole tile is in view.
    pub(crate) fn first(&self) -> usize {
        let rows = (self.hidden.get() - GAP) / (GAP + HEIGHT);
        rows.ceil().max(0.) as usize * self.columns
    }
}

/// What the tiles have in common in a drawing.
struct Shared {
    view: WeakEntity<Projects>,
    rows: InstanceRows,
    making: Option<InstanceKey>,
    past: bool,
    focus: FocusHandle,
    scroll: ScrollHandle,
    at: usize,
    selected: Option<usize>,
    follow: bool,
}

impl Shared {
    fn tile(&self, index: usize, window: &Window, cx: &App) -> impl IntoElement + use<> {
        let p = palette(cx);
        let instance = self.rows[index].clone();
        let making = self.making.as_ref() == Some(&instance.key());
        let state = Condition::of(&instance, making, self.past);
        let on = self.selected == Some(index);
        let id = SharedString::from(format!("tile-{}/{}", instance.project, instance.name));
        let selector = id.to_string();
        let name = instances::cell(&instance, 0);
        // The picture says what it is.
        let words = [name.clone(), instances::cell(&instance, 2), state.spoken()];
        let picture = Tile::new(Kind::of(&instance.kind), state.picture).last_known(self.past);
        let contrast = cx.try_global::<theme::Material>() == Some(&theme::Material::Contrast);
        let view = self.view.clone();
        div()
            .id(id)
            .group(HOVER)
            .debug_selector(move || selector)
            .relative()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .items_center()
            .gap(px(2.))
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .px(px(8.))
            .pt(px(NAME))
            .cursor_default()
            .role(Role::ListBoxOption)
            .aria_label(words.join(", "))
            .aria_selected(on)
            .aria_position_in_set(index + 1)
            .aria_size_of_set(self.rows.len())
            // The picture stands on what is drawn before it.
            .children(match on {
                true => Some(Platform::selected(p).draw(ORIGIN)),
                false => Platform::resting(contrast, p).map(|rest| rest.draw(ORIGIN)),
            })
            .when(!on, |s| {
                let hovered = Platform::hovered(contrast, p).draw(ORIGIN);
                let layer = div().absolute().inset_0().invisible();
                s.child(layer.group_hover(HOVER, |s| s.visible()).child(hovered))
            })
            .when(self.at == index, |s| {
                let ring = theme::focus_ring(&self.focus, window, cx);
                s.children(ring.map(|_| {
                    let ring = div()
                        .absolute()
                        .inset_0()
                        .child(Platform::focus(p).draw(ORIGIN));
                    ring.debug_selector(|| "tile-focus".into())
                }))
            })
            .child(
                div()
                    .debug_selector(move || format!("instance-picture-{index}"))
                    .absolute()
                    .left(px(ORIGIN[0] - IN_PICTURE[0]))
                    .top(px(ORIGIN[1] - IN_PICTURE[1]))
                    .child(picture),
            )
            .child(
                div()
                    .debug_selector(move || format!("instance-cell-{index}-0"))
                    .max_w_full()
                    .truncate()
                    .text_size(px(theme::CONTROL))
                    .line_height(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
            .child(state.label())
            .when(self.at == index, |s| {
                s.track_focus(&self.focus)
                    .when(self.follow, |s| s.child(bring_into_view(&self.scroll)))
            })
            .on_click(move |event: &ClickEvent, window, cx| {
                let _ = view.update(cx, |view, cx| match event.click_count() {
                    1 => view.pick(&instance, window, cx),
                    2 => view.open_listed(instance.clone(), window, cx),
                    _ => {}
                });
            })
    }
}

impl Projects {
    /// The owner selected this tile.
    fn pick(&mut self, instance: &Arc<Instance>, window: &mut Window, cx: &mut Context<Self>) {
        let list = &mut self.instances;
        if let Some(rows) = list.rows()
            && let Some(at) = rows.iter().position(|row| row.same(instance))
        {
            list.cursor.go(at, &rows, true);
            window.focus(&list.tiles, cx);
            cx.notify();
        }
    }

    fn move_in_tiles(&mut self, key: &str, window: &Window, cx: &mut Context<Self>) -> bool {
        let columns = columns(room(window, self.has_details()));
        let list = &mut self.instances;
        let Some(rows) = list.rows() else {
            return false;
        };
        let Some(to) = step(key, list.cursor.at(), rows.len(), columns) else {
            return false;
        };
        list.cursor.go(to, &rows, true);
        list.follow = true;
        cx.notify();
        true
    }

    /// All tiles of the project, in the part of the page that scrolls. After
    /// them stands what waits for the owner, and below the agents that have it.
    pub(crate) fn tiles(
        &mut self,
        data: &Instances,
        follow: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let columns = columns(room(window, self.has_details()));
        let list = &mut self.instances;
        // A tile that is selected or has the focus stays in view when the rows
        // change with the width.
        let held = list.cursor.selected().is_some() || list.tiles.is_focused(window);
        let moved = list.grid.columns != columns && held;
        list.grid.columns = columns;
        let (hidden, scroll) = (list.grid.hidden.clone(), self.scroll.clone());
        let shared = Shared {
            view: cx.weak_entity(),
            rows: data.rows.clone(),
            making: data.making.clone(),
            past: data.state != InstanceState::Current,
            focus: list.tiles.clone(),
            scroll: self.scroll.clone(),
            at: list.cursor.at(),
            selected: list.cursor.selected(),
            follow: follow || moved,
        };
        let (count, at) = (data.rows.len(), shared.at);
        let rows = count.div_ceil(columns);
        let drawn = Rows::new(rows, GAP + HEIGHT, move |row, window, cx| {
            let tiles = row * columns..((row + 1) * columns).min(count);
            div()
                .flex()
                .gap(px(BESIDE))
                .pt(px(GAP))
                .children(tiles.map(|index| shared.tile(index, window, cx)))
                .into_any_element()
        })
        .keep(Some(at / columns));
        let measure =
            move |area: gpui_kit::Bounds<gpui_kit::Pixels>, _: &mut Window, _: &mut App| {
                hidden.set((scroll.bounds().top() - area.top()).as_f32());
            };
        let tiles = div()
            .id("instances")
            .debug_selector(|| "instances".into())
            .role(Role::ListBox)
            .aria_label("Instances")
            .relative()
            .flex_shrink_0()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if !event.keystroke.modifiers.modified()
                    && this.move_in_tiles(&event.keystroke.key, window, cx)
                {
                    cx.stop_propagation();
                }
            }))
            .child(canvas(measure, |_, _, _, _| {}).absolute().size_full())
            .child(drawn);
        let (waiting, more) = self.waiting_after(count, columns, cx);
        let agents = self.agents_part(&self.scroll, window, cx);
        div()
            .id("project-parts")
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(28.))
            .child(
                div()
                    .relative()
                    .flex_shrink_0()
                    .pb(px(more))
                    .child(tiles)
                    .children(waiting),
            )
            .children(agents)
    }
}

/// The width that the page has for its instances, with the details beside them
/// or without.
pub(crate) fn room(window: &Window, details: bool) -> f32 {
    let taken = match details {
        true => DetailsPanel::WIDTH,
        false => 0.,
    };
    (window.viewport_size().width - px(sidebar::WIDTH + 2. * theme::PAGE + taken)).as_f32()
}

#[cfg(test)]
#[path = "tiles_tests.rs"]
mod tests;
