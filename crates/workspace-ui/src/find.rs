//! Find. It is not there yet: while this says "not ready", no page, menu or
//! key mentions it.
use crate::Workspace;
use gpui_kit::{Context, Window};

/// Whether the frame offers Find.
pub const READY: bool = false;

/// The owner asked for Find.
pub(crate) fn open(_: &mut Workspace, _: &mut Window, _: &mut Context<Workspace>) {}
