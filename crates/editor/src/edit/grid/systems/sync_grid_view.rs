use bevy::{prelude::*, window::PrimaryWindow};
use snd_app::core::EditorCamera;

use crate::edit::grid::GridMaterial;

// Drives the grid shader's `view` uniform from the editor camera's own
// Transform/Projection, since bevy_ui doesn't read a world camera's
// Transform/Projection when rendering UI nodes. Runs every frame (cheap: one
// camera, one grid material) so it also transparently follows window resizes
// and scale-factor changes.
pub fn sync_grid_view(
    camera: Query<(&Transform, &Projection), With<EditorCamera>>,
    window: Query<&Window, With<PrimaryWindow>>,
    grid: Query<&MaterialNode<GridMaterial>>,
    mut materials: ResMut<Assets<GridMaterial>>,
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
    let Ok(handle) = grid.single() else {
        return;
    };
    let Some(mut material) = materials.get_mut(handle.id()) else {
        return;
    };

    let pixels_per_unit = window.scale_factor() / ortho.scale;
    let physical_size = window.physical_size().as_vec2();
    let camera_pos = transform.translation.xy();

    material.view = (physical_size / 2.0 - camera_pos * pixels_per_unit)
        .extend(pixels_per_unit)
        .extend(0.0);
}
