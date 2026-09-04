use bevy::prelude::*;
use snd_app::core::PendingSaveConflicts;
use snd_file::ConflictResolution;

use crate::edit::persistence::{ConflictTarget, attempt_save};

/// Records the user's pick for one conflicting store instance (see [`ConflictTarget`]), then
/// immediately re-attempts the save. Other still-unresolved conflicts (if any) come back as a
/// fresh, smaller [`PendingSaveConflicts`] session for the panel to keep showing; once every
/// instance has a resolution, the save either succeeds or -- rare, see `attempt_save`'s doc
/// comment -- surfaces a genuinely new conflict.
pub struct ResolveSaveConflict {
    pub target:     ConflictTarget,
    pub resolution: ConflictResolution,
}

impl Command for ResolveSaveConflict {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        {
            let mut pending = world.resource_mut::<PendingSaveConflicts>();
            let Some(session) = pending.0.as_mut() else {
                warn!("ResolveSaveConflict: no conflict session active");
                return;
            };
            match self.target {
                ConflictTarget::Graph(id) => {
                    session.resolutions.graph.insert(id, self.resolution);
                },
                ConflictTarget::Properties => {
                    session.resolutions.properties = Some(self.resolution);
                },
                ConflictTarget::LinkedFiles => {
                    session.resolutions.linked_files = Some(self.resolution);
                },
                ConflictTarget::Variables => {
                    session.resolutions.variables = Some(self.resolution);
                },
                ConflictTarget::Profiles(id) => {
                    session.resolutions.profiles.insert(id, self.resolution);
                },
                ConflictTarget::Themes(id) => {
                    session.resolutions.themes.insert(id, self.resolution);
                },
                ConflictTarget::Executions(id) => {
                    session.resolutions.executions.insert(id, self.resolution);
                },
            }
        }

        attempt_save(world);
    }
}
