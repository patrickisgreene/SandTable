use std::collections::BTreeMap;

use bevy::{
    prelude::*,
    render::mesh::{Mesh, Meshable},
};
use smol_str::SmolStr;

use crate::{
    exec::{ExecutionError, PortValues, RuntimeValue, ShapeValue, input_shape},
    graph::{
        node::{
            CpuExecute, NodeSpec, NodeStyle, PortDescriptor, PortDirection, Ports,
            ReflectCpuExecute, ReflectNodeSpec,
        },
        types::{AssetType, PrimitiveType, Type},
    },
};

/// Builds a real mesh out of a `ShapeValue` (e.g. from `nodes::shape_constant::ShapeConstant`),
/// via bevy's own `Meshable` trait on its primitive shape structs. Its `shape` input is
/// `Type::Any` (same as `nodes::log_value::LogValue`'s ports) rather than a specific `ShapeType`
/// -- `MathPrimitive::can_convert` has no case letting one `Shape` variant connect to another, so
/// a concrete type here would reject every `ShapeConstant` output except one exact shape family.
/// `Line2d`/`Line3d` have no `Meshable` impl (an infinite line has nothing to mesh) and fail at
/// execute time -- every other `ShapeValue` variant meshes directly.
#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct MeshFromShape;

impl NodeSpec for MeshFromShape {
    fn category(&self) -> Option<SmolStr> { Some("Mesh".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            pull_targetable: true,
            push_targetable: true,
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports {
        let mut ports = BTreeMap::default();
        ports.insert(
            "shape".into(),
            PortDescriptor {
                ty:        Type::Any,
                direction: PortDirection::Input,
            },
        );
        ports.insert(
            "mesh".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Asset(AssetType::Mesh)),
                direction: PortDirection::Output,
            },
        );
        ports
    }
}

impl CpuExecute for MeshFromShape {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mesh = match input_shape(inputs, "shape")? {
            ShapeValue::Sphere(shape) => Mesh::from(shape.mesh()),
            ShapeValue::Cuboid(shape) => Mesh::from(shape.mesh()),
            ShapeValue::Cone(shape) => Mesh::from(shape.mesh()),
            ShapeValue::Circle(shape) => Mesh::from(shape.mesh()),
            ShapeValue::Annulus(shape) => Mesh::from(shape.mesh()),
            ShapeValue::CircularSector(shape) => Mesh::from(shape.mesh()),
            ShapeValue::CircularSegment(shape) => Mesh::from(shape.mesh()),
            ShapeValue::Capsule2d(shape) => Mesh::from(shape.mesh()),
            ShapeValue::Capsule3d(shape) => Mesh::from(shape.mesh()),
            ShapeValue::Line2d(_) | ShapeValue::Line3d(_) => {
                return Err(ExecutionError::NodeFailed {
                    message: "a line has no interior to mesh".into(),
                });
            },
        };

        let mut outputs = PortValues::new();
        outputs.insert("mesh".into(), RuntimeValue::RawMesh(mesh));
        Ok(outputs)
    }
}
