use bevy::{asset::embedded_asset, prelude::*, ui::UiSystems};
use snd_app::{AppState, RunningState};

use super::attach::{
    despawn_problem_rings_on_exit_edit, despawn_status_rings_on_edit, sync_failed_status_rings,
    sync_problem_rings, sync_ring_materials, sync_running_status_rings,
    sync_succeeded_status_rings,
};
use crate::widgets::TargetOutlineMaterial;

pub struct TargetStatusPlugin;

impl Plugin for TargetStatusPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "./shader.wgsl");
        app.add_plugins(UiMaterialPlugin::<TargetOutlineMaterial>::default());

        // `sync_running_status_rings`/`sync_failed_status_rings`/`sync_succeeded_status_rings`
        // spawn/despawn rings in reaction to `ExecutionState`; `sync_ring_materials` reads this
        // frame's `ComputedNode` to keep every ring's `half_size` matched to its card's actual
        // size, so it must run after bevy_ui has finished layout for the frame.
        //
        // The three sync systems are **exclusive** (`&mut World`), matching `attach_target_ring`'s
        // pattern, so ring entities are created synchronously in the hierarchy. This guarantees
        // they exist when `UiSystems::Stack` builds the per-frame render stack and assigns
        // `ComputedStackIndex` -- deferred `Commands` cannot provide this guarantee even with
        // an explicit `ApplyDeferred`, causing status rings to render above link overlays despite
        // carrying `ZIndex(-1)`.
        //
        // The spawn systems are gated on `not(in_state(RunningState::Edit))` so they only run
        // during Executing/Trace. `sync_ring_materials` still runs in Edit to keep target rings
        // sized correctly.
        app.add_systems(
            PostUpdate,
            (
                (
                    sync_running_status_rings,
                    sync_failed_status_rings,
                    sync_succeeded_status_rings,
                )
                    .after(UiSystems::Layout)
                    .before(UiSystems::Stack)
                    .run_if(not(in_state(RunningState::Edit))),
                // The problem ring is the mirror image: it only has anything to show while the
                // graph is editable (`snd_exec::GraphValidation` is only ever recomputed during
                // `RunningState::Edit`), unlike the execution-status rings above.
                sync_problem_rings
                    .after(UiSystems::Layout)
                    .before(UiSystems::Stack)
                    .run_if(in_state(RunningState::Edit)),
                sync_ring_materials
                    .after(UiSystems::Layout)
                    .before(UiSystems::Stack),
            )
                .run_if(in_state(AppState::Running)),
        );

        app.add_systems(
            OnEnter(RunningState::Edit),
            despawn_status_rings_on_edit.run_if(in_state(AppState::Running)),
        );
        app.add_systems(
            OnExit(RunningState::Edit),
            despawn_problem_rings_on_exit_edit.run_if(in_state(AppState::Running)),
        );
    }
}
