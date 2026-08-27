use bevy::{ecs::system::SystemParam, prelude::*};
use snd_file::{GraphNodeId, SndConnection, SndContents, SndNodeData, graph::GraphEditOperations};

use crate::app::core::{WorkingGraphRevisions, WorkspaceHandle, WorkspaceViewedGraph};

/// Applies a batch of `GraphEdit`s directly onto the currently loaded [`SndContents`] asset in
/// memory -- see the `editor::persistence` module docs for why this doesn't touch disk. Every
/// [`revise`](Self::revise) call reads the graph's checksum immediately beforehand, so as long as
/// this app is the only writer touching the asset (true today -- nothing else calls `revise`),
/// `GraphDatabase::revise`'s concurrent-modification check never trips.
///
/// Folds edits into one open revision per graph rather than minting a new one every call --
/// [`WorkingGraphRevisions`] tracks which revision (if any) is still open, so a whole editing
/// session between saves accumulates into a single [`GraphRevision`](snd_file::graph::GraphRevision),
/// the same way `git commit` doesn't happen on every keystroke. `editor::persistence::attempt_save`
/// clears it on a successful save, so the next edit starts a fresh revision.
#[derive(SystemParam)]
pub struct GraphWriter<'w> {
    handle:       Res<'w, WorkspaceHandle>,
    viewed_graph: Res<'w, WorkspaceViewedGraph>,
    files:        ResMut<'w, Assets<SndContents>>,
    working:      ResMut<'w, WorkingGraphRevisions>,
}

impl GraphWriter<'_> {
    /// Applies `ops` to whichever graph is currently spawned on the canvas
    /// ([`WorkspaceViewedGraph`] -- the root graph normally, or a subgraph while one is open).
    /// Silently drops them (with a `warn!`) if there's no viewed graph or the workspace asset
    /// isn't loaded -- both are startup-ordering states rather than user-facing errors, so
    /// there's nothing more useful to do with them here.
    pub fn revise(&mut self, ops: GraphEditOperations<SndNodeData, SndConnection>) {
        let Some(graph_id) = self.viewed_graph.0 else {
            warn!(
                "GraphWriter::revise: no viewed graph, dropping {} op(s)",
                ops.len()
            );
            return;
        };
        self.revise_graph(graph_id, ops);
    }

    /// Applies `ops` to `graph_id` explicitly, regardless of what's currently viewed -- for the
    /// one case that must reach past `WorkspaceViewedGraph`: recomputing a `Subgraph` node's
    /// cached ports in the *root* graph while its nested graph is still the one being viewed (see
    /// `editor::commands::subgraph_support::resync_subgraph_ports`).
    pub fn revise_graph(
        &mut self,
        graph_id: GraphNodeId,
        ops: GraphEditOperations<SndNodeData, SndConnection>,
    ) {
        let Some(mut file) = self.files.get_mut(&self.handle.0) else {
            warn!("GraphWriter::revise_graph: workspace asset not loaded");
            return;
        };
        // "Create on first use", matching `snd_file::writer::SndFileWriter::write_locked`'s own
        // `contents.graph.entry(graph).or_insert_with(Vec::new)` before its `revise()` call --
        // `GraphDatabase::revise` itself errors on an unregistered graph id (`InvalidGraphId`)
        // rather than creating one, so every caller needs this same step first.
        file.graph.entry(graph_id).or_insert_with(Vec::new);

        // Fold into the already-open revision if this graph has one; otherwise this is the first
        // edit since the last save (or since load), so start a new one and remember its id.
        let outcome = if let Some(&working) = self.working.0.get(&graph_id) {
            file.graph.amend(graph_id, working, ops)
        } else {
            let checksum = file.graph.checksum();
            file.graph.revise(graph_id, checksum, ops).map(|id| {
                self.working.0.insert(graph_id, id);
            })
        };
        if let Err(errors) = outcome {
            warn!("GraphWriter::revise_graph failed: {errors:?}");
        }
    }
}
