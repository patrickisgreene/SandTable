//! Per-`Type` input widgets, styled with `bevy_feathers`. Mirrors how Feathers widgets
//! themselves are built (a props struct + a scene function): the entry point here is
//! [`type_input`], which takes a [`PrimitiveType`] value directly and returns the appropriate
//! scene for editing it. There's no label baked in -- callers are expected to place their own
//! label next to/above the widget.

mod components;
mod observers;
mod plugin;

use bevy::{
    feathers::{
        controls::{
            FeathersCheckbox, FeathersNumberInput, FeathersTextInput, FeathersTextInputContainer,
            NumberFormat,
        },
        display::label,
        theme::{ThemeBackgroundColor, ThemeToken},
        tokens,
    },
    prelude::*,
    ui_widgets::checkbox_self_update,
};
pub use components::*;
pub use observers::*;
pub use plugin::*;
use smol_str::SmolStr;

use crate::{
    elements::NodePropertyMarker,
    graph::types::{MathPrimitive, MathType, PrimitiveType, VecDimension},
};

/// Returns the scene for editing a value of the given type. Carries no label of its own.
pub fn type_input(primitive: PrimitiveType) -> Box<dyn SceneList> {
    type_input_impl(primitive, None)
}

/// Same as [`type_input`], but tags the control that actually emits `ValueChange` (not its
/// wrapper) with a [`NodePropertyMarker`] naming `marker` -- lets a node's own `footer()` wire an
/// edited value straight to a reflected field, the same way `header()` already tags an
/// `enum_select` (see `nodes::constant`).
pub fn type_input_marked(primitive: PrimitiveType, marker: SmolStr) -> Box<dyn SceneList> {
    type_input_impl(primitive, Some(marker))
}

fn type_input_impl(primitive: PrimitiveType, marker: Option<SmolStr>) -> Box<dyn SceneList> {
    match primitive {
        PrimitiveType::String | PrimitiveType::Path | PrimitiveType::Json | PrimitiveType::Ron => {
            Box::new(
                bsn_list![(text_input(marker)                 ThemeBackgroundColor(tokens::GROUP_BODY_BG)
                BorderColor::all(primitive.color().with_alpha(0.6)))],
            )
        },
        PrimitiveType::Bool => Box::new(bsn_list![checkbox(marker)]),
        PrimitiveType::Asset(_) => Box::new(bsn_list![label("asset")]),
        PrimitiveType::Math(MathType::Primitive(primitive)) => primitive_input(primitive, marker),
        PrimitiveType::Math(MathType::Vec {
            dimension,
            primitive,
        }) => Box::new(bsn_list![vec_input(dimension, primitive)]),
    }
}

/// Widget for a single math primitive (not part of a vector).
fn primitive_input(primitive: MathPrimitive, marker: Option<SmolStr>) -> Box<dyn SceneList> {
    match primitive {
        MathPrimitive::Quat => Box::new(bsn_list![label("quat")]),
        MathPrimitive::Transform => Box::new(bsn_list![label("transform")]),
        MathPrimitive::Shape(_) => Box::new(bsn_list![label("shape")]),
        // `FeathersNumberInput` colors its own edge from a `sigil_color` theme token (that's
        // how `vec_field`'s X/Y/Z axis colors work), not an arbitrary `Color` -- and patching
        // `BorderColor` directly alongside it would just get overwritten by its own
        // `ThemeBorderColor`-driven observer. So the color goes on a plain wrapper box instead.
        numeric => Box::new(bsn_list![(
            Node {
                border: UiRect {
                    left:   px(3),
                    top:    px(0),
                    right:  px(0),
                    bottom: px(0),
                },
                border_radius: BorderRadius::all(px(4)),
            }
            BorderColor::all(numeric.color().with_alpha(0.6))
            NumericInputFrame { resting_border: {numeric.color().with_alpha(0.6)} }
            UiTransform::IDENTITY
            Children [ number_input(number_format_for(numeric), marker) ]
        )]),
    }
}

/// Maps a numeric `MathPrimitive` onto the closest `NumberFormat` Feathers offers (there's no
/// unsigned variant, so `U32`/`U64` borrow the signed int formats).
fn number_format_for(primitive: MathPrimitive) -> NumberFormat {
    match primitive {
        MathPrimitive::U32 | MathPrimitive::I32 => NumberFormat::I32,
        MathPrimitive::U64 | MathPrimitive::I64 => NumberFormat::I64,
        MathPrimitive::F64 => NumberFormat::F64,
        _ => NumberFormat::F32,
    }
}

/// A plain text field, used for `string`/`path`/`json`/`ron`. The marker (if any) has to go on
/// the inner `@FeathersTextInput` -- that's the control that actually emits `ValueChange<String>`,
/// not the `@FeathersTextInputContainer` wrapper around it.
fn text_input(marker: Option<SmolStr>) -> Box<dyn Scene> {
    match marker {
        Some(marker) => Box::new(bsn! {
            @FeathersTextInputContainer
            Node { width: px(120) }
            Children [ (@FeathersTextInput NodePropertyMarker(marker)) ]
        }),
        None => Box::new(bsn! {
            @FeathersTextInputContainer
            Node { width: px(120) }
            Children [ @FeathersTextInput ]
        }),
    }
}

/// A bare checkbox, used for `bool`. `FeathersCheckbox` doesn't manage its own state -- without
/// `checkbox_self_update` it emits its `ValueChange<bool>` but the check mark never appears
/// (the same pattern `node_header`'s disclosure toggle follows).
fn checkbox(marker: Option<SmolStr>) -> Box<dyn Scene> {
    match marker {
        Some(marker) => Box::new(bsn! {
            (@FeathersCheckbox on(checkbox_self_update) NodePropertyMarker(marker))
        }),
        None => Box::new(bsn! {
            (@FeathersCheckbox on(checkbox_self_update))
        }),
    }
}

/// A single number field, used for scalar math primitives.
fn number_input(format: NumberFormat, marker: Option<SmolStr>) -> Box<dyn Scene> {
    match marker {
        Some(marker) => Box::new(bsn! {
            @FeathersNumberInput {
                @number_format: format,
            }
            NodePropertyMarker(marker)
            Node { width: px(90) }
        }),
        None => Box::new(bsn! {
            @FeathersNumberInput {
                @number_format: format,
            }
            Node { width: px(90) }
        }),
    }
}

/// A row of number fields (one per component), styled like `feathers_gallery`'s Vec3 input:
/// each field gets an axis-colored sigil stripe (X/Y/Z; `W` falls back to the neutral input
/// background since Feathers doesn't define a fourth axis color).
fn vec_input(dimension: VecDimension, primitive: MathPrimitive) -> impl Scene {
    let format = number_format_for(primitive);
    let mut axes: Vec<(&'static str, ThemeToken)> = vec![
        ("X", tokens::TEXT_INPUT_X_AXIS),
        ("Y", tokens::TEXT_INPUT_Y_AXIS),
    ];
    if !dimension.is_2d() {
        axes.push(("Z", tokens::TEXT_INPUT_Z_AXIS));
    }
    if dimension.is_4d() {
        axes.push(("W", tokens::TEXT_INPUT_BG));
    }
    let fields: Vec<_> = axes
        .into_iter()
        .map(|(label_text, sigil)| vec_field(label_text, sigil, format))
        .collect();

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(4),
        }
        Children [ { fields } ]
    }
}

fn vec_field(
    label_text: &'static str,
    sigil_color: ThemeToken,
    format: NumberFormat,
) -> impl Scene {
    bsn! {
        @FeathersNumberInput {
            @sigil_color: sigil_color,
            @label_text: label_text,
            @number_format: format,
        }
        Node {
            flex_grow: 1.0,
            min_width: px(46),
        }
    }
}
