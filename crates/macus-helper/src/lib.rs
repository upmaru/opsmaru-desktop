//! Typed operations on the helper packaged with the Macus desktop.
//! No caller can select a program or pass raw arguments. Only the app's own
//! enrollment token and the access of agents can target a state other than the
//! default.
#[cfg(any(target_os = "macos", test))]
mod agents;
#[cfg(target_os = "macos")]
mod detach;
#[cfg(target_os = "macos")]
mod diagnostics;
#[cfg(any(target_os = "macos", test))]
mod location;
#[cfg(any(target_os = "macos", test))]
mod plan;
#[cfg(any(target_os = "macos", test))]
mod progress;
#[cfg(any(target_os = "macos", test))]
mod protocol;
#[cfg(any(target_os = "macos", test))]
mod status;
#[cfg(any(target_os = "macos", test))]
pub use agents::AgentRequest;
#[cfg(any(target_os = "macos", test))]
pub use location::{Folder, Location, Refusal};
#[cfg(any(target_os = "macos", test))]
pub use progress::Record;
#[cfg(any(target_os = "macos", test))]
pub use protocol::{Executable, Failure, Installation, Outcome, Request, Token, decode};

#[cfg(any(target_os = "macos", test))]
pub use status::Status;

#[cfg(target_os = "macos")]
mod runner;
#[cfg(target_os = "macos")]
mod state;
#[cfg(target_os = "macos")]
pub use detach::{Begun, Start};
#[cfg(target_os = "macos")]
pub use runner::{Error, Operation, Stream, agent_command, check, default_state};
#[cfg(target_os = "macos")]
pub use state::Setup;
