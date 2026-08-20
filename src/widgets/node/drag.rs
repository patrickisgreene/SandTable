use bevy::{
    ecs::hierarchy::{ChildOf, Children},
    feathers::rounded_corners::RoundedCorners,
    prelude::*,
    ui_widgets::ValueChange,
};

use super::{NodeBody, NodeHeader, NodeWorldPosition};
use crate::core::EditorCamera;

/// Shows/hides the sibling `NodeBody`, and re-rounds the sibling `NodeHeader`'s corners to
/// match, two levels up (toggle -> header -> card) when the header's disclosure toggle is
/// clicked.
pub(super) fn collapse_on_toggle(
    change: On<ValueChange<bool>>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    mut bodies: Query<&mut Node, (With<NodeBody>, Without<NodeHeader>)>,
    mut headers: Query<&mut Node, (With<NodeHeader>, Without<NodeBody>)>,
) {
    let Ok(header) = parents.get(change.source) else {
        return;
    };
    let Ok(card) = parents.get(header.parent()) else {
        return;
    };
    let Ok(siblings) = children_of.get(card.parent()) else {
        return;
    };
    let expanded = change.value;
    for &sibling in siblings {
        if let Ok(mut body) = bodies.get_mut(sibling) {
            body.display = if expanded {
                Display::Flex
            } else {
                Display::None
            };
        }
        if let Ok(mut header_node) = headers.get_mut(sibling) {
            header_node.border_radius = if expanded {
                RoundedCorners::Top.to_border_radius(9.0)
            } else {
                RoundedCorners::All.to_border_radius(9.0)
            };
        }
    }
}

/// Moves the card one level up from the header (header -> card) by exactly the pointer's
/// movement since the last event, converted from screen-space pixels into world-space by the
/// editor camera's current zoom (screen Y grows downward, world Y grows upward, hence the
/// negation -- mirrors `editor::camera::pan_camera`), so the grabbed spot never drifts out from
/// under the cursor. Only fires for drags that start on the header (or one of its children, e.g.
/// the title or the collapse toggle), since the observer is only attached there -- not on the
/// body.
pub(super) fn drag_card(
    drag: On<Pointer<Drag>>,
    parents: Query<&ChildOf>,
    camera: Query<&Projection, With<EditorCamera>>,
    mut cards: Query<&mut NodeWorldPosition>,
) {
    if drag.event.button != PointerButton::Primary {
        return;
    }
    let Ok(Projection::Orthographic(ortho)) = camera.single() else {
        return;
    };
    let Ok(header) = parents.get(drag.entity) else {
        return;
    };
    let Ok(mut card) = cards.get_mut(header.parent()) else {
        return;
    };
    card.0 += Vec2::new(drag.event.delta.x, -drag.event.delta.y) * ortho.scale;
}
