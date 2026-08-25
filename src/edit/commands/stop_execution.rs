use bevy::prelude::*;

use crate::{
    app::RunningState,
    exec::{ExecutionState, RunQueue},
};

/// Soft-stops a running execution: clears the [`RunQueue`], marks
/// [`ExecutionState::running`] as `false`, and returns to [`RunningState::Edit`]. In-flight async
/// node tasks are not cancelled (they will finish naturally and write into orphaned entities) --
/// this is a UI-level stop, not a process kill.
pub struct StopExecution;

impl Command for StopExecution {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        *world.resource_mut::<RunQueue>() = RunQueue::default();
        world.resource_mut::<ExecutionState>().running = false;
        world
            .resource_mut::<NextState<RunningState>>()
            .set(RunningState::Edit);
    }
}
