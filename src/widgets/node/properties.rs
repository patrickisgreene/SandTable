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
use crate::node::NodeRegistry;

/// Everything [`respawn_body`] needs to walk up to a card, update its [`NodeProperties`], and
/// rebuild its body from the resulting [`NodeSpec`](crate::node::NodeSpec).
#[derive(SystemParam)]
pub(super) struct RespawnContext<'w, 's> {
    parents:     Query<'w, 's, &'static ChildOf>,
    cards:       Query<'w, 's, (&'static NodeTypePath, &'static mut NodeProperties)>,
    children_of: Query<'w, 's, &'static Children>,
    bodies:      Query<'w, 's, (), With<NodeBody>>,
    registry:    NodeRegistry<'w>,
    commands:    Commands<'w, 's>,
}

/// Walks up from `source` (the control whose value changed) to the nearest ancestor with
/// [`NodeProperties`], records `name: value` there, reconstructs the node from its updated
/// properties (via [`NodeRegistry::get_descriptor`]), and respawns the card's body -- despawning
/// the existing [`NodeBody`] child and spawning a fresh one from the reconstructed node's
/// current `ports()`/`style()`.
fn respawn_body(ctx: &mut RespawnContext, source: Entity, name: SmolStr, value: SndData) {
    let Some(card) = std::iter::once(source)
        .chain(ctx.parents.iter_ancestors(source))
        .find(|&entity| ctx.cards.contains(entity))
    else {
        return;
    };
    let Ok((type_path, mut properties)) = ctx.cards.get_mut(card) else {
        return;
    };
    properties.0.insert(name, value);

    let Some(node) = ctx.registry.get_descriptor(&type_path.0, &properties.0) else {
        return;
    };

    if let Ok(children) = ctx.children_of.get(card)
        && let Some(body) = children.iter().find(|&child| ctx.bodies.contains(child))
    {
        ctx.commands.entity(body).despawn();
    }

    ctx.commands
        .entity(card)
        .queue_spawn_related_scenes::<Children>(bsn_list![node_body(node.style(), node.ports())]);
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
