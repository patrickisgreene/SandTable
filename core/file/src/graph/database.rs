use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{BuildHasher, Hash, Hasher},
};

use bevy::platform::hash::FixedState;
use chrono::Utc;
use derive_more::{Deref, DerefMut};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{
    DEFAULT_MAX_REVISION_COUNT, GraphError, GraphId, GraphLink, GraphNode, GraphRevision,
    GraphRevisionId, GraphState,
};
use crate::{
    GraphNodeId, RawValue,
    graph::{GraphEdit, GraphEditOperations},
};

#[derive(Debug, Default, Clone, Deref, DerefMut, Serialize, Deserialize)]
#[serde(bound = "N: Serialize + DeserializeOwned, L: Serialize + DeserializeOwned")]
pub struct GraphDatabase<N: GraphNode, L: GraphLink> {
    checksum: u64,
    #[deref]
    #[deref_mut]
    inner:    BTreeMap<GraphId, Vec<GraphRevision<N, L>>>,
}

impl<N: GraphNode, L: GraphLink> Hash for GraphDatabase<N, L> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Exclude the cached `checksum` field so recomputed checksums are
        // stable and `calculate_checksum` agrees with the stored value.
        self.inner.hash(state);
    }
}

impl<N: GraphNode, L: GraphLink> GraphDatabase<N, L> {
    pub fn new() -> GraphDatabase<N, L> {
        let inner: BTreeMap<uuid::Uuid, Vec<GraphRevision<N, L>>> = Default::default();
        let checksum = FixedState::default().hash_one(&inner);
        GraphDatabase { checksum, inner }
    }

    /// Fetch all the graph ids for graphs defined in this database.
    pub fn graph_ids(&self) -> impl Iterator<Item = GraphId> { self.keys().copied() }

    pub fn checksum(&self) -> u64 { self.checksum }

    pub fn calculate_checksum(&self) -> u64 { FixedState::default().hash_one(self) }

    pub fn revision_ids(
        &self,
        graph: GraphId,
    ) -> Result<impl Iterator<Item = GraphRevisionId>, GraphError<N, L>> {
        self.get(&graph)
            .ok_or(GraphError::InvalidGraphId(graph))
            .map(|x| x.iter().map(|x| x.id))
    }

    pub fn revisions(
        &self,
        graph: GraphId,
    ) -> Result<impl Iterator<Item = &GraphRevision<N, L>>, GraphError<N, L>> {
        self.get(&graph)
            .ok_or(GraphError::InvalidGraphId(graph))
            .map(|x| x.iter())
    }

    pub fn current_revision(
        &self,
        graph: GraphId,
    ) -> Result<&GraphRevision<N, L>, GraphError<N, L>> {
        self.get(&graph)
            .and_then(|x| x.iter().last())
            .ok_or(GraphError::InvalidGraphId(graph))
    }

    pub fn current_revision_id(&self, graph: GraphId) -> Result<GraphRevisionId, GraphError<N, L>> {
        self.get(&graph)
            .and_then(|x| x.iter().last().map(|x| x.id))
            .ok_or(GraphError::InvalidGraphId(graph))
    }

    pub fn revision(
        &self,
        graph: GraphId,
        revision: GraphRevisionId,
    ) -> Result<&GraphRevision<N, L>, GraphError<N, L>> {
        self.get(&graph)
            .ok_or(GraphError::InvalidGraphId(graph))
            .and_then(|rev_list| {
                rev_list
                    .iter()
                    .find(|rev| rev.id == revision)
                    .ok_or(GraphError::InvalidRevisionId(revision))
            })
    }

    pub fn attribute<S: AsRef<str>>(&self, graph: GraphId, key: S) -> Option<&RawValue> {
        let graph = self.get(&graph)?;
        for rev in graph.iter().rev() {
            for edit in rev.modifications.iter() {
                if edit.is_update_attribute()
                    && let Some((attr, value)) = edit.try_unwrap_update_attribute_ref()
                    && key.as_ref() == attr
                {
                    return Some(value);
                }
            }
        }
        None
    }

    /// Retrieve the max_revision_count attribute for the given graph
    /// or else return DEFAULT_MAX_REVISION_COUNT.
    pub fn max_revision_count(&self, graph: GraphNodeId) -> usize {
        self.attribute(graph, "max_revision_count")
            .and_then(|value| value.bytes.as_slice().try_into().ok())
            .map(u32::from_le_bytes)
            .unwrap_or(DEFAULT_MAX_REVISION_COUNT) as usize
    }

    pub fn revision_state(
        &self,
        graph: GraphNodeId,
        revision: GraphRevisionId,
    ) -> Result<GraphState<N, L>, Vec<GraphError<N, L>>> {
        let revisions: Vec<_> = self.revisions(graph).map_err(|x| vec![x; 1])?.collect();
        let revision_index = revisions
            .iter()
            .position(|x| x.id == revision)
            .ok_or(vec![GraphError::InvalidRevisionId(revision)])?;

        let mut state = GraphState::<N, L>::default();
        for rev in revisions.iter().take(revision_index + 1) {
            state.apply(&rev.modifications)?;
        }

        Ok(state)
    }

    /// State after folding every revision so far, or the empty state if the
    /// graph is registered but has no revisions yet. Unlike going through
    /// `current_revision_id`, a freshly-registered graph with zero revisions
    /// isn't an error here — there's just nothing to fold, which `revise()`
    /// relies on to validate the very first revision it adds to a new graph.
    pub fn current_revision_state(
        &self,
        graph: GraphNodeId,
    ) -> Result<GraphState<N, L>, Vec<GraphError<N, L>>> {
        let revisions = self.revisions(graph).map_err(|x| vec![x; 1])?;

        let mut state = GraphState::<N, L>::default();
        for rev in revisions {
            state.apply(&rev.modifications)?;
        }

        Ok(state)
    }

    pub(crate) fn graph_revisions_mut(
        &mut self,
        graph: GraphId,
    ) -> Result<&mut Vec<GraphRevision<N, L>>, GraphError<N, L>> {
        self.get_mut(&graph)
            .ok_or(GraphError::InvalidGraphId(graph))
    }

    /// Every modification recorded after the revision whose `checksum_after`
    /// matches `checksum`, concatenated in revision order. If no revision
    /// matches (the caller's view predates every revision we have, or the
    /// graph was reset), every revision is treated as "since" -- the same
    /// fallback `revise` uses when scoping conflict detection.
    pub fn revisions_since(
        &self,
        graph: GraphId,
        checksum: u64,
    ) -> Result<GraphEditOperations<N, L>, GraphError<N, L>> {
        let graph_revisions = self.get(&graph).ok_or(GraphError::InvalidGraphId(graph))?;

        let boundary = graph_revisions
            .iter()
            .rposition(|rev| rev.checksum_after == checksum)
            .map(|index| index + 1)
            .unwrap_or(0);

        let mut ops = GraphEditOperations::<N, L>::new();
        for rev in graph_revisions.iter().skip(boundary) {
            ops.extend(rev.modifications.iter().cloned());
        }

        Ok(ops)
    }

    /// Validates that every `AddGraphNode`/`RemoveGraphNode`/`LinkGraphNode`/`UnlinkGraphNodes` in
    /// `operations` references a node that actually exists at the point it's applied -- shared by
    /// [`revise`](Self::revise) (a brand new revision) and [`amend`](Self::amend) (folding into
    /// the currently open one), since both need to check against the same "state so far"
    /// (`current_revision_state` already folds every revision, including whichever one is being
    /// amended). Walks the batch in order, tracking nodes added/removed earlier in this same
    /// batch, so e.g. an `AddGraphNode` followed by a `LinkGraphNode` referencing it in the same
    /// batch is recognized rather than checked against a single pre-batch snapshot.
    fn validate_ops(
        &self,
        graph: GraphId,
        operations: &GraphEditOperations<N, L>,
    ) -> Result<(), Vec<GraphError<N, L>>> {
        let current_revision = self.current_revision_state(graph)?;
        let mut known_nodes: BTreeSet<GraphNodeId> =
            current_revision.nodes.keys().copied().collect();
        let mut node_errors = vec![];

        for op in operations.iter() {
            match op {
                GraphEdit::AddGraphNode(uuid, _) => {
                    known_nodes.insert(*uuid);
                },
                GraphEdit::RemoveGraphNode(uuid) => {
                    if !known_nodes.remove(uuid) {
                        node_errors.push(GraphError::InvalidNodeId(*uuid));
                    }
                },
                GraphEdit::LinkGraphNode(uuid, uuid1, _) => {
                    if !known_nodes.contains(uuid) {
                        node_errors.push(GraphError::InvalidNodeId(*uuid));
                    }
                    if !known_nodes.contains(uuid1) {
                        node_errors.push(GraphError::InvalidNodeId(*uuid1));
                    }
                },
                GraphEdit::UnlinkGraphNodes(uuid, uuid1) => {
                    if !known_nodes.contains(uuid) {
                        node_errors.push(GraphError::InvalidNodeId(*uuid));
                    }
                    if !known_nodes.contains(uuid1) {
                        node_errors.push(GraphError::InvalidNodeId(*uuid1));
                    }
                },
                _ => {},
            }
        }

        if !node_errors.is_empty() {
            return Err(node_errors);
        }
        Ok(())
    }

    pub fn revise(
        &mut self,
        graph: GraphId,
        db_checksum: u64,
        operations: GraphEditOperations<N, L>,
    ) -> Result<GraphRevisionId, Vec<GraphError<N, L>>> {
        // Identify wether the database has changed since we've last seen it.
        let db_modified = db_checksum != self.checksum;

        // Get max revision count from the revised options first else check the initial options
        // and return MAX_REVISION_COUNT if neither one is set.
        let max_revision_count = operations
            .attribute("max_revision_count")
            .and_then(|x| x.bytes.as_slice().try_into().ok())
            .map(|bytes| u32::from_le_bytes(bytes) as usize)
            .unwrap_or(self.max_revision_count(graph));

        let id = GraphRevisionId::new_v4();

        self.validate_ops(graph, &operations)?;

        if db_modified {
            let remote = self
                .revisions_since(graph, db_checksum)
                .map_err(|x| vec![x; 1])?;
            let conflicts = operations.conflicts_with(&remote);

            if !conflicts.is_empty() {
                return Err(vec![GraphError::Conflict(conflicts)]);
            }
        }

        // Add the new revision
        let previous_checksum = self.checksum;
        {
            let graph_revisions = self.graph_revisions_mut(graph).map_err(|x| vec![x; 1])?;

            graph_revisions.push(GraphRevision::<N, L> {
                id,
                datetime: Utc::now(),
                modifications: operations,
                checksum_after: previous_checksum,
            });

            // If weve reached the max number of revisions perform a merge.
            while graph_revisions.len() > max_revision_count {
                let first_leaf = graph_revisions.remove(0).modifications;
                let second_leaf = &mut graph_revisions[0];

                first_leaf
                    .merge_into_self(&mut second_leaf.modifications)
                    .map_err(|x| vec![x; 1])?;
            }
        }

        // Record the database checksum as of this revision so future conflict
        // detection can scope to the revisions added since a caller's view.
        let checksum = self.calculate_checksum();
        if let Some(last) = self
            .graph_revisions_mut(graph)
            .map_err(|x| vec![x; 1])?
            .last_mut()
        {
            last.checksum_after = checksum;
        }
        self.checksum = checksum;

        Ok(id)
    }

    /// Folds `operations` into `working` -- the currently open (not-yet-saved) revision for
    /// `graph` -- instead of appending a brand new [`GraphRevision`], so an editing session
    /// between saves accumulates into one revision rather than one per edit (see the app's own
    /// `GraphWriter`, which tracks which revision is still open). Reuses the same
    /// [`GraphEditOperations::merge_into_self`] that [`revise`](Self::revise)'s max-revision-count
    /// cap already uses to squash old history, so the amended revision ends up exactly as it
    /// would have if it had always contained every folded-in op, with superseded ops pruned along
    /// the way.
    ///
    /// Skips `revise`'s conflict check: this only ever folds this app's own not-yet-saved local
    /// edits into a revision it itself just created, never a remote writer's -- there's nothing to
    /// conflict with.
    pub fn amend(
        &mut self,
        graph: GraphId,
        working: GraphRevisionId,
        operations: GraphEditOperations<N, L>,
    ) -> Result<(), Vec<GraphError<N, L>>> {
        self.validate_ops(graph, &operations)?;

        let mut operations = operations;
        {
            let graph_revisions = self.graph_revisions_mut(graph).map_err(|x| vec![x; 1])?;
            let Some(last) = graph_revisions.last_mut() else {
                return Err(vec![GraphError::InvalidRevisionId(working)]);
            };
            if last.id != working {
                return Err(vec![GraphError::InvalidRevisionId(working)]);
            }

            let existing = std::mem::replace(&mut last.modifications, GraphEditOperations::new());
            existing
                .merge_into_self(&mut operations)
                .map_err(|x| vec![x; 1])?;
            last.modifications = operations;
            last.datetime = Utc::now();
        }

        // Record the database checksum as of this amendment, same as `revise` does.
        let checksum = self.calculate_checksum();
        if let Some(last) = self
            .graph_revisions_mut(graph)
            .map_err(|x| vec![x; 1])?
            .last_mut()
        {
            last.checksum_after = checksum;
        }
        self.checksum = checksum;

        Ok(())
    }
}
