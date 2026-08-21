use bevy::{
    ecs::hierarchy::{ChildOf, Children},
    feathers::rounded_corners::RoundedCorners,
    prelude::*,
    ui_widgets::ValueChange,
};

use super::{NodeBody, NodeHeader, NodeHeaderInputs, NodeHeaderOutputs, NodeWorldPosition};
use crate::{
    core::EditorCamera,
    node::{PortAnchor, PortDirection, PortHomeRow},
};

/// Shows/hides the sibling `NodeBody`, re-rounds the sibling `NodeHeader`'s corners to match,
/// two levels up (toggle -> header -> card) when the header's disclosure toggle is clicked, and
/// moves this card's ports between their normal row (see `PortHomeRow`) and the header's
/// `NodeHeaderInputs`/`NodeHeaderOutputs` slots (grouped by `PortAnchor::direction`) -- collapsing
/// the body takes its whole subtree out of layout, so without this move the ports inside it would
/// simply disappear rather than stay visible and connectable.
pub(super) fn collapse_on_toggle(
    change: On<ValueChange<bool>>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    mut bodies: Query<&mut Node, (With<NodeBody>, Without<NodeHeader>)>,
    mut headers: Query<&mut Node, (With<NodeHeader>, Without<NodeBody>)>,
    ports: Query<(&PortAnchor, &PortHomeRow)>,
    input_slots: Query<Entity, With<NodeHeaderInputs>>,
    output_slots: Query<Entity, With<NodeHeaderOutputs>>,
    mut commands: Commands,
) {
    let Ok(header) = parents.get(change.source) else {
        return;
    };
    let header_entity = header.parent();
    let Ok(card) = parents.get(header_entity) else {
        return;
    };
    let card_entity = card.parent();
    let Ok(siblings) = children_of.get(card_entity) else {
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

    let Some((input_slot, output_slot)) =
        children_of.get(header_entity).ok().and_then(|children| {
            let input = children
                .iter()
                //.copied()
                .find(|&e| input_slots.contains(e))?;
            let output = children
                .iter()
                //.copied()
                .find(|&e| output_slots.contains(e))?;
            Some((input, output))
        })
    else {
        return;
    };

    for port_entity in children_of.iter_descendants(card_entity) {
        let Ok((anchor, home)) = ports.get(port_entity) else {
            continue;
        };
        if expanded {
            // Index 0: restores the socket as the row's first child, ahead of the name/type
            // label, matching how `widgets::node::port_socket` originally ordered them.
            commands
                .entity(home.0)
                .insert_related::<ChildOf>(0, &[port_entity]);
        } else {
            let slot = if anchor.direction == PortDirection::Input {
                input_slot
            } else {
                output_slot
            };
            commands
                .entity(slot)
                .add_one_related::<ChildOf>(port_entity);
        }
    }
}

/// Hands out ever-increasing `GlobalZIndex` values to whichever card was most recently raised
/// (see [`raise_card_on_drag_start`]), so it renders above every other card without disturbing
/// the relative order of cards that haven't been touched since.
#[derive(Resource, Default)]
pub(super) struct NodeStackOrder(i32);

/// Raises the card being dragged above every other card the instant a drag starts, so it stays
/// fully visible even while overlapping other cards. Cards otherwise carry no `GlobalZIndex`
/// (implicitly 0) and render in an arbitrary relative order among themselves (see
/// `bevy_ui::stack::ui_stack_system`'s docs on root-node ordering), so a plain z-bump here is
/// enough to guarantee the dragged one wins.
pub(super) fn raise_card_on_drag_start(
    drag: On<Pointer<DragStart>>,
    parents: Query<&ChildOf>,
    mut order: ResMut<NodeStackOrder>,
    mut commands: Commands,
) {
    if drag.event.button != PointerButton::Primary {
        return;
    }
    let Ok(header) = parents.get(drag.entity) else {
        return;
    };
    order.0 += 1;
    commands
        .entity(header.parent())
        .insert(GlobalZIndex(order.0));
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
