mod attach;
mod material;
mod plugin;

use bevy::prelude::*;
pub use attach::*;
pub use material::*;
pub use plugin::*;

pub const OUTLINE_OFFSET: f32 = 4.0;
pub const RING_THICKNESS: f32 = 3.0;
/// How far beyond the node on each side the overlay quad needs to extend to fit the full ring
/// plus its antialiasing falloff.
pub const OVERLAY_MARGIN: f32 = OUTLINE_OFFSET + RING_THICKNESS * 2.0;

/// The "running" ring (see [`attach::sync_running_status_rings`]) sits concentric with, and just
/// outside, the push/pull target ring -- offset by the target ring's own thickness plus a small
/// gap -- so a targeted node that's also currently running shows both rings distinctly rather than
/// them overlapping.
pub const RUNNING_OUTLINE_OFFSET: f32 = OUTLINE_OFFSET + RING_THICKNESS + 2.0;
pub const RUNNING_OVERLAY_MARGIN: f32 = RUNNING_OUTLINE_OFFSET + RING_THICKNESS * 2.0;

/// The "terminal" ring -- red for [`attach::sync_failed_status_rings`], green for
/// [`attach::sync_succeeded_status_rings`] -- sits concentric with, and just outside, the running
/// ring -- same reasoning as [`RUNNING_OUTLINE_OFFSET`] -- so a node that's targeted, was running,
/// and has now finished (either way) can show all three rings distinctly. Shared between the two
/// outcomes rather than each getting its own layer: [`NodeExecStatus::Done`](crate::execution::NodeExecStatus::Done)
/// and `Failed` are mutually exclusive, so a node only ever wears one terminal ring at a time.
/// Unlike the target/running rings, this one persists after the run finishes (nothing clears
/// `ExecutionState::node_status` until the next `RunTarget`), which is the point: it's how you see
/// how a node's last run went after the fact, not just while it's in flight.
pub const TERMINAL_OUTLINE_OFFSET: f32 = RUNNING_OUTLINE_OFFSET + RING_THICKNESS + 2.0;
pub const TERMINAL_OVERLAY_MARGIN: f32 = TERMINAL_OUTLINE_OFFSET + RING_THICKNESS * 2.0;

/// Which role a node currently holds -- also a live [`Component`] on the card entity itself (set
/// by [`attach::attach_target_ring`]), so `editor::commands::RunTarget` (and, in Phase 3, the exec
/// panel's target list) can query for it directly instead of re-deriving it from the CRDT's
/// persisted `node_meta["target_kind"]` every time.
#[derive(Component, Clone, Copy)]
pub enum TargetKind {
    Push,
    Pull,
}

impl TargetKind {
    pub fn direction(self) -> f32 {
        match self {
            TargetKind::Push => 1.0,
            TargetKind::Pull => -1.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TargetKind::Push => "Push target",
            TargetKind::Pull => "Pull target",
        }
    }
}
