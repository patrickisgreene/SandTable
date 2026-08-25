use bevy::{ecs::observer::Observer, prelude::*};

use super::{
    VariableType, Variables,
    observers::{
        on_bool_value_changed, on_f32_value_changed, on_f64_value_changed, on_i32_value_changed,
        on_i64_value_changed, on_variable_type_selected,
    },
    sync::{
        sync_variable_names, sync_variable_node_ports, sync_variable_rows,
        sync_variable_text_values, sync_variables_panel_visibility, sync_variables_to_properties,
    },
};
use crate::app::AppState;

pub struct VariablesPlugin;

impl Plugin for VariablesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Variables>()
            .register_type::<VariableType>();

        // `.chain()`'d so a frame's captures (a committed rename / a live text value) land
        // before the systems that react to `Variables` changes read it in the same frame.
        app.add_systems(
            Update,
            (
                sync_variables_panel_visibility,
                sync_variable_names,
                sync_variable_text_values,
                sync_variable_rows,
                sync_variable_node_ports,
                sync_variables_to_properties,
            )
                .chain()
                .run_if(in_state(AppState::Running)),
        );

        // Control observers are global (spawned the same way `NodePlugin`'s property observers
        // are): rows are assembled from reused widget scenes (`enum_select`/`type_input`) that
        // fire their `ValueChange<T>` events from entities built inside those scenes, so none of
        // them have a call site to attach an observer to.
        app.world_mut()
            .spawn(Observer::new(on_variable_type_selected).run_if(in_state(AppState::Running)));
        app.world_mut()
            .spawn(Observer::new(on_bool_value_changed).run_if(in_state(AppState::Running)));
        app.world_mut()
            .spawn(Observer::new(on_i32_value_changed).run_if(in_state(AppState::Running)));
        app.world_mut()
            .spawn(Observer::new(on_i64_value_changed).run_if(in_state(AppState::Running)));
        app.world_mut()
            .spawn(Observer::new(on_f32_value_changed).run_if(in_state(AppState::Running)));
        app.world_mut()
            .spawn(Observer::new(on_f64_value_changed).run_if(in_state(AppState::Running)));
    }
}
