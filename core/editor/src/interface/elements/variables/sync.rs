use std::{collections::HashSet, path::PathBuf};

use bevy::{
    feathers::{
        controls::{FeathersMenu, FeathersMenuButton, FeathersMenuItem, FeathersMenuPopup},
        theme::{ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    text::EditableText,
    ui_widgets::Activate,
};
use snd_app::core::{WorkspaceHandle, WorkspacePath};
use snd_controls::UiType;
use snd_file::{
    RawValue, SndContents,
    oplog::{TargetId, revision_history},
    properties::{PropertiesEdit, PropertiesEditOperations},
};
use snd_graph::{NodeProperties, NodeRegistry, NodeTypePath};

use super::{
    VariableId, VariableRevisionRowsContainer, VariableRowsContainer, VariableTypeRegistry,
    Variables, VariablesPanel,
    observers::{marked_ancestor, variable_type_item},
    row::{VariableRow, VariableRowType, VariableTypeItems, VariableValueSlot, variable_row},
};
use crate::{
    edit::persistence::VariablesWriter,
    elements::{ActivePanel, NodeBody, PanelKind, RespawnNodeBody, revisions::row::revision_row},
    widgets::{EditableLabelValue, LabelText},
};

pub(super) fn sync_variable_revision_rows(
    path: Option<Res<WorkspacePath>>,
    _handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    container: Query<Entity, With<VariableRevisionRowsContainer>>,
    children: Query<&Children>,
    mut commands: Commands,
) {
    let Some(path) = path else { return };
    if !path.is_changed() && !files.is_changed() {
        return;
    }
    let Ok(container) = container.single() else {
        return;
    };
    if let Ok(existing) = children.get(container) {
        for child in existing.iter() {
            commands.entity(child).despawn();
        }
    }
    let target = TargetId::Variables;
    let Ok(history) = revision_history(&path.0, &target) else {
        return;
    };
    let current = history.last().map(|revision| revision.seq);
    for revision in history.iter().rev() {
        let is_current = current == Some(revision.seq);
        let author = revision.author.0.simple().to_string();
        let header = format!(
            "{}  {}  by {}{}",
            revision.seq,
            revision.timestamp.format("%Y-%m-%d %H:%M:%S UTC"),
            &author[..8],
            if is_current { "  · current" } else { "" }
        );
        let count = revision.operations.len();
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![revision_row(
                target.clone(),
                revision.seq,
                header,
                format!("{count} operation{}", if count == 1 { "" } else { "s" }),
                !is_current
            )]);
    }
}

#[derive(Component, Clone, Copy)]
pub(super) struct VariableNodeSelector(Entity);

impl Default for VariableNodeSelector {
    fn default() -> Self { Self(Entity::PLACEHOLDER) }
}

#[derive(Component, Clone, Copy)]
pub(super) struct VariableNodeChoices(Entity);

impl Default for VariableNodeChoices {
    fn default() -> Self { Self(Entity::PLACEHOLDER) }
}

#[derive(Component, Clone, Copy)]
pub(super) struct VariableNodeChoice {
    card:     Entity,
    variable: VariableId,
}

impl Default for VariableNodeChoice {
    fn default() -> Self {
        Self {
            card:     Entity::PLACEHOLDER,
            variable: VariableId::default(),
        }
    }
}

fn variable_node_selector(card: Entity, label: String) -> impl Scene {
    bsn! {
        @FeathersMenu
        VariableNodeSelector(card)
        Children [
            @FeathersMenuButton { @caption: bsn! { Text(label) ThemeTextColor(tokens::BUTTON_TEXT) ThemedText } },
            (@FeathersMenuPopup VariableNodeChoices(card))
        ]
    }
}

fn variable_node_choice(card: Entity, variable: VariableId, label: String) -> impl Scene {
    bsn! {
        @FeathersMenuItem { @caption: bsn! { Text(label) ThemeTextColor(tokens::BUTTON_TEXT) ThemedText } }
        VariableNodeChoice { card, variable }
        on(select_node_variable)
    }
}

fn select_node_variable(
    activate: On<Activate>,
    choices: Query<&VariableNodeChoice>,
    variables: Res<Variables>,
    registry: NodeRegistry,
    mut cards: Query<(&NodeTypePath, &mut NodeProperties)>,
    mut commands: Commands,
) {
    let Ok(choice) = choices.get(activate.entity) else {
        return;
    };
    let Some(variable) = variables.get(choice.variable) else {
        return;
    };
    let Ok((type_path, mut properties)) = cards.get_mut(choice.card) else {
        return;
    };
    let Some(mut node) = registry.get_variable_node(&type_path.0, &properties.0) else {
        return;
    };
    if node.accepts_variable(variable) && node.sync_variable(variable) {
        properties.0 = registry.to_node_data(&*node);
        commands.trigger(RespawnNodeBody {
            entity: choice.card,
        });
    }
}

pub(super) fn sync_variable_nodes(
    variables: Res<Variables>,
    mut cards: Query<(Entity, Ref<NodeTypePath>, &mut NodeProperties)>,
    registry: NodeRegistry,
    mut commands: Commands,
) {
    let variables_changed = variables.is_changed();
    for (entity, type_path, mut properties) in &mut cards {
        if !variables_changed && !type_path.is_added() {
            continue;
        }
        let Some(mut node) = registry.get_variable_node(&type_path.0, &properties.0) else {
            continue;
        };
        let selected = variables
            .get(node.variable_id())
            .filter(|variable| node.accepts_variable(variable))
            .or_else(|| {
                variables
                    .iter()
                    .find(|variable| node.accepts_variable(variable))
            });
        let changed = selected.is_some_and(|variable| node.sync_variable(variable));
        if changed {
            properties.0 = registry.to_node_data(&*node);
            commands.trigger(RespawnNodeBody { entity });
        }
    }
}

pub(super) fn sync_variable_node_selectors(
    variables: Res<Variables>,
    cards: Query<(Entity, &NodeTypePath, &NodeProperties)>,
    bodies: Query<Entity, With<NodeBody>>,
    selectors: Query<(Entity, &VariableNodeSelector)>,
    children_of: Query<&Children>,
    registry: NodeRegistry,
    mut commands: Commands,
) {
    for (card, type_path, properties) in &cards {
        let Some(node) = registry.get_variable_node(&type_path.0, &properties.0) else {
            continue;
        };
        let Some(body) = children_of
            .iter_descendants(card)
            .find(|entity| bodies.contains(*entity))
        else {
            continue;
        };
        if let Some((selector, _)) = selectors.iter().find(|(_, selector)| selector.0 == card) {
            if !variables.is_changed() {
                continue;
            }
            commands.entity(selector).despawn();
        }
        let selected_label = variables
            .get(node.variable_id())
            .map(|variable| variable.name.to_string())
            .unwrap_or_else(|| "Select variable".to_string());
        commands
            .entity(body)
            .queue_spawn_related_scenes::<Children>(bsn_list![variable_node_selector(
                card,
                selected_label
            )]);
    }
}

pub(super) fn seed_variable_node_choices(
    popups: Query<(Entity, &VariableNodeChoices), Added<VariableNodeChoices>>,
    cards: Query<(&NodeTypePath, &NodeProperties)>,
    variables: Res<Variables>,
    registry: NodeRegistry,
    mut commands: Commands,
) {
    for (popup, choices) in &popups {
        let Ok((type_path, properties)) = cards.get(choices.0) else {
            continue;
        };
        let Some(node) = registry.get_variable_node(&type_path.0, &properties.0) else {
            continue;
        };
        for variable in variables
            .iter()
            .filter(|variable| node.accepts_variable(variable))
        {
            commands
                .entity(popup)
                .queue_spawn_related_scenes::<Children>(bsn_list![variable_node_choice(
                    choices.0,
                    variable.id,
                    variable.name.to_string()
                )]);
        }
    }
}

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

pub(super) fn seed_variable_type_items(
    popups: Query<(Entity, &VariableTypeItems), Added<VariableTypeItems>>,
    registry: Res<VariableTypeRegistry>,
    mut commands: Commands,
) {
    for (entity, popup) in &popups {
        for descriptor in registry.iter() {
            commands
                .entity(entity)
                .queue_spawn_related_scenes::<Children>(bsn_list![variable_type_item(
                    popup.0,
                    descriptor.id.clone(),
                    descriptor.label.clone()
                )]);
        }
    }
}

pub(super) fn sync_variable_rows(
    variables: Res<Variables>,
    registry: Res<VariableTypeRegistry>,
    container: Query<Entity, With<VariableRowsContainer>>,
    rows: Query<(Entity, &VariableRow, &VariableRowType)>,
    mut commands: Commands,
) {
    if !variables.is_changed() {
        return;
    }
    let Ok(container) = container.single() else {
        return;
    };
    for (entity, row, _) in &rows {
        if variables.get(row.0).is_none() {
            commands.entity(entity).despawn();
        }
    }
    for (entity, row, row_type) in &rows {
        let Some(variable) = variables.get(row.0) else {
            continue;
        };
        if row_type.0 != variable.ty {
            commands.entity(entity).despawn();
        }
    }
    let existing: HashSet<_> = rows
        .iter()
        .filter_map(|(_, row, ty)| {
            variables
                .get(row.0)
                .filter(|variable| variable.ty == ty.0)
                .map(|_| row.0)
        })
        .collect();
    for variable in variables.iter() {
        if existing.contains(&variable.id) {
            continue;
        }
        let Some(descriptor) = registry.get(&variable.ty) else {
            warn!("variable type '{}' is not registered", variable.ty);
            continue;
        };
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![variable_row(
                variable.id,
                &variable.name,
                descriptor,
                &variable.value
            )]);
    }
}

pub(super) fn sync_variable_names(
    mut labels: Query<(Entity, &mut EditableLabelValue)>,
    rows: Query<&VariableRow>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    mut texts: Query<&mut Text, With<LabelText>>,
    mut variables: ResMut<Variables>,
) {
    let committed: Vec<_> = labels
        .iter_mut()
        .filter(|(_, value)| value.is_changed())
        .map(|(entity, value)| (entity, value.0.clone()))
        .collect();
    for (entity, name) in committed {
        let Some(row) = marked_ancestor(entity, &rows, &parents) else {
            continue;
        };
        let Some(variable) = variables.get(row.0) else {
            continue;
        };
        if variable.name == name {
            continue;
        }
        let old = variable.name.to_string();
        if variables.set_name(row.0, name) {
            continue;
        }
        if let Ok((_, mut value)) = labels.get_mut(entity) {
            value.0 = old.clone();
        }
        for descendant in children_of.iter_descendants(entity) {
            if let Ok(mut text) = texts.get_mut(descendant) {
                text.0 = old.clone();
            }
        }
    }
}

pub(super) fn sync_variable_text_values(
    inputs: Query<(Entity, Ref<EditableText>)>,
    label_roots: Query<(), With<EditableLabelValue>>,
    slots: Query<&VariableValueSlot>,
    parents: Query<&ChildOf>,
    registry: Res<VariableTypeRegistry>,
    mut variables: ResMut<Variables>,
) {
    for (entity, text) in &inputs {
        if !text.is_changed() {
            continue;
        }
        if std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .any(|e| label_roots.contains(e))
        {
            continue;
        }
        let Some(slot) = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .find_map(|e| slots.get(e).ok())
        else {
            continue;
        };
        let Some(variable) = variables.get(slot.0) else {
            continue;
        };
        let Some(ui_type) = registry
            .get(&variable.ty)
            .and_then(|descriptor| descriptor.ui_type)
        else {
            continue;
        };
        if !matches!(
            ui_type,
            UiType::String | UiType::Path | UiType::Json | UiType::Ron
        ) {
            continue;
        }
        let text = text.value().into_iter().collect::<String>();
        let value = if ui_type == UiType::Path {
            RawValue::from_path(PathBuf::from(text))
        } else {
            RawValue::from_string(text)
        };
        variables.set_value(slot.0, value);
    }
}

pub(super) fn sync_variables_to_storage(variables: Res<Variables>, mut writer: VariablesWriter) {
    if !variables.is_changed() {
        return;
    }
    let Some(current) = writer.current_entries() else {
        return;
    };
    let desired = variables.desired_storage();
    if current == &desired {
        return;
    }
    let mut ops = PropertiesEditOperations::new();
    for key in current.keys().filter(|key| !desired.contains_key(*key)) {
        ops.push(PropertiesEdit::Remove(key.clone()));
    }
    for (key, value) in desired {
        if current.get(&key) != Some(&value) {
            ops.push(PropertiesEdit::Insert(key, value));
        }
    }
    writer.apply(ops);
}
