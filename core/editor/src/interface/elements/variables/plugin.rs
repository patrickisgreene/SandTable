use bevy::{ecs::observer::Observer, prelude::*};
use snd_app::{AppState, RunningState};

use super::{
    VariableTypeRegistry, Variables,
    observers::{
        on_bool_value_changed, on_f32_value_changed, on_f64_value_changed, on_i32_value_changed,
        on_i64_value_changed,
    },
    sync::{
        seed_variable_node_choices, seed_variable_type_items, sync_variable_names,
        sync_variable_node_selectors, sync_variable_nodes, sync_variable_revision_rows,
        sync_variable_rows, sync_variable_text_values, sync_variables_panel_visibility,
        sync_variables_to_storage,
    },
};

pub struct VariablesPlugin;

impl Plugin for VariablesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Variables>()
            .init_resource::<VariableTypeRegistry>();

        // Tab visibility only, unrelated to `Variables` itself -- stays active in every
        // `RunningState` like `file_panel::sync_active_panel`.
        app.add_systems(
            Update,
            sync_variables_panel_visibility.run_if(in_state(AppState::Running)),
        );
        app.add_systems(
            Update,
            sync_variable_revision_rows.run_if(in_state(AppState::Running)),
        );

        // `Variables` can only change via the Edit-gated inputs/observers below, so this whole
        // chain is a no-op outside `RunningState::Edit` -- gated the same way rather than left to
        // no-op on its own. `.chain()`'d so a frame's captures (a committed rename / a live text
        // value) land before the systems that react to `Variables` changes read it in the same
        // frame.
        app.add_systems(
            Update,
            (
                sync_variable_names,
                sync_variable_text_values,
                sync_variable_rows,
                seed_variable_type_items,
                sync_variable_nodes,
                sync_variable_node_selectors,
                seed_variable_node_choices,
                sync_variables_to_storage,
            )
                .chain()
                .run_if(in_state(RunningState::Edit)),
        );

        // Control observers are global (spawned the same way `NodePlugin`'s property observers
        // are): rows are assembled from reused widget scenes (`enum_select`/`type_input`) that
        // fire their `ValueChange<T>` events from entities built inside those scenes, so none of
        // them have a call site to attach an observer to. Edit-only: every one of these mutates
        // `Variables`.
        app.world_mut()
            .spawn(Observer::new(on_bool_value_changed).run_if(in_state(RunningState::Edit)));
        app.world_mut()
            .spawn(Observer::new(on_i32_value_changed).run_if(in_state(RunningState::Edit)));
        app.world_mut()
            .spawn(Observer::new(on_i64_value_changed).run_if(in_state(RunningState::Edit)));
        app.world_mut()
            .spawn(Observer::new(on_f32_value_changed).run_if(in_state(RunningState::Edit)));
        app.world_mut()
            .spawn(Observer::new(on_f64_value_changed).run_if(in_state(RunningState::Edit)));
    }
}
