use bevy::{ecs::observer::Observer, prelude::*};

use super::{
    properties::{
        on_f32_property_changed, on_f64_property_changed, on_i32_property_changed,
        on_i64_property_changed, on_string_property_changed,
    },
    sync::sync_card_position,
};
use crate::AppState;

pub struct NodePlugin;

impl Plugin for NodePlugin {
    fn build(&self, app: &mut App) {
        // Dragging and collapse are handled by observers attached at spawn time (see
        // `drag::drag_card`/`drag::collapse_on_toggle`). Position tracking needs a real system
        // since it has to run every frame regardless of input; cards only ever exist once
        // `AppState::Running` is reached, so it's gated the same way as everything else here.
        app.add_systems(
            Update,
            sync_card_position.run_if(in_state(AppState::Running)),
        );

        // Property-change observers are global (react to any `NodePropertyMarker`-tagged
        // control, not just ones a node author wires up individually), so they're registered
        // here rather than attached per-control in `node_body`.
        app.world_mut()
            .spawn(Observer::new(on_string_property_changed).run_if(in_state(AppState::Running)));
        app.world_mut()
            .spawn(Observer::new(on_f32_property_changed).run_if(in_state(AppState::Running)));
        app.world_mut()
            .spawn(Observer::new(on_f64_property_changed).run_if(in_state(AppState::Running)));
        app.world_mut()
            .spawn(Observer::new(on_i32_property_changed).run_if(in_state(AppState::Running)));
        app.world_mut()
            .spawn(Observer::new(on_i64_property_changed).run_if(in_state(AppState::Running)));
    }
}
