//! A page with a control on each side of the terminal, in Kit's own root.
#![allow(dead_code)]
use gpui_kit::{base::Root, component::button::Button, prelude::*, *};
use std::{cell::RefCell, rc::Rc};
use terminal::{
    colors::DARK,
    engine::{Engine, Output, Session, Size},
    view::{self, Terminal},
};

gpui_kit::actions!(page, [Back]);

pub const FONT: &[u8] =
    include_bytes!("../../../workspace-ui/assets/fonts/JetBrainsMono-Regular.ttf");

pub struct Page {
    pub terminal: Entity<Terminal>,
    pub backs: usize,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .key_context("Page")
            .on_action(cx.listener(|this, _: &Back, _, _| this.backs += 1))
            .child(Button::new("before").label("Before"))
            .child(div().flex_1().min_h_0().child(self.terminal.clone()))
            .child(Button::new("after").label("After"))
    }
}

pub type Sent = Rc<RefCell<Vec<u8>>>;

pub struct Built {
    pub root: Entity<Root>,
    pub page: Entity<Page>,
    pub terminal: Entity<Terminal>,
    pub session: Session,
    pub output: Output,
    pub sent: Sent,
}

pub fn initialize(cx: &mut App) {
    gpui_kit::init(cx);
    cx.text_system().add_fonts(vec![FONT.into()]).unwrap();
    cx.bind_keys([KeyBinding::new("escape", Back, Some("Page"))]);
    view::init(cx);
}

pub fn build(window: &mut Window, cx: &mut App) -> Built {
    let engine = Engine::new(
        Size {
            columns: 80,
            rows: 24,
        },
        DARK,
    );
    let (session, output) = Session::start(engine, |_| {});
    // GPUI's test scheduler takes no wake from another thread after its test.
    std::mem::forget(output.clone());
    let sent = Sent::default();
    let sink = sent.clone();
    let terminal = cx.new(|cx| {
        let send = move |bytes: &[u8]| sink.borrow_mut().extend_from_slice(bytes);
        Terminal::new(session.clone(), "web", DARK, send, cx)
    });
    let page = cx.new(|_| Page {
        terminal: terminal.clone(),
        backs: 0,
    });
    let root = cx.new(|cx| Root::new(page.clone(), window, cx));
    Built {
        root,
        page,
        terminal,
        session,
        output,
        sent,
    }
}

pub struct Shell(pub Entity<Root>);

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.clone()
    }
}
