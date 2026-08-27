use bevy::prelude::*;
use snd_file::SndStoreChecksums;

/// Per-store checksums as of the last time the app synced with disk -- the load, or the last
/// successful save. `editor::persistence::save_workspace` diffs a fresh on-disk read against this
/// to tell which stores (if any) an external writer touched since, and scopes conflict detection
/// accordingly. Inserted once loading reaches `LoadState::Configure` (see
/// `load::configure::systems::configure_graph`), mirroring `WorkspaceActiveGraph`.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceSaveBaseline(pub SndStoreChecksums);
