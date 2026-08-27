use std::collections::BTreeSet;

use bevy::{feathers::display::label_dim, prelude::*};
use snd_file::{
    GraphNodeId, SndConnection, SndContents, SndNodeData,
    graph::{GraphEdit, GraphEditOperations},
};

use super::{RevisionRowsContainer, RevisionsPanel, row::revision_row};
use crate::{
    app::core::{WorkspaceHandle, WorkspaceViewedGraph},
    elements::{ActivePanel, PanelKind},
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

    // Summarized in forward (oldest-first) order so `known_nodes` reflects each revision's actual
    // prior state -- `AddGraphNode` is reused as a whole-node upsert for property edits too (see
    // `widgets::node::persistence_sync::sync_properties_to_graph`), so telling a genuine creation
    // apart from an edit to an already-known node needs that running history, not just the one
    // revision's own ops in isolation.
    let mut known_nodes = BTreeSet::new();
    let summaries: Vec<String> = revisions
        .iter()
        .map(|rev| summarize_ops(&rev.modifications, &mut known_nodes))
        .collect();

    let current_id = revisions.last().map(|rev| rev.id);
    for (rev, summary) in revisions.iter().zip(summaries).rev() {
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
/// ones, e.g. `"+2 nodes  ~1 node  -1 node  ~1 attr"`. `known_nodes` is the set of node ids that
/// exist as of the start of this revision, threaded in from the caller and updated in place as
/// `ops` are walked, so an `AddGraphNode` for an id already in it -- a wholesale property-update
/// upsert, not a real creation -- counts as `~1 node` instead of `+1 node`.
fn summarize_ops(
    ops: &GraphEditOperations<SndNodeData, SndConnection>,
    known_nodes: &mut BTreeSet<GraphNodeId>,
) -> String {
    let (mut nodes_added, mut nodes_updated, mut nodes_removed) = (0u32, 0u32, 0u32);
    let (mut links_added, mut links_removed) = (0u32, 0u32);
    let (mut meta, mut attrs) = (0u32, 0u32);

    for op in ops.iter() {
        match op {
            GraphEdit::AddGraphNode(id, _) => {
                if known_nodes.insert(*id) {
                    nodes_added += 1;
                } else {
                    nodes_updated += 1;
                }
            },
            GraphEdit::RemoveGraphNode(id) => {
                known_nodes.remove(id);
                nodes_removed += 1;
            },
            GraphEdit::LinkGraphNode(..) => links_added += 1,
            GraphEdit::UnlinkGraphNodes(..) => links_removed += 1,
            GraphEdit::UpdateNodeMeta(..) | GraphEdit::DeleteNodeMeta(..) => meta += 1,
            GraphEdit::UpdateAttribute(..) | GraphEdit::DeleteAttribute(..) => attrs += 1,
        }
    }

    let counts = [
        (nodes_added, "+", "node"),
        (nodes_updated, "~", "node"),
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
