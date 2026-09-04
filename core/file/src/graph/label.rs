use super::{GraphDatabase, GraphId, GraphLink, GraphNode};
use crate::RawValue;

/// The `attributes` key a graph's optional human-friendly label is stored under (see
/// `GraphState::attributes`) -- the same generic per-graph metadata mechanism
/// `design/shader/ShaderGraph.md`'s per-graph `stage` property already uses, not a bespoke struct
/// field. Per `design/app/CliArgs.md`'s "Graph label" section: settable from the UI (not required
/// to be unique), and resolved by [`resolve_graph_ref`] for `sandtable run --graph`.
pub const GRAPH_LABEL_ATTRIBUTE: &str = "label";
/// Reserved per-graph Graph Type identity. Files written before Graph Types existed omit this;
/// callers must treat absence as [`DEFAULT_GRAPH_TYPE`].
pub const GRAPH_TYPE_ATTRIBUTE: &str = "graph_type";
pub const DEFAULT_GRAPH_TYPE: &str = "system";

pub fn graph_type<N: GraphNode, L: GraphLink>(
    database: &GraphDatabase<N, L>,
    graph: GraphId,
) -> &str {
    database
        .attribute(graph, GRAPH_TYPE_ATTRIBUTE)
        .and_then(RawValue::as_str)
        .unwrap_or(DEFAULT_GRAPH_TYPE)
}

/// A graph's current label, if it has one and it's still string-typed.
pub fn graph_label<N: GraphNode, L: GraphLink>(
    database: &GraphDatabase<N, L>,
    graph: GraphId,
) -> Option<&str> {
    database
        .attribute(graph, GRAPH_LABEL_ATTRIBUTE)
        .and_then(RawValue::as_str)
}

/// Resolves `sandtable run --graph`'s argument (`design/app/CliArgs.md`) against `database`:
/// first as a literal [`GraphId`] (UUID) that actually exists in `database`, then by
/// [`GRAPH_LABEL_ATTRIBUTE`] if that fails. Per that doc, the UUID form wins if a label
/// collides with another graph's UUID string (an unlikely but possible coincidence).
pub fn resolve_graph_ref<N: GraphNode, L: GraphLink>(
    database: &GraphDatabase<N, L>,
    reference: &str,
) -> Option<GraphId> {
    if let Ok(id) = reference.parse::<GraphId>()
        && database.graph_ids().any(|existing| existing == id)
    {
        return Some(id);
    }
    database
        .graph_ids()
        .find(|&id| graph_label(database, id) == Some(reference))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        SndConnection, SndNodeData,
        graph::{GraphEdit, GraphEditOperations},
    };

    fn database_with_labeled_graph(
        label: &str,
    ) -> (GraphDatabase<SndNodeData, SndConnection>, GraphId) {
        let mut database = GraphDatabase::<SndNodeData, SndConnection>::new();
        let graph = GraphId::new_v4();
        database.insert(graph, Vec::new());
        let mut ops = GraphEditOperations::new();
        ops.push(GraphEdit::UpdateAttribute(
            GRAPH_LABEL_ATTRIBUTE.into(),
            RawValue::from_string(label.to_string()),
        ));
        database.revise(graph, database.checksum(), ops).unwrap();
        (database, graph)
    }

    #[test]
    fn resolves_by_exact_uuid() {
        let (database, graph) = database_with_labeled_graph("main");
        assert_eq!(
            resolve_graph_ref(&database, &graph.to_string()),
            Some(graph)
        );
    }

    #[test]
    fn missing_graph_type_is_legacy_system() {
        let (database, graph) = database_with_labeled_graph("main");
        assert_eq!(graph_type(&database, graph), DEFAULT_GRAPH_TYPE);
    }

    #[test]
    fn resolves_by_label() {
        let (database, graph) = database_with_labeled_graph("main");
        assert_eq!(resolve_graph_ref(&database, "main"), Some(graph));
    }

    #[test]
    fn unknown_reference_resolves_to_nothing() {
        let (database, _graph) = database_with_labeled_graph("main");
        assert_eq!(resolve_graph_ref(&database, "does-not-exist"), None);
    }

    #[test]
    fn a_uuid_that_happens_to_match_a_label_string_is_not_treated_as_an_id() {
        // "main" doesn't parse as a UUID at all, so this just confirms the label fallback path
        // (rather than a `Uuid::parse_str` panic/short-circuit) is what resolves it.
        let (database, graph) = database_with_labeled_graph("main");
        assert!("main".parse::<GraphId>().is_err());
        assert_eq!(resolve_graph_ref(&database, "main"), Some(graph));
    }
}
