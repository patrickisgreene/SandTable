use std::collections::BTreeMap;

use bevy::{
    feathers::{
        controls::{FeathersCheckbox, FeathersNumberInput, NumberFormat},
        display::label,
    },
    prelude::*,
    ui::Checked,
    ui_widgets::checkbox_self_update,
};
use derive_more::Display;
use smol_str::SmolStr;
use strum::{EnumIter, EnumString};

use crate::{
    elements::NodePropertyMarker,
    exec::{ExecutionError, PortValues, RuntimeValue, ShapeValue},
    graph::{
        node::{
            CpuExecute, NodeSpec, NodeStyle, PortDescriptor, PortDirection, Ports,
            ReflectCpuExecute, ReflectNodeSpec,
        },
        types::{MathPrimitive, MathType, PrimitiveType, ShapeDimension, ShapeType, Type},
    },
    widgets::enum_select,
};

/// The node's own shape-family picker -- deliberately *not* `ShapeType` itself. `ShapeType`'s
/// variants have custom lowercase `#[display]` text (`"circular_sector"`, `"cuboid"`, ...) for
/// user-facing type labels elsewhere, but `enum_select`'s chosen-variant round trip
/// (`widgets::node::properties::respawn_string_body`) applies the picked string as a
/// [`DynamicEnum`](bevy::reflect::enums::DynamicEnum) *unit variant named after it* -- which only
/// works if the string is the exact Rust variant identifier (see `ConstantKind`, which has no
/// custom `#[display]` for exactly this reason). `ShapeType` also isn't all-unit-variants
/// (`Capsule`/`Line`/etc. carry a `dimension` field), which `DynamicVariant::Unit` can't
/// construct at all. So this is its own small, all-unit-variant, default-`Display` enum instead;
/// `as_shape_type` combines it with `ShapeConstant::is_3d` into the real `ShapeType` at
/// `ports()`/`execute()` time.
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
    Line,
}

impl ShapeFamily {
    /// Whether this family carries a `dimension: ShapeDimension` field on `ShapeType` (only
    /// `Capsule`/`Line` do, of the families supported here) -- i.e. whether `ShapeConstant`'s
    /// `is_3d` checkbox is meaningful for it.
    fn has_dimension(self) -> bool { matches!(self, Self::Capsule | Self::Line) }

    fn as_shape_type(self, is_3d: bool) -> ShapeType {
        let dimension = if is_3d { ShapeDimension::D3 } else { ShapeDimension::D2 };
        match self {
            Self::Sphere => ShapeType::Sphere,
            Self::Cuboid => ShapeType::Cuboid,
            Self::Cone => ShapeType::Cone,
            Self::Circle => ShapeType::Circle,
            Self::Annulus => ShapeType::Annulus,
            Self::CircularSector => ShapeType::CircularSector,
            Self::CircularSegment => ShapeType::CircularSegment,
            Self::Capsule => ShapeType::Capsule { dimension },
            Self::Line => ShapeType::Line { dimension },
        }
    }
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
        ShapeFamily::Annulus => vec![
            ("inner radius", "secondary"),
            ("outer radius", "radius"),
        ],
        ShapeFamily::CircularSector | ShapeFamily::CircularSegment => {
            vec![("radius", "radius"), ("half-angle (rad)", "secondary")]
        },
        ShapeFamily::Capsule => vec![("radius", "radius"), ("half-length", "secondary")],
        ShapeFamily::Line => vec![
            ("x", "direction_x"),
            ("y", "direction_y"),
            ("z", "direction_z"),
        ],
    }
}

#[derive(Debug, Default, PartialEq, Clone, Copy)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct ShapeConstant {
    family:      ShapeFamily,
    /// Only meaningful for `family`s where [`ShapeFamily::has_dimension`] is true (`Capsule`/
    /// `Line`) -- ignored otherwise.
    is_3d:       bool,
    /// The shape's primary radius: `Sphere`/`Circle`'s only radius, `Cone`/`CircularSector`/
    /// `CircularSegment`/`Capsule`'s radius, `Annulus`'s outer radius.
    radius:      f32,
    /// A shape's "other" numeric knob, whatever that means for the current `family`: `Cone`'s
    /// height, `Annulus`'s inner radius, `CircularSector`/`CircularSegment`'s half-angle (in
    /// radians), `Capsule`'s half-length. See [`fields_for`] for exactly which.
    secondary:   f32,
    /// `Cuboid`'s full size along each axis -- halved into bevy's own `half_size` convention at
    /// `execute` time.
    size_x:      f32,
    size_y:      f32,
    size_z:      f32,
    /// `Line`'s direction -- normalized (falling back to the X axis if given the zero vector) at
    /// `execute` time. `direction_z` is ignored when `is_3d` is false.
    direction_x: f32,
    direction_y: f32,
    direction_z: f32,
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
                ty:        Type::Primitive(PrimitiveType::Math(MathType::Primitive(
                    MathPrimitive::Shape(self.family.as_shape_type(self.is_3d)),
                ))),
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
        let value = match self.family {
            ShapeFamily::Sphere => ShapeValue::Sphere(Sphere {
                radius: self.radius,
            }),
            ShapeFamily::Cuboid => ShapeValue::Cuboid(Cuboid {
                half_size: Vec3::new(self.size_x, self.size_y, self.size_z) / 2.0,
            }),
            ShapeFamily::Cone => ShapeValue::Cone(Cone {
                radius: self.radius,
                height: self.secondary,
            }),
            ShapeFamily::Circle => ShapeValue::Circle(Circle {
                radius: self.radius,
            }),
            ShapeFamily::Annulus => ShapeValue::Annulus(Annulus {
                inner_circle: Circle {
                    radius: self.secondary,
                },
                outer_circle: Circle {
                    radius: self.radius,
                },
            }),
            ShapeFamily::CircularSector => ShapeValue::CircularSector(CircularSector {
                arc: Arc2d {
                    radius:     self.radius,
                    half_angle: self.secondary,
                },
            }),
            ShapeFamily::CircularSegment => ShapeValue::CircularSegment(CircularSegment {
                arc: Arc2d {
                    radius:     self.radius,
                    half_angle: self.secondary,
                },
            }),
            ShapeFamily::Capsule if self.is_3d => ShapeValue::Capsule3d(Capsule3d {
                radius:      self.radius,
                half_length: self.secondary,
            }),
            ShapeFamily::Capsule => ShapeValue::Capsule2d(Capsule2d {
                radius:      self.radius,
                half_length: self.secondary,
            }),
            ShapeFamily::Line if self.is_3d => ShapeValue::Line3d(Line3d {
                direction: Dir3::new(Vec3::new(
                    self.direction_x,
                    self.direction_y,
                    self.direction_z,
                ))
                .unwrap_or(Dir3::X),
            }),
            ShapeFamily::Line => ShapeValue::Line2d(Line2d {
                direction: Dir2::new(Vec2::new(self.direction_x, self.direction_y))
                    .unwrap_or(Dir2::X),
            }),
        };

        let mut outputs = PortValues::new();
        outputs.insert("output".into(), RuntimeValue::Shape(value));
        Ok(outputs)
    }
}
