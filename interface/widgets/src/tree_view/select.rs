//! Tree-row selection behavior.
use bevy::{prelude::*, ui::Selected};

use super::TreeRowPath;

/// Selects a leaf row on click, clearing any previously selected row -- at most one row is
/// `Selected` at a time app-wide (only one dialog can be open, per `RunningState::Dialog`).
/// Styling is entirely handled by Feathers' own `ListViewPlugin`, which already restyles a
/// `FeathersListRow` based on `Has<Selected>` -- this observer only needs to move the marker.
/// Attached alongside [`super::toggle_row_on_click`] (see `tree_row`), only on rows built with
/// `selectable: true`.
pub fn select_tree_row(
    mut click: On<Pointer<Click>>,
    selected: Query<Entity, With<Selected>>,
    rows: Query<(), With<TreeRowPath>>,
    mut commands: Commands,
) {
    if !rows.contains(click.entity) {
        return;
    }
    click.propagate(false);
    for old in &selected {
        commands.entity(old).remove::<Selected>();
    }
    commands.entity(click.entity).insert(Selected);
}
