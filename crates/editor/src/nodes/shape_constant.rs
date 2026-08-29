use std::collections::BTreeMap;

use bevy::{
    feathers::{
        controls::{FeathersCheckbox, FeathersNumberInput, NumberFormat},
        display::label_small,
        theme::ThemeToken,
        tokens,
    },
    math::primitives::{
        Annulus, Arc2d, Capsule2d, Capsule3d, Circle, CircularSector, CircularSegment, Cone, Cuboid,
    },
    prelude::*,
    render::mesh::{Mesh, MeshBuilder, Meshable, SphereKind, SphereMeshBuilder},
    ui::Checked,
    ui_widgets::checkbox_self_update,
};
use derive_more::Display;
use smol_str::SmolStr;
use snd_graph::{
    CpuExecute, NodeSpec, NodeStyle, PortDescriptor, Ports, ReflectCpuExecute, ReflectNodeSpec,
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

/// Icon glyphs (Nerd Font / Material Design Icons, from the same font family as the folder icon
/// in `widgets::types::path_input`) standing in for each field's word label -- same idea as the
/// Vec3 input's "X"/"Y"/"Z" captions, just for concepts that don't have a single-letter shorthand.
/// Codepoints verified against `nerd-fonts`' own `glyphnames.json`, not guessed.
const ICON_RADIUS: &str = "\u{f0cc0}"; // md-radius
const ICON_INNER_RADIUS: &str = "\u{f0cc1}"; // md-radius_outline -- distinct from, but visually related to, ICON_RADIUS
const ICON_SECTORS: &str = "\u{f0f5a}"; // md-longitude
const ICON_STACKS: &str = "\u{f51e}"; // oct-stack
const ICON_HEIGHT: &str = "\u{f084f}"; // md-arrow_expand_vertical
const ICON_HALF_ANGLE: &str = "\u{f0937}"; // md-angle_acute
const ICON_HALF_LENGTH: &str = "\u{f084e}"; // md-arrow_expand_horizontal

/// Which numeric fields are relevant for `family`, the icon each should show, and the
/// `NumberFormat` its input should use -- drives both `shape_row` (built fresh on every respawn)
/// and stays purely descriptive data (not used by `execute`, which reads its own named fields
/// directly). `Cuboid`'s three fields are included here too (for a single source of truth on
/// field name/order) even though `shape_row` renders them via the axis-sigil-styled
/// `cuboid_size_fields` instead of the generic `inline_field` -- their icon slot is unused
/// (Cuboid never reaches the `inline_field` loop) so it's left as plain text.
fn fields_for(family: ShapeFamily) -> Vec<(&'static str, &'static str, NumberFormat)> {
    match family {
        ShapeFamily::Sphere => vec![
            (ICON_RADIUS, "radius", NumberFormat::F32),
            (ICON_SECTORS, "sectors", NumberFormat::I32),
            (ICON_STACKS, "stacks", NumberFormat::I32),
        ],
        ShapeFamily::Circle => vec![(ICON_RADIUS, "radius", NumberFormat::F32)],
        ShapeFamily::Cuboid => vec![
            ("width", "size_x", NumberFormat::F32),
            ("height", "size_y", NumberFormat::F32),
            ("depth", "size_z", NumberFormat::F32),
        ],
        ShapeFamily::Cone => vec![
            (ICON_RADIUS, "radius", NumberFormat::F32),
            (ICON_HEIGHT, "secondary", NumberFormat::F32),
        ],
        ShapeFamily::Annulus => vec![
            (ICON_INNER_RADIUS, "secondary", NumberFormat::F32),
            (ICON_RADIUS, "radius", NumberFormat::F32),
        ],
        ShapeFamily::CircularSector | ShapeFamily::CircularSegment => vec![
            (ICON_RADIUS, "radius", NumberFormat::F32),
            (ICON_HALF_ANGLE, "secondary", NumberFormat::F32),
        ],
        ShapeFamily::Capsule => vec![
            (ICON_RADIUS, "radius", NumberFormat::F32),
            (ICON_HALF_LENGTH, "secondary", NumberFormat::F32),
        ],
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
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
    /// UV sphere longitudinal resolution (`SphereKind::Uv::sectors`). Clamped to `>= 1` at
    /// `execute` time -- `0` doesn't panic but divides-by-zero into `inf`/`NaN` vertex positions,
    /// silently producing a broken mesh.
    sectors:   i32,
    /// UV sphere latitudinal resolution (`SphereKind::Uv::stacks`). Same `>= 1` clamp as `sectors`.
    stacks:    i32,
}

impl Default for ShapeConstant {
    /// Not `#[derive(Default)]`: a naive derive would zero `sectors`/`stacks`, producing a
    /// silently-broken UV sphere the instant a user creates the node without having touched
    /// those fields yet. `32`/`18` mirror `SphereMeshBuilder::uv`'s own doc comment ("a good
    /// default is 32 sectors and 18 stacks"). Every other field keeps today's existing all-zero
    /// convention (`radius`/`secondary`/`size_x/y/z` defaulting to `0.0`) -- unrelated to this
    /// task, not revisited here.
    fn default() -> Self {
        Self {
            family:    ShapeFamily::default(),
            is_3d:     false,
            radius:    1.0,
            secondary: 0.0,
            size_x:    1.0,
            size_y:    1.0,
            size_z:    1.0,
            sectors:   32,
            stacks:    18,
        }
    }
}

impl NodeSpec for ShapeConstant {
    fn category(&self) -> Option<SmolStr> { Some("Math".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            push_targetable: true,
            header: Box::new(shape_row(self.family, self.is_3d)),
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports {
        let mut ports = BTreeMap::default();
        ports.insert(
            "output".into(),
            PortDescriptor::output(PortType::exact(Type::Mesh)),
        );
        ports
    }
}

/// One horizontal row holding this node's entire editable state: the family selector, then
/// (conditionally) the `is_3d` checkbox, then the family's own numeric fields -- `Cuboid`'s three
/// sizes via the axis-sigil-styled `cuboid_size_fields`, everything else via the compact
/// `inline_field`. Lives in `NodeStyle::header` (rendered above the port list) rather than
/// `footer` -- `node::node_body` treats both as plain siblings with no styling difference, so this
/// just keeps this node's editable controls where its family switcher has always lived.
/// Deliberately never wraps (`FlexWrap` defaults to `NoWrap`) -- the card has no explicit width
/// (`Val::Auto`), so it simply grows to fit everything on one line instead.
fn shape_row(family: ShapeFamily, is_3d: bool) -> impl SceneList {
    let mut controls: Vec<Box<dyn Scene>> = vec![Box::new(bsn! {
        (
            enum_select(family)
            NodePropertyMarker({SmolStr::new_static("family")})
        )
    })];

    if family.has_dimension() {
        controls.push(Box::new(label_small("3d")));
        controls.push(is_3d_checkbox(is_3d));
    }

    if family == ShapeFamily::Cuboid {
        controls.push(Box::new(cuboid_size_fields()));
    } else {
        for (&(icon, field, format), sigil) in
            fields_for(family).iter().zip(AXIS_TOKENS.iter().cycle())
        {
            controls.push(Box::new(inline_field(icon, field, format, sigil.clone())));
        }
    }

    // No explicit `width` -- a `Val::Percent` here would resolve against the full window/canvas
    // size (this card has no sized ECS ancestor to bound it), inflating the whole card to
    // window-width instead of shrink-wrapping its content. Leaving `width` at its `Auto` default
    // is what lets the card size to this row's actual content, same as `vec_input_n`'s row.
    bsn_list![
        (
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(8),
            }
            Children [ { controls } ]
        )
    ]
}

/// `is_3d`'s checkbox control -- only ever shown when `family.has_dimension()` (currently just
/// `Capsule`).
fn is_3d_checkbox(is_3d: bool) -> Box<dyn Scene> {
    if is_3d {
        Box::new(bsn! {
            (
                @FeathersCheckbox
                on(checkbox_self_update)
                NodePropertyMarker({SmolStr::new_static("is_3d")})
                Checked
            )
        })
    } else {
        Box::new(bsn! {
            (
                @FeathersCheckbox
                on(checkbox_self_update)
                NodePropertyMarker({SmolStr::new_static("is_3d")})
            )
        })
    }
}

/// The same three axis-accent colors `widgets::types::vec_field` cycles through for a Vec3 input
/// -- reused here purely for visual consistency (a "framed field" look), not because any of
/// these fields are actually axes. No shape family ever has more than three fields on one row
/// (`Sphere` + `UvSphere`: radius, sectors, stacks), so three colors is always enough; callers
/// `.cycle()` this if they need to zip against a shorter or longer list safely regardless.
const AXIS_TOKENS: [ThemeToken; 3] = [
    tokens::TEXT_INPUT_X_AXIS,
    tokens::TEXT_INPUT_Y_AXIS,
    tokens::TEXT_INPUT_Z_AXIS,
];

/// One of `fields_for`'s entries as a compact number input -- an icon baked into the field's own
/// colored sigil area (see [`AXIS_TOKENS`]) stands in for a word label, exactly the way the Vec3
/// input uses "X"/"Y"/"Z" instead of full axis names, so several of these can sit side by side on
/// one row instead of each needing its own separate caption.
fn inline_field(
    icon: &'static str,
    field: &'static str,
    format: NumberFormat,
    sigil_color: ThemeToken,
) -> impl Scene {
    bsn! {
        @FeathersNumberInput {
            @sigil_color: sigil_color,
            @label_text: icon,
            @number_format: format,
        }
        NodePropertyMarker({SmolStr::new_static(field)})
        Node { width: px(32) }
    }
}

/// `Cuboid`'s `size_x`/`size_y`/`size_z`, styled like the shared Vec3 input
/// (`widgets::types::vec_field`/`vec_input_n`) -- an axis-colored sigil stripe per field (X/Y/Z)
/// -- but written locally rather than by calling that shared, private helper: `ShapeConstant`
/// doesn't have a real `Vec3` field to hand to `type_input` (these are three independently-named
/// `f32` struct fields), and `vec_field`/`vec_input_n` don't thread a `NodePropertyMarker` per
/// component today regardless. Axis order matches `fields_for`'s Cuboid entries (`width`/`size_x`
/// -> X, `height`/`size_y` -> Y, `depth`/`size_z` -> Z), which is also the order `execute`'s
/// `Cuboid` arm builds `Vec3::new(size_x, size_y, size_z)` in.
fn cuboid_size_fields() -> impl Scene {
    let axis_fields = ["size_x", "size_y", "size_z"];
    let axis_labels = ["X", "Y", "Z"];
    let fields: Vec<_> = axis_fields
        .into_iter()
        .zip(AXIS_TOKENS)
        .zip(axis_labels)
        .map(|((field, sigil), axis_label)| {
            bsn! {
                @FeathersNumberInput {
                    @sigil_color: sigil,
                    @label_text: axis_label,
                    @number_format: NumberFormat::F32,
                }
                NodePropertyMarker({SmolStr::new_static(field)})
                Node { width: px(56) }
            }
        })
        .collect();

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            //column_gap: px(4),
        }
        Children [ { fields } ]
    }
}

impl CpuExecute for ShapeConstant {
    fn execute(&self, _inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mesh = match self.family {
            ShapeFamily::Sphere => {
                let kind = SphereKind::Uv {
                    // `.uv()` doesn't panic on 0 but divides by sectors/stacks -- clamp to `>= 1`
                    // to avoid a silently inf/NaN-vertexed mesh.
                    sectors: self.sectors.max(1) as u32,
                    stacks:  self.stacks.max(1) as u32,
                };
                SphereMeshBuilder::new(self.radius, kind).build()
            },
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
