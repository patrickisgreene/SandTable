use bevy::prelude::*;
use smol_str::SmolStr;

use super::{ExecutionState, ImageValue, RunQueue, RuntimeValue};

/// For every node whose `RunQueue.outputs` currently holds a `RuntimeValue::RawImage` (produced
/// this frame by a node like `nodes::load_asset::LoadAsset`, itself unable to touch
/// `Assets<Image>`), registers it as a real asset and swaps the value in place for a
/// `RuntimeValue::Image` -- downstream `dispatch_ready_nodes` gathers only ever see the resolved
/// handle. Also handles nodes whose output is already a resolved `RuntimeValue::Image` (a
/// `GpuExecute` node like `nodes::blur_image::BlurImage`, whose output asset is registered by the
/// scheduler up front, before dispatch even starts) -- these skip the conversion step but still
/// need recording. Either way, the resolved handle is copied into `ExecutionState.node_images`,
/// which -- unlike `RunQueue.outputs`, wiped by `finalize_completed_run` at the end of every run --
/// persists across runs, so `nodes::preview_image::sync_preview_image` has something stable to
/// read once a run completes.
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
                .filter(|(_, value)| {
                    matches!(value, RuntimeValue::RawImage(_) | RuntimeValue::Image(_))
                })
                .map(move |(port, _)| (node, port.clone()))
        })
        .collect();

    for (node, port) in pending {
        let display_node = queue.display_nodes.get(&node).copied().unwrap_or(node);
        let Some(outputs) = queue.outputs.get_mut(&node) else {
            continue;
        };
        let handle = match outputs.get(&port) {
            Some(RuntimeValue::RawImage(_)) => {
                let Some(RuntimeValue::RawImage(raw)) = outputs.remove(&port) else {
                    unreachable!()
                };
                let handle = images.add(raw);
                outputs.insert(
                    port.clone(),
                    RuntimeValue::Image(ImageValue(handle.clone())),
                );
                handle
            },
            Some(RuntimeValue::Image(ImageValue(handle))) => handle.clone(),
            _ => continue,
        };

        // A GPU node's output stays in `queue.outputs` (still matching the filter above) for
        // every remaining frame of the run, not just the one it completed on -- skip the
        // re-insert once it's already recorded so this doesn't do needless work every frame.
        let slot = state.node_images.entry(display_node).or_default();
        if slot.get(&port) != Some(&handle) {
            slot.insert(port, handle);
        }
    }
}
