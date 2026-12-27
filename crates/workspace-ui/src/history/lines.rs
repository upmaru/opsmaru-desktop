//! Requests below the headings of their days, in a part that scrolls. Only
//! those in view are drawn, because there can be 50,000.
use super::days::Day;
use gpui_kit::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId,
    Pixels, ScrollHandle, Style, Window, point, px, relative, size,
};
use std::{ops::Range, rc::Rc};

pub(super) const ROW: f32 = 50.;
pub(super) const HEADING: f32 = 30.;
/// The focus ring of the list and some space, at its edges.
const RING: f32 = 10.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    Day(usize),
    Row(usize),
}

/// Where each line is.
#[derive(Clone, Debug, Default)]
pub(super) struct Places {
    days: Rc<[Day]>,
    rows: usize,
}

impl Places {
    pub(super) fn new(days: Vec<Day>, rows: usize) -> Self {
        Self {
            days: days.into(),
            rows,
        }
    }

    pub(super) fn days(&self) -> &[Day] {
        &self.days
    }

    fn height(&self) -> f32 {
        self.rows as f32 * ROW + self.days.len() as f32 * HEADING
    }

    fn top_of_day(&self, day: usize) -> f32 {
        self.days[day].first as f32 * ROW + day as f32 * HEADING
    }

    /// The day of a request.
    fn day(&self, row: usize) -> usize {
        self.days
            .partition_point(|day| day.first <= row)
            .saturating_sub(1)
    }

    pub(super) fn top(&self, row: usize) -> f32 {
        row as f32 * ROW + (self.day(row) + 1) as f32 * HEADING
    }

    /// The first request that ends below this height.
    pub(super) fn at(&self, y: f32) -> usize {
        let (mut from, mut to) = (0, self.rows);
        while from < to {
            let row = usize::midpoint(from, to);
            match self.top(row) + ROW > y {
                true => to = row,
                false => from = row + 1,
            }
        }
        from
    }

    /// The requests that touch this part, and the days whose heading does.
    fn within(&self, top: f32, bottom: f32) -> (Range<usize>, Range<usize>) {
        let first = self.at(top);
        let mut end = self.at(bottom);
        if end < self.rows && self.top(end) < bottom {
            end += 1;
        }
        // The first day for which this is true. It then is for all later ones.
        let day = |found: &dyn Fn(f32) -> bool| {
            let (mut from, mut to) = (0, self.days.len());
            while from < to {
                let day = usize::midpoint(from, to);
                match found(self.top_of_day(day)) {
                    true => to = day,
                    false => from = day + 1,
                }
            }
            from
        };
        let headings = day(&|at| at + HEADING > top)..day(&|at| at >= bottom);
        (
            first..end.max(first),
            headings.start..headings.end.max(headings.start),
        )
    }

    /// Scroll until this request is whole and clear of the focus ring, with the
    /// heading above it if it is the first of its day.
    pub(super) fn reveal(&self, row: usize, scroll: &ScrollHandle) {
        let height = scroll.bounds().size.height.as_f32();
        let top = self.top(row);
        let first = self.days.get(self.day(row)).is_some_and(|d| d.first == row);
        let above = if first { top - HEADING } else { top - RING };
        let now = -scroll.offset().y.as_f32();
        let y = if above < now {
            above
        } else if top + ROW + RING > now + height {
            top + ROW + RING - height
        } else {
            return;
        };
        scroll.set_offset(point(px(0.), px(-y.max(0.))));
    }
}

type Draw = Box<dyn FnMut(Line, &mut Window, &mut App) -> AnyElement>;

pub(super) struct Lines {
    places: Places,
    keep: Option<usize>,
    draw: Draw,
}

impl Lines {
    /// `keep` is drawn also out of view, because assistive technology is there.
    pub(super) fn new(
        places: Places,
        keep: Option<usize>,
        draw: impl FnMut(Line, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            keep: keep.filter(|row| *row < places.rows),
            places,
            draw: Box::new(draw),
        }
    }
}

impl Element for Lines {
    type RequestLayoutState = ();
    type PrepaintState = Vec<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = px(self.places.height()).into();
        style.flex_shrink = 0.;
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let seen = window.content_mask().bounds;
        let from_top = |y: Pixels| (y - bounds.top()).as_f32();
        let (rows, days) = self
            .places
            .within(from_top(seen.top()), from_top(seen.bottom()));
        let keep = self.keep.filter(|row| !rows.contains(row));
        let row = |row| (self.places.top(row), ROW, Line::Row(row));
        let mut lines: Vec<_> = rows.chain(keep).map(row).collect();
        lines.extend(days.map(|day| (self.places.top_of_day(day), HEADING, Line::Day(day))));
        // As they are read.
        lines.sort_by(|a, b| a.0.total_cmp(&b.0));
        lines
            .into_iter()
            .map(|(top, height, line)| {
                let mut element = (self.draw)(line, window, cx);
                let space = size(bounds.size.width, px(height)).map(Into::into);
                element.layout_as_root(space, window, cx);
                let at = point(bounds.left(), bounds.top() + px(top));
                element.prepaint_at(at, window, cx);
                element
            })
            .collect()
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        lines: &mut Vec<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        for line in lines {
            line.paint(window, cx);
        }
    }
}

#[test]
fn only_the_lines_in_view_are_drawn() {
    let day = |first| Day { date: None, first };
    let places = Places::new(vec![day(0), day(2)], 5);
    // A heading, two requests, a heading and three.
    assert_eq!(places.height(), 5. * ROW + 2. * HEADING);
    let tops: Vec<_> = (0..5).map(|row| places.top(row)).collect();
    assert_eq!(tops, [30., 80., 160., 210., 260.]);
    assert_eq!(places.within(0., 30.), (0..0, 0..1));
    assert_eq!(places.within(0., 31.), (0..1, 0..1));
    assert_eq!(places.within(30., 130.), (0..2, 1..1));
    assert_eq!(places.within(79., 131.), (0..2, 1..2));
    assert_eq!(places.within(130., 160.), (2..2, 1..2));
    assert_eq!(places.within(161., 900.), (2..5, 2..2));
    assert_eq!(places.within(-90., -10.), (0..0, 0..0));
    assert_eq!(places.within(900., 990.), (5..5, 2..2));
    assert_eq!(Places::default().within(0., 900.), (0..0, 0..0));
    assert_eq!((places.at(0.), places.at(80.), places.at(130.)), (0, 1, 2));
}
