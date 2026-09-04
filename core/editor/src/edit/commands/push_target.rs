use bevy::{ecs::system::SystemState, prelude::*};
use snd_file::{
    RawValue,
    graph::{GraphEdit, GraphEditOperations},
};
use snd_graph::NodeGraphId;

use crate::{
    edit::persistence::GraphWriter,
    widgets::{TargetKind, attach_target_ring},
};

/// The node header context menu's "Push target" row: attaches the animated purple ring (see
/// `widgets::target_status`) to `node`, directioned to read as "push", and persists that choice
/// into the card's `node_meta["target_kind"]` (see `EXECUTION.md` 1.5) so it survives save/reload
/// -- `LoadViewedGraph` reads this same key back to reattach the ring on load. Marking a node
/// Push a second time (or Pull, on the same node) just overwrites the one `target_kind` entry,
/// matching `attach_target_ring`'s own replace-never-stack behavior -- a card's target role is
/// exclusive.
pub struct PushTarget {
    pub node: Entity,
}

impl Command for PushTarget {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        attach_target_ring(world, self.node, TargetKind::Push);

        let Some(&NodeGraphId(graph_id)) = world.get::<NodeGraphId>(self.node) else {
            warn!(
                "PushTarget: node {:?} has no NodeGraphId, target won't persist",
                self.node
            );
            return;
        };
        let mut ops = GraphEditOperations::new();
        ops.push(GraphEdit::UpdateNodeMeta(
            graph_id,
            "target_kind".into(),
            RawValue::from_string("push"),
        ));

        let mut state = SystemState::<GraphWriter>::new(world);
        if let Ok(mut writer) = state.get_mut(world) {
            writer.revise(ops);
        }
        state.apply(world);
    }
}
