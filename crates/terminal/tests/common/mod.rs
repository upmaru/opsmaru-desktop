//! A page with a control on each side of the terminal, in Kit's own root.
#![allow(dead_code)]
use gpui_kit::{base::Root, component::button::Button, prelude::*, *};
use std::{cell::RefCell, rc::Rc};
use terminal::{Content, Engine, Event, Output, Session, Size, Terminal};

gpui_kit::actions!(page, [Back]);

pub const NAME: &str = "Terminal, web, shell open as root";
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

/// What the terminal asked of its host.
#[derive(Default)]
pub struct Asked {
    pub input: Vec<u8>,
    pub sizes: Vec<Size>,
    pub bells: usize,
}

pub struct Built {
    pub root: Entity<Root>,
    pub page: Entity<Page>,
    pub terminal: Entity<Terminal>,
    pub session: Session,
    pub output: Output,
    pub asked: Rc<RefCell<Asked>>,
}

impl Built {
    /// What was sent to the program since the last call.
    pub fn sent(&self) -> String {
        String::from_utf8(std::mem::take(&mut self.asked.borrow_mut().input)).unwrap()
    }
}

pub fn initialize(cx: &mut App) {
    gpui_kit::init(cx);
    cx.text_system().add_fonts(vec![FONT.into()]).unwrap();
    // Shortcuts of a page that would take keys from the program.
    cx.bind_keys(
        ["escape", "ctrl-a", "ctrl-z", "up", "cmd-["]
            .map(|key| KeyBinding::new(key, Back, Some("Page"))),
    );
    terminal::init(cx);
}

pub fn build(window: &mut Window, cx: &mut App) -> Built {
    let engine = Engine::new(Size {
        columns: 80,
        rows: 24,
    });
    let (session, output) = Session::start(engine, |_: Content| {});
    // GPUI's test scheduler takes no wake from another thread after its test.
    std::mem::forget(output.clone());
    let terminal = cx.new(|cx| Terminal::new(session.clone(), NAME, window, cx));
    let asked = Rc::<RefCell<Asked>>::default();
    let sink = asked.clone();
    cx.subscribe(&terminal, move |_, event, _| {
        let mut asked = sink.borrow_mut();
        match event {
            Event::Input(content) => asked.input.extend_from_slice(content.bytes()),
            Event::Resized(size) => asked.sizes.push(*size),
            Event::Bell => asked.bells += 1,
        }
    })
    .detach();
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
        asked,
    }
}

pub struct Shell(pub Entity<Root>);

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.clone()
    }
}
