//! Wires the editor canvas to the file's CRDT storage: every node add/move/delete/link/property
//! edit is applied to the currently-active graph as it happens, via [`GraphWriter`]. Writes land
//! on the already-loaded [`SndContents`] asset in memory; [`WorkspaceDirty`](crate::core::WorkspaceDirty)
//! tracks when that in-memory state has diverged from disk, via [`sync_workspace_dirty`].
//! [`attempt_save`] is what actually gets it back onto disk, replaying local changes onto
//! whatever's currently there and surfacing conflicts via [`PendingSaveConflicts`](crate::core::PendingSaveConflicts)
//! rather than clobbering a concurrent external writer.
//!
//! [`SndContents`]: snd_file::SndContents

mod card_lookup;
mod conflict;
mod dirty;
mod graph_writer;
mod profile_writer;
mod properties_writer;
mod save;
mod theme_writer;
mod variables_writer;

use bevy::prelude::*;
pub(crate) use card_lookup::resolve_graph_id;
pub use conflict::*;
pub use dirty::sync_workspace_dirty;
pub use graph_writer::GraphWriter;
pub use profile_writer::ProfileWriter;
pub use properties_writer::PropertiesWriter;
pub use save::{attempt_save, open_save_as_panel};
pub(crate) use save::{attempt_save_unchecked, open_save_as_panel_with, proceed_after_save};
use snd_app::{
    RunningState,
    core::{
        PendingLinkedFilesOps, PendingPropertiesOps, PendingSaveConflicts, PendingVariablesOps,
        SessionClientId, WorkingGraphRevisions, WorkspaceDirty,
    },
};
pub use theme_writer::ThemeWriter;
pub use variables_writer::VariablesWriter;

pub struct PersistencePlugin;

impl Plugin for PersistencePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorkspaceDirty>();
        app.init_resource::<PendingPropertiesOps>();
        app.init_resource::<PendingLinkedFilesOps>();
        app.init_resource::<PendingSaveConflicts>();
        app.init_resource::<PendingVariablesOps>();
        app.init_resource::<SessionClientId>();
        app.init_resource::<WorkingGraphRevisions>();

        // Only graph edits (Edit-only, see below) can dirty the workspace, so this only needs to
        // recheck while editing is even possible.
        app.add_systems(
            Update,
            sync_workspace_dirty.run_if(in_state(RunningState::Edit)),
        );
    }
}
