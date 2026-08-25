use bevy::{asset::embedded_asset, prelude::*, ui::UiSystems};

use super::attach::{
    sync_failed_status_rings, sync_ring_materials, sync_running_status_rings,
    sync_succeeded_status_rings,
};
use crate::{app::AppState, widgets::TargetOutlineMaterial};

pub struct TargetStatusPlugin;

impl Plugin for TargetStatusPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "./shader.wgsl");
        app.add_plugins(UiMaterialPlugin::<TargetOutlineMaterial>::default());

        app.add_systems(
            PostUpdate,
            // `sync_running_status_rings`/`sync_failed_status_rings`/`sync_succeeded_status_rings`
            // spawn/despawn rings in reaction to `ExecutionState`; `sync_ring_materials` reads this
            // frame's `ComputedNode` to keep every ring's
            // `half_size` matched to its card's actual size, so it must run after bevy_ui has
            // finished layout for the frame -- same constraint `editor::links::LinksPlugin` has on
            // its own overlay sync system. A ring spawned this frame (its `Commands` spawn is
            // deferred) picks up its correct `half_size` on the following frame instead of
            // immediately -- same one-frame pop-in `attach_target_ring` already has today.
            (
                sync_running_status_rings,
                sync_failed_status_rings,
                sync_succeeded_status_rings,
                sync_ring_materials.after(UiSystems::Layout),
            )
                .run_if(in_state(AppState::Running)),
        );
    }
}
