use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    hash::BuildHasher,
};

use bevy::{
    platform::hash::FixedState,
    prelude::*,
    reflect::{TypeRegistry, serde::TypedReflectDeserializer},
};
use serde::de::DeserializeSeed;
use smol_str::SmolStr;
use snd_exec::{CompileContext, CompileError, PlainValue};
use snd_file::{GraphNodeId, SndConnection, SndContents, SndNodeData, graph::GraphState};
use snd_graph::{
    NodeSpec, PortDirection, ReflectNodeSpec, node_meta_string, port_defaults_from_meta,
};

use crate::{
    BindingAccess, ReflectWeslEmit, ShaderBinding, ShaderDiagnostic, ShaderStageArtifact, Stage,
    Type, WeslEmission, WeslEmit, WeslEmitContext,
    nodes::{If, *},
};

impl<T: NodeSpec + Reflect> WeslEmit for T {
    fn emit(&self, context: &WeslEmitContext) -> Result<WeslEmission, ShaderDiagnostic> {
        emit_node(self, context)
    }
}

pub(crate) fn structured_dependency_fingerprint(
    context: &CompileContext<'_>,
    registry: &AppTypeRegistry,
) -> Result<u64, CompileError> {
    let registry = registry.read();
    let mut pending = vec![context.graph_id];
    let mut visited = BTreeSet::new();
    let mut revisions = Vec::new();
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
            .map_err(|errors| failed(format!("could not materialize graph: {errors:?}")))?;
        for (node_id, data) in &state.nodes {
            let node = decode_node(*node_id, data, &state, &registry)
                .map_err(|error| failed(error.message))?;
            if let Some(node) = node
                .as_any()
                .downcast_ref::<If>()
                .filter(|node| node.side_effecting)
            {
                pending.extend(
                    [node.then_graph_id, node.else_graph_id]
                        .into_iter()
                        .flatten(),
                );
            } else if let Some(node) = node.as_any().downcast_ref::<Loop>()
                && let Some(body) = node.body_graph_id
            {
                pending.push(body);
            }
        }
    }
    revisions.sort();
    Ok(FixedState::default().hash_one(revisions))
}

pub fn compile_stage(
    context: &CompileContext<'_>,
    registry: &AppTypeRegistry,
) -> Result<ShaderStageArtifact, CompileError> {
    let stage = context
        .file
        .graph
        .attribute(context.graph_id, crate::GRAPH_STAGE_ATTRIBUTE)
        .and_then(snd_file::RawValue::as_str)
        .unwrap_or("vertex")
        .parse::<Stage>()
        .map_err(|error| failed(error.to_string()))?;
    let state = context
        .file
        .graph
        .current_revision_state(context.graph_id)
        .map_err(|errors| failed(format!("could not materialize graph: {errors:?}")))?;
    let registry = registry.read();
    let mut nodes = BTreeMap::new();
    let mut diagnostics = Vec::new();
    for (id, data) in &state.nodes {
        match decode_node(*id, data, &state, &registry) {
            Ok(node) => {
                nodes.insert(*id, node);
            },
            Err(error) => diagnostics.push(error),
        }
    }
    let targets = stage_targets(stage, &nodes);
    if targets.is_empty() {
        diagnostics.push(ShaderDiagnostic {
            node:    None,
            message: match stage {
                Stage::Vertex => "Vertex graph requires one VertexOutput".into(),
                Stage::Fragment => "Fragment graph requires one FragmentOutput".into(),
                Stage::Compute => {
                    "Compute graph requires at least one write or structured-control target".into()
                },
            },
        });
    }
    if stage != Stage::Compute && targets.len() > 1 {
        diagnostics.push(ShaderDiagnostic {
            node:    None,
            message: "stage graph has more than one output node".into(),
        });
    }
    for (id, node) in &nodes {
        if let Some(required) = node
            .tags()
            .iter()
            .find_map(|tag| tag.strip_prefix("stage:"))
            && required != stage.to_string()
        {
            diagnostics.push(ShaderDiagnostic {
                node:    Some(*id),
                message: format!("{} is unavailable in the {stage} stage", node.label()),
            });
        }
    }
    let reachable = upstream_reachable(&state, &targets);
    let order = topological_order(&state, &reachable).map_err(failed)?;
    let incoming = incoming_links(&state);
    let mut expressions: BTreeMap<(GraphNodeId, SmolStr), String> = BTreeMap::new();
    let mut statements = Vec::new();
    let mut nested_bindings = Vec::new();
    let mut graph_stack = BTreeSet::from([context.graph_id]);
    for id in order {
        let Some(node) = nodes.get(&id) else { continue };
        let mut inputs = BTreeMap::new();
        let defaults = port_defaults_from_meta(state.node_meta.get(&id));
        for (name, port) in node.ports() {
            if port.direction != PortDirection::Input {
                continue;
            }
            if let Some((source, source_port)) = incoming.get(&(id, name.clone())) {
                if let Some(expression) = expressions.get(&(*source, source_port.clone())) {
                    inputs.insert(name, expression.clone());
                } else {
                    diagnostics.push(at(
                        id,
                        format!("input '{name}' has no emitted upstream value"),
                    ));
                }
            } else if let Some(value) = defaults.0.get(&name).and_then(PlainValue::from_raw_value) {
                if let Some(literal) = literal(&value) {
                    inputs.insert(name, literal);
                }
            } else if port.role != snd_graph::PortRole::Execution {
                diagnostics.push(at(id, format!("required input '{name}' is not connected")));
            }
        }
        let emit_context = WeslEmitContext {
            node_name: format!("n_{}", id.simple()).into(),
            inputs,
        };
        let emission = if is_structured(&**node) {
            emit_structured(
                &**node,
                id,
                &emit_context,
                context.file,
                stage,
                &registry,
                &mut graph_stack,
                &mut nested_bindings,
            )
        } else {
            decode_emitter(id, &state.nodes[&id], &state, &registry)
                .and_then(|emitter| emitter.emit(&emit_context))
        };
        match emission {
            Ok(emission) => {
                statements.extend(emission.statements);
                expressions.extend(
                    emission
                        .outputs
                        .into_iter()
                        .map(|(port, expression)| ((id, port), expression)),
                );
            },
            Err(error) => diagnostics.push(error),
        }
    }
    let mut bindings = collect_bindings(&nodes, &mut diagnostics);
    merge_bindings(&mut bindings, nested_bindings, &mut diagnostics);
    if !diagnostics.is_empty() {
        return Err(failed(
            diagnostics
                .into_iter()
                .map(|error| match error.node {
                    Some(node) => format!("{node}: {}", error.message),
                    None => error.message,
                })
                .collect::<Vec<_>>()
                .join("\n"),
        ));
    }
    let (inputs, outputs) = stage_interface(stage, &nodes, &targets);
    let source = statements.join("\n");
    let workgroup_size = parse_workgroup_size(context);
    Ok(ShaderStageArtifact {
        stage,
        source,
        inputs,
        outputs,
        bindings,
        workgroup_size,
    })
}

fn is_structured(node: &dyn NodeSpec) -> bool {
    node.as_any().is::<Loop>()
        || node
            .as_any()
            .downcast_ref::<If>()
            .is_some_and(|node| node.side_effecting)
}

struct RegionEmission {
    statements: Vec<String>,
    outputs:    BTreeMap<SmolStr, String>,
}

#[allow(clippy::too_many_arguments)]
fn emit_structured(
    node: &dyn NodeSpec,
    id: GraphNodeId,
    context: &WeslEmitContext,
    file: &SndContents,
    stage: Stage,
    registry: &TypeRegistry,
    graph_stack: &mut BTreeSet<GraphNodeId>,
    bindings: &mut Vec<ShaderBinding>,
) -> Result<WeslEmission, ShaderDiagnostic> {
    if let Some(branch) = node.as_any().downcast_ref::<If>() {
        let condition = context
            .inputs
            .get("condition")
            .ok_or_else(|| at(id, "side-effecting If has no condition"))?;
        let then_id = branch
            .then_graph_id
            .ok_or_else(|| at(id, "side-effecting If has no then region"))?;
        let else_id = branch
            .else_graph_id
            .ok_or_else(|| at(id, "side-effecting If has no else region"))?;
        let then_body = compile_region(
            file,
            then_id,
            stage,
            registry,
            graph_stack,
            default(),
            None,
            bindings,
        )?;
        let else_body = compile_region(
            file,
            else_id,
            stage,
            registry,
            graph_stack,
            default(),
            None,
            bindings,
        )?;
        return Ok(WeslEmission {
            statements: vec![format!(
                "if {condition} {{\n{}\n}} else {{\n{}\n}}",
                crate::compiler::indent(&then_body.statements.join("\n")),
                crate::compiler::indent(&else_body.statements.join("\n"))
            )],
            outputs:    default(),
        });
    }

    let loop_node = node
        .as_any()
        .downcast_ref::<Loop>()
        .ok_or_else(|| at(id, "unknown structured-control-flow node"))?;
    let body_id = loop_node
        .body_graph_id
        .ok_or_else(|| at(id, "Loop has no body region"))?;
    let count = context
        .inputs
        .get("count")
        .ok_or_else(|| at(id, "Loop has no count"))?;
    let prefix = format!("n_{}", id.simple());
    let index = format!("{prefix}_index");
    let mut statements = Vec::new();
    let mut boundary_inputs = BTreeMap::from([("index".into(), index.clone())]);
    let mut carried = BTreeMap::new();
    for (ordinal, (name, _)) in loop_node.values.iter().enumerate() {
        let input_name = format!("in.{name}");
        let initial = context
            .inputs
            .get(input_name.as_str())
            .ok_or_else(|| at(id, format!("Loop input 'in.{name}' is not connected")))?;
        let variable = format!("{prefix}_value_{ordinal}");
        statements.push(format!("var {variable} = {initial};"));
        boundary_inputs.insert(name.clone(), variable.clone());
        carried.insert(name.clone(), variable);
    }
    let body = compile_region(
        file,
        body_id,
        stage,
        registry,
        graph_stack,
        boundary_inputs,
        Some(&loop_node.values),
        bindings,
    )?;
    let mut body_statements = body.statements;
    for (name, variable) in &carried {
        let next = body.outputs.get(name).ok_or_else(|| {
            at(
                id,
                format!("LoopOutput does not provide carried value '{name}'"),
            )
        })?;
        body_statements.push(format!("{variable} = {next};"));
    }
    statements.push(format!(
        "for (var {index}: u32 = 0u; {index} < {count}; {index}++) {{\n{}\n}}",
        crate::compiler::indent(&body_statements.join("\n"))
    ));
    Ok(WeslEmission {
        statements,
        outputs: carried
            .into_iter()
            .map(|(name, value)| (format!("out.{name}").into(), value))
            .collect(),
    })
}

#[allow(clippy::too_many_arguments)]
fn compile_region(
    file: &SndContents,
    graph_id: GraphNodeId,
    stage: Stage,
    registry: &TypeRegistry,
    graph_stack: &mut BTreeSet<GraphNodeId>,
    boundary_inputs: BTreeMap<SmolStr, String>,
    loop_interface: Option<&BTreeMap<SmolStr, Type>>,
    bindings: &mut Vec<ShaderBinding>,
) -> Result<RegionEmission, ShaderDiagnostic> {
    if !graph_stack.insert(graph_id) {
        return Err(ShaderDiagnostic {
            node:    None,
            message: format!("structured-region graph cycle at {graph_id}"),
        });
    }
    let result = (|| {
        let state = file
            .graph
            .current_revision_state(graph_id)
            .map_err(|errors| ShaderDiagnostic {
                node:    None,
                message: format!("cannot materialize structured region {graph_id}: {errors:?}"),
            })?;
        let nodes = state
            .nodes
            .iter()
            .map(|(id, data)| decode_node(*id, data, &state, registry).map(|node| (*id, node)))
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        for (id, node) in &nodes {
            if let Some(required) = node
                .tags()
                .iter()
                .find_map(|tag| tag.strip_prefix("stage:"))
                && required != stage.to_string()
            {
                return Err(at(
                    *id,
                    format!("{} is unavailable in the {stage} stage", node.label()),
                ));
            }
        }
        let loop_inputs = nodes
            .iter()
            .filter(|(_, node)| node.as_any().is::<LoopInput>())
            .map(|(id, _)| *id)
            .collect::<Vec<_>>();
        let loop_outputs = nodes
            .iter()
            .filter(|(_, node)| node.as_any().is::<LoopOutput>())
            .map(|(id, _)| *id)
            .collect::<Vec<_>>();
        if loop_interface.is_some() && (loop_inputs.len() != 1 || loop_outputs.len() != 1) {
            return Err(ShaderDiagnostic {
                node:    None,
                message: "Loop body requires exactly one LoopInput and one LoopOutput".into(),
            });
        }
        if loop_interface.is_none() && (!loop_inputs.is_empty() || !loop_outputs.is_empty()) {
            return Err(ShaderDiagnostic {
                node:    None,
                message: "Loop boundary node used outside a Loop body".into(),
            });
        }
        if let Some(expected) = loop_interface {
            for boundary in [loop_inputs[0], loop_outputs[0]] {
                let boundary_node = &nodes[&boundary];
                let actual = if let Some(input) = boundary_node.as_any().downcast_ref::<LoopInput>()
                {
                    &input.values
                } else {
                    &boundary_node
                        .as_any()
                        .downcast_ref::<LoopOutput>()
                        .unwrap()
                        .values
                };
                if actual != expected {
                    return Err(at(
                        boundary,
                        "Loop boundary interface does not match its parent Loop",
                    ));
                }
            }
        }
        let mut targets = nodes
            .iter()
            .filter_map(|(id, node)| {
                (node.as_any().is::<BufferWrite>()
                    || node.as_any().is::<TextureWrite>()
                    || is_structured(&**node)
                    || (loop_interface.is_some() && node.as_any().is::<LoopOutput>()))
                .then_some(*id)
            })
            .collect::<Vec<_>>();
        targets.sort();
        let reachable = upstream_reachable(&state, &targets);
        let order = topological_order(&state, &reachable).map_err(|message| ShaderDiagnostic {
            node:    None,
            message: format!("structured region {graph_id}: {message}"),
        })?;
        let incoming = incoming_links(&state);
        let mut expressions = BTreeMap::new();
        let mut statements = Vec::new();
        let mut outputs = BTreeMap::new();
        for id in order {
            let node = &nodes[&id];
            if node.as_any().is::<LoopInput>() {
                expressions.extend(
                    boundary_inputs
                        .iter()
                        .map(|(port, value)| ((id, port.clone()), value.clone())),
                );
                continue;
            }
            let inputs = resolve_inputs(id, &**node, &state, &incoming, &expressions)?;
            if node.as_any().is::<LoopOutput>() {
                outputs = inputs;
                continue;
            }
            let context = WeslEmitContext {
                node_name: format!("n_{}", id.simple()).into(),
                inputs,
            };
            let emission = if is_structured(&**node) {
                emit_structured(
                    &**node,
                    id,
                    &context,
                    file,
                    stage,
                    registry,
                    graph_stack,
                    bindings,
                )?
            } else {
                decode_emitter(id, &state.nodes[&id], &state, registry)?.emit(&context)?
            };
            statements.extend(emission.statements);
            expressions.extend(
                emission
                    .outputs
                    .into_iter()
                    .map(|(port, value)| ((id, port), value)),
            );
        }
        let mut binding_diagnostics = Vec::new();
        bindings.extend(collect_bindings(&nodes, &mut binding_diagnostics));
        if let Some(error) = binding_diagnostics.into_iter().next() {
            return Err(error);
        }
        Ok(RegionEmission {
            statements,
            outputs,
        })
    })();
    graph_stack.remove(&graph_id);
    result
}

fn resolve_inputs(
    id: GraphNodeId,
    node: &dyn NodeSpec,
    state: &GraphState<SndNodeData, SndConnection>,
    incoming: &BTreeMap<(GraphNodeId, SmolStr), (GraphNodeId, SmolStr)>,
    expressions: &BTreeMap<(GraphNodeId, SmolStr), String>,
) -> Result<BTreeMap<SmolStr, String>, ShaderDiagnostic> {
    let defaults = port_defaults_from_meta(state.node_meta.get(&id));
    let mut inputs = BTreeMap::new();
    for (name, port) in node.ports() {
        if port.direction != PortDirection::Input {
            continue;
        }
        if let Some((source, source_port)) = incoming.get(&(id, name.clone())) {
            let expression = expressions
                .get(&(*source, source_port.clone()))
                .ok_or_else(|| at(id, format!("input '{name}' has no emitted upstream value")))?;
            inputs.insert(name, expression.clone());
        } else if let Some(value) = defaults.0.get(&name).and_then(PlainValue::from_raw_value)
            && let Some(value) = literal(&value)
        {
            inputs.insert(name, value);
        } else if port.role != snd_graph::PortRole::Execution {
            return Err(at(id, format!("required input '{name}' is not connected")));
        }
    }
    Ok(inputs)
}

fn decode_node(
    id: GraphNodeId,
    data: &SndNodeData,
    state: &GraphState<SndNodeData, SndConnection>,
    registry: &TypeRegistry,
) -> Result<Box<dyn NodeSpec>, ShaderDiagnostic> {
    let path = node_meta_string(state.node_meta.get(&id), "type_path")
        .ok_or_else(|| at(id, "node has no type_path"))?;
    let registration = registry
        .get_with_type_path(&path)
        .ok_or_else(|| at(id, format!("unknown node type '{path}'")))?;
    let value = deserialize(data, registration, registry)
        .or_else(|| {
            registration
                .data::<ReflectDefault>()
                .map(|default| default.default())
        })
        .ok_or_else(|| at(id, format!("cannot deserialize '{path}'")))?;
    registration
        .data::<ReflectNodeSpec>()
        .ok_or_else(|| at(id, format!("'{path}' is not a node")))?
        .get_boxed(value)
        .map_err(|_| at(id, format!("cannot reflect '{path}' as NodeSpec")))
}

fn decode_emitter(
    id: GraphNodeId,
    data: &SndNodeData,
    state: &GraphState<SndNodeData, SndConnection>,
    registry: &TypeRegistry,
) -> Result<Box<dyn WeslEmit>, ShaderDiagnostic> {
    let path = node_meta_string(state.node_meta.get(&id), "type_path")
        .ok_or_else(|| at(id, "node has no type_path"))?;
    let registration = registry
        .get_with_type_path(&path)
        .ok_or_else(|| at(id, format!("unknown node type '{path}'")))?;
    let value = deserialize(data, registration, registry)
        .or_else(|| {
            registration
                .data::<ReflectDefault>()
                .map(|default| default.default())
        })
        .ok_or_else(|| at(id, format!("cannot deserialize '{path}'")))?;
    registration
        .data::<ReflectWeslEmit>()
        .ok_or_else(|| at(id, format!("'{path}' has no WESL emitter")))?
        .get_boxed(value)
        .map_err(|_| at(id, format!("cannot reflect '{path}' as WeslEmit")))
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

fn stage_targets(
    stage: Stage,
    nodes: &BTreeMap<GraphNodeId, Box<dyn NodeSpec>>,
) -> Vec<GraphNodeId> {
    nodes
        .iter()
        .filter_map(|(id, node)| match stage {
            Stage::Vertex if node.as_any().is::<VertexOutput>() => Some(*id),
            Stage::Fragment if node.as_any().is::<FragmentOutput>() => Some(*id),
            Stage::Compute
                if node.as_any().is::<BufferWrite>()
                    || node.as_any().is::<TextureWrite>()
                    || is_structured(&**node) =>
            {
                Some(*id)
            },
            _ => None,
        })
        .collect()
}

fn upstream_reachable(
    state: &GraphState<SndNodeData, SndConnection>,
    targets: &[GraphNodeId],
) -> BTreeSet<GraphNodeId> {
    let mut reachable = targets.iter().copied().collect::<BTreeSet<_>>();
    let mut queue = VecDeque::from(targets.to_vec());
    while let Some(to) = queue.pop_front() {
        for (from, ..) in state
            .links
            .iter()
            .filter(|(_, candidate, _)| *candidate == to)
        {
            if reachable.insert(*from) {
                queue.push_back(*from);
            }
        }
    }
    reachable
}

fn topological_order(
    state: &GraphState<SndNodeData, SndConnection>,
    reachable: &BTreeSet<GraphNodeId>,
) -> Result<Vec<GraphNodeId>, String> {
    let mut degrees = reachable
        .iter()
        .map(|id| (*id, 0usize))
        .collect::<BTreeMap<_, _>>();
    for (from, to, _) in &state.links {
        if reachable.contains(from) && reachable.contains(to) {
            *degrees.get_mut(to).unwrap() += 1;
        }
    }
    let mut ready = degrees
        .iter()
        .filter_map(|(id, degree)| (*degree == 0).then_some(*id))
        .collect::<VecDeque<_>>();
    let mut result = Vec::new();
    while let Some(node) = ready.pop_front() {
        result.push(node);
        for (_, to, _) in state.links.iter().filter(|(from, ..)| *from == node) {
            if let Some(degree) = degrees.get_mut(to) {
                *degree -= 1;
                if *degree == 0 {
                    ready.push_back(*to);
                }
            }
        }
    }
    (result.len() == reachable.len())
        .then_some(result)
        .ok_or_else(|| "Shader graph contains a cycle".into())
}

fn incoming_links(
    state: &GraphState<SndNodeData, SndConnection>,
) -> BTreeMap<(GraphNodeId, SmolStr), (GraphNodeId, SmolStr)> {
    state
        .links
        .iter()
        .map(|(from, to, link)| ((*to, link.to_port.clone()), (*from, link.from_port.clone())))
        .collect()
}

fn stage_interface(
    stage: Stage,
    nodes: &BTreeMap<GraphNodeId, Box<dyn NodeSpec>>,
    targets: &[GraphNodeId],
) -> (BTreeMap<SmolStr, Type>, BTreeMap<SmolStr, Type>) {
    let mut inputs = BTreeMap::new();
    let mut outputs = BTreeMap::new();
    if stage == Stage::Fragment {
        for node in nodes.values() {
            if let Some(varying) = node.as_any().downcast_ref::<Varying>() {
                inputs.insert(varying.name.clone(), varying.ty);
            }
        }
    }
    if stage == Stage::Vertex
        && let Some(target) = targets.first()
        && let Some(output) = nodes[target].as_any().downcast_ref::<VertexOutput>()
    {
        outputs = output.varyings.clone();
    }
    (inputs, outputs)
}

fn collect_bindings(
    nodes: &BTreeMap<GraphNodeId, Box<dyn NodeSpec>>,
    diagnostics: &mut Vec<ShaderDiagnostic>,
) -> Vec<ShaderBinding> {
    let mut bindings: BTreeMap<(u32, u32), ShaderBinding> = BTreeMap::new();
    for (id, node) in nodes {
        let binding = if let Some(value) = node.as_any().downcast_ref::<BufferRead>() {
            Some(buffer_binding(
                value.name.clone(),
                value.group,
                value.binding,
                value.element_type,
                BindingAccess::Read,
            ))
        } else if let Some(value) = node.as_any().downcast_ref::<BufferWrite>() {
            Some(buffer_binding(
                value.name.clone(),
                value.group,
                value.binding,
                value.element_type,
                BindingAccess::Write,
            ))
        } else if let Some(value) = node.as_any().downcast_ref::<TextureRead>() {
            Some(texture_binding(
                value.name.clone(),
                value.group,
                value.binding,
                value.texture_type,
                value.format,
                BindingAccess::Read,
            ))
        } else if let Some(value) = node.as_any().downcast_ref::<TextureWrite>() {
            Some(texture_binding(
                value.name.clone(),
                value.group,
                value.binding,
                value.texture_type,
                value.format,
                BindingAccess::Write,
            ))
        } else if let Some(value) = node.as_any().downcast_ref::<Texture2dBinding>() {
            Some(ShaderBinding {
                name:        value.name.clone(),
                group:       value.group,
                binding:     value.binding,
                ty:          Type::Texture2d,
                access:      BindingAccess::Read,
                declaration: format!(
                    "@group({}) @binding({}) var {}: texture_2d<f32>;",
                    value.group, value.binding, value.name
                ),
            })
        } else if let Some(value) = node.as_any().downcast_ref::<SamplerBinding>() {
            let ty = if value.comparison {
                Type::ComparisonSampler
            } else {
                Type::Sampler
            };
            let declaration_ty = if value.comparison {
                "sampler_comparison"
            } else {
                "sampler"
            };
            Some(ShaderBinding {
                name: value.name.clone(),
                group: value.group,
                binding: value.binding,
                ty,
                access: BindingAccess::Read,
                declaration: format!(
                    "@group({}) @binding({}) var {}: {declaration_ty};",
                    value.group, value.binding, value.name
                ),
            })
        } else {
            None
        };
        let Some(binding) = binding else { continue };
        let key = (binding.group, binding.binding);
        if let Some(existing) = bindings.get_mut(&key) {
            if existing.name != binding.name || existing.ty != binding.ty {
                diagnostics.push(at(
                    *id,
                    format!(
                        "binding @group({}) @binding({}) conflicts with '{}'",
                        key.0, key.1, existing.name
                    ),
                ));
            } else if existing.access != binding.access {
                existing.access = BindingAccess::ReadWrite;
                existing.declaration = existing
                    .declaration
                    .replace(", read>", ", read_write>")
                    .replace(", write>", ", read_write>");
            }
        } else {
            bindings.insert(key, binding);
        }
    }
    bindings.into_values().collect()
}

fn merge_bindings(
    bindings: &mut Vec<ShaderBinding>,
    nested: Vec<ShaderBinding>,
    diagnostics: &mut Vec<ShaderDiagnostic>,
) {
    for binding in nested {
        if let Some(existing) = bindings
            .iter_mut()
            .find(|existing| existing.group == binding.group && existing.binding == binding.binding)
        {
            if existing.name != binding.name || existing.ty != binding.ty {
                diagnostics.push(ShaderDiagnostic {
                    node:    None,
                    message: format!(
                        "binding @group({}) @binding({}) conflicts with '{}'",
                        binding.group, binding.binding, existing.name
                    ),
                });
            } else if existing.access != binding.access {
                existing.access = BindingAccess::ReadWrite;
                existing.declaration = existing
                    .declaration
                    .replace(", read>", ", read_write>")
                    .replace(", write>", ", read_write>");
            }
        } else {
            bindings.push(binding);
        }
    }
    bindings.sort_by_key(|binding| (binding.group, binding.binding));
}

fn buffer_binding(
    name: SmolStr,
    group: u32,
    binding: u32,
    element: Type,
    access: BindingAccess,
) -> ShaderBinding {
    let access_name = match access {
        BindingAccess::Read => "read",
        BindingAccess::Write | BindingAccess::ReadWrite => "read_write",
    };
    let struct_name = format!("SandtableBuffer_{group}_{binding}");
    let declaration = format!(
        "struct {struct_name} {{ values: array<{element}>, }}\n@group({group}) @binding({binding}) var<storage, {access_name}> {name}: {struct_name};"
    );
    ShaderBinding {
        name,
        group,
        binding,
        ty: Type::Buffer,
        access,
        declaration,
    }
}

fn texture_binding(
    name: SmolStr,
    group: u32,
    binding: u32,
    ty: Type,
    format: StorageTextureFormat,
    access: BindingAccess,
) -> ShaderBinding {
    let dimension = match ty {
        Type::StorageTexture1d => "texture_storage_1d",
        Type::StorageTexture2dArray => "texture_storage_2d_array",
        Type::StorageTexture3d => "texture_storage_3d",
        _ => "texture_storage_2d",
    };
    let format = match format {
        StorageTextureFormat::R32Float => "r32float",
        StorageTextureFormat::R32Sint => "r32sint",
        StorageTextureFormat::R32Uint => "r32uint",
        StorageTextureFormat::Rgba8Unorm => "rgba8unorm",
        StorageTextureFormat::Rgba8Snorm => "rgba8snorm",
        StorageTextureFormat::Rgba8Uint => "rgba8uint",
        StorageTextureFormat::Rgba8Sint => "rgba8sint",
        StorageTextureFormat::Rgba16Float => "rgba16float",
        StorageTextureFormat::Rgba32Float => "rgba32float",
        StorageTextureFormat::Rgba32Sint => "rgba32sint",
        StorageTextureFormat::Rgba32Uint => "rgba32uint",
    };
    let access_name = match access {
        BindingAccess::Read => "read",
        BindingAccess::Write => "write",
        BindingAccess::ReadWrite => "read_write",
    };
    let declaration = format!(
        "@group({group}) @binding({binding}) var {name}: {dimension}<{format}, {access_name}>;"
    );
    ShaderBinding {
        name,
        group,
        binding,
        ty,
        access,
        declaration,
    }
}

fn parse_workgroup_size(context: &CompileContext<'_>) -> [u32; 3] {
    ["workgroup_x", "workgroup_y", "workgroup_z"].map(|key| {
        context
            .file
            .graph
            .attribute(context.graph_id, key)
            .and_then(snd_file::RawValue::as_u32)
            .unwrap_or(1)
            .max(1)
    })
}

fn literal(value: &PlainValue) -> Option<String> {
    Some(match value {
        PlainValue::Uint(value) => format!("{value}u"),
        PlainValue::Int(value) => format!("{value}i"),
        PlainValue::Bool(value) => value.to_string(),
        PlainValue::Float(value) => format!("{value:?}"),
        PlainValue::Vec2(value) => format!("vec2f({:?}, {:?})", value.x, value.y),
        PlainValue::Vec3(value) => format!("vec3f({:?}, {:?}, {:?})", value.x, value.y, value.z),
        PlainValue::Vec4(value) => format!(
            "vec4f({:?}, {:?}, {:?}, {:?})",
            value.x, value.y, value.z, value.w
        ),
        PlainValue::IVec2(value) => format!("vec2i({}, {})", value.x, value.y),
        PlainValue::IVec3(value) => format!("vec3i({}, {}, {})", value.x, value.y, value.z),
        PlainValue::IVec4(value) => {
            format!("vec4i({}, {}, {}, {})", value.x, value.y, value.z, value.w)
        },
        _ => return None,
    })
}

fn failed(message: impl Into<String>) -> CompileError {
    CompileError::Failed {
        message: message.into(),
    }
}
fn at(node: GraphNodeId, message: impl Into<String>) -> ShaderDiagnostic {
    ShaderDiagnostic {
        node:    Some(node),
        message: message.into(),
    }
}

fn emit_node(
    node: &dyn NodeSpec,
    context: &WeslEmitContext,
) -> Result<WeslEmission, ShaderDiagnostic> {
    let input = |name: &str| {
        context
            .inputs
            .get(name)
            .cloned()
            .ok_or_else(|| ShaderDiagnostic {
                node:    None,
                message: format!("missing expression for '{name}'"),
            })
    };
    let bind = |port: &str, expression: String| {
        let variable = format!("{}_{}", context.node_name, port);
        WeslEmission {
            statements: vec![format!("let {variable} = {expression};")],
            outputs:    [(port.into(), variable)].into(),
        }
    };
    let source = [
        (node.as_any().is::<VertexPosition>(), "input.position"),
        (node.as_any().is::<VertexNormal>(), "input.normal"),
        (node.as_any().is::<VertexUv>(), "input.uv"),
        (node.as_any().is::<VertexColor>(), "input.color"),
        (node.as_any().is::<VertexTangent>(), "input.tangent"),
        (node.as_any().is::<ScreenUv>(), "input.screen_position.xy"),
        (node.as_any().is::<ThreadId>(), "global_invocation_id"),
        (node.as_any().is::<LocalThreadId>(), "local_invocation_id"),
        (node.as_any().is::<WorkgroupId>(), "workgroup_id"),
        (node.as_any().is::<DispatchSize>(), "dispatch_size"),
        (node.as_any().is::<crate::nodes::Time>(), "sandtable_time"),
        (
            node.as_any().is::<CameraPosition>(),
            "sandtable_camera_position",
        ),
        (node.as_any().is::<ModelMatrix>(), "sandtable_model"),
        (node.as_any().is::<ViewMatrix>(), "sandtable_view"),
        (
            node.as_any().is::<ProjectionMatrix>(),
            "sandtable_projection",
        ),
    ]
    .into_iter()
    .find(|(matches, _)| *matches)
    .map(|(_, expression)| expression);
    if let Some(expression) = source {
        let port = node
            .ports()
            .into_iter()
            .find(|(_, port)| port.direction == PortDirection::Output)
            .unwrap()
            .0;
        return Ok(bind(&port, expression.into()));
    }
    if let Some(varying) = node.as_any().downcast_ref::<Varying>() {
        return Ok(bind("value", format!("input.{}", varying.name)));
    }
    if let Some(raw) = node.as_any().downcast_ref::<RawWesl>() {
        return Ok(bind("value", raw.expression.clone()));
    }
    if let Some(math) = node.as_any().downcast_ref::<Math>() {
        let a = input(if context.inputs.contains_key("a") {
            "a"
        } else {
            "value"
        })?;
        let binary =
            |operator: &str| Ok::<_, ShaderDiagnostic>(format!("({a} {operator} {})", input("b")?));
        let expression = match math.operation {
            MathOperation::Add => binary("+")?,
            MathOperation::Subtract => binary("-")?,
            MathOperation::Multiply => binary("*")?,
            MathOperation::Divide => binary("/")?,
            MathOperation::Mod => binary("%")?,
            MathOperation::Dot => format!("dot({a}, {})", input("b")?),
            MathOperation::Cross => format!("cross({a}, {})", input("b")?),
            MathOperation::Normalize => format!("normalize({a})"),
            MathOperation::Length => format!("length({a})"),
            MathOperation::Min => format!("min({a}, {})", input("b")?),
            MathOperation::Max => format!("max({a}, {})", input("b")?),
            MathOperation::Abs => format!("abs({a})"),
            MathOperation::Pow => format!("pow({a}, {})", input("b")?),
            MathOperation::Sqrt => format!("sqrt({a})"),
            MathOperation::Sin => format!("sin({a})"),
            MathOperation::Cos => format!("cos({a})"),
            MathOperation::Fract => format!("fract({a})"),
            MathOperation::Floor => format!("floor({a})"),
            MathOperation::Ceil => format!("ceil({a})"),
            MathOperation::OneMinus => format!("(1.0 - {a})"),
            MathOperation::Saturate => format!("clamp({a}, 0.0, 1.0)"),
            MathOperation::Lerp => format!("mix({a}, {}, {})", input("b")?, input("factor")?),
            MathOperation::Clamp => format!("clamp({a}, {}, {})", input("b")?, input("factor")?),
            MathOperation::Step => format!("step({a}, {})", input("b")?),
            MathOperation::SmoothStep => {
                format!("smoothstep({a}, {}, {})", input("b")?, input("factor")?)
            },
        };
        return Ok(bind("result", expression));
    }
    if let Some(compare) = node.as_any().downcast_ref::<Compare>() {
        let operator = match compare.operation {
            CompareOperation::Equal => "==",
            CompareOperation::NotEqual => "!=",
            CompareOperation::Less => "<",
            CompareOperation::LessEqual => "<=",
            CompareOperation::Greater => ">",
            CompareOperation::GreaterEqual => ">=",
        };
        return Ok(bind(
            "result",
            format!("({} {operator} {})", input("a")?, input("b")?),
        ));
    }
    if let Some(vector) = node.as_any().downcast_ref::<Vector>() {
        return match vector.operation {
            VectorOperation::Split => {
                let value = input("vector")?;
                Ok(WeslEmission {
                    statements: vec![],
                    outputs:    ["x", "y", "z", "w"]
                        .into_iter()
                        .filter(|name| node.ports().contains_key(*name))
                        .map(|name| (name.into(), format!("{value}.{name}")))
                        .collect(),
                })
            },
            VectorOperation::Combine => {
                let components = ["x", "y", "z", "w"]
                    .into_iter()
                    .filter_map(|name| context.inputs.get(name))
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ");
                Ok(bind("vector", format!("{}({components})", vector.ty)))
            },
            VectorOperation::Swizzle => Ok(bind(
                "result",
                format!("{}.{}", input("vector")?, vector.swizzle),
            )),
        };
    }
    if node.as_any().is::<SampleTexture2d>() {
        return Ok(bind(
            "color",
            format!(
                "textureSample({}, {}, {})",
                input("texture")?,
                input("sampler")?,
                input("uv")?
            ),
        ));
    }
    if node.as_any().is::<TextureSize>() {
        return Ok(bind(
            "size",
            format!("textureDimensions({})", input("texture")?),
        ));
    }
    if node.as_any().is::<NormalMap>() {
        return Ok(bind(
            "normal",
            format!("normalize({}.xyz * 2.0 - 1.0)", input("color")?),
        ));
    }
    if let Some(shading) = node.as_any().downcast_ref::<Shading>() {
        let expression = match shading.operation {
            ShadingOperation::Fresnel => format!(
                "pow(1.0 - clamp(dot(normalize({}), normalize({})), 0.0, 1.0), {})",
                input("normal")?,
                input("view")?,
                input("power")?
            ),
            ShadingOperation::Remap => format!(
                "mix({}, {}, ({} - {}) / ({} - {}))",
                input("output_min")?,
                input("output_max")?,
                input("value")?,
                input("input_min")?,
                input("input_max")?,
                input("input_min")?
            ),
            ShadingOperation::PerlinNoise
            | ShadingOperation::SimplexNoise
            | ShadingOperation::VoronoiNoise => format!(
                "sandtable_noise({} * {})",
                input("position")?,
                input("scale")?
            ),
        };
        return Ok(bind(
            if matches!(shading.operation, ShadingOperation::Remap) {
                "result"
            } else {
                "value"
            },
            expression,
        ));
    }
    if let Some(color) = node.as_any().downcast_ref::<ColorSpace>() {
        let value = input("color")?;
        let expression = match color.operation {
            ColorSpaceOperation::GammaToLinear => format!("pow({value}, vec3<f32>(2.2))"),
            ColorSpaceOperation::LinearToGamma => format!("pow({value}, vec3<f32>(1.0 / 2.2))"),
            ColorSpaceOperation::RgbToHsv => format!("sandtable_rgb_to_hsv({value})"),
            ColorSpaceOperation::HsvToRgb => format!("sandtable_hsv_to_rgb({value})"),
        };
        return Ok(bind("result", expression));
    }
    if let Some(binding) = node.as_any().downcast_ref::<Texture2dBinding>() {
        return Ok(WeslEmission {
            statements: vec![],
            outputs:    [("texture".into(), binding.name.to_string())].into(),
        });
    }
    if let Some(binding) = node.as_any().downcast_ref::<SamplerBinding>() {
        return Ok(WeslEmission {
            statements: vec![],
            outputs:    [("sampler".into(), binding.name.to_string())].into(),
        });
    }
    if let Some(read) = node.as_any().downcast_ref::<BufferRead>() {
        return Ok(bind(
            "value",
            format!("{}.values[{}]", read.name, input("index")?),
        ));
    }
    if let Some(write) = node.as_any().downcast_ref::<BufferWrite>() {
        return Ok(WeslEmission {
            statements: vec![format!(
                "{}.values[{}] = {};",
                write.name,
                input("index")?,
                input("value")?
            )],
            outputs:    default(),
        });
    }
    if let Some(read) = node.as_any().downcast_ref::<TextureRead>() {
        return Ok(bind(
            "value",
            format!("textureLoad({}, {})", read.name, input("coordinate")?),
        ));
    }
    if let Some(write) = node.as_any().downcast_ref::<TextureWrite>() {
        return Ok(WeslEmission {
            statements: vec![format!(
                "textureStore({}, {}, {});",
                write.name,
                input("coordinate")?,
                input("value")?
            )],
            outputs:    default(),
        });
    }
    if let Some(if_node) = node.as_any().downcast_ref::<If>()
        && !if_node.side_effecting
    {
        return Ok(bind(
            "value",
            format!(
                "select({}, {}, {})",
                input("else")?,
                input("then")?,
                input("condition")?
            ),
        ));
    }
    if let Some(variable) = node.as_any().downcast_ref::<VariableInput>() {
        return Ok(WeslEmission {
            statements: vec![],
            outputs:    [("value".into(), variable.name.to_string())].into(),
        });
    }
    if let Some(variable) = node.as_any().downcast_ref::<VariableOutput>() {
        return Ok(WeslEmission {
            statements: vec![format!("{} = {};", variable.name, input("value")?)],
            outputs:    default(),
        });
    }
    if node.as_any().is::<Loop>()
        || node.as_any().is::<LoopInput>()
        || node.as_any().is::<LoopOutput>()
        || node
            .as_any()
            .downcast_ref::<If>()
            .is_some_and(|value| value.side_effecting)
    {
        return Err(ShaderDiagnostic {
            node:    None,
            message: "structured side-effect control flow requires the CompileShader region pass"
                .into(),
        });
    }
    if node.as_any().is::<ShaderSubgraph>()
        || node.as_any().is::<SubgraphInput>()
        || node.as_any().is::<SubgraphOutput>()
    {
        return Err(ShaderDiagnostic {
            node:    None,
            message: "Shader subgraph inlining requires the CompileShader recursive pass".into(),
        });
    }
    if let Some(output) = node.as_any().downcast_ref::<VertexOutput>() {
        let values = std::iter::once(input("position")?)
            .chain(
                output
                    .varyings
                    .keys()
                    .map(|name| input(name))
                    .collect::<Result<Vec<_>, _>>()?,
            )
            .collect::<Vec<_>>()
            .join(", ");
        return Ok(WeslEmission {
            statements: vec![format!("return SandtableVertexOutput({values});")],
            outputs:    default(),
        });
    }
    if node.as_any().is::<FragmentOutput>() {
        return Ok(WeslEmission {
            statements: vec![format!("return {};", input("color")?)],
            outputs:    default(),
        });
    }
    Err(ShaderDiagnostic {
        node:    None,
        message: format!("{} has no WESL lowering", node.label()),
    })
}

#[cfg(test)]
mod tests {
    use bevy::{
        prelude::App,
        reflect::{TypePath, serde::TypedReflectSerializer},
    };
    use snd_file::graph::{GraphEdit, GraphEditOperations};

    use super::*;

    fn registry() -> AppTypeRegistry {
        let mut app = App::new();
        app.register_type::<Type>().add_plugins(ShaderNodesPlugin);
        app.world().resource::<AppTypeRegistry>().clone()
    }

    fn node_data<T: Reflect>(node: &T, registry: &AppTypeRegistry) -> SndNodeData {
        let registry = registry.read();
        let serializer = TypedReflectSerializer::new(node.as_partial_reflect(), &registry);
        SndNodeData(ron::ser::to_string(&serializer).unwrap().into_bytes())
    }

    fn add_node<T: Reflect + TypePath>(
        ops: &mut GraphEditOperations<SndNodeData, SndConnection>,
        id: GraphNodeId,
        node: &T,
        registry: &AppTypeRegistry,
    ) {
        ops.push(GraphEdit::AddGraphNode(id, node_data(node, registry)));
        ops.push(GraphEdit::UpdateNodeMeta(
            id,
            "type_path".into(),
            snd_file::RawValue::from_string(T::type_path()),
        ));
    }

    fn link(
        ops: &mut GraphEditOperations<SndNodeData, SndConnection>,
        from: GraphNodeId,
        from_port: &str,
        to: GraphNodeId,
        to_port: &str,
    ) {
        ops.push(GraphEdit::LinkGraphNode(
            from,
            to,
            SndConnection {
                from_port: from_port.into(),
                to_port: to_port.into(),
                ..Default::default()
            },
        ));
    }

    fn revise(
        file: &mut SndContents,
        graph: GraphNodeId,
        ops: GraphEditOperations<SndNodeData, SndConnection>,
    ) {
        file.graph.entry(graph).or_default();
        let checksum = file.graph.checksum();
        file.graph.revise(graph, checksum, ops).unwrap();
    }

    #[test]
    fn flow_links_order_effect_nodes_without_emitted_values() {
        let before = GraphNodeId::new_v4();
        let structured = GraphNodeId::new_v4();
        let after = GraphNodeId::new_v4();
        let mut state = GraphState::default();
        state.nodes.extend([
            (before, SndNodeData::default()),
            (structured, SndNodeData::default()),
            (after, SndNodeData::default()),
        ]);
        state.links.extend([
            (
                before,
                structured,
                SndConnection {
                    from_port: "out".into(),
                    to_port: "in".into(),
                    ..Default::default()
                },
            ),
            (
                structured,
                after,
                SndConnection {
                    from_port: "out".into(),
                    to_port: "in".into(),
                    ..Default::default()
                },
            ),
        ]);

        let reachable = upstream_reachable(&state, &[after]);
        assert_eq!(
            topological_order(&state, &reachable),
            Ok(vec![before, structured, after])
        );
    }

    #[test]
    fn nested_branches_inline_as_nested_wesl_conditionals() {
        let registry = registry();
        let mut file = SndContents::default();
        let outer_then = GraphNodeId::new_v4();
        let outer_else = GraphNodeId::new_v4();
        let inner_then = GraphNodeId::new_v4();
        let inner_else = GraphNodeId::new_v4();
        for graph in [outer_else, inner_then, inner_else] {
            file.graph.entry(graph).or_default();
        }

        let condition = GraphNodeId::new_v4();
        let inner = GraphNodeId::new_v4();
        let mut ops = GraphEditOperations::new();
        add_node(
            &mut ops,
            condition,
            &RawWesl {
                expression: "true".into(),
                output_type: Type::Bool,
                ..Default::default()
            },
            &registry,
        );
        add_node(
            &mut ops,
            inner,
            &If {
                side_effecting: true,
                then_graph_id: Some(inner_then),
                else_graph_id: Some(inner_else),
                ..Default::default()
            },
            &registry,
        );
        link(&mut ops, condition, "value", inner, "condition");
        revise(&mut file, outer_then, ops);

        let outer = If {
            side_effecting: true,
            then_graph_id: Some(outer_then),
            else_graph_id: Some(outer_else),
            ..Default::default()
        };
        let app_registry = registry.read();
        let emission = emit_structured(
            &outer,
            GraphNodeId::new_v4(),
            &WeslEmitContext {
                inputs: [("condition".into(), "outer_condition".into())].into(),
                ..Default::default()
            },
            &file,
            Stage::Compute,
            &app_registry,
            &mut BTreeSet::new(),
            &mut Vec::new(),
        )
        .unwrap();
        let wesl = emission.statements.join("\n");
        assert!(wesl.contains("if outer_condition"));
        assert_eq!(wesl.matches("if ").count(), 2);
    }

    fn loop_body(file: &mut SndContents, registry: &AppTypeRegistry, graph: GraphNodeId, ty: Type) {
        let input = GraphNodeId::new_v4();
        let output = GraphNodeId::new_v4();
        let values: BTreeMap<SmolStr, Type> = [("value".into(), ty)].into();
        let mut ops = GraphEditOperations::new();
        add_node(
            &mut ops,
            input,
            &LoopInput {
                values: values.clone(),
            },
            registry,
        );
        add_node(&mut ops, output, &LoopOutput { values }, registry);
        link(&mut ops, input, "value", output, "value");
        revise(file, graph, ops);
    }

    #[test]
    fn nested_loops_inline_and_generate_carried_value_updates() {
        let registry = registry();
        let mut file = SndContents::default();
        let inner_body = GraphNodeId::new_v4();
        loop_body(&mut file, &registry, inner_body, Type::U32);

        let outer_body = GraphNodeId::new_v4();
        let input = GraphNodeId::new_v4();
        let nested = GraphNodeId::new_v4();
        let output = GraphNodeId::new_v4();
        let values: BTreeMap<SmolStr, Type> = [("value".into(), Type::U32)].into();
        let mut ops = GraphEditOperations::new();
        add_node(
            &mut ops,
            input,
            &LoopInput {
                values: values.clone(),
            },
            &registry,
        );
        add_node(
            &mut ops,
            nested,
            &Loop {
                body_graph_id: Some(inner_body),
                values:        values.clone(),
            },
            &registry,
        );
        add_node(
            &mut ops,
            output,
            &LoopOutput {
                values: values.clone(),
            },
            &registry,
        );
        link(&mut ops, input, "index", nested, "count");
        link(&mut ops, input, "value", nested, "in.value");
        link(&mut ops, nested, "out.value", output, "value");
        revise(&mut file, outer_body, ops);

        let outer = Loop {
            body_graph_id: Some(outer_body),
            values,
        };
        let app_registry = registry.read();
        let emission = emit_structured(
            &outer,
            GraphNodeId::new_v4(),
            &WeslEmitContext {
                inputs: [
                    ("count".into(), "4u".into()),
                    ("in.value".into(), "0u".into()),
                ]
                .into(),
                ..Default::default()
            },
            &file,
            Stage::Compute,
            &app_registry,
            &mut BTreeSet::new(),
            &mut Vec::new(),
        )
        .unwrap();
        let wesl = emission.statements.join("\n");
        assert_eq!(wesl.matches("for (var ").count(), 2);
        assert!(wesl.contains(" = 0u;"));
        assert!(emission.outputs.contains_key("out.value"));
    }

    #[test]
    fn loop_rejects_boundary_type_mismatches() {
        let registry = registry();
        let mut file = SndContents::default();
        let body = GraphNodeId::new_v4();
        loop_body(&mut file, &registry, body, Type::F32);
        let node = Loop {
            body_graph_id: Some(body),
            values:        [("value".into(), Type::U32)].into(),
        };
        let app_registry = registry.read();
        let error = emit_structured(
            &node,
            GraphNodeId::new_v4(),
            &WeslEmitContext {
                inputs: [
                    ("count".into(), "1u".into()),
                    ("in.value".into(), "0u".into()),
                ]
                .into(),
                ..Default::default()
            },
            &file,
            Stage::Compute,
            &app_registry,
            &mut BTreeSet::new(),
            &mut Vec::new(),
        )
        .unwrap_err();
        assert!(error.message.contains("interface does not match"));
    }
}
