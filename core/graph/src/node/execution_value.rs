use std::{collections::BTreeMap, path::PathBuf};

use bevy::{
    asset::Handle,
    image::Image,
    math::{IVec2, IVec3, IVec4, Quat, Vec2, Vec3, Vec4},
    reflect::TypePath,
    render::mesh::Mesh,
    shader::Shader,
    transform::components::Transform,
};
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use snd_file::RawValue;
use uuid::Uuid;

use super::ExecutionError;

/// Stable Serde-facing representation for Bevy's [`Transform`], which is reflected but does not
/// itself implement `Serialize`/`Deserialize`. Keeping the persisted type path as `Transform`
/// preserves the existing `RawValue` contract while avoiding a dependency on Bevy's internal
/// representation.
#[derive(Serialize, Deserialize)]
struct SerializedTransform {
    translation: Vec3,
    rotation:    Quat,
    scale:       Vec3,
}

impl From<&Transform> for SerializedTransform {
    fn from(value: &Transform) -> Self {
        Self {
            translation: value.translation,
            rotation:    value.rotation,
            scale:       value.scale,
        }
    }
}

impl From<SerializedTransform> for Transform {
    fn from(value: SerializedTransform) -> Self {
        Self {
            translation: value.translation,
            rotation:    value.rotation,
            scale:       value.scale,
        }
    }
}

/// The closed set of plain, immediately-computable values a `CpuExecute::execute` can read/write
/// -- distinct from `RawValue` (the generic, `AppTypeRegistry`-backed persisted/literal-default
/// representation, `design/graph/Value.md`). `CpuExecute::execute` runs off the main thread with
/// no `World`/`AppTypeRegistry` access, so it can't decode an arbitrary `RawValue` itself -- the
/// scheduler decodes a port's stored `RawValue` default into a `PlainValue` once, at dispatch time
/// (`exec::port_defaults::fill_default_inputs`), before a node ever sees it. Encoding/decoding
/// here matches primitive-type RON bytes directly rather than going through
/// `TypedReflectSerializer`/`Deserializer` -- `bevy_reflect`'s serde support for plain "value"
/// types like these already forwards to the type's own `Serialize`/`Deserialize` impl, so the
/// bytes are identical either way, and this closed set doesn't need `AppTypeRegistry` lookups.
#[derive(Debug, Clone, PartialEq)]
pub enum PlainValue {
    Uint(u32),
    Int(i32),
    Uuid(Uuid),
    Bool(bool),
    String(String),
    Path(PathBuf),
    Float(f32),
    Double(f64),
    Int64(i64),
    Uint64(u64),
    Bytes(Vec<u8>),
    Array(Vec<PlainValue>),
    Vec2(Vec2),
    Vec3(Vec3),
    Vec4(Vec4),
    IVec2(IVec2),
    IVec3(IVec3),
    IVec4(IVec4),
    Quat(Quat),
    Transform(Transform),
    /// A reflected value outside the built-in scalar fast path. System-specific wrappers such as
    /// `DurationValue` remain decodable by the node that owns their semantics.
    Raw(RawValue),
}

impl PlainValue {
    pub fn to_raw_value(&self) -> RawValue {
        let (type_path, bytes) = match self {
            Self::Uint(v) => (u32::type_path(), ron::ser::to_string(v)),
            Self::Int(v) => (i32::type_path(), ron::ser::to_string(v)),
            Self::Uuid(v) => (Uuid::type_path(), ron::ser::to_string(v)),
            Self::Bool(v) => (bool::type_path(), ron::ser::to_string(v)),
            Self::String(v) => (String::type_path(), ron::ser::to_string(v)),
            Self::Path(v) => (PathBuf::type_path(), ron::ser::to_string(v)),
            Self::Float(v) => (f32::type_path(), ron::ser::to_string(v)),
            Self::Double(v) => (f64::type_path(), ron::ser::to_string(v)),
            Self::Int64(v) => (i64::type_path(), ron::ser::to_string(v)),
            Self::Uint64(v) => (u64::type_path(), ron::ser::to_string(v)),
            Self::Bytes(v) => (Vec::<u8>::type_path(), ron::ser::to_string(v)),
            Self::Vec2(v) => (Vec2::type_path(), ron::ser::to_string(v)),
            Self::Vec3(v) => (Vec3::type_path(), ron::ser::to_string(v)),
            Self::Vec4(v) => (Vec4::type_path(), ron::ser::to_string(v)),
            Self::IVec2(v) => (IVec2::type_path(), ron::ser::to_string(v)),
            Self::IVec3(v) => (IVec3::type_path(), ron::ser::to_string(v)),
            Self::IVec4(v) => (IVec4::type_path(), ron::ser::to_string(v)),
            Self::Quat(v) => (Quat::type_path(), ron::ser::to_string(v)),
            Self::Transform(v) => (
                Transform::type_path(),
                ron::ser::to_string(&SerializedTransform::from(v)),
            ),
            Self::Array(values) => {
                return RawValue {
                    type_path: "sandtable::runtime::Array".into(),
                    bytes:     format!("{values:?}").into_bytes(),
                };
            },
            Self::Raw(value) => return value.clone(),
        };
        RawValue {
            type_path: type_path.into(),
            bytes:     bytes.unwrap_or_default().into_bytes(),
        }
    }

    pub fn from_raw_value(value: &RawValue) -> Option<Self> {
        let path = value.type_path.as_ref();
        let bytes = &value.bytes;
        if path == u32::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::Uint)
        } else if path == i32::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::Int)
        } else if path == Uuid::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::Uuid)
        } else if path == bool::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::Bool)
        } else if path == String::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::String)
        } else if path == PathBuf::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::Path)
        } else if path == f32::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::Float)
        } else if path == f64::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::Double)
        } else if path == i64::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::Int64)
        } else if path == u64::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::Uint64)
        } else if path == Vec::<u8>::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::Bytes)
        } else if path == Vec2::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::Vec2)
        } else if path == Vec3::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::Vec3)
        } else if path == Vec4::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::Vec4)
        } else if path == IVec2::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::IVec2)
        } else if path == IVec3::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::IVec3)
        } else if path == IVec4::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::IVec4)
        } else if path == Quat::type_path() {
            ron::de::from_bytes(bytes).ok().map(Self::Quat)
        } else if path == Transform::type_path() {
            ron::de::from_bytes::<SerializedTransform>(bytes)
                .ok()
                .map(Transform::from)
                .map(Self::Transform)
        } else {
            Some(Self::Raw(value.clone()))
        }
    }
}

/// A value flowing over a port at execution time -- distinct from `PlainValue` (the runtime value
/// representation `Cpu` below carries) and from `Type`/`PortDescriptor` (a port's *declared* type,
/// not any particular run's actual value on it).
///
/// `Clone` so the scheduler (`execution::scheduler`) can copy an already-`Done` upstream node's
/// output into however many downstream nodes read that same port, without moving it out of
/// `RunQueue::outputs`. This intentionally has no `PartialEq`: Bevy's unregistered [`Shader`]
/// payload has no meaningful structural equality. Tests should inspect the variant and compare
/// the comparable payload they expect.
#[derive(Debug, Clone)]
pub enum RuntimeValue {
    Cpu(PlainValue),
    /// A fully decoded image that hasn't been uploaded as a real asset yet -- what
    /// `nodes::load_asset::LoadAsset::execute` produces. `CpuExecute::execute` has no `World`/
    /// `Assets<Image>` access (and may run on a background thread), so it can only decode pixels,
    /// not mint a `Handle<Image>`. `exec::images::register_pending_images` replaces this with a
    /// real `RuntimeValue::Image` the same frame a node reaches `Done`, before any downstream
    /// node's `dispatch_ready_nodes` gather can observe it -- nothing should consume `RawImage`
    /// directly.
    RawImage(Image),
    /// A resolved image asset -- a cheap, ref-counted `Handle<Image>` into `Assets<Image>`, so
    /// `RuntimeValue`'s `Clone` (needed for output fan-out to N downstream nodes, same as every
    /// other variant) never has to deep-copy pixel data once an image is uploaded.
    Image(ImageValue),
    /// A shader source that hasn't been uploaded as a real asset yet -- the `Shader` counterpart
    /// of `RawImage`, produced by `nodes::load_asset::LoadAsset::execute` when loading an
    /// `Type::Shader`. `exec::shaders::register_pending_shaders` replaces this with a real
    /// `RuntimeValue::Shader` the same frame a node reaches `Done`, mirroring
    /// `exec::images::register_pending_images` -- nothing should consume `RawShader` directly.
    RawShader(Shader),
    /// A resolved shader asset -- a cheap, ref-counted `Handle<Shader>` into `Assets<Shader>`,
    /// what `nodes::compute_shader::ComputeShader`'s `shader` input port expects.
    Shader(Handle<Shader>),
    /// A fully built mesh that hasn't been uploaded as a real asset yet -- the `Mesh` counterpart
    /// of `RawImage`/`RawShader`, produced by `nodes::shape_constant::ShapeConstant::execute`.
    /// `exec::meshes::register_pending_meshes` replaces this with a real `RuntimeValue::Mesh` the
    /// same frame a node reaches `Done`, mirroring `register_pending_images`/
    /// `register_pending_shaders` -- nothing should consume `RawMesh` directly.
    RawMesh(Mesh),
    /// A resolved mesh asset -- a cheap, ref-counted `Handle<Mesh>` into `Assets<Mesh>`, what a
    /// future GPU mesh-subdivision node's `mesh` input port expects.
    Mesh(MeshValue),
}

#[derive(Debug, PartialEq, Clone)]
pub struct ImageValue(pub Handle<Image>);

#[derive(Debug, PartialEq, Clone)]
pub struct MeshValue(pub Handle<Mesh>);

/// A node's runtime input/output values, keyed by port name -- matches the
/// `BTreeMap<SmolStr, PortDescriptor>` convention `node::Ports` already uses, so a node's declared
/// ports and its runtime values line up 1:1 by name.
pub type PortValues = BTreeMap<SmolStr, RuntimeValue>;

/// Looks up `port` in `inputs`, unwrapped down to the underlying [`PlainValue`] -- every `CpuExecute`
/// impl's first step for each of its declared input ports (see `nodes::math_operation` etc.),
/// centralized here since it's identical across every node type: a missing port is always
/// [`ExecutionError::MissingInput`], never a silent default.
pub fn input<'a>(inputs: &'a PortValues, port: &str) -> Result<&'a PlainValue, ExecutionError> {
    match inputs.get(port) {
        Some(RuntimeValue::Cpu(data)) => Ok(data),
        Some(
            RuntimeValue::RawImage(_)
            | RuntimeValue::Image(_)
            | RuntimeValue::RawShader(_)
            | RuntimeValue::Shader(_)
            | RuntimeValue::RawMesh(_)
            | RuntimeValue::Mesh(_),
        ) => Err(ExecutionError::NodeFailed {
            message: format!("'{port}' is not a plain value"),
        }),
        None => Err(ExecutionError::MissingInput { port: port.into() }),
    }
}

/// The `RuntimeValue::Image` counterpart of [`input`] -- used by `GpuExecute::prepare` impls
/// (`nodes::compute_shader`/`nodes::blur_image`) to pull a resolved `Handle<Image>` off an input
/// port instead of an `PlainValue` value.
pub fn input_image(inputs: &PortValues, port: &str) -> Result<Handle<Image>, ExecutionError> {
    match inputs.get(port) {
        Some(RuntimeValue::Image(ImageValue(handle))) => Ok(handle.clone()),
        Some(_) => Err(ExecutionError::NodeFailed {
            message: format!("'{port}' is not an image"),
        }),
        None => Err(ExecutionError::MissingInput { port: port.into() }),
    }
}

/// The `RuntimeValue::Shader` counterpart of [`input`] -- used by
/// `nodes::compute_shader::ComputeShader::prepare` to pull a resolved `Handle<Shader>` off its
/// `shader` input port.
pub fn input_shader(inputs: &PortValues, port: &str) -> Result<Handle<Shader>, ExecutionError> {
    match inputs.get(port) {
        Some(RuntimeValue::Shader(handle)) => Ok(handle.clone()),
        Some(_) => Err(ExecutionError::NodeFailed {
            message: format!("'{port}' is not a shader"),
        }),
        None => Err(ExecutionError::MissingInput { port: port.into() }),
    }
}

/// The `RuntimeValue::Mesh` counterpart of [`input`] -- used by mesh-consuming nodes (e.g. a
/// future GPU mesh-subdivision node's `GpuExecute::prepare`) to pull a resolved `Handle<Mesh>`
/// off an input port.
pub fn input_mesh(inputs: &PortValues, port: &str) -> Result<Handle<Mesh>, ExecutionError> {
    match inputs.get(port) {
        Some(RuntimeValue::Mesh(MeshValue(handle))) => Ok(handle.clone()),
        Some(_) => Err(ExecutionError::NodeFailed {
            message: format!("'{port}' is not a mesh"),
        }),
        None => Err(ExecutionError::MissingInput { port: port.into() }),
    }
}
