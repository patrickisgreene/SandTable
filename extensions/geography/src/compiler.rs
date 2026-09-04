//! Pull-based compiler for Geography graphs.

use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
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
use snd_file::{GraphNodeId, RawValue, SndConnection, SndNodeData, graph::GraphState};
use snd_graph::{
    CpuExecute, GraphTypeSystem, NodeExecutionMode, NodeSpec, PortDirection, ReflectCpuExecute,
    ReflectNodeSpec, ReflectNodeVerify, node_meta_string, port_defaults_from_meta,
};

use crate::{
    GeoDataset, GeographyTypeSystem, fingerprint_files,
    nodes::{GeographyOutput, ReadGeoJSON, ReadGeoTIFF, ReadShapefile},
    read_geojson, read_geotiff, read_shapefile, resolve_workspace_path, shapefile_sources,
};

type GeographyCompileTask = Task<Result<RawValue, CompileError>>;

/// Direct Geography compiler. Work is retained in an async-compute task so file reads and
/// in-memory GIS operations never block the main thread.
pub struct GeographyCompiler {
    registry: AppTypeRegistry,
    jobs:     Mutex<HashMap<(GraphNodeId, u64, u64), GeographyCompileTask>>,
}

impl GeographyCompiler {
    pub fn new(registry: AppTypeRegistry) -> Self {
        Self {
            registry,
            jobs: Mutex::new(HashMap::new()),
        }
    }
}

impl GraphCompiler for GeographyCompiler {
    fn version(&self) -> u32 { 1 }

    fn dependency_fingerprint(&self, context: &CompileContext<'_>) -> Result<u64, CompileError> {
        geography_dependency_fingerprint(context, &self.registry)
    }

    fn compile(&self, context: &mut CompileContext<'_>) -> Result<RawValue, CompileError> {
        let fingerprint = self.dependency_fingerprint(context)?;
        let key = (context.graph_id, context.revision, fingerprint);
        let mut jobs = self
            .jobs
            .lock()
            .map_err(|_| failed("Geography compile queue is poisoned"))?;
        if let Some(task) = jobs.get_mut(&key) {
            let Some(result) = block_on(poll_once(task)) else {
                return Err(CompileError::Pending);
            };
            jobs.remove(&key);
            return result;
        }

        let file = context.file.clone();
        let registry = self.registry.clone();
        let graph_id = context.graph_id;
        let revision = context.revision;
        let workspace_root = context.workspace_root.map(ToOwned::to_owned);
        let resolved_artifacts = context.resolved_artifacts.cloned().unwrap_or_default();
        jobs.insert(
            key,
            AsyncComputeTaskPool::get().spawn(async move {
                let mut compile_context = CompileContext {
                    graph_id,
                    revision,
                    file: &file,
                    variables: None,
                    extensions: None,
                    workspace_root: workspace_root.as_deref(),
                    resolved_artifacts: Some(&resolved_artifacts),
                };
                compile_geography(&mut compile_context, &registry)?
                    .to_raw_value()
                    .map_err(failed)
            }),
        );
        Err(CompileError::Pending)
    }
}

/// Evaluates the one dataset reachable from the graph's required `GeographyOutput`.
pub fn compile_geography(
    context: &mut CompileContext<'_>,
    registry: &AppTypeRegistry,
) -> Result<GeoDataset, CompileError> {
    let state = graph_state(context)?;
    let registry = registry.read();
    let (nodes, target) = decode_graph(&state, &registry)?;
    let order = compile_execution_order(&state, target, TargetKind::Pull)
        .map_err(|error| failed(format!("could not order Geography graph: {error}")))?;
    let mut diagnostics = Vec::new();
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
    for id in order.iter().copied().filter(|id| *id != target) {
        let node = &nodes[&id];
        let inputs = gather_inputs(id, node.as_ref(), &state, &incoming, &outputs)?;
        let values = if node.as_any().is::<ReadGeoJSON>() {
            let workspace_root = import_root(context, id)?;
            import_output(GeoDataset::Vector(
                read_geojson(workspace_root, path_input(&inputs, "path")?)
                    .map_err(|error| failed(format!("{id} (ReadGeoJSON): {error}")))?,
            ))?
        } else if node.as_any().is::<ReadShapefile>() {
            let workspace_root = import_root(context, id)?;
            import_output(GeoDataset::Vector(
                read_shapefile(workspace_root, path_input(&inputs, "path")?)
                    .map_err(|error| failed(format!("{id} (ReadShapefile): {error}")))?,
            ))?
        } else if node.as_any().is::<ReadGeoTIFF>() {
            let workspace_root = import_root(context, id)?;
            import_output(GeoDataset::Raster(
                read_geotiff(workspace_root, path_input(&inputs, "path")?)
                    .map_err(|error| failed(format!("{id} (ReadGeoTIFF): {error}")))?,
            ))?
        } else {
            decode_cpu(id, &state.nodes[&id], &state, &registry)
                .map_err(failed)?
                .execute(&inputs)
                .map_err(|error| failed(format!("{id} ({}): {error}", node.label())))?
        };
        outputs.insert(id, values);
    }

    let inputs = gather_inputs(target, nodes[&target].as_ref(), &state, &incoming, &outputs)?;
    let Some(RuntimeValue::Cpu(PlainValue::Raw(raw))) = inputs.get("dataset") else {
        return Err(failed("GeographyOutput did not receive a GeoDataset value"));
    };
    GeoDataset::from_raw_value(raw).map_err(failed)
}

fn geography_dependency_fingerprint(
    context: &CompileContext<'_>,
    registry: &AppTypeRegistry,
) -> Result<u64, CompileError> {
    let state = graph_state(context)?;
    let registry = registry.read();
    let (nodes, target) = decode_graph(&state, &registry)?;
    let order = compile_execution_order(&state, target, TargetKind::Pull)
        .map_err(|error| failed(format!("could not order Geography graph: {error}")))?;
    let mut sources = Vec::new();
    for id in order {
        let node = &nodes[&id];
        if !node.as_any().is::<ReadGeoJSON>()
            && !node.as_any().is::<ReadShapefile>()
            && !node.as_any().is::<ReadGeoTIFF>()
        {
            continue;
        }
        let workspace_root = import_root(context, id)?;
        let path = default_path(id, &state)?;
        if node.as_any().is::<ReadShapefile>() {
            sources.extend(
                shapefile_sources(workspace_root, &path)
                    .map_err(|error| failed(format!("{id} (ReadShapefile): {error}")))?,
            );
        } else {
            sources.push(
                resolve_workspace_path(workspace_root, &path)
                    .map_err(|error| failed(format!("{id}: invalid import path: {error:?}")))?,
            );
        }
    }
    fingerprint_files(sources)
        .map_err(|error| failed(format!("could not fingerprint Geography sources: {error}")))
}

fn import_root<'a>(
    context: &CompileContext<'a>,
    id: GraphNodeId,
) -> Result<&'a Path, CompileError> {
    context.workspace_root.ok_or_else(|| {
        failed(format!(
            "{id}: import nodes require an active workspace path"
        ))
    })
}

fn graph_state(
    context: &CompileContext<'_>,
) -> Result<GraphState<SndNodeData, SndConnection>, CompileError> {
    context
        .file
        .graph
        .current_revision_state(context.graph_id)
        .map_err(|errors| failed(format!("could not materialize Geography graph: {errors:?}")))
}

fn decode_graph(
    state: &GraphState<SndNodeData, SndConnection>,
    registry: &TypeRegistry,
) -> Result<(BTreeMap<GraphNodeId, Box<dyn NodeSpec>>, GraphNodeId), CompileError> {
    let mut diagnostics = Vec::new();
    let mut nodes = BTreeMap::new();
    for (id, data) in &state.nodes {
        match decode_node(*id, data, state, registry) {
            Ok(node) if node.graph_type() == GeographyTypeSystem::ID => {
                nodes.insert(*id, node);
            },
            Ok(node) => diagnostics.push(format!(
                "{id}: {} belongs to Graph Type '{}', not Geography",
                node.label(),
                node.graph_type()
            )),
            Err(error) => diagnostics.push(error),
        }
    }
    let targets = nodes
        .iter()
        .filter_map(|(id, node)| node.as_any().is::<GeographyOutput>().then_some(*id))
        .collect::<Vec<_>>();
    match targets.as_slice() {
        [] => diagnostics.push("Geography graph requires one GeographyOutput".into()),
        [.., _, _] => diagnostics.push("Geography graph has more than one GeographyOutput".into()),
        [_] => {},
    }
    if diagnostics.is_empty() {
        Ok((nodes, targets[0]))
    } else {
        Err(diagnostics_failed(diagnostics))
    }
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
    for id in order {
        let node = &nodes[id];
        if let Ok(verifier) = decode_verify(*id, &state.nodes[id], state, registry) {
            diagnostics.extend(
                verifier.verify().into_iter().map(|diagnostic| {
                    format!("{id} ({}): {}", node.label(), diagnostic.describe())
                }),
            );
        }
        let defaults = port_defaults_from_meta(state.node_meta.get(id));
        for (name, port) in node.ports() {
            if port.direction != PortDirection::Input {
                continue;
            }
            if let Some((source, source_port)) = incoming.get(&(*id, name.clone())) {
                match nodes
                    .get(source)
                    .and_then(|node| node.ports().get(source_port).cloned())
                {
                    Some(output) if output.direction == PortDirection::Output => {},
                    _ => diagnostics.push(format!(
                        "{id}: input '{name}' references missing output '{source_port}' on {source}"
                    )),
                }
            } else if defaults
                .0
                .get(&name)
                .and_then(PlainValue::from_raw_value)
                .is_none()
            {
                diagnostics.push(format!(
                    "{id} ({}): required input '{name}' is not connected",
                    node.label()
                ));
            }
        }
        if *id == target {
            continue;
        }
        match node.execution_mode() {
            NodeExecutionMode::Sync | NodeExecutionMode::Background => {},
            mode => diagnostics.push(format!(
                "{id} ({}): {mode:?} execution is not supported by Geography compilation",
                node.label()
            )),
        }
        let reader = node.as_any().is::<ReadGeoJSON>()
            || node.as_any().is::<ReadShapefile>()
            || node.as_any().is::<ReadGeoTIFF>();
        if !reader && decode_cpu(*id, &state.nodes[id], state, registry).is_err() {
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
        if incoming
            .insert((*to, link.to_port.clone()), (*from, link.from_port.clone()))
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

fn default_path(
    id: GraphNodeId,
    state: &GraphState<SndNodeData, SndConnection>,
) -> Result<PathBuf, CompileError> {
    let defaults = port_defaults_from_meta(state.node_meta.get(&id));
    match defaults.0.get("path").and_then(PlainValue::from_raw_value) {
        Some(PlainValue::Path(path)) => Ok(path),
        _ => Err(failed(format!("{id}: import node requires a Path literal"))),
    }
}

fn path_input<'a>(inputs: &'a PortValues, name: &str) -> Result<&'a Path, CompileError> {
    match inputs.get(name) {
        Some(RuntimeValue::Cpu(PlainValue::Path(path))) => Ok(path),
        Some(_) => Err(failed(format!("'{name}' is not a Path value"))),
        None => Err(failed(format!("missing import input '{name}'"))),
    }
}

fn import_output(dataset: GeoDataset) -> Result<PortValues, CompileError> {
    Ok([(
        "dataset".into(),
        RuntimeValue::Cpu(PlainValue::Raw(dataset.to_raw_value().map_err(failed)?)),
    )]
    .into())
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

fn decode_verify(
    id: GraphNodeId,
    data: &SndNodeData,
    state: &GraphState<SndNodeData, SndConnection>,
    registry: &TypeRegistry,
) -> Result<Box<dyn snd_graph::NodeVerify>, String> {
    let (registration, value, path) = decode_reflected(id, data, state, registry)?;
    registration
        .data::<ReflectNodeVerify>()
        .ok_or_else(|| format!("{id}: '{path}' has no node verifier"))?
        .get_boxed(value)
        .map_err(|_| format!("{id}: cannot reflect '{path}' as NodeVerify"))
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
