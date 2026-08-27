use std::collections::BTreeMap;

use bevy::{
    feathers::{
        controls::{FeathersCheckbox, FeathersNumberInput, NumberFormat},
        display::label,
    },
    math::primitives::{
        Annulus, Arc2d, Capsule2d, Capsule3d, Circle, CircularSector, CircularSegment, Cone,
        Cuboid, Sphere,
    },
    prelude::*,
    render::mesh::{Mesh, Meshable},
    ui::Checked,
    ui_widgets::checkbox_self_update,
};
use derive_more::Display;
use smol_str::SmolStr;
use snd_graph::{
    CpuExecute, NodeSpec, NodeStyle, PortDescriptor, PortDirection, Ports, ReflectCpuExecute,
    ReflectNodeSpec,
    exec::{ExecutionError, PortValues, RuntimeValue},
    types::{PortType, Type},
};
use strum::{EnumIter, EnumString};

use crate::{elements::NodePropertyMarker, widgets::enum_select};

/// The node's own shape-family picker -- deliberately its own small, all-unit-variant,
/// default-`Display` enum (see `ConstantKind` for the same reasoning) rather than reusing any
/// shared type directly, since `enum_select`'s chosen-variant round trip
/// (`widgets::node::properties::respawn_string_body`) applies the picked string as a
/// [`DynamicEnum`](bevy::reflect::enums::DynamicEnum) *unit variant named after it*.
#[derive(Debug, Display, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect, EnumIter, EnumString)]
pub enum ShapeFamily {
    #[default]
    Sphere,
    Cuboid,
    Cone,
    Circle,
    Annulus,
    CircularSector,
    CircularSegment,
    Capsule,
}

impl ShapeFamily {
    /// Whether `ShapeConstant`'s `is_3d` checkbox is meaningful for this family -- only `Capsule`
    /// has both a 2d (`Capsule2d`) and 3d (`Capsule3d`) mesh.
    fn has_dimension(self) -> bool { matches!(self, Self::Capsule) }
}

/// Which numeric fields are relevant for `family`, and the label each should show -- drives both
/// `footer` (built fresh on every respawn, so this only ever needs to describe the *current*
/// family) and `execute`.
fn fields_for(family: ShapeFamily) -> Vec<(&'static str, &'static str)> {
    match family {
        ShapeFamily::Sphere | ShapeFamily::Circle => vec![("radius", "radius")],
        ShapeFamily::Cuboid => vec![
            ("width", "size_x"),
            ("height", "size_y"),
            ("depth", "size_z"),
        ],
        ShapeFamily::Cone => vec![("radius", "radius"), ("height", "secondary")],
        ShapeFamily::Annulus => vec![("inner radius", "secondary"), ("outer radius", "radius")],
        ShapeFamily::CircularSector | ShapeFamily::CircularSegment => {
            vec![("radius", "radius"), ("half-angle (rad)", "secondary")]
        },
        ShapeFamily::Capsule => vec![("radius", "radius"), ("half-length", "secondary")],
    }
}

#[derive(Debug, Default, PartialEq, Clone, Copy)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ShapeConstant {
    family:    ShapeFamily,
    /// Only meaningful for `family`s where [`ShapeFamily::has_dimension`] is true (`Capsule`) --
    /// ignored otherwise.
    is_3d:     bool,
    /// The shape's primary radius: `Sphere`/`Circle`'s only radius, `Cone`/`CircularSector`/
    /// `CircularSegment`/`Capsule`'s radius, `Annulus`'s outer radius.
    radius:    f32,
    /// A shape's "other" numeric knob, whatever that means for the current `family`: `Cone`'s
    /// height, `Annulus`'s inner radius, `CircularSector`/`CircularSegment`'s half-angle (in
    /// radians), `Capsule`'s half-length. See [`fields_for`] for exactly which.
    secondary: f32,
    /// `Cuboid`'s full size along each axis -- halved into bevy's own `half_size` convention at
    /// `execute` time.
    size_x:    f32,
    size_y:    f32,
    size_z:    f32,
}

impl NodeSpec for ShapeConstant {
    fn category(&self) -> Option<SmolStr> { Some("Math".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            push_targetable: true,
            header: Box::new(header(self.family, self.is_3d)),
            footer: Box::new(footer(&fields_for(self.family))),
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports {
        let mut ports = BTreeMap::default();
        ports.insert(
            "output".into(),
            PortDescriptor {
                ty:        PortType::exact(Type::Mesh),
                direction: PortDirection::Output,
            },
        );
        ports
    }
}

fn header(family: ShapeFamily, is_3d: bool) -> impl SceneList {
    let mut controls: Vec<Box<dyn Scene>> = vec![
        Box::new(label("shape")),
        Box::new(bsn! {
            (
                enum_select(family)
                NodePropertyMarker({SmolStr::new_static("family")})
            )
        }),
    ];
    if family.has_dimension() {
        controls.push(Box::new(label("3d")));
        controls.push(if is_3d {
            Box::new(bsn! {
                (
                    @FeathersCheckbox
                    on(checkbox_self_update)
                    NodePropertyMarker({SmolStr::new_static("is_3d")})
                    Checked
                )
            }) as Box<dyn Scene>
        } else {
            Box::new(bsn! {
                (
                    @FeathersCheckbox
                    on(checkbox_self_update)
                    NodePropertyMarker({SmolStr::new_static("is_3d")})
                )
            }) as Box<dyn Scene>
        });
    }

    bsn_list![
        (
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(6),
            }
            Children [ { controls } ]
        )
    ]
}

fn footer(fields: &[(&'static str, &'static str)]) -> impl SceneList {
    let rows: Vec<_> = fields
        .iter()
        .map(|&(text, field)| shape_field_row(text, field))
        .collect();

    bsn_list![
        (
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
            }
            Children [ { rows } ]
        )
    ]
}

fn shape_field_row(text: &'static str, field: &'static str) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
        }
        Children [
            label(text),
            (
                @FeathersNumberInput {
                    @number_format: NumberFormat::F32,
                }
                NodePropertyMarker({SmolStr::new_static(field)})
                Node { width: px(70) }
            )
        ]
    }
}

impl CpuExecute for ShapeConstant {
    fn execute(&self, _inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mesh = match self.family {
            ShapeFamily::Sphere => Mesh::from(
                Sphere {
                    radius: self.radius,
                }
                .mesh(),
            ),
            ShapeFamily::Cuboid => Mesh::from(
                Cuboid {
                    half_size: Vec3::new(self.size_x, self.size_y, self.size_z) / 2.0,
                }
                .mesh(),
            ),
            ShapeFamily::Cone => Mesh::from(
                Cone {
                    radius: self.radius,
                    height: self.secondary,
                }
                .mesh(),
            ),
            ShapeFamily::Circle => Mesh::from(
                Circle {
                    radius: self.radius,
                }
                .mesh(),
            ),
            ShapeFamily::Annulus => Mesh::from(
                Annulus {
                    inner_circle: Circle {
                        radius: self.secondary,
                    },
                    outer_circle: Circle {
                        radius: self.radius,
                    },
                }
                .mesh(),
            ),
            ShapeFamily::CircularSector => Mesh::from(
                CircularSector {
                    arc: Arc2d {
                        radius:     self.radius,
                        half_angle: self.secondary,
                    },
                }
                .mesh(),
            ),
            ShapeFamily::CircularSegment => Mesh::from(
                CircularSegment {
                    arc: Arc2d {
                        radius:     self.radius,
                        half_angle: self.secondary,
                    },
                }
                .mesh(),
            ),
            ShapeFamily::Capsule if self.is_3d => Mesh::from(
                Capsule3d {
                    radius:      self.radius,
                    half_length: self.secondary,
                }
                .mesh(),
            ),
            ShapeFamily::Capsule => Mesh::from(
                Capsule2d {
                    radius:      self.radius,
                    half_length: self.secondary,
                }
                .mesh(),
            ),
        };

        let mut outputs = PortValues::new();
        outputs.insert("output".into(), RuntimeValue::RawMesh(mesh));
        Ok(outputs)
    }
}
