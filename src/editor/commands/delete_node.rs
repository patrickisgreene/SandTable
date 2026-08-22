use bevy::prelude::*;

/// Despawns `node` (a card entity) outright. Any link touching one of its ports is pruned
/// automatically the next frame by `editor::links::systems::sync_links_view` (it already drops
/// links whose endpoint entity no longer exists), so there's nothing else to clean up here.
pub struct DeleteNode {
    pub node: Entity,
}

impl Command for DeleteNode {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        // TODO: remove the node from the graph's CRDT storage (see AddNode's TODO -- nodes
        //       aren't persisted there yet at all).
        if let Ok(entity) = world.get_entity_mut(self.node) {
            entity.despawn();
        }
    }
}
