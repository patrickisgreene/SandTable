//! Reflected Shader node specifications. WESL emission is owned by the compiler layer.

use std::collections::BTreeMap;

use bevy::{
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        theme::{ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    ui_widgets::Activate,
};
use smol_str::SmolStr;
use snd_editor::edit::commands::EditorCommandsExt;
use snd_file::GraphNodeId;
use snd_graph::{
    GraphTypeSystem, NodeGraphId, NodeSpec, NodeStyle, OwnedGraphRegions, OwnedRegionBoundary,
    PortDescriptor, PortRole, Ports, ReflectNodeSpec, ReflectOwnedGraphRegions,
    ReflectOwnedRegionBoundary, ReflectSubgraphBoundary, ReflectSubgraphSpec, SubgraphBoundary,
    SubgraphBoundaryDirection, SubgraphSpec,
};

use crate::{PortType, ReflectWeslEmit, ShaderTypeSystem, Type};

fn input(ty: Type) -> PortDescriptor { PortDescriptor::input(PortType::exact(ty)) }
fn output(ty: Type) -> PortDescriptor { PortDescriptor::output(PortType::exact(ty)) }
fn flow_input() -> PortDescriptor { input(Type::Flow).with_role(PortRole::Execution) }
fn flow_output() -> PortDescriptor { output(Type::Flow).with_role(PortRole::Execution) }
fn shader_tags(stage: Option<&str>) -> Vec<SmolStr> {
    stage
        .into_iter()
        .map(|stage| format!("stage:{stage}").into())
        .collect()
}

macro_rules! shader_node {
    ($name:ident, $category:literal, $stage:expr, $ports:expr) => {
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
        #[reflect(Default, NodeSpec, WeslEmit)]
        pub struct $name;
        impl NodeSpec for $name {
            fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

            fn tags(&self) -> Vec<SmolStr> { shader_tags($stage) }

            fn category(&self) -> Option<SmolStr> { Some($category.into()) }

            fn ports(&self) -> Ports { $ports }
        }
    };
}

shader_node!(
    VertexPosition,
    "Stage/Vertex/Input",
    Some("vertex"),
    [("position".into(), output(Type::Vec3F32))].into()
);
shader_node!(
    VertexNormal,
    "Stage/Vertex/Input",
    Some("vertex"),
    [("normal".into(), output(Type::Vec3F32))].into()
);
shader_node!(
    VertexUv,
    "Stage/Vertex/Input",
    Some("vertex"),
    [("uv".into(), output(Type::Vec2F32))].into()
);
shader_node!(
    VertexColor,
    "Stage/Vertex/Input",
    Some("vertex"),
    [("color".into(), output(Type::Vec4F32))].into()
);
shader_node!(
    VertexTangent,
    "Stage/Vertex/Input",
    Some("vertex"),
    [("tangent".into(), output(Type::Vec4F32))].into()
);
shader_node!(
    ScreenUv,
    "Stage/Fragment/Input",
    Some("fragment"),
    [("uv".into(), output(Type::Vec2F32))].into()
);
shader_node!(
    ThreadId,
    "Stage/Compute/Input",
    Some("compute"),
    [("id".into(), output(Type::Vec3U32))].into()
);
shader_node!(
    LocalThreadId,
    "Stage/Compute/Input",
    Some("compute"),
    [("id".into(), output(Type::Vec3U32))].into()
);
shader_node!(
    WorkgroupId,
    "Stage/Compute/Input",
    Some("compute"),
    [("id".into(), output(Type::Vec3U32))].into()
);
shader_node!(
    DispatchSize,
    "Stage/Compute/Input",
    Some("compute"),
    [("size".into(), output(Type::Vec3U32))].into()
);
shader_node!(
    Time,
    "Input",
    None,
    [("seconds".into(), output(Type::F32))].into()
);
shader_node!(
    CameraPosition,
    "Input",
    None,
    [("position".into(), output(Type::Vec3F32))].into()
);
shader_node!(
    ModelMatrix,
    "Input",
    None,
    [("matrix".into(), output(Type::Mat4x4F32))].into()
);
shader_node!(
    ViewMatrix,
    "Input",
    None,
    [("matrix".into(), output(Type::Mat4x4F32))].into()
);
shader_node!(
    ProjectionMatrix,
    "Input",
    None,
    [("matrix".into(), output(Type::Mat4x4F32))].into()
);

#[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, WeslEmit)]
pub struct Varying {
    pub name: SmolStr,
    pub ty:   Type,
}
impl Default for Varying {
    fn default() -> Self {
        Self {
            name: "varying".into(),
            ty:   Type::Vec4F32,
        }
    }
}
impl NodeSpec for Varying {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn tags(&self) -> Vec<SmolStr> { shader_tags(Some("fragment")) }

    fn category(&self) -> Option<SmolStr> { Some("Stage/Fragment/Input".into()) }

    fn label(&self) -> SmolStr { self.name.clone() }

    fn ports(&self) -> Ports { [("value".into(), output(self.ty))].into() }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, WeslEmit)]
pub struct VertexOutput {
    pub varyings: BTreeMap<SmolStr, Type>,
}
impl NodeSpec for VertexOutput {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn tags(&self) -> Vec<SmolStr> { shader_tags(Some("vertex")) }

    fn category(&self) -> Option<SmolStr> { Some("Stage/Vertex/Output".into()) }

    fn ports(&self) -> Ports {
        std::iter::once(("position".into(), input(Type::Vec4F32)))
            .chain(
                self.varyings
                    .iter()
                    .map(|(name, ty)| (name.clone(), input(*ty))),
            )
            .collect()
    }
}
shader_node!(
    FragmentOutput,
    "Stage/Fragment/Output",
    Some("fragment"),
    [("color".into(), input(Type::Vec4F32))].into()
);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum MathOperation {
    #[default]
    Add,
    Subtract,
    Multiply,
    Divide,
    Dot,
    Cross,
    Normalize,
    Length,
    Lerp,
    Clamp,
    Saturate,
    Min,
    Max,
    Abs,
    Pow,
    Sqrt,
    Sin,
    Cos,
    Fract,
    Floor,
    Ceil,
    Mod,
    OneMinus,
    Step,
    SmoothStep,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, WeslEmit)]
pub struct Math {
    pub operation: MathOperation,
    pub ty:        Type,
}
impl Default for Math {
    fn default() -> Self {
        Self {
            operation: default(),
            ty:        Type::F32,
        }
    }
}
impl NodeSpec for Math {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Math".into()) }

    fn ports(&self) -> Ports {
        let names: &[&str] = match self.operation {
            MathOperation::Normalize
            | MathOperation::Length
            | MathOperation::Saturate
            | MathOperation::Abs
            | MathOperation::Sqrt
            | MathOperation::Sin
            | MathOperation::Cos
            | MathOperation::Fract
            | MathOperation::Floor
            | MathOperation::Ceil
            | MathOperation::OneMinus => &["value"],
            MathOperation::Lerp | MathOperation::Clamp | MathOperation::SmoothStep => {
                &["a", "b", "factor"]
            },
            _ => &["a", "b"],
        };
        names
            .iter()
            .map(|name| ((*name).into(), input(self.ty)))
            .chain(std::iter::once((
                "result".into(),
                output(
                    if matches!(self.operation, MathOperation::Dot | MathOperation::Length) {
                        Type::F32
                    } else {
                        self.ty
                    },
                ),
            )))
            .collect()
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum CompareOperation {
    #[default]
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, WeslEmit)]
pub struct Compare {
    pub operation: CompareOperation,
    pub ty:        Type,
}
impl Default for Compare {
    fn default() -> Self {
        Self {
            operation: default(),
            ty:        Type::F32,
        }
    }
}
impl NodeSpec for Compare {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Math/Compare".into()) }

    fn ports(&self) -> Ports {
        [
            ("a".into(), input(self.ty)),
            ("b".into(), input(self.ty)),
            ("result".into(), output(Type::Bool)),
        ]
        .into()
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum VectorOperation {
    #[default]
    Split,
    Combine,
    Swizzle,
}
#[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, WeslEmit)]
pub struct Vector {
    pub operation: VectorOperation,
    pub ty:        Type,
    pub swizzle:   SmolStr,
}
impl Default for Vector {
    fn default() -> Self {
        Self {
            operation: default(),
            ty:        Type::Vec3F32,
            swizzle:   "xyz".into(),
        }
    }
}
impl NodeSpec for Vector {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Vector".into()) }

    fn ports(&self) -> Ports {
        match self.operation {
            VectorOperation::Split => [
                ("vector".into(), input(self.ty)),
                ("x".into(), output(Type::F32)),
                ("y".into(), output(Type::F32)),
                ("z".into(), output(Type::F32)),
                ("w".into(), output(Type::F32)),
            ]
            .into(),
            VectorOperation::Combine => [
                ("x".into(), input(Type::F32)),
                ("y".into(), input(Type::F32)),
                ("z".into(), input(Type::F32)),
                ("w".into(), input(Type::F32)),
                ("vector".into(), output(self.ty)),
            ]
            .into(),
            VectorOperation::Swizzle => [
                ("vector".into(), input(self.ty)),
                ("result".into(), output(self.ty)),
            ]
            .into(),
        }
    }
}

shader_node!(
    SampleTexture2d,
    "Texture",
    None,
    [
        ("texture".into(), input(Type::Texture2d)),
        ("sampler".into(), input(Type::Sampler)),
        ("uv".into(), input(Type::Vec2F32)),
        ("color".into(), output(Type::Vec4F32))
    ]
    .into()
);
#[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, WeslEmit)]
pub struct Texture2dBinding {
    pub name:    SmolStr,
    pub group:   u32,
    pub binding: u32,
}
impl Default for Texture2dBinding {
    fn default() -> Self {
        Self {
            name:    "texture".into(),
            group:   0,
            binding: 0,
        }
    }
}
impl NodeSpec for Texture2dBinding {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Texture/Binding".into()) }

    fn ports(&self) -> Ports { [("texture".into(), output(Type::Texture2d))].into() }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, WeslEmit)]
pub struct SamplerBinding {
    pub name:       SmolStr,
    pub group:      u32,
    pub binding:    u32,
    pub comparison: bool,
}
impl Default for SamplerBinding {
    fn default() -> Self {
        Self {
            name:       "sampler".into(),
            group:      0,
            binding:    1,
            comparison: false,
        }
    }
}
impl NodeSpec for SamplerBinding {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Texture/Binding".into()) }

    fn ports(&self) -> Ports {
        [(
            "sampler".into(),
            output(if self.comparison {
                Type::ComparisonSampler
            } else {
                Type::Sampler
            }),
        )]
        .into()
    }
}
shader_node!(
    TextureSize,
    "Texture",
    None,
    [
        ("texture".into(), input(Type::Texture2d)),
        ("size".into(), output(Type::Vec2U32))
    ]
    .into()
);
shader_node!(
    NormalMap,
    "Texture",
    None,
    [
        ("color".into(), input(Type::Vec4F32)),
        ("normal".into(), output(Type::Vec3F32))
    ]
    .into()
);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum ShadingOperation {
    #[default]
    Fresnel,
    Remap,
    PerlinNoise,
    SimplexNoise,
    VoronoiNoise,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, WeslEmit)]
pub struct Shading {
    pub operation: ShadingOperation,
}
impl NodeSpec for Shading {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Shading".into()) }

    fn ports(&self) -> Ports {
        match self.operation {
            ShadingOperation::Fresnel => [
                ("normal".into(), input(Type::Vec3F32)),
                ("view".into(), input(Type::Vec3F32)),
                ("power".into(), input(Type::F32)),
                ("value".into(), output(Type::F32)),
            ]
            .into(),
            ShadingOperation::Remap => [
                ("value".into(), input(Type::F32)),
                ("input_min".into(), input(Type::F32)),
                ("input_max".into(), input(Type::F32)),
                ("output_min".into(), input(Type::F32)),
                ("output_max".into(), input(Type::F32)),
                ("result".into(), output(Type::F32)),
            ]
            .into(),
            _ => [
                ("position".into(), input(Type::Vec3F32)),
                ("scale".into(), input(Type::F32)),
                ("value".into(), output(Type::F32)),
            ]
            .into(),
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum ColorSpaceOperation {
    #[default]
    GammaToLinear,
    LinearToGamma,
    RgbToHsv,
    HsvToRgb,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, WeslEmit)]
pub struct ColorSpace {
    pub operation: ColorSpaceOperation,
}
impl NodeSpec for ColorSpace {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Color".into()) }

    fn ports(&self) -> Ports {
        [
            ("color".into(), input(Type::Vec3F32)),
            ("result".into(), output(Type::Vec3F32)),
        ]
        .into()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, OwnedGraphRegions, WeslEmit)]
pub struct If {
    pub ty:             Type,
    pub side_effecting: bool,
    pub then_graph_id:  Option<GraphNodeId>,
    pub else_graph_id:  Option<GraphNodeId>,
}
impl Default for If {
    fn default() -> Self {
        Self {
            ty:             Type::F32,
            side_effecting: false,
            then_graph_id:  None,
            else_graph_id:  None,
        }
    }
}
impl OwnedGraphRegions for If {
    fn as_node_spec(&self) -> &dyn NodeSpec { self }

    fn regions(&self) -> BTreeMap<SmolStr, Option<GraphNodeId>> {
        [
            ("then".into(), self.then_graph_id),
            ("else".into(), self.else_graph_id),
        ]
        .into()
    }

    fn set_region_graph_id(&mut self, region: &str, graph_id: GraphNodeId) -> bool {
        match region {
            "then" => self.then_graph_id = Some(graph_id),
            "else" => self.else_graph_id = Some(graph_id),
            _ => return false,
        }
        true
    }
}
impl NodeSpec for If {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Control".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            footer: if self.side_effecting {
                Box::new(if_region_footer())
            } else {
                Box::new(bsn_list![])
            },
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports {
        if self.side_effecting {
            [
                ("in".into(), flow_input()),
                ("condition".into(), input(Type::Bool)),
                ("out".into(), flow_output()),
            ]
            .into()
        } else {
            [
                ("condition".into(), input(Type::Bool)),
                ("then".into(), input(self.ty)),
                ("else".into(), input(self.ty)),
                ("value".into(), output(self.ty)),
            ]
            .into()
        }
    }
}

fn if_region_footer() -> impl SceneList {
    bsn_list![
        (
            @FeathersButton {
                @caption: bsn! { Text("Then \u{2197}") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                @variant: ButtonVariant::Primary,
            }
            on(open_then_region)
        ),
        (
            @FeathersButton {
                @caption: bsn! { Text("Else \u{2197}") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                @variant: ButtonVariant::Primary,
            }
            on(open_else_region)
        )
    ]
}

fn open_then_region(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    cards: Query<(), With<NodeGraphId>>,
    mut commands: Commands,
) {
    open_if_region(activate.entity, "then", &parents, &cards, &mut commands);
}

fn open_else_region(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    cards: Query<(), With<NodeGraphId>>,
    mut commands: Commands,
) {
    open_if_region(activate.entity, "else", &parents, &cards, &mut commands);
}

fn open_if_region(
    button: Entity,
    region: &'static str,
    parents: &Query<&ChildOf>,
    cards: &Query<(), With<NodeGraphId>>,
    commands: &mut Commands,
) {
    let Some(card) = std::iter::once(button)
        .chain(parents.iter_ancestors(button))
        .find(|&entity| cards.contains(entity))
    else {
        return;
    };
    commands.enter_owned_region(card, region);
}
#[derive(Debug, Default, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, OwnedGraphRegions, WeslEmit)]
pub struct Loop {
    pub body_graph_id: Option<GraphNodeId>,
    pub values:        BTreeMap<SmolStr, Type>,
}
impl OwnedGraphRegions for Loop {
    fn as_node_spec(&self) -> &dyn NodeSpec { self }

    fn regions(&self) -> BTreeMap<SmolStr, Option<GraphNodeId>> {
        [("body".into(), self.body_graph_id)].into()
    }

    fn set_region_graph_id(&mut self, region: &str, graph_id: GraphNodeId) -> bool {
        if region != "body" {
            return false;
        }
        self.body_graph_id = Some(graph_id);
        true
    }

    fn region_interface(&self, region: &str) -> Option<BTreeMap<SmolStr, SmolStr>> {
        (region == "body").then(|| {
            self.values
                .iter()
                .map(|(name, ty)| (name.clone(), ty.to_string().into()))
                .collect()
        })
    }
}
impl NodeSpec for Loop {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Control".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            footer: Box::new(loop_region_footer()),
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports {
        [
            ("in".into(), flow_input()),
            ("count".into(), input(Type::U32)),
        ]
        .into_iter()
        .chain(
            self.values
                .iter()
                .map(|(name, ty)| (format!("in.{name}").into(), input(*ty))),
        )
        .chain(
            self.values
                .iter()
                .map(|(name, ty)| (format!("out.{name}").into(), output(*ty))),
        )
        .chain(std::iter::once(("out".into(), flow_output())))
        .collect()
    }
}

fn loop_region_footer() -> impl SceneList {
    bsn_list![
        (
            @FeathersButton {
                @caption: bsn! { Text("Body \u{2197}") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                @variant: ButtonVariant::Primary,
            }
            on(open_loop_body)
        )
    ]
}

fn open_loop_body(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    cards: Query<(), With<NodeGraphId>>,
    mut commands: Commands,
) {
    let Some(card) = std::iter::once(activate.entity)
        .chain(parents.iter_ancestors(activate.entity))
        .find(|&entity| cards.contains(entity))
    else {
        return;
    };
    commands.enter_owned_region(card, "body");
}

macro_rules! loop_boundary {
    ($name:ident, $ports:expr) => {
        #[derive(Debug, Default, Clone, PartialEq, Eq, Hash, Reflect)]
        #[reflect(Default, NodeSpec, OwnedRegionBoundary, WeslEmit)]
        pub struct $name {
            pub values: BTreeMap<SmolStr, Type>,
        }
        impl NodeSpec for $name {
            fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

            fn category(&self) -> Option<SmolStr> { Some("Control/Loop Body".into()) }

            fn ports(&self) -> Ports { ($ports)(self) }
        }
        impl OwnedRegionBoundary for $name {
            fn as_node_spec(&self) -> &dyn NodeSpec { self }

            fn region(&self) -> &str { "body" }

            fn set_interface(&mut self, interface: BTreeMap<SmolStr, SmolStr>) {
                self.values = interface
                    .into_iter()
                    .filter_map(|(name, ty)| ty.parse().ok().map(|ty| (name, ty)))
                    .collect();
            }
        }
    };
}
loop_boundary!(LoopInput, |node: &LoopInput| {
    std::iter::once(("index".into(), output(Type::U32)))
        .chain(
            node.values
                .iter()
                .map(|(name, ty)| (name.clone(), output(*ty))),
        )
        .collect()
});
loop_boundary!(LoopOutput, |node: &LoopOutput| {
    node.values
        .iter()
        .map(|(name, ty)| (name.clone(), input(*ty)))
        .collect()
});

#[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, WeslEmit)]
pub struct RawWesl {
    pub expression:  String,
    pub inputs:      BTreeMap<SmolStr, Type>,
    pub output_type: Type,
}
impl Default for RawWesl {
    fn default() -> Self {
        Self {
            expression:  String::new(),
            inputs:      default(),
            output_type: Type::F32,
        }
    }
}
impl NodeSpec for RawWesl {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Control/Low Level".into()) }

    fn ports(&self) -> Ports {
        self.inputs
            .iter()
            .map(|(name, ty)| (name.clone(), input(*ty)))
            .chain(std::iter::once(("value".into(), output(self.output_type))))
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, WeslEmit)]
pub struct BufferRead {
    pub name:         SmolStr,
    pub group:        u32,
    pub binding:      u32,
    pub element_type: Type,
}
impl Default for BufferRead {
    fn default() -> Self {
        Self {
            name:         "buffer".into(),
            group:        0,
            binding:      0,
            element_type: Type::F32,
        }
    }
}
impl NodeSpec for BufferRead {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn tags(&self) -> Vec<SmolStr> { shader_tags(Some("compute")) }

    fn category(&self) -> Option<SmolStr> { Some("Stage/Compute/IO".into()) }

    fn ports(&self) -> Ports {
        [
            ("index".into(), input(Type::U32)),
            ("value".into(), output(self.element_type)),
        ]
        .into()
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, WeslEmit)]
pub struct BufferWrite {
    pub name:         SmolStr,
    pub group:        u32,
    pub binding:      u32,
    pub element_type: Type,
}
impl Default for BufferWrite {
    fn default() -> Self {
        Self {
            name:         "buffer".into(),
            group:        0,
            binding:      0,
            element_type: Type::F32,
        }
    }
}
impl NodeSpec for BufferWrite {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn tags(&self) -> Vec<SmolStr> { shader_tags(Some("compute")) }

    fn category(&self) -> Option<SmolStr> { Some("Stage/Compute/IO".into()) }

    fn ports(&self) -> Ports {
        [
            ("in".into(), flow_input()),
            ("index".into(), input(Type::U32)),
            ("value".into(), input(self.element_type)),
            ("out".into(), flow_output()),
        ]
        .into()
    }
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum StorageTextureFormat {
    R32Float,
    R32Sint,
    R32Uint,
    Rgba8Unorm,
    Rgba8Snorm,
    Rgba8Uint,
    Rgba8Sint,
    #[default]
    Rgba16Float,
    Rgba32Float,
    Rgba32Sint,
    Rgba32Uint,
}
fn storage_coordinate_type(texture: Type) -> Type {
    match texture {
        Type::StorageTexture1d => Type::U32,
        Type::StorageTexture3d => Type::Vec3U32,
        _ => Type::Vec2U32,
    }
}
fn storage_value_type(format: StorageTextureFormat) -> Type {
    match format {
        StorageTextureFormat::R32Sint
        | StorageTextureFormat::Rgba8Sint
        | StorageTextureFormat::Rgba32Sint => Type::Vec4I32,
        StorageTextureFormat::R32Uint
        | StorageTextureFormat::Rgba8Uint
        | StorageTextureFormat::Rgba32Uint => Type::Vec4U32,
        _ => Type::Vec4F32,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, WeslEmit)]
pub struct TextureRead {
    pub name:         SmolStr,
    pub group:        u32,
    pub binding:      u32,
    pub texture_type: Type,
    pub format:       StorageTextureFormat,
}
impl Default for TextureRead {
    fn default() -> Self {
        Self {
            name:         "texture".into(),
            group:        0,
            binding:      0,
            texture_type: Type::StorageTexture2d,
            format:       default(),
        }
    }
}
impl NodeSpec for TextureRead {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn tags(&self) -> Vec<SmolStr> { shader_tags(Some("compute")) }

    fn category(&self) -> Option<SmolStr> { Some("Stage/Compute/IO".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "coordinate".into(),
                input(storage_coordinate_type(self.texture_type)),
            ),
            ("value".into(), output(storage_value_type(self.format))),
        ]
        .into()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, WeslEmit)]
pub struct TextureWrite {
    pub name:         SmolStr,
    pub group:        u32,
    pub binding:      u32,
    pub texture_type: Type,
    pub format:       StorageTextureFormat,
}
impl Default for TextureWrite {
    fn default() -> Self {
        Self {
            name:         "texture".into(),
            group:        0,
            binding:      0,
            texture_type: Type::StorageTexture2d,
            format:       default(),
        }
    }
}
impl NodeSpec for TextureWrite {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn tags(&self) -> Vec<SmolStr> { shader_tags(Some("compute")) }

    fn category(&self) -> Option<SmolStr> { Some("Stage/Compute/IO".into()) }

    fn ports(&self) -> Ports {
        [
            ("in".into(), flow_input()),
            (
                "coordinate".into(),
                input(storage_coordinate_type(self.texture_type)),
            ),
            ("value".into(), input(storage_value_type(self.format))),
            ("out".into(), flow_output()),
        ]
        .into()
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, SubgraphSpec, WeslEmit)]
pub struct ShaderSubgraph {
    pub graph_id: Option<GraphNodeId>,
    pub name:     SmolStr,
    pub inputs:   BTreeMap<SmolStr, Type>,
    pub outputs:  BTreeMap<SmolStr, Type>,
}
impl SubgraphSpec for ShaderSubgraph {
    fn as_node_spec(&self) -> &dyn NodeSpec { self }

    fn graph_id(&self) -> Option<GraphNodeId> { self.graph_id }

    fn set_graph_id(&mut self, graph_id: GraphNodeId) { self.graph_id = Some(graph_id); }

    fn interface(&self) -> (BTreeMap<SmolStr, SmolStr>, BTreeMap<SmolStr, SmolStr>) {
        let erase = |ports: &BTreeMap<SmolStr, Type>| {
            ports
                .iter()
                .map(|(name, ty)| (name.clone(), ty.to_string().into()))
                .collect()
        };
        (erase(&self.inputs), erase(&self.outputs))
    }

    fn set_interface(
        &mut self,
        inputs: BTreeMap<SmolStr, SmolStr>,
        outputs: BTreeMap<SmolStr, SmolStr>,
    ) {
        let restore = |ports: BTreeMap<SmolStr, SmolStr>| {
            ports
                .into_iter()
                .filter_map(|(name, ty)| ty.parse().ok().map(|ty| (name, ty)))
                .collect()
        };
        self.inputs = restore(inputs);
        self.outputs = restore(outputs);
    }
}
impl NodeSpec for ShaderSubgraph {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Subgraph".into()) }

    fn label(&self) -> SmolStr {
        if self.name.is_empty() {
            "Subgraph".into()
        } else {
            self.name.clone()
        }
    }

    fn ports(&self) -> Ports {
        self.inputs
            .iter()
            .map(|(n, t)| (n.clone(), input(*t)))
            .chain(self.outputs.iter().map(|(n, t)| (n.clone(), output(*t))))
            .collect()
    }
}

macro_rules! subgraph_boundary {
    ($name:ident, $direction:ident, $port:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
        #[reflect(Default, NodeSpec, SubgraphBoundary, WeslEmit)]
        pub struct $name {
            pub name: SmolStr,
            pub ty:   Type,
        }
        impl Default for $name {
            fn default() -> Self {
                Self {
                    name: "value".into(),
                    ty:   Type::F32,
                }
            }
        }
        impl NodeSpec for $name {
            fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

            fn category(&self) -> Option<SmolStr> { Some("Subgraph".into()) }

            fn label(&self) -> SmolStr { self.name.clone() }

            fn ports(&self) -> Ports { [(self.name.clone(), $port(self.ty))].into() }
        }
        impl SubgraphBoundary for $name {
            fn boundary_name(&self) -> &SmolStr { &self.name }

            fn boundary_type(&self) -> SmolStr { self.ty.to_string().into() }

            fn boundary_direction(&self) -> SubgraphBoundaryDirection {
                SubgraphBoundaryDirection::$direction
            }
        }
    };
}
subgraph_boundary!(SubgraphInput, Input, output);
subgraph_boundary!(SubgraphOutput, Output, input);
#[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, WeslEmit)]
pub struct VariableInput {
    pub name: SmolStr,
    pub ty:   Type,
}
impl Default for VariableInput {
    fn default() -> Self {
        Self {
            name: "variable".into(),
            ty:   Type::F32,
        }
    }
}
impl NodeSpec for VariableInput {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Variables".into()) }

    fn ports(&self) -> Ports { [("value".into(), output(self.ty))].into() }
}
#[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, WeslEmit)]
pub struct VariableOutput {
    pub name: SmolStr,
    pub ty:   Type,
}
impl Default for VariableOutput {
    fn default() -> Self {
        Self {
            name: "variable".into(),
            ty:   Type::F32,
        }
    }
}
impl NodeSpec for VariableOutput {
    fn graph_type(&self) -> &str { ShaderTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Variables".into()) }

    fn ports(&self) -> Ports { [("value".into(), input(self.ty))].into() }
}

pub struct ShaderNodesPlugin;
impl Plugin for ShaderNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<VertexPosition>()
            .register_type::<VertexNormal>()
            .register_type::<VertexUv>()
            .register_type::<VertexColor>()
            .register_type::<VertexTangent>()
            .register_type::<ScreenUv>()
            .register_type::<ThreadId>()
            .register_type::<LocalThreadId>()
            .register_type::<WorkgroupId>()
            .register_type::<DispatchSize>()
            .register_type::<Time>()
            .register_type::<CameraPosition>()
            .register_type::<ModelMatrix>()
            .register_type::<ViewMatrix>()
            .register_type::<ProjectionMatrix>()
            .register_type::<Varying>()
            .register_type::<VertexOutput>()
            .register_type::<FragmentOutput>()
            .register_type::<MathOperation>()
            .register_type::<Math>()
            .register_type::<CompareOperation>()
            .register_type::<Compare>()
            .register_type::<VectorOperation>()
            .register_type::<Vector>()
            .register_type::<SampleTexture2d>()
            .register_type::<Texture2dBinding>()
            .register_type::<SamplerBinding>()
            .register_type::<TextureSize>()
            .register_type::<NormalMap>()
            .register_type::<ShadingOperation>()
            .register_type::<Shading>()
            .register_type::<ColorSpaceOperation>()
            .register_type::<ColorSpace>()
            .register_type::<If>()
            .register_type::<Loop>()
            .register_type::<LoopInput>()
            .register_type::<LoopOutput>()
            .register_type::<RawWesl>()
            .register_type::<BufferRead>()
            .register_type::<BufferWrite>()
            .register_type::<StorageTextureFormat>()
            .register_type::<TextureRead>()
            .register_type::<TextureWrite>()
            .register_type::<ShaderSubgraph>()
            .register_type::<SubgraphInput>()
            .register_type::<SubgraphOutput>()
            .register_type::<VariableInput>()
            .register_type::<VariableOutput>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_writes_are_ordered_by_shader_flow_ports() {
        let ports = BufferWrite::default().ports();
        assert_eq!(ports["in"].role, PortRole::Execution);
        assert_eq!(ports["out"].role, PortRole::Execution);
        assert_eq!(ports["value"].role, PortRole::Value);
    }

    #[test]
    fn stage_specific_nodes_publish_picker_tags() {
        assert_eq!(VertexPosition.tags(), shader_tags(Some("vertex")));
        assert_eq!(ThreadId.tags(), shader_tags(Some("compute")));
        assert!(Time.tags().is_empty());
    }

    #[test]
    fn dynamic_interfaces_keep_declared_types() {
        let output = VertexOutput {
            varyings: [("normal".into(), Type::Vec3F32)].into(),
        };
        let ports = output.ports();
        assert_eq!(ports.len(), 2);
        assert_eq!(ports["normal"].ty.label(), "vec3<f32>");
    }

    #[test]
    fn side_effecting_if_owns_distinct_branch_graphs() {
        let mut node = If {
            side_effecting: true,
            ..Default::default()
        };
        let then_graph = GraphNodeId::new_v4();
        let else_graph = GraphNodeId::new_v4();
        assert!(node.set_region_graph_id("then", then_graph));
        assert!(node.set_region_graph_id("else", else_graph));
        assert!(!node.set_region_graph_id("unknown", GraphNodeId::new_v4()));
        assert_eq!(
            node.regions(),
            [
                ("then".into(), Some(then_graph)),
                ("else".into(), Some(else_graph)),
            ]
            .into()
        );
        assert_eq!(node.ports()["in"].role, PortRole::Execution);
        assert_eq!(node.ports()["out"].role, PortRole::Execution);
        assert!(!node.ports().contains_key("then"));
        assert!(!node.ports().contains_key("else"));
    }

    #[test]
    fn pure_if_keeps_value_selection_ports() {
        let node = If::default();
        let ports = node.ports();
        assert_eq!(ports["then"].direction, snd_graph::PortDirection::Input);
        assert_eq!(ports["else"].direction, snd_graph::PortDirection::Input);
        assert_eq!(ports["value"].direction, snd_graph::PortDirection::Output);
    }

    #[test]
    fn loop_owns_body_and_publishes_carried_values() {
        let body = GraphNodeId::new_v4();
        let mut node = Loop {
            values: [("accumulator".into(), Type::Vec3F32)].into(),
            ..Default::default()
        };
        assert!(node.set_region_graph_id("body", body));
        assert!(!node.set_region_graph_id("unknown", GraphNodeId::new_v4()));
        assert_eq!(node.regions(), [("body".into(), Some(body))].into());

        let ports = node.ports();
        assert_eq!(ports["in"].role, PortRole::Execution);
        assert_eq!(ports["out"].role, PortRole::Execution);
        assert!(!ports.contains_key("done"));
        assert_eq!(ports["count"].direction, snd_graph::PortDirection::Input);
        assert_eq!(
            ports["in.accumulator"].direction,
            snd_graph::PortDirection::Input
        );
        assert_eq!(
            ports["out.accumulator"].direction,
            snd_graph::PortDirection::Output
        );
        assert_eq!(ports["in.accumulator"].ty.label(), "vec3<f32>");
    }

    #[test]
    fn loop_boundaries_mirror_the_carried_value_interface() {
        let interface: BTreeMap<SmolStr, SmolStr> =
            [("accumulator".into(), "vec3<f32>".into())].into();
        let mut input = LoopInput::default();
        let mut output = LoopOutput::default();
        input.set_interface(interface.clone());
        output.set_interface(interface);

        let input_ports = input.ports();
        assert_eq!(input_ports["index"].ty.label(), "u32");
        assert_eq!(
            input_ports["accumulator"].direction,
            snd_graph::PortDirection::Output
        );
        assert_eq!(
            output.ports()["accumulator"].direction,
            snd_graph::PortDirection::Input
        );
    }
}
