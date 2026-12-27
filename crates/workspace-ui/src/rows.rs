//! Rows of one height, in a page that scrolls. Only those in view are drawn,
//! so that a list can have thousands.
use gpui_kit::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId,
    Pixels, Style, Window, point, px, relative, size,
};
use std::ops::Range;

type Draw = Box<dyn FnMut(usize, &mut Window, &mut App) -> AnyElement>;

pub(crate) struct Rows {
    count: usize,
    height: f32,
    gap: f32,
    keep: Option<usize>,
    draw: Draw,
}

impl Rows {
    pub(crate) fn new(
        count: usize,
        height: f32,
        draw: impl FnMut(usize, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            count,
            height,
            gap: 0.,
            keep: None,
            draw: Box::new(draw),
        }
    }

    pub(crate) fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Draw this row also out of view, because it has the focus.
    pub(crate) fn keep(mut self, row: Option<usize>) -> Self {
        self.keep = row.filter(|row| *row < self.count);
        self
    }

    fn total(&self) -> f32 {
        let gaps = self.count.saturating_sub(1) as f32;
        self.count as f32 * self.height + gaps * self.gap
    }

    /// The rows that touch the part from `top` to `bottom`.
    fn within(&self, top: f32, bottom: f32) -> Range<usize> {
        let pitch = self.height + self.gap;
        let end = ((bottom / pitch).ceil().max(0.) as usize).min(self.count);
        let start = ((top / pitch).floor().max(0.) as usize).min(end);
        start..end
    }
}

impl Element for Rows {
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
        style.size.height = px(self.total()).into();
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
        let seen = self.within(from_top(seen.top()), from_top(seen.bottom()));
        let keep = self.keep.filter(|row| !seen.contains(row));
        // In their order, which the keyboard and assistive technology follow.
        let before = keep.filter(|row| *row < seen.start);
        let after = keep.filter(|row| *row >= seen.end);
        let pitch = self.height + self.gap;
        let rows = before.into_iter().chain(seen).chain(after);
        rows.map(|row| {
            let mut element = (self.draw)(row, window, cx);
            let space = size(bounds.size.width, px(self.height)).map(Into::into);
            element.layout_as_root(space, window, cx);
            let at = point(bounds.left(), bounds.top() + px(row as f32 * pitch));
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
        rows: &mut Vec<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        for row in rows {
            row.paint(window, cx);
        }
    }
}

#[test]
fn only_the_rows_in_view_are_drawn() {
    let rows = |count| Rows::new(count, 32., |_, _, _| unreachable!()).gap(1.);
    assert_eq!(rows(0).total(), 0.);
    assert_eq!(rows(60).total(), 60. * 33. - 1.);
    assert_eq!(rows(60).within(0., 330.), 0..10);
    assert_eq!(rows(60).within(40., 331.), 1..11);
    assert_eq!(rows(60).within(-100., 100.), 0..4);
    assert_eq!(rows(60).within(-100., -10.), 0..0);
    assert_eq!(rows(60).within(1900., 9000.), 57..60);
    assert_eq!(rows(60).within(9000., 9100.), 60..60);
    assert_eq!(rows(3).keep(Some(3)).keep, None);
}
