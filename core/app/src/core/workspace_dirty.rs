use bevy::prelude::*;

/// Whether the in-memory workspace has diverged from [`WorkspaceSaveBaseline`](super::WorkspaceSaveBaseline)
/// -- kept in sync by `editor::persistence::sync_workspace_dirty`.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceDirty(pub bool);
