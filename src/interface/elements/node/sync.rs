use bevy::{ecs::hierarchy::ChildOf, prelude::*, window::PrimaryWindow};

use super::NodeWorldPosition;
use crate::{
    app::core::EditorCamera,
    graph::{PortAnchor, PortHomeRow},
};

/// Converts each card's [`NodeWorldPosition`] (its top-left corner) into a screen-space
/// [`UiTransform`] every frame, tracking `EditorCamera`'s pan/zoom. Mirrors the inverse of the
/// screen-to-world math in `editor::camera::zoom_camera`.
pub(super) fn sync_card_position(
    camera: Query<(&Transform, &Projection), With<EditorCamera>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut cards: Query<(&NodeWorldPosition, &ComputedNode, &mut UiTransform)>,
) {
    let Ok((transform, projection)) = camera.single() else {
        return;
    };
    let Projection::Orthographic(ortho) = projection else {
        return;
    };
    let Ok(window) = window.single() else {
        return;
    };

    let camera_pos = transform.translation.xy();
    let window_size = Vec2::new(window.width(), window.height());
    let ui_scale = 1.0 / ortho.scale;

    for (world_pos, computed_node, mut ui_transform) in cards.iter_mut() {
        let offset = (world_pos.0 - camera_pos) / ortho.scale;
        let top_left = Vec2::new(
            offset.x + window_size.x / 2.0,
            window_size.y / 2.0 - offset.y,
        );

        // `UiTransform.scale` pivots around the card's own layout-computed center, not its
        // top-left corner (bevy_ui always scales/rotates a node in its own object-centered
        // local space -- see `UiTransform::compute_affine`). The card is an unparented,
        // top-level UI entity (see `add_node.rs`) with `left`/`top` pinned to zero, so in
        // bevy_ui's composed transform space (center-origin relative to the viewport --
        // `update_uinode_geometry_recursive` starts each root at `Affine2::IDENTITY` with
        // `parent_size` set to the full viewport) its layout center sits at
        // `half_size - half_viewport`. Working through that composition, the viewport term
        // cancels out and only the `half_size * (1 - ui_scale)` term below survives: it undoes
        // the center-pivot so the card's top-left corner -- what `NodeWorldPosition`
        // represents -- lands exactly on `top_left` at every zoom level (reducing to
        // `translation == top_left` at `ui_scale == 1`), instead of drifting relative to the
        // world as the card visually grows/shrinks around its own center.
        let half_size = computed_node.size() * computed_node.inverse_scale_factor() / 2.0;
        let translation = top_left - half_size * (1.0 - ui_scale);

        ui_transform.translation = Val2::px(translation.x, translation.y);
        ui_transform.scale = Vec2::splat(ui_scale);
    }
}

type PortsQuery<'w, 's, 'a> =
    Query<'w, 's, (Entity, &'a ChildOf), (With<PortAnchor>, Without<PortHomeRow>)>;

/// Tags every newly-spawned port socket with [`PortHomeRow`] -- its `port_row` parent at spawn
/// time -- so `drag::collapse_on_toggle` can move it back there after relocating it onto the
/// card's header while collapsed. A `bsn!` scene can't record this itself (the row's `Entity` id
/// doesn't exist until the scene is actually spawned), so it's captured here instead, once,
/// right after spawn.
pub(super) fn capture_port_home_row(mut commands: Commands, ports: PortsQuery) {
    for (port, parent) in &ports {
        commands.entity(port).insert(PortHomeRow(parent.parent()));
    }
}
