use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use snd_exec::{CompileContext, CompileError, GraphCompiler};
use snd_file::RawValue;

use crate::{Stage, Type};

pub const STAGE_ARTIFACT_TYPE: &str = "snd_shader::ShaderStageArtifact";

#[derive(Debug, Clone, PartialEq, Eq, Reflect, Serialize, Deserialize)]
pub struct ShaderDiagnostic {
    pub node:    Option<uuid::Uuid>,
    pub message: String,
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Reflect,
    Serialize,
    Deserialize
)]
pub enum BindingAccess {
    Read,
    Write,
    ReadWrite,
}

#[derive(Debug, Clone, PartialEq, Eq, Reflect, Serialize, Deserialize)]
pub struct ShaderBinding {
    pub name:        SmolStr,
    pub group:       u32,
    pub binding:     u32,
    pub ty:          Type,
    pub access:      BindingAccess,
    /// Complete WGSL/WESL resource declaration emitted by the stage linker.
    pub declaration: String,
}

/// Cacheable output of one Shader graph. It is deliberately not a usable shader until linked.
#[derive(Debug, Clone, PartialEq, Eq, Reflect, Serialize, Deserialize)]
pub struct ShaderStageArtifact {
    pub stage:          Stage,
    pub source:         String,
    pub inputs:         BTreeMap<SmolStr, Type>,
    pub outputs:        BTreeMap<SmolStr, Type>,
    pub bindings:       Vec<ShaderBinding>,
    pub workgroup_size: [u32; 3],
}

impl ShaderStageArtifact {
    pub fn to_raw_value(&self) -> Result<RawValue, CompileError> {
        ron::ser::to_string(self)
            .map(|source| RawValue {
                type_path: STAGE_ARTIFACT_TYPE.into(),
                bytes:     source.into_bytes(),
            })
            .map_err(|error| CompileError::Failed {
                message: error.to_string(),
            })
    }

    pub fn from_raw_value(value: &RawValue) -> Result<Self, String> {
        if value.type_path != STAGE_ARTIFACT_TYPE {
            return Err(format!(
                "expected {STAGE_ARTIFACT_TYPE}, found {}",
                value.type_path
            ));
        }
        ron::de::from_bytes(&value.bytes).map_err(|error| error.to_string())
    }
}

/// Links two render stages after validating every fragment varying, or finalizes one compute stage.
pub fn link_shader_program(
    vertex: Option<&ShaderStageArtifact>,
    fragment: Option<&ShaderStageArtifact>,
    compute: Option<&ShaderStageArtifact>,
) -> Result<String, Vec<ShaderDiagnostic>> {
    let mut errors = Vec::new();
    if compute.is_some() && (vertex.is_some() || fragment.is_some()) {
        errors.push(diagnostic(
            "compute is mutually exclusive with vertex/fragment",
        ));
    }
    if let Some(compute) = compute {
        if compute.stage != Stage::Compute {
            errors.push(diagnostic("compute input is not a Compute artifact"));
        }
        return errors.is_empty().then(|| format!(
            "{}\n{}\n@compute @workgroup_size({}, {}, {})\nfn compute_main(\n    @builtin(global_invocation_id) global_invocation_id: vec3<u32>,\n    @builtin(local_invocation_id) local_invocation_id: vec3<u32>,\n    @builtin(workgroup_id) workgroup_id: vec3<u32>,\n) {{\n{}\n}}\n",
            shared_declarations(), binding_declarations(compute), compute.workgroup_size[0], compute.workgroup_size[1], compute.workgroup_size[2], indent(&compute.source)
        )).ok_or(errors);
    }
    let (Some(vertex), Some(fragment)) = (vertex, fragment) else {
        return Err(vec![diagnostic(
            "render programs require both vertex and fragment artifacts",
        )]);
    };
    if vertex.stage != Stage::Vertex {
        errors.push(diagnostic("vertex input is not a Vertex artifact"));
    }
    if fragment.stage != Stage::Fragment {
        errors.push(diagnostic("fragment input is not a Fragment artifact"));
    }
    for (name, ty) in &fragment.inputs {
        match vertex.outputs.get(name) {
            Some(output) if output == ty => {},
            Some(output) => errors.push(diagnostic(format!(
                "varying '{name}' expects {ty}, vertex provides {output}"
            ))),
            None => errors.push(diagnostic(format!(
                "fragment varying '{name}' has no vertex output"
            ))),
        }
    }
    let mut program_bindings: BTreeMap<(u32, u32), String> = BTreeMap::new();
    for binding in vertex.bindings.iter().chain(&fragment.bindings) {
        let key = (binding.group, binding.binding);
        if let Some(existing) = program_bindings.get(&key) {
            if existing != &binding.declaration {
                errors.push(diagnostic(format!(
                    "resource binding @group({}) @binding({}) differs between stages",
                    key.0, key.1
                )));
            }
        } else {
            program_bindings.insert(key, binding.declaration.clone());
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let varying_fields = vertex
        .outputs
        .iter()
        .enumerate()
        .map(|(location, (name, ty))| format!("    @location({location}) {name}: {ty},"))
        .collect::<Vec<_>>()
        .join("\n");
    let fragment_fields = fragment
        .inputs
        .iter()
        .enumerate()
        .map(|(location, (name, ty))| format!("    @location({location}) {name}: {ty},"))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(format!(
        "{}\n{}\nstruct SandtableVertexInput {{\n    @location(0) position: vec3<f32>,\n    @location(1) normal: vec3<f32>,\n    @location(2) uv: vec2<f32>,\n    @location(3) color: vec4<f32>,\n    @location(4) tangent: vec4<f32>,\n}}\nstruct SandtableVertexOutput {{\n    @builtin(position) position: vec4<f32>,\n{}\n}}\nstruct SandtableFragmentInput {{\n    @builtin(position) screen_position: vec4<f32>,\n{}\n}}\n@vertex\nfn vertex_main(input: SandtableVertexInput) -> SandtableVertexOutput {{\n{}\n}}\n@fragment\nfn fragment_main(input: SandtableFragmentInput) -> @location(0) vec4<f32> {{\n{}\n}}\n",
        shared_declarations(),
        program_bindings
            .into_values()
            .collect::<Vec<_>>()
            .join("\n"),
        varying_fields,
        fragment_fields,
        indent(&vertex.source),
        indent(&fragment.source)
    ))
}

fn diagnostic(message: impl Into<String>) -> ShaderDiagnostic {
    ShaderDiagnostic {
        node:    None,
        message: message.into(),
    }
}

fn shared_declarations() -> &'static str {
    "var<private> sandtable_time: f32;\nvar<private> sandtable_camera_position: vec3<f32>;\nvar<private> sandtable_model: mat4x4<f32>;\nvar<private> sandtable_view: mat4x4<f32>;\nvar<private> sandtable_projection: mat4x4<f32>;\nvar<private> dispatch_size: vec3<u32>;\nfn sandtable_noise(p: vec3<f32>) -> f32 { return fract(sin(dot(p, vec3<f32>(12.9898, 78.233, 37.719))) * 43758.5453); }\nfn sandtable_rgb_to_hsv(c: vec3<f32>) -> vec3<f32> { let k = vec4<f32>(0.0, -0.33333334, 0.6666667, -1.0); let p = mix(vec4<f32>(c.bg, k.wz), vec4<f32>(c.gb, k.xy), step(c.b, c.g)); let q = mix(vec4<f32>(p.xyw, c.r), vec4<f32>(c.r, p.yzx), step(p.x, c.r)); let d = q.x - min(q.w, q.y); return vec3<f32>(abs(q.z + (q.w - q.y) / (6.0 * d + 1e-10)), d / (q.x + 1e-10), q.x); }\nfn sandtable_hsv_to_rgb(c: vec3<f32>) -> vec3<f32> { let p = abs(fract(c.xxx + vec3<f32>(0.0, 0.6666667, 0.33333334)) * 6.0 - 3.0); return c.z * mix(vec3<f32>(1.0), clamp(p - 1.0, vec3<f32>(0.0), vec3<f32>(1.0)), c.y); }"
}

pub fn indent(source: &str) -> String {
    source
        .lines()
        .map(|line| format!("    {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn binding_declarations(artifact: &ShaderStageArtifact) -> String {
    artifact
        .bindings
        .iter()
        .map(|binding| binding.declaration.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Debug, Default, Clone)]
pub struct WeslEmitContext {
    pub node_name: SmolStr,
    pub inputs:    BTreeMap<SmolStr, String>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct WeslEmission {
    pub statements: Vec<String>,
    pub outputs:    BTreeMap<SmolStr, String>,
}

/// Object-safe code-generation contract implemented by every built-in Shader node.
#[reflect_trait]
pub trait WeslEmit: Reflect {
    fn emit(&self, context: &WeslEmitContext) -> Result<WeslEmission, ShaderDiagnostic>;
}

/// Stage compiler shell. Node emission is delegated to the reflected emitter registry.
pub struct ShaderCompiler {
    registry: AppTypeRegistry,
}

impl ShaderCompiler {
    pub fn new(registry: AppTypeRegistry) -> Self { Self { registry } }
}

impl GraphCompiler for ShaderCompiler {
    fn version(&self) -> u32 { 4 }

    fn dependency_fingerprint(&self, context: &CompileContext<'_>) -> Result<u64, CompileError> {
        crate::emit::structured_dependency_fingerprint(context, &self.registry)
    }

    fn compile(&self, context: &mut CompileContext<'_>) -> Result<RawValue, CompileError> {
        crate::emit::compile_stage(context, &self.registry)?.to_raw_value()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn artifact(stage: Stage) -> ShaderStageArtifact {
        ShaderStageArtifact {
            stage,
            source: stage.to_string(),
            inputs: default(),
            outputs: default(),
            bindings: vec![],
            workgroup_size: [1; 3],
        }
    }
    #[test]
    fn linker_rejects_missing_varyings() {
        let vertex = artifact(Stage::Vertex);
        let mut fragment = artifact(Stage::Fragment);
        fragment.inputs.insert("normal".into(), Type::Vec3F32);
        assert!(link_shader_program(Some(&vertex), Some(&fragment), None).is_err());
    }
    #[test]
    fn artifact_roundtrips_through_raw_value() {
        let artifact = artifact(Stage::Compute);
        let raw = artifact.to_raw_value().unwrap();
        assert_eq!(ShaderStageArtifact::from_raw_value(&raw), Ok(artifact));
    }
}
