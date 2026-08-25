use bevy::{ecs::hierarchy::ChildOf, prelude::*};

use crate::app::core::EditorCamera;

/// Hit-target diameter of the corner resize handle -- deliberately bigger than
/// [`RESIZE_HANDLE_BORDER_WIDTH`] alone would suggest, straddling the card's own bottom-right
/// corner so half of it overlaps the card (see `super::resize_handle`'s docs) for a grabbable
/// area without widening what's actually drawn.
pub(super) const RESIZE_HANDLE_SIZE: f32 = 18.0;

/// Thickness of the two visible border edges (right, bottom) that hint at the handle.
pub(super) const RESIZE_HANDLE_BORDER_WIDTH: f32 = 2.0;

/// Floors on how small a resizable card can be dragged, so a fast drag can't collapse it to
/// nothing (or negative size, which taffy's layout solver won't accept).
const MIN_NODE_WIDTH: f32 = 140.0;
const MIN_NODE_HEIGHT: f32 = 60.0;

/// Locks in the card's current laid-out size as an explicit `Node::width`/`Node::height` the
/// moment a resize drag starts -- until then they're `Val::Auto` (see `node_card`), so a
/// resizable card looks exactly like a non-resizable one right up until it's actually resized.
/// From here on, [`resize_card`] just adds the drag delta onto these explicit values.
pub(super) fn start_resize_drag(
    drag: On<Pointer<DragStart>>,
    parents: Query<&ChildOf>,
    mut cards: Query<(&ComputedNode, &mut Node)>,
) {
    if drag.event.button != PointerButton::Primary {
        return;
    }
    let Ok(child_of) = parents.get(drag.entity) else {
        return;
    };
    let Ok((computed, mut node)) = cards.get_mut(child_of.parent()) else {
        return;
    };
    let size = computed.size() * computed.inverse_scale_factor();
    node.width = px(size.x);
    node.height = px(size.y);
}

/// Grows/shrinks the card by exactly the pointer's movement since the last event, converted from
/// screen-space pixels into the same unscaled layout units `Node::width`/`height` are already in
/// once [`start_resize_drag`] has run -- mirrors `drag::drag_card`'s screen-to-world conversion
/// (see its docs), except a size has no axis to flip: dragging the handle right/down should
/// always grow the card, matching the screen delta's sign directly.
pub(super) fn resize_card(
    drag: On<Pointer<Drag>>,
    parents: Query<&ChildOf>,
    camera: Query<&Projection, With<EditorCamera>>,
    mut cards: Query<&mut Node>,
) {
    if drag.event.button != PointerButton::Primary {
        return;
    }
    let Ok(Projection::Orthographic(ortho)) = camera.single() else {
        return;
    };
    let Ok(child_of) = parents.get(drag.entity) else {
        return;
    };
    let Ok(mut node) = cards.get_mut(child_of.parent()) else {
        return;
    };
    // Only `Val::Px` (set by `start_resize_drag`, which fires for every drag gesture before its
    // first `Drag` event) is something to add a delta onto -- anything else means this event
    // arrived out of order, and there's nothing sensible to do with it.
    let (Val::Px(width), Val::Px(height)) = (node.width, node.height) else {
        return;
    };

    let delta = Vec2::new(drag.event.delta.x, drag.event.delta.y) * ortho.scale;
    node.width = px((width + delta.x).max(MIN_NODE_WIDTH));
    node.height = px((height + delta.y).max(MIN_NODE_HEIGHT));
}
