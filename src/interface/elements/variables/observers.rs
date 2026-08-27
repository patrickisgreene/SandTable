use bevy::{
    prelude::*,
    ui_widgets::{Activate, ValueChange},
};
use snd_file::SndData;

use super::{
    VariableType, Variables,
    row::{VariableRow, VariableTypeSelect, VariableValueSlot},
};

/// Appends a new variable with a freshly-generated unique name (see
/// [`Variables::push_default`]); [`super::sync::sync_variable_rows`] reacts by spawning its row.
pub(super) fn add_variable(_activate: On<Activate>, mut variables: ResMut<Variables>) {
    variables.push_default();
}

/// The delete button carries its own row's [`VariableRow`] directly (no ancestor walk needed).
pub(super) fn delete_variable(
    activate: On<Activate>,
    rows: Query<&VariableRow>,
    mut variables: ResMut<Variables>,
) {
    let Ok(row) = rows.get(activate.entity) else {
        return;
    };
    variables.remove(row.0);
}

// ---------------------------------------------------------------------------------------
// Control observers. All of these are registered globally (see `plugin`) rather than
// attached per-control: the controls inside a row are built by reused widget scenes
// (`enum_select`/`type_input`), which fire their `ValueChange<T>` events from entities this
// module never sees at a call site. Each one identifies its variable by walking up to the
// row wrapper that carries its id (marked_ancestor), then writes through [`Variables`].
// ---------------------------------------------------------------------------------------

/// Nearest entity at or above `source` carrying marker component `M`.
pub(super) fn marked_ancestor<'a, M: Component>(
    source: Entity,
    markers: &'a Query<&M>,
    parents: &Query<&ChildOf>,
) -> Option<&'a M> {
    let marker = std::iter::once(source)
        .chain(parents.iter_ancestors(source))
        .find(|&entity| markers.contains(entity))?;
    markers.get(marker).ok()
}

/// A type was picked in a row's dropdown -- [`enum_select`] fires `ValueChange<String>` from
/// the menu root carrying the picked item's display text, which round-trips back through
/// `FromStr` (see [`VariableType`]'s roundtrip test). Resets the value along with the type,
/// via [`Variables::set_type`].
pub(super) fn on_variable_type_selected(
    change: On<ValueChange<String>>,
    selects: Query<&VariableTypeSelect>,
    parents: Query<&ChildOf>,
    mut variables: ResMut<Variables>,
) {
    let Ok(ty) = change.value.parse::<VariableType>() else {
        return;
    };
    let Some(select) = marked_ancestor(change.source, &selects, &parents) else {
        return;
    };
    variables.set_type(select.0, ty);
}

/// A bool row's checkbox toggled (`FeathersCheckbox` emits `ValueChange<bool>` on click or on
/// Enter/Space while focused).
pub(super) fn on_bool_value_changed(
    change: On<ValueChange<bool>>,
    slots: Query<&VariableValueSlot>,
    parents: Query<&ChildOf>,
    mut variables: ResMut<Variables>,
) {
    let Some(slot) = marked_ancestor(change.source, &slots, &parents) else {
        return;
    };
    if variables.get(slot.0).map(|var| var.ty) == Some(VariableType::Bool) {
        variables.set_value(slot.0, SndData::Bool(change.value));
    }
}

/// An i32-or-u32 row's number field changed (`FeathersNumberInput` emits as you type). U32 has
/// no unsigned `NumberFormat`, so it borrows the signed i32 editor -- the conversion dispatches
/// on the variable's actual type, not the event's width.
pub(super) fn on_i32_value_changed(
    change: On<ValueChange<i32>>,
    slots: Query<&VariableValueSlot>,
    parents: Query<&ChildOf>,
    mut variables: ResMut<Variables>,
) {
    let Some(slot) = marked_ancestor(change.source, &slots, &parents) else {
        return;
    };
    let ty = variables.get(slot.0).map(|var| var.ty);
    match ty {
        Some(VariableType::I32) => variables.set_value(slot.0, SndData::Int(change.value)),
        Some(VariableType::U32) => {
            // The borrowed signed format admits negatives; clamp them to zero.
            variables.set_value(slot.0, SndData::Uint(change.value.max(0) as u32));
        },
        _ => {},
    }
}

/// An i64 row's number field changed.
pub(super) fn on_i64_value_changed(
    change: On<ValueChange<i64>>,
    slots: Query<&VariableValueSlot>,
    parents: Query<&ChildOf>,
    mut variables: ResMut<Variables>,
) {
    let Some(slot) = marked_ancestor(change.source, &slots, &parents) else {
        return;
    };
    if variables.get(slot.0).map(|var| var.ty) == Some(VariableType::I64) {
        variables.set_value(slot.0, SndData::Int64(change.value));
    }
}

/// An f32 row's number field changed.
pub(super) fn on_f32_value_changed(
    change: On<ValueChange<f32>>,
    slots: Query<&VariableValueSlot>,
    parents: Query<&ChildOf>,
    mut variables: ResMut<Variables>,
) {
    let Some(slot) = marked_ancestor(change.source, &slots, &parents) else {
        return;
    };
    if variables.get(slot.0).map(|var| var.ty) == Some(VariableType::F32) {
        variables.set_value(slot.0, SndData::Float(change.value));
    }
}

/// An f64 row's number field changed.
pub(super) fn on_f64_value_changed(
    change: On<ValueChange<f64>>,
    slots: Query<&VariableValueSlot>,
    parents: Query<&ChildOf>,
    mut variables: ResMut<Variables>,
) {
    let Some(slot) = marked_ancestor(change.source, &slots, &parents) else {
        return;
    };
    if variables.get(slot.0).map(|var| var.ty) == Some(VariableType::F64) {
        variables.set_value(slot.0, SndData::Double(change.value));
    }
}
