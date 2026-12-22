//! Typed operations on the helper packaged with the Macus desktop.
//! No caller can select a program, pass raw arguments or override the state.
#[cfg(any(target_os = "macos", test))]
mod location;
#[cfg(any(target_os = "macos", test))]
mod protocol;
#[cfg(any(target_os = "macos", test))]
pub use location::{Folder, Location, Refusal};
#[cfg(any(target_os = "macos", test))]
pub use protocol::{Executable, Failure, Installation, Outcome, Request, decode};

#[cfg(target_os = "macos")]
mod runner;
#[cfg(target_os = "macos")]
pub use runner::{Error, Operation, Stream, check, default_state};
