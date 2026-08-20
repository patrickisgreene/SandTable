use bevy::prelude::*;

use crate::{AppState, editor::commands::EditorCommandsExt, widgets::NodePickerPanel};

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, toggle_node_menu.run_if(in_state(AppState::Running)));
    }
}

pub fn toggle_node_menu(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    query: Query<Entity, With<NodePickerPanel>>,
) {
    if keys.just_pressed(KeyCode::Space) {
        if query.is_empty() {
            commands.pick_node();
        }
    }
}
