use std::collections::HashMap;

use snd_file::{GraphNodeId, SndConnection, SndNodeData, graph::GraphState};
use snd_graph::node_meta_string;

use crate::{TargetKind, topo::whole_graph_topological_order};

/// The `node_meta` key `editor::commands::{PushTarget, PullTarget}` write and
/// `editor::commands::load_viewed_graph`'s own `meta_target_kind` reads back for the live UI --
/// duplicated here rather than imported since it's a plain string convention, not a shared
/// constant either of those modules exports.
const TARGET_KIND_META_KEY: &str = "target_kind";

/// Every push/pull target persisted in `state`'s `node_meta`, read directly from `GraphState`
/// instead of a spawned card's live `TargetKind` component -- a headless `sandtable run`
/// invocation has no ECS cards to query, only the persisted graph data `--graph` resolved to.
pub fn persisted_targets(
    state: &GraphState<SndNodeData, SndConnection>,
) -> Vec<(GraphNodeId, TargetKind)> {
    state
        .nodes
        .keys()
        .filter_map(|&id| {
            let meta = state.node_meta.get(&id);
            match node_meta_string(meta, TARGET_KIND_META_KEY).as_deref() {
                Some("push") => Some((id, TargetKind::Push)),
                Some("pull") => Some((id, TargetKind::Pull)),
                _ => None,
            }
        })
        .collect()
}

/// Orders `targets` for `sandtable run --sequential` (`design/app/CliArgs.md`): "topological
/// where a dependency exists between two targets, otherwise declaration order." `GraphState`
/// itself doesn't preserve original node-creation order, so independent targets instead fall back
/// to [`whole_graph_topological_order`]'s own tie-break -- still "unspecified but deterministic,"
/// which is all the design doc requires. A single whole-graph order is valid regardless of each
/// target's individual Push/Pull direction: the forward output-to-input data dependency it sorts
/// by is the same either way (`compile::compile_execution_order`'s own doc comment makes the same
/// point about direction only ever deciding *scope*, never sort order). Only meaningful to call
/// once pre-flight verification has already confirmed `state` has no cycle -- with one, some
/// targets would simply be omitted from the returned order (whatever
/// [`whole_graph_topological_order`] couldn't place), which is why nothing here checks for that
/// itself.
pub fn sequential_target_order(
    state: &GraphState<SndNodeData, SndConnection>,
    targets: &[(GraphNodeId, TargetKind)],
) -> Vec<GraphNodeId> {
    let (order, _cyclic) = whole_graph_topological_order(state);
    let position: HashMap<GraphNodeId, usize> = order
        .iter()
        .enumerate()
        .map(|(index, &id)| (id, index))
        .collect();

    let mut ordered: Vec<GraphNodeId> = targets.iter().map(|(id, _)| *id).collect();
    ordered.sort_by_key(|id| position.get(id).copied().unwrap_or(usize::MAX));
    ordered
}

#[cfg(test)]
mod tests {
    use snd_file::{RawValue, SndConnectionQuality};

    use super::*;

    fn node_with_target_kind(
        kind: &str,
    ) -> std::collections::BTreeMap<smol_str::SmolStr, RawValue> {
        let mut meta = std::collections::BTreeMap::new();
        meta.insert(
            TARGET_KIND_META_KEY.into(),
            RawValue {
                type_path: "String".into(),
                bytes:     kind.as_bytes().to_vec(),
            },
        );
        meta
    }

    fn link(from: GraphNodeId, to: GraphNodeId) -> (GraphNodeId, GraphNodeId, SndConnection) {
        (
            from,
            to,
            SndConnection {
                from_port: "output".into(),
                to_port:   "input".into(),
                quality:   SndConnectionQuality::Solid,
            },
        )
    }

    #[test]
    fn finds_every_persisted_push_and_pull_target() {
        let (a, b, c) = (
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
        );
        let mut state = GraphState::default();
        state.nodes.insert(a, SndNodeData::default());
        state.nodes.insert(b, SndNodeData::default());
        state.nodes.insert(c, SndNodeData::default());
        state.node_meta.insert(a, node_with_target_kind("push"));
        state.node_meta.insert(b, node_with_target_kind("pull"));
        // c has no target_kind meta at all -- not a target.

        let mut targets = persisted_targets(&state);
        targets.sort_by_key(|(id, _)| *id);
        let mut expected = vec![(a, TargetKind::Push), (b, TargetKind::Pull)];
        expected.sort_by_key(|(id, _)| *id);
        assert_eq!(targets, expected);
    }

    #[test]
    fn sequential_order_respects_dependencies_between_targets() {
        // a -> b -> c, all three targeted. However they're passed in, b must always come after a
        // and before c.
        let (a, b, c) = (
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
        );
        let mut state = GraphState::default();
        for id in [a, b, c] {
            state.nodes.insert(id, SndNodeData::default());
        }
        state.links = vec![link(a, b), link(b, c)];

        let targets = vec![
            (c, TargetKind::Pull),
            (a, TargetKind::Push),
            (b, TargetKind::Push),
        ];
        assert_eq!(sequential_target_order(&state, &targets), vec![a, b, c]);
    }

    #[test]
    fn independent_targets_get_a_stable_deterministic_order() {
        let (a, b) = (GraphNodeId::new_v4(), GraphNodeId::new_v4());
        let mut state = GraphState::default();
        state.nodes.insert(a, SndNodeData::default());
        state.nodes.insert(b, SndNodeData::default());
        // No links between them at all.

        let targets = vec![(a, TargetKind::Push), (b, TargetKind::Push)];
        let first = sequential_target_order(&state, &targets);
        let second = sequential_target_order(&state, &targets);
        assert_eq!(first, second);
        assert_eq!(first.len(), 2);
    }
}
