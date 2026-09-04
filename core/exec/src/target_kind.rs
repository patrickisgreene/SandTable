use bevy::prelude::*;

/// Which role a node currently holds -- also a live [`Component`] on the card entity itself (set
/// by `widgets::target_status::attach::attach_target_ring`), so `editor::commands::RunTarget`
/// (and the exec panel's target list) can query for it directly instead of re-deriving it from
/// the CRDT's persisted `node_meta["target_kind"]` every time.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Reflect)]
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
