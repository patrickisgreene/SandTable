use bevy::{prelude::*, render::mesh::Mesh};
use smol_str::SmolStr;

use super::{ExecutionState, MeshValue, RunQueue, RuntimeValue};

/// For every node whose `RunQueue.outputs` currently holds a `RuntimeValue::RawMesh` (produced
/// this frame by a node like `nodes::shape_constant::ShapeConstant`, itself unable to touch
/// `Assets<Mesh>`), registers it as a real asset and swaps the value in place for a
/// `RuntimeValue::Mesh` -- downstream `dispatch_ready_nodes` gathers only ever see the resolved
/// handle. Also copies the resolved handle into `ExecutionState.node_meshes`, mirroring
/// `exec::images::register_pending_images`'s `node_images` bookkeeping, for a future mesh preview
/// node to read once a run completes.
pub(super) fn register_pending_meshes(
    mut queue: ResMut<RunQueue>,
    mut state: ResMut<ExecutionState>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let pending: Vec<(Entity, SmolStr)> = queue
        .outputs
        .iter()
        .flat_map(|(&node, outputs)| {
            outputs
                .iter()
                .filter(|(_, value)| matches!(value, RuntimeValue::RawMesh(_)))
                .map(move |(port, _)| (node, port.clone()))
        })
        .collect();

    for (node, port) in pending {
        let display_node = queue.display_nodes.get(&node).copied().unwrap_or(node);
        let Some(outputs) = queue.outputs.get_mut(&node) else {
            continue;
        };
        let Some(RuntimeValue::RawMesh(raw)) = outputs.remove(&port) else {
            continue;
        };

        let handle = meshes.add(raw);
        state
            .node_meshes
            .entry(display_node)
            .or_default()
            .insert(port.clone(), handle.clone());
        outputs.insert(port, RuntimeValue::Mesh(MeshValue(handle)));
    }
}
