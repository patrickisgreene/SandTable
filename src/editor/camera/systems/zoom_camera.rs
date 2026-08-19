use bevy::{
    input::mouse::{AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
    window::PrimaryWindow,
};

use crate::core::EditorCamera;

/// Trackpad `Pixel`-unit scroll deltas are ~2 orders of magnitude larger than
/// mouse-wheel `Line` deltas; normalize pixel deltas to line-equivalents so
/// both feel the same.
const PIXELS_PER_LINE: f32 = 100.0;
const ZOOM_SPEED: f32 = 0.1;
const MIN_SCALE: f32 = 0.05;
const MAX_SCALE: f32 = 20.0;

// Cursor-anchored zoom: the world point under the cursor stays fixed on
// screen as the scale changes.
pub fn zoom_camera(
    mut camera: Query<(&mut Transform, &mut Projection), With<EditorCamera>>,
    window: Query<&Window, With<PrimaryWindow>>,
    scroll: Res<AccumulatedMouseScroll>,
) {
    if scroll.delta == Vec2::ZERO {
        return;
    }
    let Ok(window) = window.single() else {
        return;
    };
    let Some(cursor_px) = window.cursor_position() else {
        return;
    };
    let Ok((mut transform, mut projection)) = camera.single_mut() else {
        return;
    };
    let Projection::Orthographic(ortho) = &mut *projection else {
        return;
    };

    let lines = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / PIXELS_PER_LINE,
    };
    let new_scale = (ortho.scale * (-lines * ZOOM_SPEED).exp()).clamp(MIN_SCALE, MAX_SCALE);

    let window_size = Vec2::new(window.width(), window.height());
    let offset = Vec2::new(
        cursor_px.x - window_size.x / 2.0,
        -(cursor_px.y - window_size.y / 2.0),
    );
    let camera_pos = transform.translation.xy();
    let world_under_cursor = camera_pos + offset * ortho.scale;
    let new_camera_pos = world_under_cursor - offset * new_scale;

    transform.translation = new_camera_pos.extend(transform.translation.z);
    ortho.scale = new_scale;
}
