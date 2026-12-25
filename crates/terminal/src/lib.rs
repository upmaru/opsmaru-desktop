//! A terminal that knows nothing about where its bytes come from. It opens no
//! connection and starts no program. The host gives output to
//! [`Output::send`] and gets input as [`Event::Input`].
//!
//! The output is untrusted and all content is private. See decisions 10 and 11
//! of `add-macus-instance-terminal`.
mod access;
pub mod colors;
mod content;
mod engine;
mod glyphs;
mod guard;
mod input;
mod keys;
mod paste;
mod question;
mod view;

pub use content::Content;
pub use engine::{Closed, Engine, Output, SCROLLBACK, Session, Size};
pub use view::{Event, State, Terminal, init};

// The tests here share their page with those in `tests`.
#[cfg(test)]
extern crate self as terminal;
