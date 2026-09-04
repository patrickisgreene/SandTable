use std::collections::{HashMap, HashSet, VecDeque};

use snd_file::{GraphNodeId, SndConnection, SndNodeData, graph::GraphState};

use super::{ExecutionError, TargetKind};

/// Compiles the subset of `state`'s graph reachable from `start` in `kind`'s direction into a
/// topologically-sorted run order -- see `EXECUTION.md` 2.1: `Push` means "`start` and everything
/// downstream of it", `Pull` means "`start` and everything upstream of it". Errors (rather than
/// panics) on a cycle in the reachable subset.
///
/// Pure over `GraphState`/`GraphNodeId` -- no ECS access -- so it's independently unit-testable
/// (see the `tests` module below) regardless of how a caller resolves `start`/`state` from the
/// live world (see `editor::commands::RunTarget`).
pub fn compile_execution_order(
    state: &GraphState<SndNodeData, SndConnection>,
    start: GraphNodeId,
    kind: TargetKind,
) -> Result<Vec<GraphNodeId>, ExecutionError> {
    // `forward` is always the true data-dependency direction (output -> input), regardless of
    // `kind` -- Push/Pull only decide which nodes are *in scope* (via `walk` below), never the
    // order dependencies run in once they are.
    let mut forward: HashMap<GraphNodeId, Vec<GraphNodeId>> = HashMap::new();
    let mut backward: HashMap<GraphNodeId, Vec<GraphNodeId>> = HashMap::new();
    for (from, to, _) in &state.links {
        forward.entry(*from).or_default().push(*to);
        backward.entry(*to).or_default().push(*from);
    }

    let walk = match kind {
        TargetKind::Push => &forward,
        TargetKind::Pull => &backward,
    };
    let mut reachable: HashSet<GraphNodeId> = HashSet::from([start]);
    let mut frontier = VecDeque::from([start]);
    while let Some(node) = frontier.pop_front() {
        for &next in walk.get(&node).into_iter().flatten() {
            if reachable.insert(next) {
                frontier.push_back(next);
            }
        }
    }

    // Kahn's algorithm over just the reachable subset.
    let mut in_degree: HashMap<GraphNodeId, usize> = reachable.iter().map(|&id| (id, 0)).collect();
    for &node in &reachable {
        for &next in forward.get(&node).into_iter().flatten() {
            if let Some(degree) = in_degree.get_mut(&next) {
                *degree += 1;
            }
        }
    }

    // Sorted rather than taken in `HashMap` iteration order, so ties among independent nodes
    // resolve the same way every run (useful for the tests below, and for reproducible logs).
    let mut ready: Vec<GraphNodeId> = reachable
        .iter()
        .copied()
        .filter(|id| in_degree[id] == 0)
        .collect();
    ready.sort();
    let mut ready: VecDeque<GraphNodeId> = ready.into();

    let mut order = Vec::with_capacity(reachable.len());
    while let Some(node) = ready.pop_front() {
        order.push(node);
        for &next in forward.get(&node).into_iter().flatten() {
            let Some(degree) = in_degree.get_mut(&next) else {
                continue;
            };
            *degree -= 1;
            if *degree == 0 {
                ready.push_back(next);
            }
        }
    }

    if order.len() != reachable.len() {
        return Err(ExecutionError::CyclicGraph);
    }
    Ok(order)
}

#[cfg(test)]
mod tests {
    use snd_file::SndConnectionQuality;

    use super::*;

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
    fn linear_chain_push_visits_every_descendant_in_order() {
        let (a, b, c) = (
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
        );
        let mut state = GraphState::default();
        state.links = vec![link(a, b), link(b, c)];

        assert_eq!(
            compile_execution_order(&state, a, TargetKind::Push).unwrap(),
            vec![a, b, c]
        );
    }

    #[test]
    fn linear_chain_pull_visits_every_ancestor_in_order() {
        let (a, b, c) = (
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
        );
        let mut state = GraphState::default();
        state.links = vec![link(a, b), link(b, c)];

        assert_eq!(
            compile_execution_order(&state, c, TargetKind::Pull).unwrap(),
            vec![a, b, c]
        );
    }

    #[test]
    fn pull_excludes_unrelated_descendants() {
        // a -> b -> c, with an unrelated d -> e branch that shouldn't show up in b's Pull scope.
        let (a, b, c, d, e) = (
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
        );
        let mut state = GraphState::default();
        state.links = vec![link(a, b), link(b, c), link(d, e)];

        let order = compile_execution_order(&state, b, TargetKind::Pull).unwrap();
        assert_eq!(order, vec![a, b]);
    }

    #[test]
    fn branch_schedules_both_predecessors_before_the_join() {
        let (a, b, c) = (
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
        );
        let mut state = GraphState::default();
        state.links = vec![link(a, c), link(b, c)];

        let order = compile_execution_order(&state, c, TargetKind::Pull).unwrap();
        assert_eq!(order.last(), Some(&c));
        assert!(order.contains(&a) && order.contains(&b));
    }

    #[test]
    fn cycle_is_an_error_not_a_panic() {
        let (a, b) = (GraphNodeId::new_v4(), GraphNodeId::new_v4());
        let mut state = GraphState::default();
        state.links = vec![link(a, b), link(b, a)];

        assert!(matches!(
            compile_execution_order(&state, a, TargetKind::Push),
            Err(ExecutionError::CyclicGraph)
        ));
    }
}
