use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Mutex,
};

use bevy::{
    prelude::*,
    reflect::{TypeRegistry, serde::TypedReflectDeserializer},
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use serde::de::DeserializeSeed;
use smol_str::SmolStr;
use snd_exec::{
    CompileContext, CompileError, GraphCompiler, PlainValue, PortValues, RuntimeValue, TargetKind,
    compile_execution_order,
};
use snd_extension::{ExtensionRequest, InvocationMode};
use snd_file::{GraphNodeId, RawValue, SndConnection, SndNodeData, graph::GraphState};
use snd_graph::{
    CpuExecute, ExtensionNode, GraphTypeSystem, NodeExecutionMode, NodeSpec, PortDirection,
    ReflectCpuExecute, ReflectNodeSpec, node_meta_string, port_defaults_from_meta,
};

use crate::{
    GeometryMesh, GeometryTypeSystem, GeometryValue,
    nodes::{MeshOutput, Subgraph, SubgraphInput, SubgraphOutput, VariableInput, VariableOutput},
};

pub const MESH_ARTIFACT_TYPE: &str = "snd_geometry::GeometryMesh";

impl GeometryMesh {
    /// Encodes the concrete result of Geometry compilation for the shared artifact cache.
    pub fn to_raw_value(&self) -> Result<RawValue, CompileError> {
        ron::ser::to_string(self)
            .map(|value| RawValue {
                type_path: MESH_ARTIFACT_TYPE.into(),
                bytes:     value.into_bytes(),
            })
            .map_err(|error| failed(format!("could not encode compiled Mesh: {error}")))
    }

    pub fn from_raw_value(value: &RawValue) -> Result<Self, String> {
        if value.type_path != MESH_ARTIFACT_TYPE {
            return Err(format!(
                "expected {MESH_ARTIFACT_TYPE}, found {}",
                value.type_path
            ));
        }
        ron::de::from_bytes(&value.bytes)
            .map_err(|error| format!("could not decode compiled Mesh: {error}"))
    }
}

/// Direct Geometry compiler. Compilation is retained as an asynchronous task and polled by the
/// calling scheduler, keeping expensive CPU evaluation off the main thread.
pub struct GeometryCompiler {
    registry: AppTypeRegistry,
    jobs:     Mutex<HashMap<(snd_file::GraphNodeId, u64, u64), GeometryCompileTask>>,
}

type GeometryCompileTask =
    Task<Result<(RawValue, BTreeMap<snd_app::core::VariableId, RawValue>), CompileError>>;

impl GeometryCompiler {
    pub fn new(registry: AppTypeRegistry) -> Self {
        Self {
            registry,
            jobs: Mutex::new(HashMap::new()),
        }
    }
}

impl GraphCompiler for GeometryCompiler {
    fn version(&self) -> u32 { 4 }

    fn dependency_fingerprint(&self, context: &CompileContext<'_>) -> Result<u64, CompileError> {
        geometry_dependency_fingerprint(context, &self.registry)
    }

    fn dependencies(
        &self,
        context: &CompileContext<'_>,
    ) -> Result<Vec<snd_file::GraphRef>, CompileError> {
        geometry_graph_refs(context, &self.registry)
    }

    fn cacheable(&self, context: &CompileContext<'_>) -> Result<bool, CompileError> {
        Ok(!contains_variable_output(context, &self.registry)?)
    }

    fn compile(&self, context: &mut CompileContext<'_>) -> Result<RawValue, CompileError> {
        let fingerprint = self.dependency_fingerprint(context)?;
        let key = (context.graph_id, context.revision, fingerprint);
        let mut jobs = self
            .jobs
            .lock()
            .map_err(|_| failed("Geometry compile queue is poisoned"))?;
        if let Some(task) = jobs.get_mut(&key) {
            let Some(result) = block_on(poll_once(task)) else {
                return Err(CompileError::Pending);
            };
            jobs.remove(&key);
            let (artifact, updated_variables) = result?;
            if let Some(variables) = context.variables.as_deref_mut() {
                *variables = updated_variables;
            }
            return Ok(artifact);
        }

        let file = context.file.clone();
        let registry = self.registry.clone();
        let graph_id = context.graph_id;
        let revision = context.revision;
        let mut variables = context.variables.as_deref().cloned().unwrap_or_default();
        let extensions = context.extensions.cloned();
        let workspace_root = context.workspace_root.map(ToOwned::to_owned);
        let resolved_artifacts = context.resolved_artifacts.cloned().unwrap_or_default();
        jobs.insert(
            key,
            AsyncComputeTaskPool::get().spawn(async move {
                let mut compile_context = CompileContext {
                    graph_id,
                    revision,
                    file: &file,
                    variables: Some(&mut variables),
                    extensions: extensions.as_ref(),
                    workspace_root: workspace_root.as_deref(),
                    resolved_artifacts: Some(&resolved_artifacts),
                };
                let artifact = compile_geometry(&mut compile_context, &registry)?.to_raw_value()?;
                Ok((artifact, variables))
            }),
        );
        Err(CompileError::Pending)
    }
}

fn geometry_graph_refs(
    context: &CompileContext<'_>,
    registry: &AppTypeRegistry,
) -> Result<Vec<snd_file::GraphRef>, CompileError> {
    let registry = registry.read();
    let mut pending = vec![(context.graph_id, true)];
    let mut visited = BTreeSet::new();
    let mut references = BTreeSet::new();
    while let Some((graph_id, root)) = pending.pop() {
        if !visited.insert(graph_id) {
            continue;
        }
        let state = context
            .file
            .graph
            .current_revision_state(graph_id)
            .map_err(|errors| {
                failed(format!("could not materialize Geometry graph: {errors:?}"))
            })?;
        let nodes = state
            .nodes
            .iter()
            .map(|(id, data)| decode_node(*id, data, &state, &registry).map(|node| (*id, node)))
            .collect::<Result<BTreeMap<_, _>, _>>()
            .map_err(failed)?;
        let targets = nodes
            .iter()
            .filter_map(|(id, node)| {
                if root {
                    node.as_any().is::<MeshOutput>().then_some(*id)
                } else {
                    node.as_any().is::<SubgraphOutput>().then_some(*id)
                }
            })
            .collect::<Vec<_>>();
        for target in targets {
            let order = compile_execution_order(&state, target, TargetKind::Pull)
                .map_err(|error| failed(format!("could not order Geometry graph: {error}")))?;
            for id in order {
                let node = &nodes[&id];
                if let Some(subgraph) = node.as_any().downcast_ref::<Subgraph>()
                    && let Some(nested) = subgraph.graph_id
                {
                    pending.push((nested, false));
                }
                for raw in port_defaults_from_meta(state.node_meta.get(&id)).0.values() {
                    if let Some(reference) = snd_file::GraphRef::from_raw_value(raw) {
                        references.insert(reference.0);
                    }
                }
            }
        }
    }
    Ok(references.into_iter().map(snd_file::GraphRef).collect())
}

fn reachable_graphs(
    context: &CompileContext<'_>,
    registry: &AppTypeRegistry,
) -> Result<
    (
        Vec<(
            snd_file::GraphNodeId,
            Option<snd_file::graph::GraphRevisionId>,
        )>,
        BTreeSet<snd_app::core::VariableId>,
        bool,
        Vec<snd_file::GraphRef>,
    ),
    CompileError,
> {
    let registry = registry.read();
    let mut pending = vec![context.graph_id];
    let mut visited = BTreeSet::new();
    let mut revisions = Vec::new();
    let mut variables = BTreeSet::new();
    let mut writes = false;
    let mut references = BTreeSet::new();
    while let Some(graph_id) = pending.pop() {
        if !visited.insert(graph_id) {
            continue;
        }
        revisions.push((
            graph_id,
            context.file.graph.current_revision_id(graph_id).ok(),
        ));
        let state = context
            .file
            .graph
            .current_revision_state(graph_id)
            .map_err(|errors| {
                failed(format!("could not materialize Geometry graph: {errors:?}"))
            })?;
        for (id, data) in &state.nodes {
            let node = decode_node(*id, data, &state, &registry).map_err(failed)?;
            if let Some(subgraph) = node.as_any().downcast_ref::<Subgraph>() {
                let graph = subgraph
                    .graph_id
                    .ok_or_else(|| failed(format!("{id}: Subgraph has no nested graph")))?;
                pending.push(graph);
            } else if let Some(variable) = node.as_any().downcast_ref::<VariableInput>() {
                variables.insert(variable.variable_id);
            } else if let Some(variable) = node.as_any().downcast_ref::<VariableOutput>() {
                variables.insert(variable.variable_id);
                writes = true;
            }
            for raw in port_defaults_from_meta(state.node_meta.get(id)).0.values() {
                if let Some(reference) = snd_file::GraphRef::from_raw_value(raw) {
                    references.insert(reference.0);
                    revisions.push((
                        reference.0,
                        context.file.graph.current_revision_id(reference.0).ok(),
                    ));
                }
            }
        }
    }
    revisions.sort();
    revisions.dedup();
    Ok((
        revisions,
        variables,
        writes,
        references.into_iter().map(snd_file::GraphRef).collect(),
    ))
}

fn geometry_dependency_fingerprint(
    context: &CompileContext<'_>,
    registry: &AppTypeRegistry,
) -> Result<u64, CompileError> {
    use std::hash::{BuildHasher, Hash, Hasher};
    let (revisions, variables, ..) = reachable_graphs(context, registry)?;
    let state = bevy::platform::hash::FixedState::default();
    let mut hasher = state.build_hasher();
    revisions.hash(&mut hasher);
    if let Some(values) = context.variables.as_deref() {
        for id in variables {
            id.hash(&mut hasher);
            values.get(&id).hash(&mut hasher);
        }
    }
    Ok(hasher.finish())
}

fn contains_variable_output(
    context: &CompileContext<'_>,
    registry: &AppTypeRegistry,
) -> Result<bool, CompileError> {
    Ok(reachable_graphs(context, registry)?.2)
}

pub fn compile_geometry(
    context: &mut CompileContext<'_>,
    registry: &AppTypeRegistry,
) -> Result<GeometryMesh, CompileError> {
    let state = context
        .file
        .graph
        .current_revision_state(context.graph_id)
        .map_err(|errors| failed(format!("could not materialize Geometry graph: {errors:?}")))?;
    let registry = registry.read();
    let mut diagnostics = Vec::new();
    let mut nodes = BTreeMap::new();
    for (id, data) in &state.nodes {
        match decode_node(*id, data, &state, &registry) {
            Ok(node) if node.graph_type() == GeometryTypeSystem::ID => {
                nodes.insert(*id, node);
            },
            Ok(node) => diagnostics.push(format!(
                "{id}: {} belongs to Graph Type '{}', not Geometry",
                node.label(),
                node.graph_type()
            )),
            Err(error) => diagnostics.push(error),
        }
    }
    let targets = nodes
        .iter()
        .filter_map(|(id, node)| node.as_any().is::<MeshOutput>().then_some(*id))
        .collect::<Vec<_>>();
    match targets.as_slice() {
        [] => diagnostics.push("Geometry graph requires one MeshOutput".into()),
        [.., _, _] => diagnostics.push("Geometry graph has more than one MeshOutput".into()),
        [_] => {},
    }
    if !diagnostics.is_empty() {
        return Err(diagnostics_failed(diagnostics));
    }

    let target = targets[0];
    let order = compile_execution_order(&state, target, TargetKind::Pull)
        .map_err(|error| failed(format!("could not order Geometry graph: {error}")))?;
    let incoming = incoming_links(&state, &order, &mut diagnostics);
    preflight(
        &state,
        &order,
        target,
        &nodes,
        &incoming,
        &registry,
        &mut diagnostics,
    );
    if !diagnostics.is_empty() {
        return Err(diagnostics_failed(diagnostics));
    }

    let mut outputs: BTreeMap<GraphNodeId, PortValues> = BTreeMap::new();
    let mut stack = vec![context.graph_id];
    for id in order.iter().copied().filter(|id| *id != target) {
        let node = &nodes[&id];
        let mut inputs = gather_inputs(id, node.as_ref(), &state, &incoming, &outputs)?;
        resolve_graph_refs(&mut inputs, context.resolved_artifacts)?;
        if let Some(subgraph) = node.as_any().downcast_ref::<Subgraph>() {
            let values = evaluate_subgraph(context, &registry, subgraph, &inputs, &mut stack)?;
            outputs.insert(id, values);
            continue;
        }
        if let Some(variable) = node.as_any().downcast_ref::<VariableInput>() {
            let raw = context
                .variables
                .as_deref()
                .and_then(|values| values.get(&variable.variable_id))
                .ok_or_else(|| {
                    failed(format!(
                        "{id}: variable '{}' does not exist",
                        variable.variable
                    ))
                })?;
            let value =
                PlainValue::from_raw_value(raw).unwrap_or_else(|| PlainValue::Raw(raw.clone()));
            outputs.insert(id, [("value".into(), RuntimeValue::Cpu(value))].into());
            continue;
        }
        if let Some(variable) = node.as_any().downcast_ref::<VariableOutput>() {
            let value = inputs
                .get("value")
                .ok_or_else(|| failed(format!("{id}: VariableOutput is missing value")))?;
            let RuntimeValue::Cpu(value) = value else {
                return Err(failed(format!("{id}: VariableOutput requires a CPU value")));
            };
            let values = context
                .variables
                .as_deref_mut()
                .ok_or_else(|| failed("Geometry compilation has no shared variable context"))?;
            values.insert(variable.variable_id, value.to_raw_value());
            outputs.insert(
                id,
                [("output".into(), RuntimeValue::Cpu(value.clone()))].into(),
            );
            continue;
        }
        if let Some(extension) = node.as_any().downcast_ref::<ExtensionNode>() {
            outputs.insert(id, invoke_extension(context, extension, &inputs)?);
            continue;
        }
        let executor = decode_cpu(id, &state.nodes[&id], &state, &registry)
            .map_err(|message| failed(message))?;
        let values = executor
            .execute(&inputs)
            .map_err(|error| failed(format!("{id} ({}): {error}", node.label())))?;
        outputs.insert(id, values);
    }

    let target_node = &nodes[&target];
    let mut inputs = gather_inputs(target, target_node.as_ref(), &state, &incoming, &outputs)?;
    resolve_graph_refs(&mut inputs, context.resolved_artifacts)?;
    let Some(RuntimeValue::Cpu(PlainValue::Raw(raw))) = inputs.get("mesh") else {
        return Err(failed("MeshOutput did not receive a Geometry Mesh value"));
    };
    let GeometryValue::Mesh(mesh) = GeometryValue::from_raw_value(raw).map_err(failed)? else {
        return Err(failed("MeshOutput received a non-Mesh Geometry value"));
    };
    mesh.validate()
        .map_err(|errors| failed(format!("MeshOutput received an invalid Mesh: {errors:?}")))?;
    Ok(mesh)
}

fn invoke_extension(
    context: &CompileContext<'_>,
    node: &ExtensionNode,
    inputs: &PortValues,
) -> Result<PortValues, CompileError> {
    let extensions = context
        .extensions
        .ok_or_else(|| failed("Geometry compilation has no extension registry"))?;
    let request_inputs = inputs
        .iter()
        .map(|(name, value)| {
            let RuntimeValue::Cpu(value) = value else {
                return Err(failed(format!(
                    "extension input '{name}' is not a CPU value"
                )));
            };
            Ok((name.clone(), value.to_raw_value()))
        })
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    let request = ExtensionRequest {
        extension_id: node.extension_id.clone(),
        node_type:    node.node_type.clone(),
        properties:   node.properties.clone(),
        inputs:       request_inputs,
        mode:         InvocationMode::Compile,
    };
    extensions
        .invoke(&request)
        .map_err(|error| failed(error.to_string()))?
        .into_iter()
        .map(|(name, raw)| {
            let value = PlainValue::from_raw_value(&raw).unwrap_or(PlainValue::Raw(raw));
            Ok((name, RuntimeValue::Cpu(value)))
        })
        .collect()
}

fn evaluate_subgraph(
    context: &mut CompileContext<'_>,
    registry: &TypeRegistry,
    subgraph: &Subgraph,
    external_inputs: &PortValues,
    stack: &mut Vec<snd_file::GraphNodeId>,
) -> Result<PortValues, CompileError> {
    let graph_id = subgraph
        .graph_id
        .ok_or_else(|| failed("Subgraph has no nested graph"))?;
    if stack.contains(&graph_id) {
        return Err(failed(format!(
            "Geometry subgraph cycle includes {graph_id}"
        )));
    }
    stack.push(graph_id);
    let result = (|| {
        let state = context
            .file
            .graph
            .current_revision_state(graph_id)
            .map_err(|errors| {
                failed(format!(
                    "could not materialize Geometry subgraph: {errors:?}"
                ))
            })?;
        let nodes = state
            .nodes
            .iter()
            .map(|(id, data)| decode_node(*id, data, &state, registry).map(|node| (*id, node)))
            .collect::<Result<BTreeMap<_, _>, _>>()
            .map_err(failed)?;
        let targets: BTreeMap<SmolStr, GraphNodeId> = nodes
            .iter()
            .filter_map(|(id, node)| {
                node.as_any()
                    .downcast_ref::<SubgraphOutput>()
                    .map(|boundary| (boundary.name.clone(), *id))
            })
            .collect();
        let mut result = PortValues::new();
        for (name, target) in targets {
            let order = compile_execution_order(&state, target, TargetKind::Pull)
                .map_err(|error| failed(format!("could not order Geometry subgraph: {error}")))?;
            let mut diagnostics = Vec::new();
            let incoming = incoming_links(&state, &order, &mut diagnostics);
            if !diagnostics.is_empty() {
                return Err(diagnostics_failed(diagnostics));
            }
            let mut outputs: BTreeMap<GraphNodeId, PortValues> = BTreeMap::new();
            for id in order.iter().copied().filter(|id| *id != target) {
                let node = &nodes[&id];
                if let Some(boundary) = node.as_any().downcast_ref::<SubgraphInput>() {
                    let value = external_inputs
                        .get(&boundary.name)
                        .cloned()
                        .ok_or_else(|| {
                            failed(format!("Subgraph input '{}' is missing", boundary.name))
                        })?;
                    outputs.insert(id, [(boundary.name.clone(), value)].into());
                    continue;
                }
                let mut inputs = gather_inputs(id, node.as_ref(), &state, &incoming, &outputs)?;
                resolve_graph_refs(&mut inputs, context.resolved_artifacts)?;
                let values = if let Some(nested) = node.as_any().downcast_ref::<Subgraph>() {
                    evaluate_subgraph(context, registry, nested, &inputs, stack)?
                } else if let Some(variable) = node.as_any().downcast_ref::<VariableInput>() {
                    let raw = context
                        .variables
                        .as_deref()
                        .and_then(|values| values.get(&variable.variable_id))
                        .ok_or_else(|| {
                            failed(format!("variable '{}' does not exist", variable.variable))
                        })?;
                    [(
                        "value".into(),
                        RuntimeValue::Cpu(
                            PlainValue::from_raw_value(raw)
                                .unwrap_or_else(|| PlainValue::Raw(raw.clone())),
                        ),
                    )]
                    .into()
                } else if let Some(variable) = node.as_any().downcast_ref::<VariableOutput>() {
                    let RuntimeValue::Cpu(value) = inputs
                        .get("value")
                        .ok_or_else(|| failed("VariableOutput is missing value"))?
                    else {
                        return Err(failed("VariableOutput requires a CPU value"));
                    };
                    context
                        .variables
                        .as_deref_mut()
                        .ok_or_else(|| {
                            failed("Geometry compilation has no shared variable context")
                        })?
                        .insert(variable.variable_id, value.to_raw_value());
                    [("output".into(), RuntimeValue::Cpu(value.clone()))].into()
                } else if let Some(extension) = node.as_any().downcast_ref::<ExtensionNode>() {
                    invoke_extension(context, extension, &inputs)?
                } else {
                    decode_cpu(id, &state.nodes[&id], &state, registry)
                        .map_err(failed)?
                        .execute(&inputs)
                        .map_err(|error| failed(format!("{id} ({}): {error}", node.label())))?
                };
                outputs.insert(id, values);
            }
            let boundary = nodes[&target]
                .as_any()
                .downcast_ref::<SubgraphOutput>()
                .unwrap();
            let mut inputs =
                gather_inputs(target, nodes[&target].as_ref(), &state, &incoming, &outputs)?;
            resolve_graph_refs(&mut inputs, context.resolved_artifacts)?;
            result.insert(
                name,
                inputs.get(&boundary.name).cloned().ok_or_else(|| {
                    failed(format!("Subgraph output '{}' has no value", boundary.name))
                })?,
            );
        }
        Ok(result)
    })();
    stack.pop();
    result
}

fn preflight(
    state: &GraphState<SndNodeData, SndConnection>,
    order: &[GraphNodeId],
    target: GraphNodeId,
    nodes: &BTreeMap<GraphNodeId, Box<dyn NodeSpec>>,
    incoming: &BTreeMap<(GraphNodeId, SmolStr), (GraphNodeId, SmolStr)>,
    registry: &TypeRegistry,
    diagnostics: &mut Vec<String>,
) {
    let mut inferred_arrays: BTreeMap<(GraphNodeId, SmolStr), SmolStr> = BTreeMap::new();
    for ((destination, destination_port), (source, source_port)) in incoming {
        let Some(output) = nodes
            .get(source)
            .and_then(|node| node.ports().get(source_port).cloned())
        else {
            continue;
        };
        let Some(input) = nodes
            .get(destination)
            .and_then(|node| node.ports().get(destination_port).cloned())
        else {
            continue;
        };
        if output.ty.is_array() && output.ty.label() == "any" && input.ty.label() != "any" {
            let key = (*source, source_port.clone());
            if let Some(previous) = inferred_arrays.insert(key, input.ty.label().into())
                && previous != input.ty.label()
            {
                diagnostics.push(format!("{source}.{source_port}: sampled array type is constrained as both '{previous}' and '{}'", input.ty.label()));
            }
        }
    }
    for id in order {
        let node = &nodes[id];
        let ports = node.ports();
        let defaults = port_defaults_from_meta(state.node_meta.get(id));
        for (name, port) in &ports {
            if port.direction != PortDirection::Input {
                continue;
            }
            match incoming.get(&(*id, name.clone())) {
                Some((source, source_port)) => {
                    let Some(source_node) = nodes.get(source) else {
                        diagnostics.push(format!("{id}: input '{name}' has an unknown source"));
                        continue;
                    };
                    match source_node.ports().get(source_port) {
                        Some(output) if output.direction == PortDirection::Output => {
                            let output_label = output.ty.label();
                            let input_label = port.ty.label();
                            if output.ty.graph_type() != port.ty.graph_type()
                                || output.ty.is_array() != port.ty.is_array()
                                || (output_label != input_label
                                    && output_label != "any"
                                    && input_label != "any")
                            {
                                diagnostics.push(format!(
                                    "{id}: input '{name}' type '{}' does not match {source}.{source_port} type '{}'",
                                    port.ty.label(),
                                    output.ty.label()
                                ));
                            }
                        },
                        _ => diagnostics.push(format!(
                            "{id}: input '{name}' references missing output '{source_port}' on {source}"
                        )),
                    }
                },
                None if defaults
                    .0
                    .get(name)
                    .and_then(PlainValue::from_raw_value)
                    .is_some() => {},
                None if defaults.0.contains_key(name) => diagnostics.push(format!(
                    "{id} ({}): default for input '{name}' cannot be decoded",
                    node.label()
                )),
                None => diagnostics.push(format!(
                    "{id} ({}): required input '{name}' is not connected",
                    node.label()
                )),
            }
        }
        if *id == target {
            continue;
        }
        match node.execution_mode() {
            NodeExecutionMode::Sync | NodeExecutionMode::Background | NodeExecutionMode::Gpu => {},
            NodeExecutionMode::MainThread
                if node.as_any().is::<VariableInput>() || node.as_any().is::<VariableOutput>() => {
            },
            mode => diagnostics.push(format!(
                "{id} ({}): {mode:?} execution is not supported by Geometry compilation",
                node.label()
            )),
        }
        if !node.as_any().is::<Subgraph>()
            && !node.as_any().is::<VariableInput>()
            && !node.as_any().is::<VariableOutput>()
            && !node.as_any().is::<ExtensionNode>()
            && decode_cpu(*id, &state.nodes[id], state, registry).is_err()
        {
            diagnostics.push(format!(
                "{id} ({}): no CPU executor is registered",
                node.label()
            ));
        }
    }
}

fn gather_inputs(
    id: GraphNodeId,
    node: &dyn NodeSpec,
    state: &GraphState<SndNodeData, SndConnection>,
    incoming: &BTreeMap<(GraphNodeId, SmolStr), (GraphNodeId, SmolStr)>,
    outputs: &BTreeMap<GraphNodeId, PortValues>,
) -> Result<PortValues, CompileError> {
    let mut inputs = PortValues::new();
    for (name, port) in node.ports() {
        if port.direction != PortDirection::Input {
            continue;
        }
        if let Some((source, source_port)) = incoming.get(&(id, name.clone())) {
            let value = outputs
                .get(source)
                .and_then(|values| values.get(source_port))
                .ok_or_else(|| {
                    failed(format!(
                        "{id}: input '{name}' has no value from {source}.{source_port}"
                    ))
                })?;
            inputs.insert(name, value.clone());
        }
    }
    let defaults = port_defaults_from_meta(state.node_meta.get(&id));
    for (name, raw) in defaults.0 {
        if !inputs.contains_key(&name)
            && let Some(value) = PlainValue::from_raw_value(&raw)
        {
            inputs.insert(name, RuntimeValue::Cpu(value));
        }
    }
    Ok(inputs)
}

fn resolve_graph_refs(
    inputs: &mut PortValues,
    artifacts: Option<&BTreeMap<snd_file::GraphNodeId, RawValue>>,
) -> Result<(), CompileError> {
    for value in inputs.values_mut() {
        let RuntimeValue::Cpu(PlainValue::Raw(raw)) = value else {
            continue;
        };
        let Some(reference) = snd_file::GraphRef::from_raw_value(raw) else {
            continue;
        };
        let artifact = artifacts
            .and_then(|values| values.get(&reference.0))
            .ok_or_else(|| {
                failed(format!(
                    "compiled artifact for graph {} is unavailable",
                    reference.0
                ))
            })?;
        *raw = artifact.clone();
    }
    Ok(())
}

fn incoming_links(
    state: &GraphState<SndNodeData, SndConnection>,
    order: &[GraphNodeId],
    diagnostics: &mut Vec<String>,
) -> BTreeMap<(GraphNodeId, SmolStr), (GraphNodeId, SmolStr)> {
    let reachable = order
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    let mut incoming = BTreeMap::new();
    for (from, to, link) in &state.links {
        if !reachable.contains(to) {
            continue;
        }
        let key = (*to, link.to_port.clone());
        if incoming
            .insert(key, (*from, link.from_port.clone()))
            .is_some()
        {
            diagnostics.push(format!(
                "{to}: input '{}' has more than one connection",
                link.to_port
            ));
        }
    }
    incoming
}

fn decode_node(
    id: GraphNodeId,
    data: &SndNodeData,
    state: &GraphState<SndNodeData, SndConnection>,
    registry: &TypeRegistry,
) -> Result<Box<dyn NodeSpec>, String> {
    let (registration, value, path) = decode_reflected(id, data, state, registry)?;
    registration
        .data::<ReflectNodeSpec>()
        .ok_or_else(|| format!("{id}: '{path}' is not a node"))?
        .get_boxed(value)
        .map_err(|_| format!("{id}: cannot reflect '{path}' as NodeSpec"))
}

fn decode_cpu(
    id: GraphNodeId,
    data: &SndNodeData,
    state: &GraphState<SndNodeData, SndConnection>,
    registry: &TypeRegistry,
) -> Result<Box<dyn CpuExecute>, String> {
    let (registration, value, path) = decode_reflected(id, data, state, registry)?;
    registration
        .data::<ReflectCpuExecute>()
        .ok_or_else(|| format!("{id}: '{path}' has no CPU executor"))?
        .get_boxed(value)
        .map_err(|_| format!("{id}: cannot reflect '{path}' as CpuExecute"))
}

fn decode_reflected<'a>(
    id: GraphNodeId,
    data: &SndNodeData,
    state: &GraphState<SndNodeData, SndConnection>,
    registry: &'a TypeRegistry,
) -> Result<
    (
        &'a bevy::reflect::TypeRegistration,
        Box<dyn Reflect>,
        String,
    ),
    String,
> {
    let path = node_meta_string(state.node_meta.get(&id), "type_path")
        .ok_or_else(|| format!("{id}: node has no type_path"))?;
    let registration = registry
        .get_with_type_path(&path)
        .ok_or_else(|| format!("{id}: unknown node type '{path}'"))?;
    let value = deserialize(data, registration, registry)
        .or_else(|| {
            registration
                .data::<ReflectDefault>()
                .map(|value| value.default())
        })
        .ok_or_else(|| format!("{id}: cannot deserialize '{path}'"))?;
    Ok((registration, value, path))
}

fn deserialize(
    data: &SndNodeData,
    registration: &bevy::reflect::TypeRegistration,
    registry: &TypeRegistry,
) -> Option<Box<dyn Reflect>> {
    if data.0.is_empty() {
        return None;
    }
    let seed = TypedReflectDeserializer::new(registration, registry);
    let mut deserializer = ron::Deserializer::from_bytes(&data.0).ok()?;
    let partial = seed.deserialize(&mut deserializer).ok()?;
    registration
        .data::<bevy::reflect::ReflectFromReflect>()?
        .from_reflect(&*partial)
}

fn diagnostics_failed(diagnostics: Vec<String>) -> CompileError { failed(diagnostics.join("\n")) }

fn failed(message: impl Into<String>) -> CompileError {
    CompileError::Failed {
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use bevy::{asset::AssetPlugin, reflect::TypePath};
    use snd_file::{
        SndConnectionQuality, SndContents, SndNodeData,
        graph::{GraphEdit, GraphEditOperations},
    };

    use super::*;
    use crate::{
        AttributeDomain, AttributeValues, GeometryAttributes, GeometryPlugin, POSITION_ATTRIBUTE,
        nodes::Cube,
    };

    #[test]
    fn compiled_mesh_artifact_roundtrips() {
        let mut attributes = GeometryAttributes::default();
        attributes.insert(
            POSITION_ATTRIBUTE,
            AttributeDomain::Point,
            AttributeValues::Vec3F32(vec![Vec3::ZERO; 3]),
        );
        let mesh = GeometryMesh {
            face_offsets: vec![0, 3],
            corner_vertex_indices: vec![0, 1, 2],
            attributes,
        };
        let raw = mesh.to_raw_value().unwrap();
        assert_eq!(GeometryMesh::from_raw_value(&raw), Ok(mesh));
    }

    #[test]
    fn primitive_graph_compiles_through_mesh_output() {
        let mut app = App::new();
        // Geometry embeds the VolumeDisplace shader, so mirror the application's plugin order.
        app.add_plugins((AssetPlugin::default(), GeometryPlugin));
        let registry = app.world().resource::<AppTypeRegistry>().clone();

        let graph_id = GraphNodeId::new_v4();
        let cube_id = GraphNodeId::new_v4();
        let output_id = GraphNodeId::new_v4();
        let mut file = SndContents::default();
        file.graph.insert(graph_id, vec![]);
        let mut operations = GraphEditOperations::new();
        operations.push(GraphEdit::AddGraphNode(cube_id, SndNodeData::default()));
        operations.push(GraphEdit::AddGraphNode(output_id, SndNodeData::default()));
        operations.push(GraphEdit::UpdateNodeMeta(
            cube_id,
            "type_path".into(),
            RawValue::from_string(Cube::type_path()),
        ));
        operations.push(GraphEdit::UpdateNodeMeta(
            output_id,
            "type_path".into(),
            RawValue::from_string(MeshOutput::type_path()),
        ));
        operations.push(GraphEdit::LinkGraphNode(
            cube_id,
            output_id,
            SndConnection {
                from_port: "mesh".into(),
                to_port:   "mesh".into(),
                quality:   SndConnectionQuality::Solid,
            },
        ));
        let checksum = file.graph.checksum();
        file.graph.revise(graph_id, checksum, operations).unwrap();

        let mesh = compile_geometry(
            &mut CompileContext {
                graph_id,
                revision: file.graph.checksum(),
                file: &file,
                variables: None,
                extensions: None,
                workspace_root: None,
                resolved_artifacts: None,
            },
            &registry,
        )
        .unwrap();
        assert_eq!(mesh.face_offsets.len() - 1, 6);
        assert_eq!(mesh.validate(), Ok(()));
    }
}
