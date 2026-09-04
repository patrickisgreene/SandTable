//! Per-type literal input controls styled with `bevy_feathers`.
//! themselves are built (a props struct + a scene function): the entry point here is
//! [`type_input`], which takes a [`Type`] value directly and returns the appropriate scene for
//! editing it. There's no label baked in -- callers are expected to place their own label
//! next to/above the widget.

mod compact;
mod components;
mod observers;
mod path_input;
mod plugin;
mod ui_type;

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
pub use compact::*;
pub use components::*;
pub use observers::*;
use path_input::path_input;
pub use plugin::*;
use smol_str::SmolStr;
pub use ui_type::UiType;
use ui_type::UiType as Type;

use crate::NodePropertyMarker;

/// Returns the scene for editing a value of the given type. Carries no label of its own.
pub fn type_input(ty: Type) -> Box<dyn SceneList> { type_input_impl(ty, None) }

/// Same as [`type_input`], but tags the control that actually emits `ValueChange` (not its
/// wrapper) with a [`NodePropertyMarker`] naming `marker` -- lets a node's own `footer()` wire an
/// edited value straight to a reflected field, the same way `header()` already tags an
/// `enum_select` (see `nodes::constant`).
pub fn type_input_marked(ty: Type, marker: SmolStr) -> Box<dyn SceneList> {
    type_input_impl(ty, Some(marker))
}

fn type_input_impl(ty: Type, marker: Option<SmolStr>) -> Box<dyn SceneList> {
    match ty {
        Type::String | Type::Json | Type::Ron | Type::GraphRef => Box::new(
            bsn_list![(text_input(marker)                 ThemeBackgroundColor(tokens::GROUP_BODY_BG)
                BorderColor::all(ty.color().with_alpha(0.6)))],
        ),
        Type::Path => Box::new(bsn_list![path_input(marker)]),
        Type::Bool => Box::new(bsn_list![checkbox(marker)]),
        Type::Image | Type::Font | Type::Mesh | Type::Shader | Type::Buffer | Type::Atlas => {
            Box::new(bsn_list![label("asset")])
        },
        Type::U32 | Type::I32 | Type::F32 | Type::I64 | Type::F64 | Type::U64 => {
            numeric_input(ty, number_format_for(ty), marker)
        },
        Type::Quat => Box::new(bsn_list![label("quat")]),
        Type::Transform => Box::new(bsn_list![label("transform")]),
        Type::Vec2F32 => Box::new(bsn_list![vec_input_n(2, NumberFormat::F32)]),
        Type::Vec3F32 => Box::new(bsn_list![vec_input_n(3, NumberFormat::F32)]),
        Type::Vec4F32 => Box::new(bsn_list![vec_input_n(4, NumberFormat::F32)]),
        Type::Vec2I32 => Box::new(bsn_list![vec_input_n(2, NumberFormat::I32)]),
        Type::Vec3I32 => Box::new(bsn_list![vec_input_n(3, NumberFormat::I32)]),
        Type::Vec4I32 => Box::new(bsn_list![vec_input_n(4, NumberFormat::I32)]),
    }
}

/// Widget for a single scalar numeric type.
fn numeric_input(ty: Type, format: NumberFormat, marker: Option<SmolStr>) -> Box<dyn SceneList> {
    // `FeathersNumberInput` colors its own edge from a `sigil_color` theme token (that's
    // how `vec_field`'s X/Y/Z axis colors work), not an arbitrary `Color` -- and patching
    // `BorderColor` directly alongside it would just get overwritten by its own
    // `ThemeBorderColor`-driven observer. So the color goes on a plain wrapper box instead.
    Box::new(bsn_list![(
        Node {
            border: UiRect {
                left:   px(3),
                top:    px(0),
                right:  px(0),
                bottom: px(0),
            },
            border_radius: BorderRadius::all(px(4)),
        }
        BorderColor::all(ty.color().with_alpha(0.6))
        NumericInputFrame { resting_border: {ty.color().with_alpha(0.6)} }
        UiTransform::IDENTITY
        Children [ number_input(format, marker) ]
    )])
}

/// Maps a numeric [`Type`] onto the closest `NumberFormat` Feathers offers (there's no unsigned
/// variant, so `U32`/`U64` borrow the signed int formats).
fn number_format_for(ty: Type) -> NumberFormat {
    match ty {
        Type::U32 | Type::I32 => NumberFormat::I32,
        Type::U64 | Type::I64 => NumberFormat::I64,
        Type::F64 => NumberFormat::F64,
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
fn vec_input_n(count: u8, format: NumberFormat) -> impl Scene {
    let mut axes: Vec<(&'static str, ThemeToken)> = vec![
        ("X", tokens::TEXT_INPUT_X_AXIS),
        ("Y", tokens::TEXT_INPUT_Y_AXIS),
    ];
    if count >= 3 {
        axes.push(("Z", tokens::TEXT_INPUT_Z_AXIS));
    }
    if count >= 4 {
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
