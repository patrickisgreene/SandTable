//! Tree-row collapse behavior.
use bevy::{
    ecs::hierarchy::{ChildOf, Children},
    prelude::*,
    ui_widgets::{Checkbox, ToggleChecked, ValueChange},
};

use super::TreeChildren;

/// Shows/hides the sibling `TreeChildren` container two levels up (toggle -> row header -> row
/// wrapper) when a row's disclosure toggle is clicked.
pub fn collapse_tree_row(
    change: On<ValueChange<bool>>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    mut containers: Query<&mut Node, With<TreeChildren>>,
) {
    let Ok(row_header) = parents.get(change.source) else {
        return;
    };
    let Ok(row) = parents.get(row_header.parent()) else {
        return;
    };
    let Ok(siblings) = children_of.get(row.parent()) else {
        return;
    };
    for &sibling in siblings {
        if let Ok(mut node) = containers.get_mut(sibling) {
            node.display = if change.value {
                Display::Flex
            } else {
                Display::None
            };
        }
    }
}

/// Lets a click anywhere on a row's header (not just its tiny chevron) expand/collapse it, by
/// forwarding to the header's own disclosure toggle -- its first child, if that child is one (a
/// leaf row's header has a plain spacer there instead, see `tree_toggle_spacer`, so this is a
/// no-op for leaves). Attach alongside [`collapse_tree_row`]/`checkbox_self_update`, which stay
/// on the toggle itself.
///
/// Never double-fires for a click landing on the toggle directly: `bevy_ui_widgets`'s own
/// `checkbox_on_pointer_click` already claims the event (`click.propagate(false)`) right there
/// before it would bubble up to this observer on the header.
pub fn toggle_row_on_click(
    mut click: On<Pointer<Click>>,
    children_of: Query<&Children>,
    toggles: Query<(), With<Checkbox>>,
    mut commands: Commands,
) {
    let Some(&toggle) = children_of
        .get(click.entity)
        .ok()
        .and_then(|children| children.first())
    else {
        return;
    };
    if !toggles.contains(toggle) {
        return;
    }
    click.propagate(false);
    commands.trigger(ToggleChecked { entity: toggle });
}
