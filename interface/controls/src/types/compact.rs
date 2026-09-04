//! A uniformly compact literal editor for any [`Type::is_literal`] type, used inline in
//! a port row (see `elements::node::port_row`) while the port is unlinked. Deliberately separate
//! from [`super::type_input`]/[`super::type_input_marked`]: those are sized for a node's own
//! header/footer real estate, while every widget built here shares one small footprint (same
//! height, same border treatment) so a port row never grows wider than it has to, regardless of
//! which type it's showing.

use bevy::{
    feathers::controls::{
        FeathersCheckbox, FeathersNumberInput, FeathersTextInput, FeathersTextInputContainer,
    },
    prelude::*,
    ui_widgets::checkbox_self_update,
};
use smol_str::SmolStr;

use super::{NumericInputFrame, UiType as Type, number_format_for};
use crate::PortDefaultMarker;

/// Builds `ty`'s compact literal editor, tagged with a [`PortDefaultMarker`] naming `port` --
/// panics in debug builds if `ty` isn't [`Type::is_literal`], since a caller should only ever
/// reach this for a type that actually has one.
pub fn compact_literal_input(ty: Type, port: SmolStr) -> Box<dyn SceneList> {
    debug_assert!(
        ty.is_literal(),
        "compact_literal_input requires a literal type"
    );
    match ty {
        Type::U32 | Type::I32 | Type::F32 | Type::I64 | Type::F64 | Type::U64 => {
            compact_numeric(ty, port)
        },
        Type::Bool => Box::new(bsn_list![compact_checkbox(port)]),
        Type::String | Type::Path | Type::Json | Type::Ron | Type::GraphRef => {
            compact_text(ty, port)
        },
        _ => Box::new(bsn_list![]),
    }
}

/// A small, type-colored number box -- narrower than [`super::type_input`]'s own numeric widget
/// (that one's sized for a node's header/footer), reusing the same [`NumericInputFrame`] the
/// shake/invalid-input feedback (`super::observers`) already drives generically off of, so typing
/// something that doesn't parse still shakes/reddens here too.
fn compact_numeric(ty: Type, port: SmolStr) -> Box<dyn SceneList> {
    let format = number_format_for(ty);
    Box::new(bsn_list![(
        Node {
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(4)),
        }
        BorderColor::all(ty.color().with_alpha(0.6))
        NumericInputFrame { resting_border: {ty.color().with_alpha(0.6)} }
        UiTransform::IDENTITY
        Children [
            (
                @FeathersNumberInput {
                    @number_format: format,
                }
                PortDefaultMarker { port: port, ty: ty }
                Node { width: px(56) }
            )
        ]
    )])
}

/// A bare checkbox -- already about as compact as `Type::Bool` gets, so no extra sizing needed.
/// Never carries an initial `Checked` state itself: `widgets::node::seed_port_default_bool` sets
/// that right after spawn from the port's stored default, the same "can't know the value yet at
/// scene-build time" reasoning `seed_text_property`/`seed_numeric_property` already establish for
/// `NodePropertyMarker`-tagged controls.
fn compact_checkbox(port: SmolStr) -> impl Scene {
    bsn! {
        (
            @FeathersCheckbox
            on(checkbox_self_update)
            PortDefaultMarker { port: port, ty: {Type::Bool} }
        )
    }
}

/// A narrow text box for `String`/`Path`/`Json`/`Ron` -- narrower than [`super::type_input`]'s own
/// 120px text field, to fit a port row.
fn compact_text(ty: Type, port: SmolStr) -> Box<dyn SceneList> {
    Box::new(bsn_list![
        (
            @FeathersTextInputContainer
            Node { width: px(72) }
            Children [ (@FeathersTextInput PortDefaultMarker { port: port, ty: ty }) ]
        )
    ])
}
