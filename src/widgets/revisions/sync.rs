use bevy::{feathers::display::label_dim, prelude::*};
use sndfile::{
    SndConnection, SndContents, SndNodeData,
    graph::{GraphEdit, GraphEditOperations},
};

use super::{RevisionRowsContainer, RevisionsPanel, row::revision_row};
use crate::{
    core::{WorkspaceHandle, WorkspaceViewedGraph},
    widgets::{ActivePanel, PanelKind},
};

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

    let (Some(graph_id), Some(contents)) = (viewed_graph.0, files.get(&handle.0)) else {
        return;
    };
    let Ok(revisions) = contents.graph.revisions(graph_id) else {
        return;
    };
    let revisions: Vec<_> = revisions.collect();

    if revisions.is_empty() {
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![label_dim("No revisions yet")]);
        return;
    }

    let current_id = revisions.last().map(|rev| rev.id);
    for rev in revisions.iter().rev() {
        let summary = summarize_ops(&rev.modifications);
        let is_current = current_id == Some(rev.id);
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![revision_row(
                rev.id,
                rev.datetime,
                summary,
                is_current
            )]);
    }
}

/// A `git log --stat`-style one-liner: counts each edit kind in `ops` and joins the non-zero
/// ones, e.g. `"+2 nodes  -1 node  ~1 attr"`.
fn summarize_ops(ops: &GraphEditOperations<SndNodeData, SndConnection>) -> String {
    let (mut nodes_added, mut nodes_removed) = (0u32, 0u32);
    let (mut links_added, mut links_removed) = (0u32, 0u32);
    let (mut meta, mut attrs) = (0u32, 0u32);

    for op in ops.iter() {
        match op {
            GraphEdit::AddGraphNode(..) => nodes_added += 1,
            GraphEdit::RemoveGraphNode(..) => nodes_removed += 1,
            GraphEdit::LinkGraphNode(..) => links_added += 1,
            GraphEdit::UnlinkGraphNodes(..) => links_removed += 1,
            GraphEdit::UpdateNodeMeta(..) | GraphEdit::DeleteNodeMeta(..) => meta += 1,
            GraphEdit::UpdateAttribute(..) | GraphEdit::DeleteAttribute(..) => attrs += 1,
        }
    }

    let counts = [
        (nodes_added, "+", "node"),
        (nodes_removed, "-", "node"),
        (links_added, "+", "link"),
        (links_removed, "-", "link"),
        (meta, "~", "meta"),
        (attrs, "~", "attr"),
    ];
    let summary = counts
        .into_iter()
        .filter(|&(count, ..)| count > 0)
        .map(|(count, sign, noun)| {
            let plural = if count == 1 { "" } else { "s" };
            format!("{sign}{count} {noun}{plural}")
        })
        .collect::<Vec<_>>()
        .join("  ");

    if summary.is_empty() {
        "no changes".into()
    } else {
        summary
    }
}
