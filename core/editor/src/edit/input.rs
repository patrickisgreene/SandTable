use bevy::{
    picking::{hover::HoverMap, pointer::PointerId},
    prelude::*,
    window::PrimaryWindow,
};
use snd_app::RunningState;

use crate::{
    CanvasViewport, edit::commands::EditorCommandsExt, widgets::backdrop::DarkenedBackdrop,
};

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            open_node_picker.run_if(in_state(RunningState::Edit)),
        );
    }
}

/// Opens the "add node" picker at the cursor when right-clicking empty canvas -- detected the
/// same way `editor::camera::pan_camera` tells a drag-on-canvas from a drag-on-UI apart, via
/// `HoverMap` (nothing hit but the synthetic primary-window entity bevy_picking's window backend
/// always reports). Right-clicking a node card, or anything else already picked, does nothing
/// here. Suppressed entirely while a backdrop is already showing (a context menu, or
/// `file_panel`'s dropdown), so the same click can't stack a second modal on top. Checks
/// `Display` rather than just presence, since unlike a context menu (spawned fresh per use and
/// despawned on dismiss), `file_panel`'s backdrop is a persistent entity that's merely hidden via
/// `Display::None` most of the time -- it would otherwise always count as "open".
pub fn open_node_picker(
    mut commands: Commands,
    mouse_button: Res<ButtonInput<MouseButton>>,
    hover_map: Res<HoverMap>,
    window: Query<(Entity, &Window), With<PrimaryWindow>>,
    backdrops: Query<&Node, With<DarkenedBackdrop>>,
    viewport: Res<CanvasViewport>,
) {
    let menu_open = backdrops.iter().any(|node| node.display != Display::None);
    if menu_open || !mouse_button.just_pressed(MouseButton::Right) {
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
    if !viewport.contains(position) {
        return;
    }
    commands.pick_node(position);
}
