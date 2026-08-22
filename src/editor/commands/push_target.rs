use bevy::prelude::*;

/// Placeholder for the node header context menu's "Push target" row. Intentionally a no-op --
/// semantics haven't been designed yet.
pub struct PushTarget {
    pub node: Entity,
}

impl Command for PushTarget {
    type Out = ();

    fn apply(self, _world: &mut World) -> Self::Out {
        info!("Push target: not yet implemented (node {:?})", self.node);
    }
}
