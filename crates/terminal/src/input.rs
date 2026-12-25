//! Text from the keyboard layout and from input methods.
use crate::view::{Terminal, shape};
use gpui_kit::*;
use std::ops::Range;

/// Text an input method is still composing, with its selection in UTF-16.
#[derive(Clone)]
pub struct Composed {
    pub text: String,
    pub selected: Range<usize>,
}

/// GPUI's own handler offers accents when a key is held. Here it repeats.
pub struct Input(pub Entity<Terminal>);

impl InputHandler for Input {
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        cx: &mut App,
    ) -> Option<UTF16Selection> {
        let composed = self.0.read(cx).composed.as_ref();
        Some(UTF16Selection {
            range: composed.map_or(0..0, |c| c.selected.clone()),
            reversed: false,
        })
    }

    fn marked_text_range(&mut self, _: &mut Window, cx: &mut App) -> Option<Range<usize>> {
        let composed = self.0.read(cx).composed.as_ref()?;
        Some(0..composed.text.encode_utf16().count())
    }

    /// Only text being composed. What the program shows is not offered.
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        cx: &mut App,
    ) -> Option<String> {
        let text = &self.0.read(cx).composed.as_ref()?.text;
        let units: Vec<u16> = text.encode_utf16().collect();
        String::from_utf16(units.get(range)?).ok()
    }

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut App,
    ) {
        self.0.update(cx, |view, cx| view.accept(text, cx));
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut App,
    ) {
        let end = text.encode_utf16().count();
        let composed = (!text.is_empty()).then(|| Composed {
            text: text.to_owned(),
            selected: selected.unwrap_or(end..end),
        });
        self.0.update(cx, |view, cx| view.compose(composed, cx));
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |view, cx| view.compose(None, cx));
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
        let mut caret = view.caret()?;
        if let Some(composed) = &view.composed {
            let units: Vec<u16> = composed.text.encode_utf16().take(range.start).collect();
            let before = String::from_utf16_lossy(&units);
            caret.origin.x += shape(before, window).width;
        }
        Some(caret)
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
