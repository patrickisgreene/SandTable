use bevy::prelude::*;

use super::{ConflictPanelRoot, conflict_panel};
use crate::app::core::PendingSaveConflicts;

/// Despawns any existing conflicts panel and, if a session is active, respawns one fresh from
/// its current `conflicts` -- see the module doc comment for why this is a respawn rather than
/// an incremental patch.
pub(super) fn sync_conflict_panel(
    pending: Res<PendingSaveConflicts>,
    roots: Query<Entity, With<ConflictPanelRoot>>,
    mut commands: Commands,
) {
    if !pending.is_changed() {
        return;
    }

    for entity in &roots {
        if let Ok(mut entity) = commands.get_entity(entity) {
            entity.despawn();
        }
    }

    if let Some(session) = &pending.0 {
        commands.spawn_scene(conflict_panel(&session.conflicts));
    }
}
