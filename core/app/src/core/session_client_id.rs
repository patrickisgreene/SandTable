use bevy::prelude::*;
use snd_file::oplog::ClientId;

/// Identifies edits authored by this running SandTable session.
///
/// This deliberately changes on every launch. Compensating restore therefore removes only edits
/// made during the current session; earlier launches are treated like other clients.
#[derive(Resource, Debug, Clone, Copy)]
pub struct SessionClientId(pub ClientId);

impl Default for SessionClientId {
    fn default() -> Self { Self(ClientId::default()) }
}
