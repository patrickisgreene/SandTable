use bevy::{
    ecs::hierarchy::{ChildOf, Children},
    prelude::*,
    ui_widgets::ValueChange,
};

use super::TreeChildren;

/// Shows/hides the sibling `TreeChildren` container two levels up (toggle -> row header -> row
/// wrapper) when a row's disclosure toggle is clicked.
pub(crate) fn collapse_tree_row(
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
