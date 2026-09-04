use bevy::{
    feathers::{
        controls::FeathersMenuItem,
        theme::{ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    ui_widgets::{Activate, ValueChange},
};
use snd_app::core::{VariableId, VariableTypeId};
use snd_controls::UiType;
use snd_file::RawValue;

use super::{
    VariableTypeRegistry, Variables,
    row::{VariableRow, VariableValueSlot},
};

/// Appends a new variable using the first registered type; row synchronization renders it.
pub(super) fn add_variable(
    _activate: On<Activate>,
    registry: Res<VariableTypeRegistry>,
    mut variables: ResMut<Variables>,
) {
    let Some(descriptor) = registry.default_type() else {
        return;
    };
    variables.push(descriptor.id.clone(), (descriptor.default_value)());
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

/// A registered type was picked; changing type also installs that type's default value.
#[derive(Component, Clone, Default)]
pub(super) struct VariableTypeItem(pub VariableId, pub VariableTypeId);

pub(super) fn variable_type_item(
    variable: VariableId,
    ty: VariableTypeId,
    label: String,
) -> impl Scene {
    bsn! {
        @FeathersMenuItem { @caption: bsn! { Text(label) ThemeTextColor(tokens::BUTTON_TEXT) ThemedText } }
        VariableTypeItem(variable, ty)
        on(on_variable_type_selected)
    }
}

pub(super) fn on_variable_type_selected(
    activate: On<Activate>,
    items: Query<&VariableTypeItem>,
    registry: Res<VariableTypeRegistry>,
    mut variables: ResMut<Variables>,
) {
    let Ok(item) = items.get(activate.entity) else {
        return;
    };
    let Some(descriptor) = registry.get(&item.1) else {
        return;
    };
    variables.set_type(item.0, item.1.clone(), (descriptor.default_value)());
}

fn ui_type(
    variables: &Variables,
    registry: &VariableTypeRegistry,
    id: VariableId,
) -> Option<UiType> {
    registry.get(&variables.get(id)?.ty)?.ui_type
}

/// A bool row's checkbox toggled (`FeathersCheckbox` emits `ValueChange<bool>` on click or on
/// Enter/Space while focused).
pub(super) fn on_bool_value_changed(
    change: On<ValueChange<bool>>,
    slots: Query<&VariableValueSlot>,
    parents: Query<&ChildOf>,
    registry: Res<VariableTypeRegistry>,
    mut variables: ResMut<Variables>,
) {
    let Some(slot) = marked_ancestor(change.source, &slots, &parents) else {
        return;
    };
    if ui_type(&variables, &registry, slot.0) == Some(UiType::Bool) {
        variables.set_value(slot.0, RawValue::from_bool(change.value));
    }
}

/// An i32-or-u32 row's number field changed (`FeathersNumberInput` emits as you type). U32 has
/// no unsigned `NumberFormat`, so it borrows the signed i32 editor -- the conversion dispatches
/// on the variable's actual type, not the event's width.
pub(super) fn on_i32_value_changed(
    change: On<ValueChange<i32>>,
    slots: Query<&VariableValueSlot>,
    parents: Query<&ChildOf>,
    registry: Res<VariableTypeRegistry>,
    mut variables: ResMut<Variables>,
) {
    let Some(slot) = marked_ancestor(change.source, &slots, &parents) else {
        return;
    };
    let ty = ui_type(&variables, &registry, slot.0);
    match ty {
        Some(UiType::I32) => variables.set_value(slot.0, RawValue::from_i32(change.value)),
        Some(UiType::U32) => {
            // The borrowed signed format admits negatives; clamp them to zero.
            variables.set_value(slot.0, RawValue::from_u32(change.value.max(0) as u32));
        },
        _ => {},
    }
}

/// An i64 row's number field changed.
pub(super) fn on_i64_value_changed(
    change: On<ValueChange<i64>>,
    slots: Query<&VariableValueSlot>,
    parents: Query<&ChildOf>,
    registry: Res<VariableTypeRegistry>,
    mut variables: ResMut<Variables>,
) {
    let Some(slot) = marked_ancestor(change.source, &slots, &parents) else {
        return;
    };
    if ui_type(&variables, &registry, slot.0) == Some(UiType::I64) {
        variables.set_value(slot.0, RawValue::from_i64(change.value));
    }
}

/// An f32 row's number field changed.
pub(super) fn on_f32_value_changed(
    change: On<ValueChange<f32>>,
    slots: Query<&VariableValueSlot>,
    parents: Query<&ChildOf>,
    registry: Res<VariableTypeRegistry>,
    mut variables: ResMut<Variables>,
) {
    let Some(slot) = marked_ancestor(change.source, &slots, &parents) else {
        return;
    };
    if ui_type(&variables, &registry, slot.0) == Some(UiType::F32) {
        variables.set_value(slot.0, RawValue::from_f32(change.value));
    }
}

/// An f64 row's number field changed.
pub(super) fn on_f64_value_changed(
    change: On<ValueChange<f64>>,
    slots: Query<&VariableValueSlot>,
    parents: Query<&ChildOf>,
    registry: Res<VariableTypeRegistry>,
    mut variables: ResMut<Variables>,
) {
    let Some(slot) = marked_ancestor(change.source, &slots, &parents) else {
        return;
    };
    if ui_type(&variables, &registry, slot.0) == Some(UiType::F64) {
        variables.set_value(slot.0, RawValue::from_f64(change.value));
    }
}
