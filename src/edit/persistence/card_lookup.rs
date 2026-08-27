use bevy::prelude::*;

use crate::elements::NodeGraphId;

/// Resolves `entity` (or any of its `ChildOf` ancestors, `entity` itself included) to the
/// [`NodeGraphId`] of the node card it belongs to. Mirrors the ancestor walk in
/// `widgets::node::drag::find_card`, specialized to hand back the id value directly rather than
/// the marker entity -- every call site here (a port anchor from a [`Link`](crate::editor::links::Link),
/// or a card entity itself) only ever wants the id.
pub(crate) fn resolve_graph_id(
    entity: Entity,
    parents: &Query<&ChildOf>,
    graph_ids: &Query<&NodeGraphId>,
) -> Option<snd_file::GraphNodeId> {
    std::iter::once(entity)
        .chain(parents.iter_ancestors(entity))
        .find_map(|candidate| graph_ids.get(candidate).ok().map(|id| id.0))
}
