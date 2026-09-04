//! Node-context-menu action dispatch.
use bevy::{ecs::hierarchy::ChildOf, prelude::*, ui_widgets::Activate};
use snd_app::RunningState;
use snd_widgets::backdrop::DarkenedBackdrop;

use crate::EditorUiRequest;

/// Which action a [`NodeContextMenuRow`] performs.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum NodeContextMenuAction {
    #[default]
    Duplicate,
    Delete,
    PullTarget,
    PushTarget,
}

/// Marks a row with the node it acts on (the card that was right-clicked) and which action it
/// performs, so [`node_context_menu_row_click`] knows what to dispatch.
#[derive(Component, Clone, Copy)]
pub(super) struct NodeContextMenuRow {
    pub node:   Entity,
    pub action: NodeContextMenuAction,
}

impl Default for NodeContextMenuRow {
    fn default() -> Self {
        Self {
            node:   Entity::PLACEHOLDER,
            action: NodeContextMenuAction::default(),
        }
    }
}

/// Fires the row's action against its target node (via [`EditorCommandsExt`]), then despawns the
/// whole enclosing context menu (walking up to the ancestor marked [`DarkenedBackdrop`]) to
/// return to the graph -- mirrors `node_picker::select::pick_node_row`.
pub(super) fn node_context_menu_row_click(
    activate: On<Activate>,
    running: Res<State<RunningState>>,
    rows: Query<&NodeContextMenuRow>,
    parents: Query<&ChildOf>,
    panels: Query<(), With<DarkenedBackdrop>>,
    mut commands: Commands,
) {
    if !running.get().is_edit() {
        return;
    }
    let Ok(row) = rows.get(activate.entity) else {
        return;
    };

    match row.action {
        NodeContextMenuAction::Duplicate => {
            commands.trigger(EditorUiRequest::DuplicateNode { node: row.node })
        },
        NodeContextMenuAction::Delete => {
            commands.trigger(EditorUiRequest::DeleteNode { node: row.node })
        },
        NodeContextMenuAction::PullTarget => {
            commands.trigger(EditorUiRequest::PullTarget { node: row.node })
        },
        NodeContextMenuAction::PushTarget => {
            commands.trigger(EditorUiRequest::PushTarget { node: row.node })
        },
    }

    if let Some(panel) = parents
        .iter_ancestors(activate.entity)
        .find(|&entity| panels.contains(entity))
        && let Ok(mut panel) = commands.get_entity(panel)
    {
        panel.despawn();
    }
}
