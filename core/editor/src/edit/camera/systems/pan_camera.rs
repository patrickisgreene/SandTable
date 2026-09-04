use bevy::{
    input::mouse::AccumulatedMouseMotion,
    picking::{hover::HoverMap, pointer::PointerId},
    prelude::*,
    window::PrimaryWindow,
};
use snd_app::core::{ActiveProfileSettings, EditorCamera};

use crate::CanvasViewport;

// Panning is driven by a plain left-click drag with no modifier. If the drag starts on any
// picked UI element (a node card's header/body/ports, a future button, etc.) rather than the
// canvas, panning is suppressed for the rest of the gesture (latched via `blocked`, since the
// cursor can drift off the widget mid-drag without changing what the drag is actually doing).
// `bevy_picking`'s window backend always reports a synthetic hit for the primary window entity
// itself at the lowest layer, so that entity is excluded here rather than treated as a block.
// Background/canvas entities above it (e.g. the grid, see `spawn_grid`) opt out of picking via
// `Pickable::IGNORE` so they don't count as a hit either.
pub fn pan_camera(
    mut camera: Query<(&mut Transform, &Projection), With<EditorCamera>>,
    window: Query<(Entity, &Window), With<PrimaryWindow>>,
    mouse_button: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    hover_map: Res<HoverMap>,
    settings: Res<ActiveProfileSettings>,
    viewport: Res<CanvasViewport>,
    mut blocked: Local<bool>,
) {
    let Ok((window_entity, window)) = window.single() else {
        return;
    };

    if mouse_button.just_pressed(MouseButton::Left) {
        if window
            .cursor_position()
            .is_none_or(|cursor| !viewport.contains(cursor))
        {
            *blocked = true;
            return;
        }
        *blocked = hover_map
            .get(&PointerId::Mouse)
            .is_some_and(|hits| hits.keys().any(|&entity| entity != window_entity));
    }

    if !mouse_button.pressed(MouseButton::Left) || motion.delta == Vec2::ZERO || *blocked {
        return;
    }
    let Ok((mut transform, projection)) = camera.single_mut() else {
        return;
    };
    let Projection::Orthographic(ortho) = projection else {
        return;
    };

    // `motion.delta` is in physical pixels (raw device motion), while `scale`
    // is world units per *logical* pixel, so divide out the scale factor.
    let delta_world =
        Vec2::new(motion.delta.x, -motion.delta.y) * ortho.scale * settings.pan_sensitivity
            / window.scale_factor();
    transform.translation -= delta_world.extend(0.0);
}
