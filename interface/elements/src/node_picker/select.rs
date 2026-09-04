//! Node-picker selection behavior.
use bevy::{
    ecs::hierarchy::ChildOf,
    picking::events::{Click, Pointer},
    prelude::*,
};
use smol_str::SmolStr;
use snd_app::RunningState;
use snd_widgets::backdrop::DarkenedBackdrop;

use crate::EditorUiRequest;

/// Marks a leaf row with the reflected type path of the node it represents, so
/// [`pick_node_row`] knows what to pass to [`AddNode`](crate::editor::commands::AddNode).
#[derive(Component, Clone, Default)]
pub(super) struct NodePickerLeaf(pub SmolStr);

/// Fires `AddNode` for the picked node, then despawns the whole enclosing context menu (walking
/// up to the ancestor marked [`DarkenedBackdrop`]) to return to the graph.
pub(super) fn pick_node_row(
    mut click: On<Pointer<Click>>,
    running: Res<State<RunningState>>,
    leaves: Query<&NodePickerLeaf>,
    parents: Query<&ChildOf>,
    panels: Query<(), With<DarkenedBackdrop>>,
    mut commands: Commands,
) {
    if !running.get().is_edit() {
        return;
    }
    let Ok(leaf) = leaves.get(click.entity) else {
        return;
    };
    // Consume the click here rather than letting it keep bubbling toward the scrim/whatever's
    // behind it.
    click.propagate(false);

    commands.trigger(EditorUiRequest::AddNode {
        type_path: leaf.0.clone(),
    });

    if let Some(panel) = parents
        .iter_ancestors(click.entity)
        .find(|&entity| panels.contains(entity))
        && let Ok(mut panel) = commands.get_entity(panel)
    {
        panel.despawn();
    }
}
