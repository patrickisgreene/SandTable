//! Editable-label interaction observers.
use bevy::{
    input::{ButtonState, keyboard::KeyboardInput},
    input_focus::{AutoFocus, FocusedInput},
    prelude::*,
    text::{EditableText, TextEdit},
    ui_widgets::Activate,
};

use super::*;

/// Switches to the edit row, seeds the input with the current committed value (selecting it
/// all), and focuses it -- `AutoFocus` fires its focus-grab on insert, so re-inserting it here
/// each time (rather than leaving it on permanently) is what makes it refire on every edit.
pub fn start_edit(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    mut view_rows: Query<&mut Node, (With<ViewRow>, Without<EditRow>)>,
    mut edit_rows: Query<&mut Node, (With<EditRow>, Without<ViewRow>)>,
    values: Query<&EditableLabelValue>,
    mut inputs: Query<&mut EditableText, With<LabelInput>>,
    mut commands: Commands,
) {
    let Some(root) = widget_root(activate.entity, &parents) else {
        return;
    };
    let Ok(value) = values.get(root) else {
        return;
    };
    let text = value.0.clone();

    for descendant in children_of.iter_descendants(root) {
        if let Ok(mut node) = view_rows.get_mut(descendant) {
            node.display = Display::None;
        }
        if let Ok(mut node) = edit_rows.get_mut(descendant) {
            node.display = Display::Flex;
        }
        if let Ok(mut input) = inputs.get_mut(descendant) {
            input.queue_edit(TextEdit::SelectAll);
            input.queue_edit(TextEdit::Insert(text.clone().into()));
            commands.entity(descendant).insert(AutoFocus);
        }
    }
}

/// Commits the input's current text as the new value and swaps back to the view row.
pub fn accept_edit(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    mut view_rows: Query<&mut Node, (With<ViewRow>, Without<EditRow>)>,
    mut edit_rows: Query<&mut Node, (With<EditRow>, Without<ViewRow>)>,
    mut values: Query<&mut EditableLabelValue>,
    inputs: Query<&EditableText, With<LabelInput>>,
    mut labels: Query<&mut Text, With<LabelText>>,
    mut commands: Commands,
) {
    let Some(root) = widget_root(activate.entity, &parents) else {
        return;
    };

    let Some(new_value) = children_of.iter_descendants(root).find_map(|entity| {
        inputs
            .get(entity)
            .ok()
            .map(|input| input.value().to_string())
    }) else {
        return;
    };

    if let Ok(mut value) = values.get_mut(root) {
        value.0 = new_value.clone();
    }

    for descendant in children_of.iter_descendants(root) {
        if let Ok(mut node) = view_rows.get_mut(descendant) {
            node.display = Display::Flex;
        }
        if let Ok(mut node) = edit_rows.get_mut(descendant) {
            node.display = Display::None;
        }
        if let Ok(mut text) = labels.get_mut(descendant) {
            text.0 = new_value.clone();
        }
        if inputs.contains(descendant) {
            commands.entity(descendant).remove::<AutoFocus>();
        }
    }
}

/// Discards the input's text and swaps back to the view row unchanged.
pub fn cancel_edit(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    mut view_rows: Query<&mut Node, (With<ViewRow>, Without<EditRow>)>,
    mut edit_rows: Query<&mut Node, (With<EditRow>, Without<ViewRow>)>,
    label_inputs: Query<(), With<LabelInput>>,
    mut commands: Commands,
) {
    let Some(root) = widget_root(activate.entity, &parents) else {
        return;
    };

    for descendant in children_of.iter_descendants(root) {
        if let Ok(mut node) = view_rows.get_mut(descendant) {
            node.display = Display::Flex;
        }
        if let Ok(mut node) = edit_rows.get_mut(descendant) {
            node.display = Display::None;
        }
        if label_inputs.contains(descendant) {
            commands.entity(descendant).remove::<AutoFocus>();
        }
    }
}

/// Commits the edit when Enter is pressed while the input is focused, by firing `Activate` at
/// the row's accept button -- the exact same code path as clicking it (see [`accept_edit`] and
/// [`AcceptButton`]). Attached to the input itself (`on(...)` in `editable_label`), which works
/// because `FocusedInput` is an entity event targeted at whatever currently has focus.
pub fn accept_on_enter(
    key_input: On<FocusedInput<KeyboardInput>>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    inputs: Query<(), With<LabelInput>>,
    accepts: Query<(), With<AcceptButton>>,
    mut commands: Commands,
) {
    if key_input.input.state != ButtonState::Pressed
        || key_input.input.repeat
        || key_input.input.key_code != KeyCode::Enter
    {
        return;
    }
    let input = key_input.event_target();
    if !inputs.contains(input) {
        return;
    }

    // input -> container -> edit row; fire its accept button.
    let Some(container) = parents.get(input).ok().map(|parent| parent.parent()) else {
        return;
    };
    let Some(edit_row) = parents.get(container).ok().map(|parent| parent.parent()) else {
        return;
    };
    let Ok(row_children) = children_of.get(edit_row) else {
        return;
    };
    for &sibling in row_children {
        if accepts.contains(sibling) {
            commands.trigger(Activate { entity: sibling });
        }
    }
}

/// Two hops up from a button in either row (button -> row -> widget root).
fn widget_root(button: Entity, parents: &Query<&ChildOf>) -> Option<Entity> {
    let row = parents.get(button).ok()?.parent();
    Some(parents.get(row).ok()?.parent())
}
