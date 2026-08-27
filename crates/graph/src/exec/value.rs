use std::collections::BTreeMap;

use bevy::{
    asset::Handle,
    image::Image,
    math::primitives::{
        Annulus, Capsule2d, Capsule3d, Circle, CircularSector, CircularSegment, Cone, Cuboid,
        Line2d, Line3d, Sphere,
    },
    render::mesh::Mesh,
    shader::Shader,
};
use smol_str::SmolStr;
use snd_file::SndData;

use super::ExecutionError;

/// A value flowing over a port at execution time -- distinct from `SndData` (the storage/
/// serialization format a node's own properties are persisted as) and from `Type`/`PortDescriptor`
/// (a port's *declared* type, not any particular run's actual value on it).
///
/// `Clone` so the scheduler (`execution::scheduler`) can copy an already-`Done` upstream node's
/// output into however many downstream nodes read that same port, without moving it out of
/// `RunQueue::outputs`.
#[derive(Debug, Clone)]
pub enum RuntimeValue {
    Cpu(SndData),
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
    /// A concrete shape value -- what `nodes::shape_constant::ShapeConstant::execute` produces.
    /// Unlike images, this needs no follow-up asset-registration step: it's plain data (bevy's
    /// own primitive shape structs), safe to build directly inside `CpuExecute::execute`.
    Shape(ShapeValue),
    /// A shader source that hasn't been uploaded as a real asset yet -- the `Shader` counterpart
    /// of `RawImage`, produced by `nodes::load_asset::LoadAsset::execute` when loading an
    /// `AssetType::Shader`. `exec::shaders::register_pending_shaders` replaces this with a real
    /// `RuntimeValue::Shader` the same frame a node reaches `Done`, mirroring
    /// `exec::images::register_pending_images` -- nothing should consume `RawShader` directly.
    RawShader(Shader),
    /// A resolved shader asset -- a cheap, ref-counted `Handle<Shader>` into `Assets<Shader>`,
    /// what `nodes::compute_shader::ComputeShader`'s `shader` input port expects.
    Shader(Handle<Shader>),
    /// A fully built mesh that hasn't been uploaded as a real asset yet -- the `Mesh` counterpart
    /// of `RawImage`/`RawShader`, produced by e.g. a future `nodes::mesh_from_shape` node.
    /// `exec::meshes::register_pending_meshes` replaces this with a real `RuntimeValue::Mesh` the
    /// same frame a node reaches `Done`, mirroring `register_pending_images`/
    /// `register_pending_shaders` -- nothing should consume `RawMesh` directly.
    RawMesh(Mesh),
    /// A resolved mesh asset -- a cheap, ref-counted `Handle<Mesh>` into `Assets<Mesh>`, what a
    /// future GPU mesh-subdivision node's `mesh` input port expects.
    Mesh(MeshValue),
}

#[derive(Debug, Clone)]
pub struct ImageValue(pub Handle<Image>);

#[derive(Debug, Clone)]
pub struct MeshValue(pub Handle<Mesh>);

/// Mirrors `graph::types::ShapeType`'s variants (except `Polyline`/`Triangle`, not yet
/// supported -- both are variable-length point lists, a bigger UI problem than a few numeric
/// fields), but carries real parameters instead of just a type tag. Wraps bevy's own primitive
/// shape structs directly, ready for e.g. a future mesh-generating node to consume.
#[derive(Debug, Clone, Copy)]
pub enum ShapeValue {
    Sphere(Sphere),
    Cuboid(Cuboid),
    Cone(Cone),
    Circle(Circle),
    Annulus(Annulus),
    CircularSector(CircularSector),
    CircularSegment(CircularSegment),
    Capsule2d(Capsule2d),
    Capsule3d(Capsule3d),
    Line2d(Line2d),
    Line3d(Line3d),
}

/// A node's runtime input/output values, keyed by port name -- matches the
/// `BTreeMap<SmolStr, PortDescriptor>` convention `node::Ports` already uses, so a node's declared
/// ports and its runtime values line up 1:1 by name.
pub type PortValues = BTreeMap<SmolStr, RuntimeValue>;

/// Looks up `port` in `inputs`, unwrapped down to the underlying [`SndData`] -- every `CpuExecute`
/// impl's first step for each of its declared input ports (see `nodes::math_operation` etc.),
/// centralized here since it's identical across every node type: a missing port is always
/// [`ExecutionError::MissingInput`], never a silent default.
pub fn input<'a>(inputs: &'a PortValues, port: &str) -> Result<&'a SndData, ExecutionError> {
    match inputs.get(port) {
        Some(RuntimeValue::Cpu(data)) => Ok(data),
        Some(
            RuntimeValue::RawImage(_)
            | RuntimeValue::Image(_)
            | RuntimeValue::Shape(_)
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
/// port instead of an `SndData` value.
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

/// The `RuntimeValue::Shape` counterpart of [`input`] -- used by `nodes::mesh_from_shape::
/// MeshFromShape::execute` to pull a `ShapeValue` off its `shape` input port. `Copy`, like every
/// `ShapeValue` variant, so this returns by value rather than by reference.
pub fn input_shape(inputs: &PortValues, port: &str) -> Result<ShapeValue, ExecutionError> {
    match inputs.get(port) {
        Some(RuntimeValue::Shape(value)) => Ok(*value),
        Some(_) => Err(ExecutionError::NodeFailed {
            message: format!("'{port}' is not a shape"),
        }),
        None => Err(ExecutionError::MissingInput { port: port.into() }),
    }
}
