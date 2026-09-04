use bevy::{
    input::mouse::{AccumulatedMouseScroll, MouseScrollUnit},
    picking::{hover::HoverMap, pointer::PointerId},
    prelude::*,
    window::PrimaryWindow,
};
use snd_app::core::{ActiveProfileSettings, EditorCamera};

use crate::{CanvasViewport, interface::elements::NodeWorldPosition};

/// Trackpad `Pixel`-unit scroll deltas are ~2 orders of magnitude larger than
/// mouse-wheel `Line` deltas; normalize pixel deltas to line-equivalents so
/// both feel the same.
const PIXELS_PER_LINE: f32 = 100.0;
const ZOOM_SPEED: f32 = 0.1;
const MIN_SCALE: f32 = 0.05;
const MAX_SCALE: f32 = 20.0;

/// True if `entity` (or any of its `ChildOf` ancestors) belongs to a node card, identified by
/// carrying [`NodeWorldPosition`] -- mirrors the ancestor walk in
/// `widgets::node::drag::find_card`, which resolves the same marker for drag gestures.
fn is_on_card(
    entity: Entity,
    parents: &Query<&ChildOf>,
    cards: &Query<(), With<NodeWorldPosition>>,
) -> bool {
    std::iter::once(entity)
        .chain(parents.iter_ancestors(entity))
        .any(|candidate| cards.contains(candidate))
}

// Cursor-anchored zoom: the world point under the cursor stays fixed on screen as the scale
// changes. Blocked while the cursor is over UI chrome (menus, the node picker, panels, etc.),
// same as `pan_camera`'s hover check, but node cards are exempted via `is_on_card` so zooming
// while hovering a card still works -- unlike panning, which a card hit also blocks (dragging a
// card and panning the canvas would otherwise fight over the same gesture).
pub fn zoom_camera(
    mut camera: Query<(&mut Transform, &mut Projection), With<EditorCamera>>,
    window: Query<(Entity, &Window), With<PrimaryWindow>>,
    scroll: Res<AccumulatedMouseScroll>,
    hover_map: Res<HoverMap>,
    parents: Query<&ChildOf>,
    cards: Query<(), With<NodeWorldPosition>>,
    settings: Res<ActiveProfileSettings>,
    viewport: Res<CanvasViewport>,
) {
    if scroll.delta == Vec2::ZERO {
        return;
    }
    let Ok((window_entity, window)) = window.single() else {
        return;
    };
    let blocked = hover_map.get(&PointerId::Mouse).is_some_and(|hits| {
        hits.keys()
            .any(|&entity| entity != window_entity && !is_on_card(entity, &parents, &cards))
    });
    if blocked {
        return;
    }
    let Some(cursor_px) = window.cursor_position() else {
        return;
    };
    if !viewport.contains(cursor_px) {
        return;
    }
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
    let new_scale = (ortho.scale * (-lines * ZOOM_SPEED * settings.zoom_sensitivity).exp())
        .clamp(MIN_SCALE, MAX_SCALE);

    let local_cursor = cursor_px - viewport.origin;
    let offset = Vec2::new(
        local_cursor.x - viewport.size.x / 2.0,
        -(local_cursor.y - viewport.size.y / 2.0),
    );
    let camera_pos = transform.translation.xy();
    let world_under_cursor = camera_pos + offset * ortho.scale;
    let new_camera_pos = world_under_cursor - offset * new_scale;

    transform.translation = new_camera_pos.extend(transform.translation.z);
    ortho.scale = new_scale;
}
