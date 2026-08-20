use bevy::{prelude::*, window::PrimaryWindow};

use super::NodeWorldPosition;
use crate::core::EditorCamera;

/// Converts each card's [`NodeWorldPosition`] into a screen-space [`UiTransform`] every frame,
/// tracking `EditorCamera`'s pan/zoom. Mirrors the inverse of the screen-to-world math in
/// `editor::camera::zoom_camera`.
pub(super) fn sync_card_position(
    camera: Query<(&Transform, &Projection), With<EditorCamera>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut cards: Query<(&NodeWorldPosition, &mut UiTransform)>,
) {
    let Ok((transform, projection)) = camera.single() else {
        return;
    };
    let Projection::Orthographic(ortho) = projection else {
        return;
    };
    let Ok(window) = window.single() else {
        return;
    };

    let camera_pos = transform.translation.xy();
    let window_size = Vec2::new(window.width(), window.height());

    for (world_pos, mut ui_transform) in cards.iter_mut() {
        let offset = (world_pos.0 - camera_pos) / ortho.scale;
        let screen = Vec2::new(
            offset.x + window_size.x / 2.0,
            window_size.y / 2.0 - offset.y,
        );
        ui_transform.translation = Val2::px(screen.x, screen.y);
        ui_transform.scale = Vec2::splat(1.0 / ortho.scale);
    }
}
