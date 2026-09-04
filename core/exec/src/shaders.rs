use bevy::{prelude::*, shader::Shader};
use smol_str::SmolStr;

use super::{RunQueue, RuntimeValue};

/// The `Shader` counterpart of `images::register_pending_images`: for every node whose
/// `RunQueue.outputs` currently holds a `RuntimeValue::RawShader` (produced this frame by
/// `nodes::load_asset::LoadAsset::execute`, itself unable to touch `Assets<Shader>`), registers it
/// as a real asset and swaps the value in place for a `RuntimeValue::Shader` -- downstream
/// `dispatch_ready_nodes` gathers only ever see the resolved handle.
pub(super) fn register_pending_shaders(
    mut queue: ResMut<RunQueue>,
    mut shaders: ResMut<Assets<Shader>>,
) {
    let pending: Vec<(Entity, SmolStr)> = queue
        .outputs
        .iter()
        .flat_map(|(&node, outputs)| {
            outputs
                .iter()
                .filter(|(_, value)| matches!(value, RuntimeValue::RawShader(_)))
                .map(move |(port, _)| (node, port.clone()))
        })
        .collect();

    for (node, port) in pending {
        let Some(outputs) = queue.outputs.get_mut(&node) else {
            continue;
        };
        let Some(RuntimeValue::RawShader(raw)) = outputs.remove(&port) else {
            continue;
        };

        let handle = shaders.add(raw);
        outputs.insert(port, RuntimeValue::Shader(handle));
    }
}
