use bevy::prelude::*;

/// Placeholder for the node header context menu's "Pull target" row. Intentionally a no-op --
/// semantics haven't been designed yet.
pub struct PullTarget {
    pub node: Entity,
}

impl Command for PullTarget {
    type Out = ();

    fn apply(self, _world: &mut World) -> Self::Out {
        info!("Pull target: not yet implemented (node {:?})", self.node);
    }
}
