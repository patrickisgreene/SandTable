use bevy::{
    picking::{hover::HoverMap, pointer::PointerId},
    prelude::*,
    window::PrimaryWindow,
};

use crate::{
    AppState, editor::commands::EditorCommandsExt, widgets::context_menu::ContextMenuPanel,
};

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, open_node_picker.run_if(in_state(AppState::Running)));
    }
}

/// Opens the "add node" picker at the cursor when right-clicking empty canvas -- detected the
/// same way `editor::camera::pan_camera` tells a drag-on-canvas from a drag-on-UI apart, via
/// `HoverMap` (nothing hit but the synthetic primary-window entity bevy_picking's window backend
/// always reports). Right-clicking a node card, or anything else already picked, does nothing
/// here. Suppressed entirely while a context menu is already open, so the same click can't stack
/// a second one on top.
pub fn open_node_picker(
    mut commands: Commands,
    mouse_button: Res<ButtonInput<MouseButton>>,
    hover_map: Res<HoverMap>,
    window: Query<(Entity, &Window), With<PrimaryWindow>>,
    menu_open: Query<(), With<ContextMenuPanel>>,
) {
    if !menu_open.is_empty() || !mouse_button.just_pressed(MouseButton::Right) {
        return;
    }
    let Ok((window_entity, window)) = window.single() else {
        return;
    };

    let right_clicked_canvas = hover_map
        .get(&PointerId::Mouse)
        .is_none_or(|hits| hits.keys().all(|&entity| entity == window_entity));
    if !right_clicked_canvas {
        return;
    }
    let Some(position) = window.cursor_position() else {
        return;
    };
    commands.pick_node(position);
}
