use bevy::prelude::*;
use smol_str::SmolStr;

use super::{ExecutionState, ImageValue, RunQueue, RuntimeValue};

/// For every node whose `RunQueue.outputs` currently holds a `RuntimeValue::RawImage` (produced
/// this frame by a node like `nodes::load_image::LoadImage`, itself unable to touch
/// `Assets<Image>`), registers it as a real asset and swaps the value in place for a
/// `RuntimeValue::Image` -- downstream `dispatch_ready_nodes` gathers only ever see the resolved
/// handle. Also copies the resolved handle into `ExecutionState.node_images`, which -- unlike
/// `RunQueue.outputs`, wiped by `finalize_completed_run` at the end of every run -- persists
/// across runs, so `nodes::preview_image::sync_preview_image` has something stable to read once a
/// run completes.
pub(super) fn register_pending_images(
    mut queue: ResMut<RunQueue>,
    mut state: ResMut<ExecutionState>,
    mut images: ResMut<Assets<Image>>,
) {
    let pending: Vec<(Entity, SmolStr)> = queue
        .outputs
        .iter()
        .flat_map(|(&node, outputs)| {
            outputs
                .iter()
                .filter(|(_, value)| matches!(value, RuntimeValue::RawImage(_)))
                .map(move |(port, _)| (node, port.clone()))
        })
        .collect();

    for (node, port) in pending {
        let Some(outputs) = queue.outputs.get_mut(&node) else {
            continue;
        };
        let Some(RuntimeValue::RawImage(raw)) = outputs.remove(&port) else {
            continue;
        };

        let handle = images.add(raw);
        state
            .node_images
            .entry(node)
            .or_default()
            .insert(port.clone(), handle.clone());
        outputs.insert(port, RuntimeValue::Image(ImageValue(handle)));
    }
}
