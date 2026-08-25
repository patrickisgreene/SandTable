use bevy::prelude::*;

use super::{ExecPanelLabel, label_text};
use crate::{
    exec::{ExecutionState, NodeExecStatus},
    graph::NodeRegistry,
    interface::elements::{NodeProperties, NodeTypePath},
};

/// Keeps every [`ExecPanelLabel`]-tagged text node in the pill current with [`ExecutionState`],
/// whenever it changes -- the live counterpart to `super::label_text`'s use at spawn time. The
/// `StatusLog` line prefers a failing node's own message (see [`failure_message`]) over the
/// generic run-summary `ExecutionState::latest_log` -- that's how you find out *what* broke, not
/// just that something did.
pub(super) fn sync_exec_panel(
    state: Res<ExecutionState>,
    registry: NodeRegistry,
    nodes: Query<(&NodeTypePath, &NodeProperties)>,
    mut labels: Query<(&ExecPanelLabel, &mut Text)>,
) {
    if !state.is_changed() {
        return;
    }

    let failure = failure_message(&state, &registry, &nodes);
    for (&label, mut text) in &mut labels {
        text.0 = match (label, &failure) {
            (ExecPanelLabel::StatusLog, Some(message)) => message.clone(),
            _ => label_text(label, &state),
        };
    }
}

/// Some failing node's own error, as `"{label}: {error}"` -- `None` while nothing has failed
/// since the last run started (`editor::commands::RunTarget` clears `node_status` when it starts
/// a new one). Which failing node gets picked when more than one has failed isn't meaningful --
/// this is "here's *a* reason to go look", not a full error log (see `ExecutionRecord` for that).
fn failure_message(
    state: &ExecutionState,
    registry: &NodeRegistry,
    nodes: &Query<(&NodeTypePath, &NodeProperties)>,
) -> Option<String> {
    let (&entity, error) = state
        .node_status
        .iter()
        .find_map(|(entity, status)| match status {
            NodeExecStatus::Failed(error) => Some((entity, error)),
            _ => None,
        })?;

    let (type_path, properties) = nodes.get(entity).ok()?;
    let node = registry.get_descriptor(&type_path.0, &properties.0)?;
    Some(format!("{}: {error}", node.label()))
}
