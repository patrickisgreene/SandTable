use bevy::{
    ecs::hierarchy::ChildOf,
    input::mouse::AccumulatedMouseMotion,
    picking::{hover::HoverMap, pointer::PointerId},
    prelude::*,
    window::PrimaryWindow,
};

use crate::{core::EditorCamera, widgets::NodeHeader};

// Panning is driven by a plain left-click drag with no modifier. If the drag starts on a node
// card's header (or one of its descendants, e.g. the title or collapse toggle -- the same
// entities `drag_card` reacts to) rather than the canvas, panning is suppressed for the rest of
// the gesture (latched via `blocked`, since the cursor can drift off the card mid-drag without
// changing what the drag is actually doing). This checks for `NodeHeader` specifically rather
// than "is anything hovered at all", since other picking backends (e.g. the grid's own full-
// window node) can still register a hit there without actually being drag-conflicting.
#[allow(clippy::too_many_arguments)]
pub fn pan_camera(
    mut camera: Query<(&mut Transform, &Projection), With<EditorCamera>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mouse_button: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    hover_map: Res<HoverMap>,
    headers: Query<(), With<NodeHeader>>,
    parents: Query<&ChildOf>,
    mut blocked: Local<bool>,
) {
    if mouse_button.just_pressed(MouseButton::Left) {
        *blocked = hover_map.get(&PointerId::Mouse).is_some_and(|hits| {
            hits.keys().any(|&entity| {
                headers.contains(entity)
                    || parents.iter_ancestors(entity).any(|e| headers.contains(e))
            })
        });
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
    let Ok(window) = window.single() else {
        return;
    };

    // `motion.delta` is in physical pixels (raw device motion), while `scale`
    // is world units per *logical* pixel, so divide out the scale factor.
    let delta_world =
        Vec2::new(motion.delta.x, -motion.delta.y) * ortho.scale / window.scale_factor();
    transform.translation -= delta_world.extend(0.0);
}
