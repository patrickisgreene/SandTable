use bevy::{input::mouse::AccumulatedMouseMotion, prelude::*, window::PrimaryWindow};

use crate::core::EditorCamera;

// Panning is driven by a plain left-click drag with no modifier. There are no
// pickable graph-node widgets yet (the grid itself sets `Pickable::IGNORE`),
// so this can't yet conflict with node selection/dragging - once graph nodes
// are pickable, this will need to only pan when the drag didn't start on one.
pub fn pan_camera(
    mut camera: Query<(&mut Transform, &Projection), With<EditorCamera>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mouse_button: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
) {
    if !mouse_button.pressed(MouseButton::Left) || motion.delta == Vec2::ZERO {
        return;
    }
    let Ok((mut transform, projection)) = camera.single_mut() else {
        return;
    };
    let Projection::Orthographic(ortho) = projection else {
        return;
    };
    let Ok(window) = window.single() else {
        return;
    };

    // `motion.delta` is in physical pixels (raw device motion), while `scale`
    // is world units per *logical* pixel, so divide out the scale factor.
    let delta_world =
        Vec2::new(motion.delta.x, -motion.delta.y) * ortho.scale / window.scale_factor();
    transform.translation -= delta_world.extend(0.0);
}
