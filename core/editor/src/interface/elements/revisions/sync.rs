use bevy::{feathers::display::label_dim, prelude::*};
use snd_app::core::{WorkspaceHandle, WorkspacePath, WorkspaceViewedGraph};
use snd_file::{
    SndContents,
    oplog::{AnyOp, TargetId, revision_history},
};

use super::{RevisionRowsContainer, RevisionsPanel, row::revision_row};
use crate::elements::{ActivePanel, PanelKind};

/// Shows/hides the revisions panel based on whether it's the currently active tab.
pub(super) fn sync_revisions_panel_visibility(
    active: Res<ActivePanel>,
    mut panel: Query<&mut Node, With<RevisionsPanel>>,
) {
    if !active.is_changed() {
        return;
    }
    if let Ok(mut node) = panel.single_mut() {
        node.display = if active.0 == Some(PanelKind::Revisions) {
            Display::Flex
        } else {
            Display::None
        };
    }
}

/// Rebuilds the row list from the currently-viewed graph's revision history (root graph, or a
/// subgraph's own history while one is open -- see [`WorkspaceViewedGraph`]) whenever the panel
/// is open and something that could change the list happens: the panel just opened, the viewed
/// graph changed, or the workspace asset itself changed (a new revision landed). Revisions are
/// immutable and this panel is read-only, so a full despawn/respawn is simplest -- unlike
/// `widgets::variables::sync::sync_variable_rows`, there's no in-progress row edit a wholesale
/// rebuild could clobber.
pub(super) fn sync_revision_rows(
    active: Res<ActivePanel>,
    viewed_graph: Res<WorkspaceViewedGraph>,
    handle: Res<WorkspaceHandle>,
    path: Option<Res<WorkspacePath>>,
    files: Res<Assets<SndContents>>,
    container: Query<Entity, With<RevisionRowsContainer>>,
    children: Query<&Children>,
    mut commands: Commands,
) {
    if active.0 != Some(PanelKind::Revisions) {
        return;
    }
    if !active.is_changed() && !files.is_changed() && !viewed_graph.is_changed() {
        return;
    }
    let Ok(container) = container.single() else {
        return;
    };
    if let Ok(existing) = children.get(container) {
        for child in existing.iter() {
            commands.entity(child).despawn();
        }
    }

    let (Some(graph_id), Some(_contents), Some(path)) =
        (viewed_graph.0, files.get(&handle.0), path)
    else {
        return;
    };
    let target = TargetId::Graph(graph_id);
    let Ok(revisions) = revision_history(&path.0, &target) else {
        return;
    };

    if revisions.is_empty() {
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![label_dim("No revisions yet")]);
        return;
    }

    let current_seq = revisions.last().map(|revision| revision.seq);
    for revision in revisions.iter().rev() {
        let is_current = current_seq == Some(revision.seq);
        let author = revision.author.0.simple().to_string();
        let header = format!(
            "{}  {}  by {}{}",
            revision.seq,
            revision.timestamp.format("%Y-%m-%d %H:%M:%S UTC"),
            &author[..8],
            if is_current { "  · current" } else { "" },
        );
        let summary = if revision.operations.is_empty() {
            revision.label.clone()
        } else {
            summarize_any_ops(&revision.operations)
        };
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![revision_row(
                target.clone(),
                revision.seq,
                header,
                summary,
                !is_current,
            )]);
    }
}

fn summarize_any_ops(operations: &[AnyOp]) -> String {
    let count = operations.len();
    format!("{count} operation{}", if count == 1 { "" } else { "s" })
}
