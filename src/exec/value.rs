use std::collections::BTreeMap;

use bevy::{
    asset::Handle,
    image::Image,
    math::primitives::{
        Annulus, Capsule2d, Capsule3d, CircularSector, CircularSegment, Circle, Cone, Cuboid,
        Line2d, Line3d, Sphere,
    },
};
use smol_str::SmolStr;
use sndfile::SndData;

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
    /// `nodes::load_image::LoadImage::execute` produces. `CpuExecute::execute` has no `World`/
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
}

#[derive(Debug, Clone)]
pub struct ImageValue(pub Handle<Image>);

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
        Some(RuntimeValue::RawImage(_) | RuntimeValue::Image(_) | RuntimeValue::Shape(_)) => {
            Err(ExecutionError::NodeFailed {
                message: format!("'{port}' is not a plain value"),
            })
        },
        None => Err(ExecutionError::MissingInput { port: port.into() }),
    }
}
