use std::collections::BTreeMap;

use bevy::{ecs::system::SystemParam, prelude::*};
use smol_str::SmolStr;
use sndfile::{GraphNodeId, SndConnection, SndContents, SndData, graph::GraphEditOperations};

use crate::core::{WorkspaceHandle, WorkspaceViewedGraph};

/// Applies a batch of `GraphEdit`s directly onto the currently loaded [`SndContents`] asset in
/// memory -- see the `editor::persistence` module docs for why this doesn't touch disk. Every
/// [`revise`](Self::revise) call reads the graph's checksum immediately beforehand, so as long as
/// this app is the only writer touching the asset (true today -- nothing else calls `revise`),
/// `GraphDatabase::revise`'s concurrent-modification check never trips.
#[derive(SystemParam)]
pub struct GraphWriter<'w> {
    handle:       Res<'w, WorkspaceHandle>,
    viewed_graph: Res<'w, WorkspaceViewedGraph>,
    files:        ResMut<'w, Assets<SndContents>>,
}

impl GraphWriter<'_> {
    /// Applies `ops` to whichever graph is currently spawned on the canvas
    /// ([`WorkspaceViewedGraph`] -- the root graph normally, or a subgraph while one is open).
    /// Silently drops them (with a `warn!`) if there's no viewed graph or the workspace asset
    /// isn't loaded -- both are startup-ordering states rather than user-facing errors, so
    /// there's nothing more useful to do with them here.
    pub fn revise(&mut self, ops: GraphEditOperations<BTreeMap<SmolStr, SndData>, SndConnection>) {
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
        ops: GraphEditOperations<BTreeMap<SmolStr, SndData>, SndConnection>,
    ) {
        let Some(mut file) = self.files.get_mut(&self.handle.0) else {
            warn!("GraphWriter::revise_graph: workspace asset not loaded");
            return;
        };
        // "Create on first use", matching `sndfile::writer::SndFileWriter::write_locked`'s own
        // `contents.graph.entry(graph).or_insert_with(Vec::new)` before its `revise()` call --
        // `GraphDatabase::revise` itself errors on an unregistered graph id (`InvalidGraphId`)
        // rather than creating one, so every caller needs this same step first.
        file.graph.entry(graph_id).or_insert_with(Vec::new);
        let checksum = file.graph.checksum();
        if let Err(errors) = file.graph.revise(graph_id, checksum, ops) {
            warn!("GraphWriter::revise_graph failed: {errors:?}");
        }
    }
}
