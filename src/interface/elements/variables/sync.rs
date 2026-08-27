use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
};

use bevy::{
    prelude::*,
    reflect::{GetPath, TypePath},
    text::EditableText,
};
use smol_str::SmolStr;
use snd_file::{
    SndData,
    properties::{PropertiesEdit, PropertiesEditOperations},
};

use super::{
    VariableId, VariableRowsContainer, VariableType, Variables, VariablesPanel,
    data::is_variables_property_key,
    observers::marked_ancestor,
    row::{VariableRow, VariableRowType, VariableValueSlot, variable_row},
};
use crate::{
    edit::persistence::PropertiesWriter,
    elements::{ActivePanel, NodeProperties, NodeTypePath, PanelKind, RespawnNodeBody},
    graph::{
        NodeRegistry,
        nodes::{VariableInput, VariableOutput},
    },
    widgets::{EditableLabelValue, LabelText, type_input},
};

/// Keeps every `VariableInput`/`VariableOutput` card's own `entries` field in step with the
/// current [`Variables`] list -- reflect-path-set directly on the node reconstructed from its
/// card's current [`NodeProperties`], then re-serialized back into it (see
/// `widgets::node::properties::respawn_body` for the same pattern) -- triggering a body respawn
/// ([`RespawnNodeBody`]) only when they actually differ. A pure value edit changes `Variables`
/// (so `is_changed()` fires) but never changes the desired `entries`, so this is a no-op for it --
/// that's what keeps a value edit from respawning every variable node's ports. Also covers a
/// `VariableInput`/`VariableOutput` card dropped onto the canvas *after* variables already exist
/// (it would otherwise sit portless until the next structural change).
pub(super) fn sync_variable_node_ports(
    variables: Res<Variables>,
    mut cards: Query<(Entity, Ref<NodeTypePath>, &mut NodeProperties)>,
    registry: NodeRegistry,
    mut commands: Commands,
) {
    let input_path = <VariableInput as TypePath>::type_path();
    let output_path = <VariableOutput as TypePath>::type_path();
    let variables_changed = variables.is_changed();

    let desired: BTreeMap<SmolStr, VariableType> = variables
        .iter()
        .filter(|v| !v.name.is_empty())
        .map(|v| (v.name.clone(), v.ty))
        .collect();

    for (card, type_path, mut properties) in &mut cards {
        if type_path.0.as_str() != input_path && type_path.0.as_str() != output_path {
            continue;
        }
        if !variables_changed && !type_path.is_added() {
            continue;
        }

        let Some(mut node) = registry.get_descriptor(&type_path.0, &properties.0) else {
            continue;
        };
        let Ok(entries) = node.path_mut::<BTreeMap<SmolStr, VariableType>>("entries") else {
            continue;
        };
        if *entries == desired {
            continue;
        }
        *entries = desired.clone();
        properties.0 = registry.to_node_data(&*node);
        commands.trigger(RespawnNodeBody { entity: card });
    }
}

/// Shows/hides the variables panel based on whether it's the currently active tab.
pub(super) fn sync_variables_panel_visibility(
    active: Res<ActivePanel>,
    mut panel: Query<&mut Node, With<VariablesPanel>>,
) {
    if !active.is_changed() {
        return;
    }
    if let Ok(mut node) = panel.single_mut() {
        node.display = if active.0 == Some(PanelKind::Variables) {
            Display::Flex
        } else {
            Display::None
        };
    }
}

/// Reconciles the row list against [`Variables`] -- never a wholesale respawn, since none of
/// `editable_label`/`enum_select`/`type_input` accept an initial value, so respawning every row
/// would blank whatever the user is mid-editing in any *other* row. Despawns rows whose variable
/// is gone, rebuilds just the value slot for rows whose type changed (name/type-select survive
/// untouched), and spawns a fresh row for any variable that doesn't have one yet.
pub(super) fn sync_variable_rows(
    variables: Res<Variables>,
    container: Query<Entity, With<VariableRowsContainer>>,
    rows: Query<(Entity, &VariableRow, &VariableRowType)>,
    value_slots: Query<Entity, With<VariableValueSlot>>,
    children_of: Query<&Children>,
    mut commands: Commands,
) {
    if !variables.is_changed() {
        return;
    }
    let Ok(container) = container.single() else {
        return;
    };

    for (row_entity, row, _) in &rows {
        if variables.get(row.0).is_none() {
            commands.entity(row_entity).despawn();
        }
    }

    for (row_entity, row, row_ty) in &rows {
        let Some(var) = variables.get(row.0) else {
            continue;
        };
        if row_ty.0 == var.ty {
            continue;
        }
        if let Some(slot) = children_of
            .iter_descendants(row_entity)
            .find(|&e| value_slots.contains(e))
        {
            if let Ok(slot_children) = children_of.get(slot) {
                for child in slot_children.iter() {
                    commands.entity(child).despawn();
                }
            }
            commands
                .entity(slot)
                .queue_spawn_related_scenes::<Children>(bsn_list![{
                    type_input(var.ty.as_primitive())
                }]);
        }
        commands.entity(row_entity).insert(VariableRowType(var.ty));
    }

    let existing_ids: HashSet<VariableId> = rows.iter().map(|(_, row, _)| row.0).collect();
    for var in variables.iter() {
        if !existing_ids.contains(&var.id) {
            commands
                .entity(container)
                .queue_spawn_related_scenes::<Children>(bsn_list![variable_row(
                    var.id, &var.name, var.ty
                )]);
        }
    }
}

/// Captures committed renames from each row's name field -- [`editable_label`] only writes
/// [`EditableLabelValue`] on its explicit accept (never per keystroke), so polling `is_changed()`
/// here sees exactly one change per commit. A rename colliding with another variable's name is
/// rejected ([`Variables::set_name`]); since the widget already applied the edit to itself
/// locally, both its stored value and its displayed label get snapped back here.
///
/// Runs before [`sync_variable_rows`]/[`sync_variable_node_ports`] (see `plugin`) so a rename's
/// row/port updates land in the same frame as the commit.
pub(super) fn sync_variable_names(
    mut labels: Query<(Entity, &mut EditableLabelValue)>,
    rows: Query<&VariableRow>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    mut texts: Query<&mut Text, With<LabelText>>,
    mut variables: ResMut<Variables>,
) {
    // Snapshot first: the reject path writes back through this same query, which can't happen
    // while it's still being iterated.
    let committed: Vec<(Entity, String)> = labels
        .iter_mut()
        .filter(|(_, value)| value.is_changed())
        .map(|(entity, value)| (entity, value.0.clone()))
        .collect();

    for (label_entity, new_name) in committed {
        let Some(row) = marked_ancestor(label_entity, &rows, &parents) else {
            continue;
        };
        let Some(var) = variables.get(row.0) else {
            continue; // deleted mid-edit; sync_variable_rows despawns its row
        };
        if var.name.as_str() == new_name.as_str() {
            continue; // nothing new -- also settles this system's own snap-back echo below
        }

        let old_name = var.name.to_string();
        if variables.set_name(row.0, new_name) {
            continue;
        }

        if let Ok((_, mut value)) = labels.get_mut(label_entity) {
            value.0 = old_name.clone();
        }
        for descendant in children_of.iter_descendants(label_entity) {
            if let Ok(mut text) = texts.get_mut(descendant) {
                text.0 = old_name.clone();
            }
        }
    }
}

/// Captures live text values for text-edited types (`String`/`Path`/`Json`/`Ron`). Their
/// editors are plain `FeathersTextInput`s, which emit no `ValueChange` in this bevy version --
/// typing only mutates their `EditableText` -- so there is no commit step to observe and the
/// buffer itself is polled instead. This is a pure *value* edit by construction: it changes
/// neither the port names nor a row's structure, so both downstream diff-based systems no-op on
/// it (see `sync_variable_rows`/`sync_variable_node_ports`).
pub(super) fn sync_variable_text_values(
    inputs: Query<(Entity, Ref<EditableText>)>,
    label_roots: Query<(), With<EditableLabelValue>>,
    slots: Query<&VariableValueSlot>,
    rows: Query<&VariableRowType>,
    parents: Query<&ChildOf>,
    mut variables: ResMut<Variables>,
) {
    for (entity, text) in &inputs {
        if !text.is_changed() {
            continue;
        }

        // Classify this input by its ancestors: anything under an `editable_label` root is a
        // row's *name* field (commit-gated, handled by `sync_variable_names`); anything under a
        // [`VariableValueSlot`] is that row's value editor. Numeric inputs mutate an internal
        // `EditableText` too, but those rows fail the `is_text_edited()` gate below.
        let mut slot = None;
        let mut row_ty = None;
        for ancestor in std::iter::once(entity).chain(parents.iter_ancestors(entity)) {
            if label_roots.contains(ancestor) {
                break;
            }
            slot = slot.or_else(|| slots.get(ancestor).ok());
            row_ty = row_ty.or_else(|| rows.get(ancestor).ok().copied());
        }

        let (Some(slot), Some(row_ty)) = (slot, row_ty) else {
            continue;
        };
        if !row_ty.0.is_text_edited() {
            continue;
        }

        let value = text.value().into_iter().collect::<String>();
        let value = match row_ty.0 {
            VariableType::Path => SndData::Path(PathBuf::from(value)),
            _ => SndData::String(value),
        };
        variables.set_value(slot.0, value);
    }
}

/// Mirrors [`Variables`] into the file-wide properties store (see
/// [`Variables::desired_properties`]) whenever it changes -- the file-level counterpart to
/// [`sync_variable_node_ports`] above, and the write-side of what
/// `load::configure::configure_variables` reads back at load time via
/// [`Variables::from_properties`]. Recomputes the whole desired set and diffs it against what's
/// actually stored (scoped to this feature's own keys via [`is_variables_property_key`], so it
/// never touches a property some other feature owns) rather than tracking incremental edits --
/// same "whole-upsert, diff against current" pattern `sync_variable_node_ports`/
/// `widgets::node::persistence_sync` already use.
pub(super) fn sync_variables_to_properties(
    variables: Res<Variables>,
    mut writer: PropertiesWriter,
) {
    if !variables.is_changed() {
        return;
    }
    let Some(current) = writer.current_entries() else {
        return;
    };

    let desired = variables.desired_properties();
    let current: BTreeMap<SmolStr, SndData> = current
        .iter()
        .filter(|(k, _)| is_variables_property_key(k))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    if current == desired {
        return;
    }

    let mut ops = PropertiesEditOperations::new();
    for key in current.keys() {
        if !desired.contains_key(key) {
            ops.push(PropertiesEdit::Remove(key.clone()));
        }
    }
    for (key, value) in &desired {
        if current.get(key) != Some(value) {
            ops.push(PropertiesEdit::Insert(key.clone(), value.clone()));
        }
    }

    writer.apply(ops);
}
