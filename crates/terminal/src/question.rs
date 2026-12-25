//! The question before a paste that could run at once.
use crate::{paste::Paste, view::FONT};
use gpui_kit::{
    base::FocusTrapElement,
    component::{ActiveTheme, button::Button, button::ButtonVariants},
    prelude::*,
    *,
};
use std::rc::Rc;

pub const CONTEXT: &str = "TerminalQuestion";
gpui_kit::actions!(terminal, [Dismiss]);

pub enum Question {
    Paste(Paste),
    TooLong,
}

/// What the owner chose. Escape is the same as not pasting.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Paste,
    Close,
}

impl Question {
    pub fn title(&self) -> String {
        match self {
            Self::Paste(paste) if paste.lines() == 1 => "Paste 1 line?".into(),
            Self::Paste(paste) => format!("Paste {} lines?", paste.lines()),
            Self::TooLong => "Too much to paste".into(),
        }
    }

    fn detail(&self) -> &'static str {
        match self {
            Self::Paste(_) => "Each line can run as soon as it is pasted.",
            Self::TooLong => "A paste can hold up to 1 MiB. Nothing was pasted.",
        }
    }

    /// `focus` is for the button that changes nothing.
    pub fn render<F: Fn(Choice, &mut Window, &mut App) + 'static>(
        &self,
        area: &FocusHandle,
        focus: &FocusHandle,
        choose: F,
        cx: &App,
    ) -> impl IntoElement + use<F> {
        let theme = cx.theme();
        let choose = Rc::new(choose);
        let on = |choice: Choice| {
            let choose = choose.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| choose(choice, window, cx)
        };
        let title = self.title();
        let close = Button::new("close")
            .label(match self {
                Self::Paste(_) => "Cancel",
                Self::TooLong => "Close",
            })
            .track_focus(focus)
            .on_click(on(Choice::Close));
        let mut buttons = div().flex().justify_end().gap_2().child(close);
        let mut lines = None;
        if let Self::Paste(paste) = self {
            let confirm = Button::new("paste")
                .primary()
                .label("Paste")
                .on_click(on(Choice::Paste));
            buttons = buttons.child(confirm);
            let (shown, more) = paste.first();
            let text = |i: usize, line: String| {
                div()
                    .id(("line", i))
                    .role(Role::Label)
                    .aria_label(line.clone())
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    // An empty line keeps its height.
                    .child(if line.is_empty() { " ".into() } else { line })
            };
            let rest = match more {
                0 => None,
                1 => Some("and 1 more line".to_owned()),
                n => Some(format!("and {n} more lines")),
            };
            lines = Some(
                div()
                    .p_2()
                    .rounded(px(8.))
                    .bg(theme.muted)
                    .font_family(FONT)
                    .text_size(px(13.))
                    .children(shown.into_iter().enumerate().map(|(i, l)| text(i, l)))
                    .when_some(rest, |d, rest| {
                        d.child(text(usize::MAX, rest).text_color(theme.muted_foreground))
                    }),
            );
        }
        let escape = choose.clone();
        div()
            .absolute()
            .inset_0()
            // Clicks do not reach the terminal and do not answer.
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .bg(theme.background.opacity(0.7))
            .child(
                div()
                    .id("paste-question")
                    .key_context(CONTEXT)
                    .on_action(move |_: &Dismiss, window, cx| escape(Choice::Close, window, cx))
                    .debug_selector(|| "paste-question".into())
                    .role(Role::AlertDialog)
                    .aria_label(title.clone())
                    .aria_description(self.detail())
                    .w_full()
                    .max_w(px(420.))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.popover)
                    .text_color(theme.popover_foreground)
                    .text_size(px(14.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                    .children(lines)
                    .child(
                        div()
                            .text_color(theme.muted_foreground)
                            .child(self.detail()),
                    )
                    .child(buttons)
                    .focus_trap("paste-question", area),
            )
    }
}
