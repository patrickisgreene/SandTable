use bevy::{ecs::observer::Observer, prelude::*};
use snd_app::{AppState, RunningState};

use super::{
    drag::NodeStackOrder,
    persistence_sync::sync_properties_to_graph,
    properties::{
        on_bool_property_changed, on_f32_property_changed, on_f64_property_changed,
        on_i32_property_changed, on_i64_property_changed, on_respawn_node_body,
        on_string_property_changed, seed_text_property, sync_text_property,
    },
    sync::{capture_port_home_row, sync_card_position},
    title_sync::sync_node_title,
};
use crate::edit::camera::{pan_camera, zoom_camera};

pub struct NodePlugin;

impl Plugin for NodePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NodeStackOrder>();

        // Dragging and collapse are handled by observers attached at spawn time (see
        // `drag::drag_card`/`drag::collapse_on_toggle`). Position tracking needs a real system
        // since it has to run every frame regardless of input; cards only ever exist once
        // `AppState::Running` is reached, so it's gated the same way as everything else here.
        // Pure screen-space rendering (not a graph mutation), so -- unlike the group below -- it
        // stays active in every `RunningState`, matching `GridPlugin`/`LinksPlugin`.
        //
        // Must run after pan_camera/zoom_camera (same constraint as GridPlugin's
        // sync_grid_view) so nodes and the grid read the same frame's camera state -
        // otherwise the scheduler can run this before the camera update, making nodes
        // lag a frame behind the grid and appear to drift during zoom/pan.
        app.add_systems(
            Update,
            (
                sync_card_position.after(pan_camera).after(zoom_camera),
                capture_port_home_row,
            )
                .run_if(in_state(AppState::Running)),
        );

        // These push UI edits into the graph's CRDT storage -- Edit-only, unlike the group above.
        app.add_systems(
            Update,
            (
                sync_properties_to_graph,
                sync_node_title,
                seed_text_property,
                sync_text_property.after(seed_text_property),
            )
                .run_if(in_state(RunningState::Edit)),
        );

        // Property-change observers are global (react to any `NodePropertyMarker`-tagged
        // control, not just ones a node author wires up individually), so they're registered
        // here rather than attached per-control in `node_body`. Edit-only: every one of these
        // mutates a node's properties.
        app.world_mut()
            .spawn(Observer::new(on_string_property_changed).run_if(in_state(RunningState::Edit)));
        app.world_mut()
            .spawn(Observer::new(on_f32_property_changed).run_if(in_state(RunningState::Edit)));
        app.world_mut()
            .spawn(Observer::new(on_f64_property_changed).run_if(in_state(RunningState::Edit)));
        app.world_mut()
            .spawn(Observer::new(on_i32_property_changed).run_if(in_state(RunningState::Edit)));
        app.world_mut()
            .spawn(Observer::new(on_i64_property_changed).run_if(in_state(RunningState::Edit)));
        app.world_mut()
            .spawn(Observer::new(on_bool_property_changed).run_if(in_state(RunningState::Edit)));
        app.world_mut()
            .spawn(Observer::new(on_respawn_node_body).run_if(in_state(RunningState::Edit)));
    }
}
