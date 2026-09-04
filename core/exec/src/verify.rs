use std::collections::BTreeSet;

use smol_str::SmolStr;
pub use snd_app::{NodeDiagnostic, VerificationFailure, VerificationFailureKind};
use snd_file::{GraphNodeId, RawValue, SndConnection, SndNodeData, graph::GraphState};
use snd_graph::{
    GraphTypeRegistry, NodeRegistry, PlainValue, PortDefaults, PortDirection, PortRole,
    port_defaults_from_meta,
};

use crate::topo::whole_graph_topological_order;

/// Every structural problem in `state`, checked directly (no subgraph recursion -- callers that
/// need that, e.g. the trigger-time pre-flight pass, flatten nested graphs into `state` first via
/// their own expansion step). Covers cycles, node configuration, required/defaulted inputs, and
/// connection structure/type compatibility. Artifact resolution remains the compiler's job because
/// it requires the referenced graph and compile cache rather than this graph state alone.
pub fn verify_graph(
    state: &GraphState<SndNodeData, SndConnection>,
    registry: &NodeRegistry,
    types: &GraphTypeRegistry,
) -> Vec<VerificationFailure> {
    let mut failures = collect_cycle_failures(state);
    failures.extend(collect_missing_input_failures(state, registry));
    failures.extend(collect_node_failures(state, registry));
    failures.extend(collect_invalid_default_failures(state, registry));
    failures.extend(collect_connection_failures(state, registry, types));
    failures
}

fn collect_invalid_default_failures(
    state: &GraphState<SndNodeData, SndConnection>,
    registry: &NodeRegistry,
) -> Vec<VerificationFailure> {
    let mut failures = Vec::new();
    for (node, data) in &state.nodes {
        let Some(path) = state
            .node_meta
            .get(node)
            .and_then(|meta| meta.get("type_path"))
            .and_then(RawValue::as_str)
        else {
            continue;
        };
        let Some(descriptor) = registry.get_descriptor(path, data) else {
            continue;
        };
        for (port, raw) in port_defaults_from_meta(state.node_meta.get(node)).0 {
            let valid_port = descriptor.ports().get(&port).is_some_and(|descriptor| {
                descriptor.direction == PortDirection::Input && descriptor.role == PortRole::Value
            });
            let diagnostic = if !valid_port {
                Some(
                    NodeDiagnostic::new("literal is attached to a missing or non-input port")
                        .at_port(port.clone()),
                )
            } else if PlainValue::from_raw_value(&raw).is_none() {
                Some(NodeDiagnostic::new("literal value cannot be decoded").at_port(port.clone()))
            } else {
                None
            };
            if let Some(diagnostic) = diagnostic {
                failures.push(VerificationFailure {
                    node:       *node,
                    port:       Some(port),
                    kind:       VerificationFailureKind::InvalidInput,
                    diagnostic: Some(diagnostic),
                });
            }
        }
    }
    failures
}

/// Whole-graph cycle check -- unlike `compile::compile_execution_order`'s Kahn's sort, this isn't
/// scoped to whatever's reachable from one Push/Pull target: every node in `state` is considered,
/// since live/pre-flight validation needs to know about a cycle regardless of whether any
/// particular run target would currently reach it. Every node [`whole_graph_topological_order`]
/// couldn't place (a cycle, or anything downstream of one) gets its own failure.
fn collect_cycle_failures(
    state: &GraphState<SndNodeData, SndConnection>,
) -> Vec<VerificationFailure> {
    let (_, cyclic) = whole_graph_topological_order(state);
    cyclic
        .into_iter()
        .map(|node| VerificationFailure {
            node,
            port: None,
            kind: VerificationFailureKind::Cycle,
            diagnostic: None,
        })
        .collect()
}

fn collect_missing_input_failures(
    state: &GraphState<SndNodeData, SndConnection>,
    registry: &NodeRegistry,
) -> Vec<VerificationFailure> {
    let mut linked_inputs: BTreeSet<(GraphNodeId, SmolStr)> = BTreeSet::new();
    for (_, to, connection) in &state.links {
        linked_inputs.insert((*to, connection.to_port.clone()));
    }

    let mut failures = Vec::new();
    for (node_id, data) in &state.nodes {
        let meta = state.node_meta.get(node_id);
        let Some(type_path) = meta
            .and_then(|meta| meta.get("type_path"))
            .and_then(RawValue::as_str)
        else {
            continue;
        };
        let Some(descriptor) = registry.get_descriptor(type_path, data) else {
            continue;
        };
        let defaults = port_defaults_from_meta(meta);
        let ports = descriptor
            .ports()
            .iter()
            .map(|(name, port)| (name.clone(), port.direction, port.role, port.required))
            .collect::<Vec<_>>();
        for port in missing_inputs_for_node(&ports, *node_id, &linked_inputs, &defaults) {
            failures.push(VerificationFailure {
                node:       *node_id,
                port:       Some(port),
                kind:       VerificationFailureKind::MissingInput,
                diagnostic: None,
            });
        }
    }
    failures
}

fn collect_node_failures(
    state: &GraphState<SndNodeData, SndConnection>,
    registry: &NodeRegistry,
) -> Vec<VerificationFailure> {
    let mut failures = Vec::new();
    for (node, data) in &state.nodes {
        let Some(type_path) = state
            .node_meta
            .get(node)
            .and_then(|meta| meta.get("type_path"))
            .and_then(RawValue::as_str)
        else {
            failures.push(VerificationFailure {
                node:       *node,
                port:       None,
                kind:       VerificationFailureKind::InvalidNode,
                diagnostic: Some(NodeDiagnostic::new("node has no registered type")),
            });
            continue;
        };
        if registry.get_descriptor(type_path, data).is_none() {
            failures.push(VerificationFailure {
                node:       *node,
                port:       None,
                kind:       VerificationFailureKind::InvalidNode,
                diagnostic: Some(NodeDiagnostic::new(format!(
                    "cannot load node type '{type_path}'"
                ))),
            });
            continue;
        }
        if let Some(verifier) = registry.get_node_verify(type_path, data) {
            failures.extend(
                verifier
                    .verify()
                    .into_iter()
                    .map(|diagnostic| VerificationFailure {
                        node:       *node,
                        port:       diagnostic.port.clone(),
                        kind:       VerificationFailureKind::InvalidInput,
                        diagnostic: Some(diagnostic),
                    }),
            );
        }
    }
    failures
}

fn collect_connection_failures(
    state: &GraphState<SndNodeData, SndConnection>,
    registry: &NodeRegistry,
    types: &GraphTypeRegistry,
) -> Vec<VerificationFailure> {
    let descriptor = |node: &GraphNodeId| {
        let data = state.nodes.get(node)?;
        let path = state.node_meta.get(node)?.get("type_path")?.as_str()?;
        registry.get_descriptor(path, data)
    };
    let mut occupied = BTreeSet::new();
    let mut failures = Vec::new();
    for (from, to, link) in &state.links {
        let Some(from_node) = descriptor(from) else {
            failures.push(connection_failure(
                *from,
                Some(link.from_port.clone()),
                "connection starts at a missing node",
            ));
            continue;
        };
        let Some(to_node) = descriptor(to) else {
            failures.push(connection_failure(
                *to,
                Some(link.to_port.clone()),
                "connection ends at a missing node",
            ));
            continue;
        };
        let Some(output) = from_node.ports().remove(&link.from_port) else {
            failures.push(connection_failure(
                *from,
                Some(link.from_port.clone()),
                "connection uses a missing output port",
            ));
            continue;
        };
        let Some(input) = to_node.ports().remove(&link.to_port) else {
            failures.push(connection_failure(
                *to,
                Some(link.to_port.clone()),
                "connection uses a missing input port",
            ));
            continue;
        };
        if output.direction != PortDirection::Output || input.direction != PortDirection::Input {
            failures.push(connection_failure(
                *to,
                Some(link.to_port.clone()),
                "connection has reversed port directions",
            ));
        } else if types.negotiate(&output.ty, &input.ty).is_none() {
            failures.push(connection_failure(
                *to,
                Some(link.to_port.clone()),
                format!(
                    "cannot connect {} to {}",
                    output.ty.label(),
                    input.ty.label()
                ),
            ));
        }
        if !occupied.insert((*to, link.to_port.clone())) {
            failures.push(connection_failure(
                *to,
                Some(link.to_port.clone()),
                "input has more than one connection",
            ));
        }
    }
    failures
}

fn connection_failure(
    node: GraphNodeId,
    port: Option<SmolStr>,
    message: impl Into<String>,
) -> VerificationFailure {
    let mut diagnostic = NodeDiagnostic::new(message);
    diagnostic.port = port.clone();
    VerificationFailure {
        node,
        port,
        kind: VerificationFailureKind::InvalidConnection,
        diagnostic: Some(diagnostic),
    }
}

/// The port-level check itself, factored out of [`collect_missing_input_failures`] so it's
/// testable without going through `NodeRegistry`/`bevy_reflect` -- `ports` only needs each port's
/// name/direction/role (not its full type), so callers can hand in either a real descriptor's
/// ports (mapped down) or, in tests, a hand-built list. A `Value`-role `Input` port is satisfied
/// by either an incoming link or a stored literal. Malformed literals are reported separately by
/// [`collect_invalid_default_failures`], avoiding a duplicate missing-input marker.
fn missing_inputs_for_node(
    ports: &[(SmolStr, PortDirection, PortRole, bool)],
    node: GraphNodeId,
    linked_inputs: &BTreeSet<(GraphNodeId, SmolStr)>,
    defaults: &PortDefaults,
) -> Vec<SmolStr> {
    ports
        .iter()
        .filter(|(_, direction, role, required)| {
            *direction == PortDirection::Input && *role == PortRole::Value && *required
        })
        .filter(|(name, ..)| !linked_inputs.contains(&(node, name.clone())))
        .filter(|(name, ..)| !defaults.0.contains_key(name))
        .map(|(name, ..)| name.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use snd_file::SndConnectionQuality;

    use super::*;

    fn link(
        from: GraphNodeId,
        to: GraphNodeId,
        to_port: &str,
    ) -> (GraphNodeId, GraphNodeId, SndConnection) {
        (
            from,
            to,
            SndConnection {
                from_port: "output".into(),
                to_port:   to_port.into(),
                quality:   SndConnectionQuality::Solid,
            },
        )
    }

    #[test]
    fn linear_chain_has_no_cycle_failures() {
        let (a, b, c) = (
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
        );
        let mut state = GraphState::default();
        state.nodes.insert(a, SndNodeData::default());
        state.nodes.insert(b, SndNodeData::default());
        state.nodes.insert(c, SndNodeData::default());
        state.links = vec![link(a, b, "input"), link(b, c, "input")];

        assert!(collect_cycle_failures(&state).is_empty());
    }

    #[test]
    fn a_two_node_cycle_flags_both_nodes() {
        let (a, b) = (GraphNodeId::new_v4(), GraphNodeId::new_v4());
        let mut state = GraphState::default();
        state.nodes.insert(a, SndNodeData::default());
        state.nodes.insert(b, SndNodeData::default());
        state.links = vec![link(a, b, "input"), link(b, a, "input")];

        let failures = collect_cycle_failures(&state);
        let flagged: BTreeSet<GraphNodeId> = failures.iter().map(|f| f.node).collect();
        assert_eq!(flagged, BTreeSet::from([a, b]));
        assert!(
            failures
                .iter()
                .all(|f| f.kind == VerificationFailureKind::Cycle && f.port.is_none())
        );
    }

    #[test]
    fn a_node_downstream_of_a_cycle_is_also_flagged() {
        // a -> b -> a (cycle), plus b -> c downstream of it.
        let (a, b, c) = (
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
            GraphNodeId::new_v4(),
        );
        let mut state = GraphState::default();
        for id in [a, b, c] {
            state.nodes.insert(id, SndNodeData::default());
        }
        state.links = vec![
            link(a, b, "input"),
            link(b, a, "input"),
            link(b, c, "input"),
        ];

        let flagged: BTreeSet<GraphNodeId> = collect_cycle_failures(&state)
            .into_iter()
            .map(|f| f.node)
            .collect();
        assert_eq!(flagged, BTreeSet::from([a, b, c]));
    }

    fn ports_with_one_required_input() -> Vec<(SmolStr, PortDirection, PortRole, bool)> {
        vec![
            ("value".into(), PortDirection::Input, PortRole::Value, true),
            (
                "exec".into(),
                PortDirection::Input,
                PortRole::Execution,
                true,
            ),
            ("out".into(), PortDirection::Output, PortRole::Value, false),
        ]
    }

    #[test]
    fn unlinked_value_input_with_no_literal_is_missing() {
        let node = GraphNodeId::new_v4();
        let ports = ports_with_one_required_input();
        let missing =
            missing_inputs_for_node(&ports, node, &BTreeSet::new(), &PortDefaults::default());
        assert_eq!(missing, vec![SmolStr::from("value")]);
    }

    #[test]
    fn a_link_satisfies_the_input() {
        let node = GraphNodeId::new_v4();
        let ports = ports_with_one_required_input();
        let linked = BTreeSet::from([(node, SmolStr::from("value"))]);
        assert!(
            missing_inputs_for_node(&ports, node, &linked, &PortDefaults::default()).is_empty()
        );
    }

    #[test]
    fn a_stored_literal_satisfies_the_input() {
        let node = GraphNodeId::new_v4();
        let ports = ports_with_one_required_input();
        let defaults = PortDefaults(BTreeMap::from([(
            SmolStr::from("value"),
            PlainValue::Float(1.0).to_raw_value(),
        )]));
        assert!(missing_inputs_for_node(&ports, node, &BTreeSet::new(), &defaults).is_empty());
    }

    #[test]
    fn execution_and_output_ports_are_never_flagged() {
        let node = GraphNodeId::new_v4();
        // Only the `Value` input is in the graph's link/default data at all -- `exec` (an
        // `Execution`-role input) and `out` (an output) are never satisfied by either, and must
        // still not appear in the result.
        let ports = ports_with_one_required_input();
        let linked = BTreeSet::from([(node, SmolStr::from("value"))]);
        assert!(
            missing_inputs_for_node(&ports, node, &linked, &PortDefaults::default()).is_empty()
        );
    }
}
