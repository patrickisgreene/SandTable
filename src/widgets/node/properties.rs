use bevy::{
    ecs::{
        hierarchy::{ChildOf, Children},
        system::SystemParam,
    },
    prelude::*,
    ui_widgets::ValueChange,
};
use smol_str::SmolStr;
use sndfile::SndData;

use super::{NodeBody, NodeProperties, NodePropertyMarker, NodeTypePath, node_body};
use crate::{
    editor::links::{Link, LinkCurve, Links},
    node::{NodeRegistry, PortAnchor},
};

/// Everything [`respawn_card_body`] needs to walk up to a card, update its [`NodeProperties`],
/// and rebuild its body from the resulting [`NodeSpec`](crate::node::NodeSpec).
#[derive(SystemParam)]
pub(super) struct RespawnContext<'w, 's> {
    parents:      Query<'w, 's, &'static ChildOf>,
    cards:        Query<'w, 's, (&'static NodeTypePath, &'static mut NodeProperties)>,
    children_of:  Query<'w, 's, &'static Children>,
    bodies:       Query<'w, 's, (), With<NodeBody>>,
    port_anchors: Query<'w, 's, &'static PortAnchor>,
    registry:     NodeRegistry<'w>,
    links:        ResMut<'w, Links>,
    commands:     Commands<'w, 's>,
}

/// Rebuilds `card`'s body from its current [`NodeProperties`], reconstructing a fresh
/// [`NodeSpec`](crate::node::NodeSpec) via [`NodeRegistry::get_descriptor`] and preserving any
/// link whose port still exists (matched by name) on the new body -- a link to a port that no
/// longer exists (e.g. a variable was renamed or removed) is dropped, same as before this
/// preservation existed. The caller is responsible for having already updated `card`'s
/// `NodeProperties`.
pub(super) fn respawn_card_body(ctx: &mut RespawnContext, card: Entity) -> Option<()> {
    let (type_path, properties) = ctx.cards.get(card).ok()?;
    let node = ctx.registry.get_descriptor(&type_path.0, &properties.0)?;

    let old_body = ctx
        .children_of
        .get(card)
        .ok()
        .and_then(|children| children.iter().find(|&child| ctx.bodies.contains(child)));

    // Capture (this port's name, the peer entity it was linked to, the link's curve, whether
    // this port was the link's `from` side) for every link touching a port under the
    // about-to-be-despawned body, before it's gone.
    let mut preserved: Vec<(SmolStr, Entity, LinkCurve, bool)> = Vec::new();
    if let Some(body) = old_body {
        for port in ctx.children_of.iter_descendants(body) {
            let Ok(anchor) = ctx.port_anchors.get(port) else {
                continue;
            };
            for link in ctx.links.0.iter() {
                if link.from == port {
                    preserved.push((anchor.name.clone(), link.to, link.curve, true));
                } else if link.to == port {
                    preserved.push((anchor.name.clone(), link.from, link.curve, false));
                }
            }
        }
        ctx.commands.entity(body).despawn();
    }

    ctx.commands
        .entity(card)
        .queue_spawn_related_scenes::<Children>(bsn_list![node_body(node.style(), node.ports())]);

    // `queue_spawn_related_scenes` fully spawns the new body (and its port sockets) synchronously
    // within its own deferred command, so queuing this relink pass right after it on the same
    // `Commands` guarantees it runs once those new `PortAnchor` entities actually exist -- Bevy
    // applies a `Commands` queue strictly in FIFO order, each entry running to completion before
    // the next starts.
    if !preserved.is_empty() {
        ctx.commands
            .queue(move |world: &mut World| relink_after_respawn(world, card, preserved));
    }

    Some(())
}

/// Depth-first walk collecting every `PortAnchor` under `root` (inclusive).
fn collect_port_anchors(world: &World, root: Entity) -> Vec<(Entity, PortAnchor)> {
    let mut result = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Some(anchor) = world.get::<PortAnchor>(entity) {
            result.push((entity, anchor.clone()));
        }
        if let Some(children) = world.get::<Children>(entity) {
            stack.extend(children.iter());
        }
    }
    result
}

/// Re-links `card`'s newly-respawned ports to whatever they were connected to before, by name.
/// If two linked cards both happen to respawn in the same frame, a link between them can be
/// dropped (the peer's own port may not exist yet when this runs for the first of the two) --
/// an accepted edge case rather than something worth cross-frame bookkeeping for.
fn relink_after_respawn(
    world: &mut World,
    card: Entity,
    preserved: Vec<(SmolStr, Entity, LinkCurve, bool)>,
) {
    let new_ports = collect_port_anchors(world, card);

    let mut new_links = Vec::new();
    for (name, peer, curve, this_was_from) in preserved {
        let Some(&(new_port, _)) = new_ports.iter().find(|(_, a)| a.name == name) else {
            continue;
        };
        if world.get::<PortAnchor>(peer).is_none() {
            continue;
        }
        let (from, to) = if this_was_from {
            (new_port, peer)
        } else {
            (peer, new_port)
        };
        new_links.push(Link { from, to, curve });
    }

    if !new_links.is_empty() {
        world.resource_mut::<Links>().0.extend(new_links);
    }
}

/// Walks up from `source` (the control whose value changed) to the nearest ancestor with
/// [`NodeProperties`], records `name: value` there, and respawns its body (see
/// [`respawn_card_body`]).
fn respawn_body(ctx: &mut RespawnContext, source: Entity, name: SmolStr, value: SndData) {
    let Some(card) = std::iter::once(source)
        .chain(ctx.parents.iter_ancestors(source))
        .find(|&entity| ctx.cards.contains(entity))
    else {
        return;
    };
    let Ok((_, mut properties)) = ctx.cards.get_mut(card) else {
        return;
    };
    properties.0.insert(name, value);
    respawn_card_body(ctx, card);
}

/// Rebuilds `event.entity`'s card body from whatever its [`NodeProperties`] currently say.
/// Deliberately an event rather than an exported [`RespawnContext`] -- a caller that mutates a
/// card's `NodeProperties` directly (see `widgets::variables::sync::sync_variable_node_ports`)
/// already holds `&mut NodeProperties` itself and couldn't also take `RespawnContext`'s own
/// conflicting mutable query on the same component.
#[derive(Clone, EntityEvent)]
pub struct RespawnNodeBody {
    pub entity: Entity,
}

pub(super) fn on_respawn_node_body(event: On<RespawnNodeBody>, mut ctx: RespawnContext) {
    respawn_card_body(&mut ctx, event.entity);
}

/// Reacts to any [`FeathersTextInput`](bevy::feathers::controls::FeathersTextInput) (or other
/// `ValueChange<String>` source) tagged [`NodePropertyMarker`].
pub(super) fn on_string_property_changed(
    change: On<ValueChange<String>>,
    markers: Query<&NodePropertyMarker>,
    mut ctx: RespawnContext,
) {
    let Ok(marker) = markers.get(change.source) else {
        return;
    };
    respawn_body(
        &mut ctx,
        change.source,
        marker.0.clone(),
        SndData::String(change.value.clone()),
    );
}

/// Reacts to a [`FeathersNumberInput`](bevy::feathers::controls::FeathersNumberInput) with
/// `NumberFormat::F32`, tagged [`NodePropertyMarker`].
pub(super) fn on_f32_property_changed(
    change: On<ValueChange<f32>>,
    markers: Query<&NodePropertyMarker>,
    mut ctx: RespawnContext,
) {
    let Ok(marker) = markers.get(change.source) else {
        return;
    };
    respawn_body(
        &mut ctx,
        change.source,
        marker.0.clone(),
        SndData::Float(change.value),
    );
}

/// Reacts to a [`FeathersNumberInput`](bevy::feathers::controls::FeathersNumberInput) with
/// `NumberFormat::F64`, tagged [`NodePropertyMarker`].
pub(super) fn on_f64_property_changed(
    change: On<ValueChange<f64>>,
    markers: Query<&NodePropertyMarker>,
    mut ctx: RespawnContext,
) {
    let Ok(marker) = markers.get(change.source) else {
        return;
    };
    respawn_body(
        &mut ctx,
        change.source,
        marker.0.clone(),
        SndData::Double(change.value),
    );
}

/// Reacts to a [`FeathersNumberInput`](bevy::feathers::controls::FeathersNumberInput) with
/// `NumberFormat::I32`, tagged [`NodePropertyMarker`].
pub(super) fn on_i32_property_changed(
    change: On<ValueChange<i32>>,
    markers: Query<&NodePropertyMarker>,
    mut ctx: RespawnContext,
) {
    let Ok(marker) = markers.get(change.source) else {
        return;
    };
    respawn_body(
        &mut ctx,
        change.source,
        marker.0.clone(),
        SndData::Int(change.value),
    );
}

/// Reacts to a [`FeathersNumberInput`](bevy::feathers::controls::FeathersNumberInput) with
/// `NumberFormat::I64`, tagged [`NodePropertyMarker`].
pub(super) fn on_i64_property_changed(
    change: On<ValueChange<i64>>,
    markers: Query<&NodePropertyMarker>,
    mut ctx: RespawnContext,
) {
    let Ok(marker) = markers.get(change.source) else {
        return;
    };
    respawn_body(
        &mut ctx,
        change.source,
        marker.0.clone(),
        SndData::Int64(change.value),
    );
}
