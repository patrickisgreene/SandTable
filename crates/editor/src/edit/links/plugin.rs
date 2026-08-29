use bevy::{asset::embedded_asset, ecs::observer::Observer, prelude::*, ui::UiSystems};
use snd_app::{AppState, RunningState};

use super::{LinkDragState, Links, LinksMaterial, systems};

pub struct LinksPlugin;

impl Plugin for LinksPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "./shaders/shader.wgsl");
        app.add_plugins(UiMaterialPlugin::<LinksMaterial>::default())
            .init_resource::<Links>()
            .init_resource::<LinkDragState>();

        app.add_systems(
            Update,
            systems::attach_overlay_material.run_if(in_state(AppState::Running)),
        );

        // Reads this frame's `UiGlobalTransform` to place link endpoints, so it must run after
        // bevy_ui has finished layout for the frame (same constraint that puts `sync_grid_view`
        // after `pan_camera`/`zoom_camera`, just one schedule over -- `UiGlobalTransform` isn't
        // computed until `PostUpdate`'s `UiSystems::Layout`). `sync_overlay_materials` also needs
        // this frame's layout, plus `sync_links_view` to have already written the active link
        // count it copies from the background material.
        app.add_systems(
            PostUpdate,
            (
                systems::sync_links_view,
                systems::sync_overlay_materials,
                systems::port_value_visibility,
            )
                .chain()
                .after(UiSystems::Layout)
                .run_if(in_state(AppState::Running)),
        );

        // Global observers (not per-entity `bsn!` `on(...)` attachments) since the drag gesture's
        // shared state (which port started it, which port is the current snap candidate) has to
        // be readable/writable across all three event types, dispatched against any port entity
        // -- mirrors `NodePlugin`'s property-change observers. Gated to `Edit` (not just
        // `AppState::Running`): dragging a link mutates the graph, so it must stop during
        // `Executing`/`Trace` the same as every other graph-mutating input.
        app.world_mut()
            .spawn(Observer::new(systems::start_port_drag).run_if(in_state(RunningState::Edit)));
        app.world_mut()
            .spawn(Observer::new(systems::update_port_drag).run_if(in_state(RunningState::Edit)));
        app.world_mut()
            .spawn(Observer::new(systems::end_port_drag).run_if(in_state(RunningState::Edit)));
    }
}
