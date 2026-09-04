use bevy::{
    ecs::hierarchy::{ChildOf, Children},
    feathers::rounded_corners::RoundedCorners,
    prelude::*,
    ui_widgets::ValueChange,
};
use snd_app::{RunningState, core::EditorCamera};
use snd_file::{
    RawValue,
    graph::{GraphEdit, GraphEditOperations},
};
use snd_graph::{NodeGraphId, PortAnchor, PortDirection, PortHomeRow};

use super::{NodeBody, NodeHeader, NodeHeaderInputs, NodeHeaderOutputs, NodeWorldPosition};
use crate::edit::persistence::GraphWriter;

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
pub(crate) struct NodeStackOrder(i32);

/// Whether Control is currently held, on either side of the keyboard -- see [`drag_card`]'s docs
/// for why a non-header drag needs it. Not Shift: `bevy_ui_widgets`' own text input handling
/// already gives Shift+click/drag a meaning of its own (extending the text selection -- see
/// `bevy_ui_widgets::text_input`), which would otherwise collide with dragging a card by way of
/// a text field inside it (see `nodes::text_note::body`).
fn ctrl_held(keyboard: &ButtonInput<KeyCode>) -> bool {
    keyboard.pressed(KeyCode::ControlLeft) || keyboard.pressed(KeyCode::ControlRight)
}

/// Walks from `entity` up through its `ChildOf` ancestors (inclusive of `entity` itself) to find
/// the card root -- identified by carrying [`NodeWorldPosition`], which only a card root ever
/// does -- rather than assuming a fixed number of hops. Needed because [`drag_card`]/
/// [`raise_card_on_drag_start`] get attached at varying depths: directly on `node_header`/
/// `node_body` (one hop from the card), but also, by node authors, on a specific descendant
/// buried deeper in a node's own content (see [`drag_card`]'s docs on why).
fn find_card(
    entity: Entity,
    parents: &Query<&ChildOf>,
    cards: &Query<(), With<NodeWorldPosition>>,
) -> Option<Entity> {
    std::iter::once(entity)
        .chain(parents.iter_ancestors(entity))
        .find(|&candidate| cards.contains(candidate))
}

/// Raises the card being dragged above every other card the instant a drag starts, so it stays
/// fully visible even while overlapping other cards. Cards otherwise carry no `GlobalZIndex`
/// (implicitly 0) and render in an arbitrary relative order among themselves (see
/// `bevy_ui::stack::ui_stack_system`'s docs on root-node ordering), so a plain z-bump here is
/// enough to guarantee the dragged one wins. Attached to both `node_header` and `node_body` (see
/// [`drag_card`]'s docs on the two entities and why the latter needs Control held).
pub(crate) fn raise_card_on_drag_start(
    drag: On<Pointer<DragStart>>,
    running: Res<State<RunningState>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    headers: Query<(), With<NodeHeader>>,
    parents: Query<&ChildOf>,
    cards: Query<(), With<NodeWorldPosition>>,
    mut order: ResMut<NodeStackOrder>,
    mut commands: Commands,
) {
    if !running.get().is_edit() || drag.event.button != PointerButton::Primary {
        return;
    }
    if !headers.contains(drag.entity) && !ctrl_held(&keyboard) {
        return;
    }
    let Some(card) = find_card(drag.entity, &parents, &cards) else {
        return;
    };
    order.0 += 1;
    commands.entity(card).insert(GlobalZIndex(order.0));
}

/// Moves the card by exactly the pointer's movement since the last event, converted from
/// screen-space pixels into world-space by the editor camera's current zoom (screen Y grows
/// downward, world Y grows upward, hence the negation -- mirrors `editor::camera::pan_camera`),
/// so the grabbed spot never drifts out from under the cursor.
///
/// Attached to `node_header` (always draggable -- the card's primary handle, and for a card with
/// `NodeStyle::handle == false` the only one it has by default) and `node_body` (draggable too,
/// but only while Control is held -- unlike the header, the body is also where port
/// drag-to-link gestures and ordinary content live, so Control disambiguates "move the whole
/// card" from those). A node author can also attach this directly to a specific control deeper in
/// their own content (see `nodes::text_note::body`, whose text input otherwise swallows every
/// `Pointer<Drag>` itself -- `bevy_ui_widgets::text_input`'s own drag handler calls
/// `propagate(false)`, so a `node_body`-level observer alone would never see a drag that started
/// there) -- [`find_card`] walks up to the card root regardless of how many hops that takes.
pub(crate) fn drag_card(
    drag: On<Pointer<Drag>>,
    running: Res<State<RunningState>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    headers: Query<(), With<NodeHeader>>,
    parents: Query<&ChildOf>,
    camera: Query<&Projection, With<EditorCamera>>,
    card_markers: Query<(), With<NodeWorldPosition>>,
    mut cards: Query<&mut NodeWorldPosition>,
) {
    if !running.get().is_edit() || drag.event.button != PointerButton::Primary {
        return;
    }
    if !headers.contains(drag.entity) && !ctrl_held(&keyboard) {
        return;
    }
    let Ok(Projection::Orthographic(ortho)) = camera.single() else {
        return;
    };
    let Some(card) = find_card(drag.entity, &parents, &card_markers) else {
        return;
    };
    let Ok(mut position) = cards.get_mut(card) else {
        return;
    };
    position.0 += Vec2::new(drag.event.delta.x, -drag.event.delta.y) * ortho.scale;
}

/// Flushes the card's final [`NodeWorldPosition`] into the graph's CRDT storage once a drag
/// gesture ends, rather than on every frame of [`drag_card`]'s continuous `Pointer<Drag>`
/// updates -- that would flood the graph's revision history with one revision per frame of a
/// drag. Attached at the same two sites as `drag_card` (`node_header`/`node_body`), gated by the
/// same header-or-Control rule so it only fires for gestures `drag_card` actually treated as
/// moving the card.
pub(crate) fn flush_position_on_drag_end(
    drag: On<Pointer<DragEnd>>,
    running: Res<State<RunningState>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    headers: Query<(), With<NodeHeader>>,
    parents: Query<&ChildOf>,
    card_markers: Query<(), With<NodeWorldPosition>>,
    cards: Query<(&NodeGraphId, &NodeWorldPosition)>,
    mut writer: GraphWriter,
) {
    if !running.get().is_edit() || drag.event.button != PointerButton::Primary {
        return;
    }
    if !headers.contains(drag.entity) && !ctrl_held(&keyboard) {
        return;
    }
    let Some(card) = find_card(drag.entity, &parents, &card_markers) else {
        return;
    };
    let Ok((graph_id, position)) = cards.get(card) else {
        return;
    };
    let mut ops = GraphEditOperations::new();
    ops.push(GraphEdit::UpdateNodeMeta(
        graph_id.0,
        "x".into(),
        RawValue::from_f32(position.0.x),
    ));
    ops.push(GraphEdit::UpdateNodeMeta(
        graph_id.0,
        "y".into(),
        RawValue::from_f32(position.0.y),
    ));
    writer.revise(ops);
}
