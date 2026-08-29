use bevy::{ecs::hierarchy::ChildOf, prelude::*};
use snd_graph::{NodeProperties, NodeTypePath};

use crate::{
    edit::links::{LinksBackground, LinksMaterial},
    elements::node::NodeLinksOverlay,
};

/// Gives every new [`NodeLinksOverlay`] entity its own [`LinksMaterial`] instance -- sharing the
/// background's `links` buffer (the actual link data, genuinely the same everywhere) but *not*
/// its `view`/`extent` (each overlay needs its own screen-space offset, on-screen size, and
/// owning-card index, written per-frame by [`sync_overlay_materials`]). A `UiMaterial`'s uniform
/// data lives on the asset, not per-entity, so entities can't share one instance and still each
/// have their own `view`/`extent` -- hence one asset per overlay.
///
/// `node_body` (a plain `bsn!` scene builder, with no `Assets` access of its own) can't create
/// this at spawn time, so it's resolved here instead, once the entity actually exists.
pub fn attach_overlay_material(
    mut commands: Commands,
    background: Query<&MaterialNode<LinksMaterial>, With<LinksBackground>>,
    overlays: Query<Entity, (With<NodeLinksOverlay>, Without<MaterialNode<LinksMaterial>>)>,
    mut materials: ResMut<Assets<LinksMaterial>>,
) {
    if overlays.is_empty() {
        return;
    }
    let Ok(background_handle) = background.single() else {
        return;
    };
    let Some(links) = materials
        .get(background_handle.id())
        .map(|m| m.links.clone())
    else {
        return;
    };
    for overlay in &overlays {
        let handle = materials.add(LinksMaterial {
            view:   Vec4::ZERO,
            extent: Vec2::ZERO,
            links:  links.clone(),
        });
        commands.entity(overlay).insert(MaterialNode(handle));
    }
}

/// A UI entity's on-screen bounding rect, mapping its local top-left/bottom-right corners through
/// its own `UiGlobalTransform` -- rather than `ComputedNode::size()` directly, which is unscaled
/// and would silently drift from the true on-screen size under a non-1.0 editor zoom (see
/// `LinksMaterial::extent`'s docs). Shared by [`sync_overlay_materials`] (below) and
/// `systems::sync_links_view`'s card-clearance routing.
pub(crate) fn card_screen_rect(transform: &UiGlobalTransform, node: &ComputedNode) -> Rect {
    let half_size = node.size() / 2.0;
    Rect::from_corners(
        transform.transform_point2(-half_size),
        transform.transform_point2(half_size),
    )
}

/// Keeps each [`NodeLinksOverlay`] entity's own `LinksMaterial` current: `view.xy` = its absolute
/// screen-space top-left and `extent` its actual on-screen size (both physical pixels, same
/// space `GpuLink` endpoints use -- see `LinksMaterial`'s docs), computed by mapping its local
/// top-left and bottom-right corners through its own `UiGlobalTransform` and taking their
/// difference as the extent -- rather than `ComputedNode::size` directly, which is unscaled and
/// would silently drift from the true on-screen size under a non-1.0 editor zoom (see
/// `LinksMaterial::extent`'s docs). `view.z` = the overlay's own card's `Entity::index()`, so the
/// shader only draws links that actually touch this card (see `LinksMaterial`/`GpuLink`'s docs)
/// rather than every link whose curve happens to geometrically pass behind it. `view.w` is copied
/// from the background's own `view.w` (the active link count `sync_links_view` wrote there this
/// frame) so the shader's loop bound matches everywhere.
///
/// Must run after `systems::sync_links_view` (to read this frame's `view.w`, not last frame's)
/// and, like it, after `UiSystems::Layout` (to read this frame's `UiGlobalTransform`).
pub fn sync_overlay_materials(
    background: Query<&MaterialNode<LinksMaterial>, With<LinksBackground>>,
    overlays: Query<
        (
            Entity,
            &MaterialNode<LinksMaterial>,
            &UiGlobalTransform,
            &ComputedNode,
        ),
        With<NodeLinksOverlay>,
    >,
    parents: Query<&ChildOf>,
    cards: Query<(&NodeTypePath, &NodeProperties)>,
    mut materials: ResMut<Assets<LinksMaterial>>,
) {
    let Ok(background_handle) = background.single() else {
        return;
    };
    let Some(active_count) = materials.get(background_handle.id()).map(|m| m.view.w) else {
        return;
    };

    for (overlay, handle, transform, node) in &overlays {
        let rect = card_screen_rect(transform, node);
        let top_left = rect.min;
        let extent = rect.max - rect.min;

        let card_id = parents
            .iter_ancestors(overlay)
            .find(|&card| cards.contains(card))
            .map_or(-1.0, |card| card.index().index() as f32);

        let Some(mut material) = materials.get_mut(handle.id()) else {
            continue;
        };
        material.view = Vec4::new(top_left.x, top_left.y, card_id, active_count);
        material.extent = extent;
    }
}
