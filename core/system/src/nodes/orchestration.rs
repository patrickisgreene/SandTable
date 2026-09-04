use std::collections::BTreeMap;

use bevy::{
    asset::RenderAssetUsages,
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        theme::{ThemeTextColor, ThemedText},
        tokens,
    },
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    shader::Shader,
    ui_widgets::Activate,
};
use smol_str::SmolStr;
use snd_app::AppState;
use snd_editor::edit::{commands::EditorCommandsExt, persistence::GraphWriter};
use snd_exec::{ExecutionError, PlainValue, PortValues, RuntimeValue};
use snd_graph::{
    CpuExecute, GraphTypeSystem, MainThreadExecute, MainThreadExecutionContext, NodeExecutionMode,
    NodeSpec, NodeStyle, PortDescriptor, PortRole, Ports, ReflectCpuExecute,
    ReflectMainThreadExecute, ReflectNodeSpec, ReflectSubgraphSpec, SubgraphSpec,
};

use crate::{PortType, Type};

fn child_footer() -> impl SceneList {
    bsn_list![(
        @FeathersButton {
            @caption: bsn! { Text("Open \u{2197}") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
            @variant: ButtonVariant::Primary,
        }
        on(open_child_graph)
    )]
}

fn open_child_graph(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    cards: Query<(), With<snd_graph::NodeGraphId>>,
    mut commands: Commands,
) {
    if let Some(card) = std::iter::once(activate.entity)
        .chain(parents.iter_ancestors(activate.entity))
        .find(|&entity| cards.contains(entity))
    {
        commands.enter_subgraph(card);
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, SubgraphSpec, CpuExecute)]
pub struct ShaderGraph {
    pub graph_id: Option<snd_file::GraphNodeId>,
    pub stage:    snd_shader::Stage,
}

impl SubgraphSpec for ShaderGraph {
    fn as_node_spec(&self) -> &dyn NodeSpec { self }

    fn graph_id(&self) -> Option<snd_file::GraphNodeId> { self.graph_id }

    fn set_graph_id(&mut self, graph_id: snd_file::GraphNodeId) { self.graph_id = Some(graph_id); }

    fn child_graph_type(&self) -> &str { snd_shader::ShaderTypeSystem::ID }

    fn child_graph_attributes(&self) -> BTreeMap<SmolStr, snd_file::RawValue> {
        [(
            snd_shader::GRAPH_STAGE_ATTRIBUTE.into(),
            snd_file::RawValue::from_string(self.stage.to_string()),
        )]
        .into()
    }

    fn interface(&self) -> (BTreeMap<SmolStr, SmolStr>, BTreeMap<SmolStr, SmolStr>) { default() }

    fn set_interface(&mut self, _: BTreeMap<SmolStr, SmolStr>, _: BTreeMap<SmolStr, SmolStr>) {}
}

impl NodeSpec for ShaderGraph {
    fn category(&self) -> Option<SmolStr> { Some("Assets".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            footer: Box::new(child_footer()),
            ..default()
        }
    }

    fn ports(&self) -> Ports {
        [(
            "stage".into(),
            PortDescriptor::output(PortType::exact(Type::Shader)),
        )]
        .into()
    }
}

impl CpuExecute for ShaderGraph {
    fn execute(&self, _: &PortValues) -> Result<PortValues, ExecutionError> {
        let graph = self.graph_id.ok_or_else(|| ExecutionError::NodeFailed {
            message: "Shader Graph has no child graph".into(),
        })?;
        Ok([(
            "stage".into(),
            RuntimeValue::Cpu(PlainValue::Raw(snd_file::GraphRef(graph).to_raw_value())),
        )]
        .into())
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, SubgraphSpec, MainThreadExecute)]
pub struct GeometryGraph {
    pub graph_id: Option<snd_file::GraphNodeId>,
}

impl SubgraphSpec for GeometryGraph {
    fn as_node_spec(&self) -> &dyn NodeSpec { self }

    fn graph_id(&self) -> Option<snd_file::GraphNodeId> { self.graph_id }

    fn set_graph_id(&mut self, graph_id: snd_file::GraphNodeId) { self.graph_id = Some(graph_id); }

    fn child_graph_type(&self) -> &str { snd_geometry::GeometryTypeSystem::ID }

    fn interface(&self) -> (BTreeMap<SmolStr, SmolStr>, BTreeMap<SmolStr, SmolStr>) { default() }

    fn set_interface(&mut self, _: BTreeMap<SmolStr, SmolStr>, _: BTreeMap<SmolStr, SmolStr>) {}
}

impl NodeSpec for GeometryGraph {
    fn category(&self) -> Option<SmolStr> { Some("Assets".into()) }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::MainThread }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            footer: Box::new(child_footer()),
            ..default()
        }
    }

    fn ports(&self) -> Ports {
        [(
            "mesh".into(),
            PortDescriptor::output(PortType::exact(Type::Mesh)),
        )]
        .into()
    }
}

impl MainThreadExecute for GeometryGraph {
    fn execute(
        &self,
        _: &PortValues,
        context: &mut MainThreadExecutionContext,
    ) -> Result<PortValues, ExecutionError> {
        let graph = self.graph_id.ok_or_else(|| ExecutionError::NodeFailed {
            message: "Geometry Graph has no child graph".into(),
        })?;
        let raw = (context.compile_graph)(snd_file::GraphRef(graph), context.variables)?;
        let geometry = snd_geometry::GeometryMesh::from_raw_value(&raw)
            .map_err(|message| ExecutionError::NodeFailed { message })?;
        let positions = geometry.attributes.0.get(&snd_geometry::AttributeKey::new(
            snd_geometry::POSITION_ATTRIBUTE,
            snd_geometry::AttributeDomain::Point,
        ));
        let Some(snd_geometry::AttributeValues::Vec3F32(positions)) = positions else {
            return Err(ExecutionError::NodeFailed {
                message: "compiled Geometry mesh has no point-domain positions".into(),
            });
        };
        let mut indices = Vec::new();
        for face in geometry.face_offsets.windows(2) {
            let corners = &geometry.corner_vertex_indices[face[0] as usize..face[1] as usize];
            for index in 1..corners.len().saturating_sub(1) {
                indices.extend_from_slice(&[corners[0], corners[index], corners[index + 1]]);
            }
        }
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions.clone());
        mesh.insert_indices(Indices::U32(indices));
        Ok([("mesh".into(), RuntimeValue::RawMesh(mesh))].into())
    }
}

/// Mirrors the editable stage property into the owned Shader graph's metadata. Existing nodes are
/// deliberately retained; Shader verification reports any that are incompatible with the new
/// stage.
pub fn sync_shader_graph_stage(
    graphs: Query<
        (&snd_graph::NodeTypePath, &snd_graph::NodeProperties),
        Changed<snd_graph::NodeProperties>,
    >,
    registry: snd_graph::NodeRegistry,
    mut writer: GraphWriter,
) {
    for (type_path, properties) in &graphs {
        let Some(node) = registry.get_descriptor(&type_path.0, &properties.0) else {
            continue;
        };
        let Some(shader_graph) = node.as_any().downcast_ref::<ShaderGraph>() else {
            continue;
        };
        let Some(graph_id) = shader_graph.graph_id else {
            continue;
        };
        let mut ops = snd_file::graph::GraphEditOperations::new();
        ops.push(snd_file::graph::GraphEdit::UpdateAttribute(
            snd_shader::GRAPH_STAGE_ATTRIBUTE.into(),
            snd_file::RawValue::from_string(shader_graph.stage.to_string()),
        ));
        writer.revise_graph(graph_id, ops);
    }
}

fn unavailable(feature: &str) -> ExecutionError {
    ExecutionError::NodeFailed {
        message: format!("{feature} requires its compile artifact backend"),
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, MainThreadExecute)]
pub struct ShaderProgram;
impl NodeSpec for ShaderProgram {
    fn category(&self) -> Option<SmolStr> { Some("Assets".into()) }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::MainThread }

    fn ports(&self) -> Ports {
        [
            (
                "vertex".into(),
                PortDescriptor::input(PortType::exact(Type::Shader)).optional(),
            ),
            (
                "fragment".into(),
                PortDescriptor::input(PortType::exact(Type::Shader)).optional(),
            ),
            (
                "compute".into(),
                PortDescriptor::input(PortType::exact(Type::Shader)).optional(),
            ),
            (
                "shader".into(),
                PortDescriptor::output(PortType::exact(Type::Shader)),
            ),
        ]
        .into()
    }
}
impl MainThreadExecute for ShaderProgram {
    fn execute(
        &self,
        inputs: &PortValues,
        context: &mut MainThreadExecutionContext,
    ) -> Result<PortValues, ExecutionError> {
        let resolve = |name: &str, context: &mut MainThreadExecutionContext| {
            let Some(RuntimeValue::Cpu(PlainValue::Raw(raw))) = inputs.get(name) else {
                return Ok(None);
            };
            let reference = snd_file::GraphRef::from_raw_value(raw).ok_or_else(|| {
                ExecutionError::NodeFailed {
                    message: format!("'{name}' is not a GraphRef"),
                }
            })?;
            let artifact = (context.compile_graph)(reference, context.variables)?;
            snd_shader::ShaderStageArtifact::from_raw_value(&artifact)
                .map(Some)
                .map_err(|message| ExecutionError::NodeFailed { message })
        };
        let vertex = resolve("vertex", context)?;
        let fragment = resolve("fragment", context)?;
        let compute = resolve("compute", context)?;
        let source =
            snd_shader::link_shader_program(vertex.as_ref(), fragment.as_ref(), compute.as_ref())
                .map_err(|diagnostics| ExecutionError::NodeFailed {
                message: diagnostics
                    .into_iter()
                    .map(|diagnostic| diagnostic.message)
                    .collect::<Vec<_>>()
                    .join("\n"),
            })?;
        Ok([(
            "shader".into(),
            RuntimeValue::RawShader(Shader::from_wgsl(source, "sandtable://generated.wgsl")),
        )]
        .into())
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct SaveMesh;
impl NodeSpec for SaveMesh {
    fn category(&self) -> Option<SmolStr> { Some("Assets".into()) }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }

    fn ports(&self) -> Ports {
        [
            (
                "exec".into(),
                PortDescriptor::input(PortType::exact(Type::Execution))
                    .with_role(PortRole::Execution),
            ),
            (
                "mesh".into(),
                PortDescriptor::input(PortType::exact(Type::Mesh)),
            ),
            (
                "path".into(),
                PortDescriptor::input(PortType::exact(Type::Path)),
            ),
            (
                "then".into(),
                PortDescriptor::output(PortType::exact(Type::Execution))
                    .with_role(PortRole::Execution),
            ),
        ]
        .into()
    }
}
impl CpuExecute for SaveMesh {
    fn execute(&self, _: &PortValues) -> Result<PortValues, ExecutionError> {
        Err(unavailable("SaveMesh"))
    }
}

pub struct OrchestrationNodesPlugin;
impl Plugin for OrchestrationNodesPlugin {
    fn build(&self, a: &mut App) {
        a.register_type::<ShaderProgram>()
            .register_type::<ShaderGraph>()
            .register_type::<GeometryGraph>()
            .register_type::<SaveMesh>()
            .add_systems(
                Update,
                sync_shader_graph_stage.run_if(in_state(AppState::Running)),
            );
    }
}
