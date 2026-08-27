use bevy::prelude::*;

/// A card's stable identity in the graph's CRDT storage -- generated fresh (`Uuid::new_v4()`)
/// when a card is created by the user, or read back from storage when a card is spawned by the
/// graph load path. `editor::persistence`'s write hooks key every `GraphEdit` they emit off this,
/// resolving "which card" an entity belongs to the same way [`drag::find_card`] resolves
/// [`NodeWorldPosition`] -- either marker works for that ancestor walk since both live on the
/// same card-root entity.
#[derive(Component, Clone, Copy, Default)]
pub struct NodeGraphId(pub snd_file::GraphNodeId);
