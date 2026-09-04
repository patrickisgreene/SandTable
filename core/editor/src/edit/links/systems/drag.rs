use bevy::{
    ecs::hierarchy::ChildOf,
    prelude::*,
    window::{PrimaryWindow, Window},
};
use snd_file::{
    SndConnection, SndConnectionQuality,
    graph::{GraphEdit, GraphEditOperations},
};
use snd_graph::{
    ConversionRegistry, NodeGraphId, NodeProperties, NodeRegistry, NodeTypePath,
    PORT_BORDER_RESTING_ALPHA, PortAnchor, PortDirection, port_border_color,
    types::{ConversionResult, ErasedPortType},
};

use crate::edit::{
    links::{Link, LinkCurve, LinkDragState, Links},
    persistence::{GraphWriter, resolve_graph_id},
};

/// How close (in physical pixels) the cursor needs to be to a compatible port, while dragging a
/// link, for that port to become the snap candidate. Matches the "gets near" wording in the
/// design brief -- deliberately forgiving, since a port's own hit box is only 10x10px.
const SNAP_RADIUS_PX: f32 = 24.0;

/// Starts a link-drag gesture when a primary-button drag begins on a port socket.
pub fn start_port_drag(
    drag: On<Pointer<DragStart>>,
    ports: Query<&PortAnchor>,
    mut state: ResMut<LinkDragState>,
) {
    if drag.event.button != PointerButton::Primary {
        return;
    }
    let Ok(anchor) = ports.get(drag.entity) else {
        return;
    };
    *state = LinkDragState::Dragging {
        origin:           drag.entity,
        origin_direction: anchor.direction,
        origin_ty:        anchor.ty.clone(),
        cursor:           drag.pointer_location.position,
        candidate:        None,
        candidate_result: None,
    };
}

/// Tracks the cursor and the current snap candidate for an in-progress link-drag: the nearest
/// port within [`SNAP_RADIUS_PX`] that's on a different node, has the opposite [`PortDirection`],
/// and whose destination node's [`NodeSpec::negotiate_type`](crate::node::NodeSpec::negotiate_type)
/// allows a connection. Only ports that pass those cheap filters ever reach the
/// reflection-based `negotiate_type` call, nearest-first.
pub fn update_port_drag(
    drag: On<Pointer<Drag>>,
    window: Query<&Window, With<PrimaryWindow>>,
    ports: Query<(Entity, &PortAnchor, &UiGlobalTransform)>,
    parents: Query<&ChildOf>,
    cards: Query<(&NodeTypePath, &NodeProperties)>,
    registry: NodeRegistry,
    conversion_registry: ConversionRegistry,
    mut border_colors: Query<&mut BorderColor>,
    mut state: ResMut<LinkDragState>,
) {
    if drag.event.button != PointerButton::Primary {
        return;
    }
    let LinkDragState::Dragging {
        origin,
        origin_direction,
        origin_ty,
        cursor,
        candidate,
        candidate_result,
    } = &mut *state
    else {
        return;
    };
    if drag.entity != *origin {
        return;
    }
    let Ok(window) = window.single() else {
        return;
    };
    *cursor = drag.pointer_location.position * window.scale_factor();

    let origin_card = parents.iter_ancestors(*origin).find(|&e| cards.contains(e));

    let mut nearby: Vec<(Entity, ErasedPortType, f32)> = ports
        .iter()
        .filter(|(entity, anchor, _)| {
            *entity != *origin
                && anchor.direction != *origin_direction
                && parents.iter_ancestors(*entity).find(|&c| cards.contains(c)) != origin_card
        })
        .filter_map(|(entity, anchor, transform)| {
            let dist = transform.translation.distance(*cursor);
            (dist <= SNAP_RADIUS_PX).then_some((entity, anchor.ty.clone(), dist))
        })
        .collect();
    nearby.sort_by(|a, b| a.2.total_cmp(&b.2));

    let new_candidate = nearby.into_iter().find_map(|(port_entity, ty, _)| {
        let (out_ty, in_ty, dest_port) = if *origin_direction == PortDirection::Output {
            (origin_ty.clone(), ty, port_entity)
        } else {
            (ty, origin_ty.clone(), *origin)
        };
        let dest_card = parents
            .iter_ancestors(dest_port)
            .find(|&c| cards.contains(c))?;
        let (type_path, properties) = cards.get(dest_card).ok()?;
        let node = registry.get_descriptor(&type_path.0, &properties.0)?;
        match node.negotiate_type(out_ty, in_ty, conversion_registry.rules()) {
            Some(result) if result != ConversionResult::WithNode => Some((port_entity, result)),
            _ => None,
        }
    });

    if *candidate != new_candidate.map(|(entity, _)| entity) {
        if let Some(prev) = *candidate
            && let Ok((_, anchor, _)) = ports.get(prev)
            && let Ok(mut border) = border_colors.get_mut(prev)
        {
            *border = BorderColor::all(port_border_color(&anchor.ty, PORT_BORDER_RESTING_ALPHA));
        }
        if let Some((next, _)) = new_candidate
            && let Ok((_, anchor, _)) = ports.get(next)
            && let Ok(mut border) = border_colors.get_mut(next)
        {
            *border = BorderColor::all(port_border_color(&anchor.ty, 1.0));
        }
    }
    *candidate = new_candidate.map(|(entity, _)| entity);
    *candidate_result = new_candidate.map(|(_, result)| result);
}

/// Finishes a link-drag gesture: creates a [`Link`] if the drag ended on a valid candidate,
/// otherwise cancels with nothing created. Always resets [`LinkDragState`] to `Idle`.
pub fn end_port_drag(
    drag: On<Pointer<DragEnd>>,
    ports: Query<&PortAnchor>,
    parents: Query<&ChildOf>,
    graph_ids: Query<&NodeGraphId>,
    mut border_colors: Query<&mut BorderColor>,
    mut links: ResMut<Links>,
    mut state: ResMut<LinkDragState>,
    mut writer: GraphWriter,
) {
    if drag.event.button != PointerButton::Primary {
        return;
    }
    // `Pointer<DragEnd>` bubbles from the port up through its ancestors, and this is a global
    // observer (fires for every entity's drag, not just ports), so it's normal for most calls
    // here to bail via one of these two checks -- state is `Idle` unless a port-drag is
    // genuinely in progress, and `drag.entity` only matches `origin` for the one (non-bubbled)
    // call that targeted the port directly.
    let LinkDragState::Dragging {
        origin,
        origin_direction,
        candidate,
        candidate_result,
        ..
    } = *state
    else {
        return;
    };
    if drag.entity != origin {
        return;
    }

    if let Some(candidate) = candidate {
        if let Ok(anchor) = ports.get(candidate)
            && let Ok(mut border) = border_colors.get_mut(candidate)
        {
            *border = BorderColor::all(port_border_color(&anchor.ty, PORT_BORDER_RESTING_ALPHA));
        }
        let (from, to) = if origin_direction == PortDirection::Output {
            (origin, candidate)
        } else {
            (candidate, origin)
        };
        links.0.push(Link {
            from,
            to,
            curve: LinkCurve::default(),
        });
        info!(
            "end_port_drag: created link {from:?} -> {to:?}, total links now {}",
            links.0.len()
        );

        if let (Ok(from_anchor), Ok(to_anchor)) = (ports.get(from), ports.get(to))
            && let Some(from_id) = resolve_graph_id(from, &parents, &graph_ids)
            && let Some(to_id) = resolve_graph_id(to, &parents, &graph_ids)
        {
            let quality = match candidate_result {
                Some(ConversionResult::Cast) => SndConnectionQuality::Lossy,
                Some(ConversionResult::Risky) => SndConnectionQuality::Failable,
                // `update_port_drag` only ever sets a candidate when `negotiate_type` returns
                // `None`/`Cast`/`Risky` (`WithNode` is filtered out there), so this covers both
                // `None` and the unreachable-in-practice `WithNode`/absent cases.
                _ => SndConnectionQuality::Solid,
            };
            let mut ops = GraphEditOperations::new();
            ops.push(GraphEdit::LinkGraphNode(
                from_id,
                to_id,
                SndConnection {
                    from_port: from_anchor.name.clone(),
                    to_port: to_anchor.name.clone(),
                    quality,
                },
            ));
            writer.revise(ops);
        }
    } else {
        info!("end_port_drag: no candidate on drop, cancelled");
    }
    *state = LinkDragState::Idle;
}
