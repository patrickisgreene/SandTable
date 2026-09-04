use std::collections::{BTreeMap, HashMap};

use snd_file::{GraphNodeId, SndConnection, SndNodeData, graph::GraphState};

/// Whole-graph Kahn's topological sort -- every node in `state` is seeded in, unlike
/// `compile::compile_execution_order`'s single-target reachable-subset version. Returns the
/// acyclic prefix in dependency order, plus whatever's left over (in-degree never reached zero:
/// a cycle, or anything downstream of one) in no particular order. Shared by
/// `verify::collect_cycle_failures` (only cares about the leftover set) and
/// `headless_run::sequential_target_order` (only cares about the ordered prefix, since a
/// sequential CLI run is only ever attempted once pre-flight verification has already confirmed
/// there's no cycle to worry about).
pub(crate) fn whole_graph_topological_order(
    state: &GraphState<SndNodeData, SndConnection>,
) -> (Vec<GraphNodeId>, Vec<GraphNodeId>) {
    let mut forward: HashMap<GraphNodeId, Vec<GraphNodeId>> = HashMap::new();
    let mut in_degree: BTreeMap<GraphNodeId, usize> =
        state.nodes.keys().map(|&id| (id, 0)).collect();
    for (from, to, _) in &state.links {
        forward.entry(*from).or_default().push(*to);
        if let Some(degree) = in_degree.get_mut(to) {
            *degree += 1;
        }
    }

    // Sorted rather than taken in arbitrary order, so ties among independent nodes resolve the
    // same way every run -- same reasoning `compile::compile_execution_order` documents for its
    // own `ready.sort()`.
    let mut ready: Vec<GraphNodeId> = in_degree
        .iter()
        .filter_map(|(&id, &degree)| (degree == 0).then_some(id))
        .collect();
    ready.sort();

    let mut order = Vec::with_capacity(in_degree.len());
    let mut cursor = 0;
    while cursor < ready.len() {
        let node = ready[cursor];
        cursor += 1;
        order.push(node);

        let mut newly_ready: Vec<GraphNodeId> = Vec::new();
        for &next in forward.get(&node).into_iter().flatten() {
            if let Some(degree) = in_degree.get_mut(&next) {
                *degree -= 1;
                if *degree == 0 {
                    newly_ready.push(next);
                }
            }
        }
        newly_ready.sort();
        ready.extend(newly_ready);
    }

    let ordered: std::collections::HashSet<GraphNodeId> = order.iter().copied().collect();
    let leftover = in_degree
        .into_keys()
        .filter(|id| !ordered.contains(id))
        .collect();

    (order, leftover)
}
