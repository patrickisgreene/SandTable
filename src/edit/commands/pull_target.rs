use bevy::{ecs::system::SystemState, prelude::*};
use snd_file::{
    SndData,
    graph::{GraphEdit, GraphEditOperations},
};

use crate::{
    edit::persistence::GraphWriter,
    interface::elements::NodeGraphId,
    widgets::{TargetKind, attach_target_ring},
};

/// The node header context menu's "Pull target" row: attaches the animated purple ring (see
/// `widgets::target_status`) to `node`, directioned to read as "pull", and persists that choice
/// into the card's `node_meta["target_kind"]` (see `EXECUTION.md` 1.5) so it survives save/reload
/// -- `LoadViewedGraph` reads this same key back to reattach the ring on load. Marking a node
/// Pull a second time (or Push, on the same node) just overwrites the one `target_kind` entry,
/// matching `attach_target_ring`'s own replace-never-stack behavior -- a card's target role is
/// exclusive.
pub struct PullTarget {
    pub node: Entity,
}

impl Command for PullTarget {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        attach_target_ring(world, self.node, TargetKind::Pull);

        let Some(&NodeGraphId(graph_id)) = world.get::<NodeGraphId>(self.node) else {
            warn!(
                "PullTarget: node {:?} has no NodeGraphId, target won't persist",
                self.node
            );
            return;
        };
        let mut ops = GraphEditOperations::new();
        ops.push(GraphEdit::UpdateNodeMeta(
            graph_id,
            "target_kind".into(),
            SndData::String("pull".into()),
        ));

        let mut state = SystemState::<GraphWriter>::new(world);
        if let Ok(mut writer) = state.get_mut(world) {
            writer.revise(ops);
        }
        state.apply(world);
    }
}
