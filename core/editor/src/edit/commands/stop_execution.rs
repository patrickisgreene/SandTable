use bevy::prelude::*;
use snd_app::RunningState;
use snd_exec::{ExecutionState, RunQueue};

/// Soft-stops a running execution batch: clears the [`RunQueue`], marks
/// [`ExecutionState::running`] as `false`, and returns to [`RunningState::Edit`]. In-flight async
/// node tasks are dropped with the queue; already-running external work may finish naturally,
/// but can no longer publish results into the scheduler.
pub struct StopExecution;

impl Command for StopExecution {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        let temporary = world.resource::<RunQueue>().temporary_nodes.clone();
        for entity in temporary {
            if let Ok(entity) = world.get_entity_mut(entity) {
                entity.despawn();
            }
        }
        *world.resource_mut::<RunQueue>() = RunQueue::default();
        world.resource_mut::<ExecutionState>().running = false;
        world
            .resource_mut::<NextState<RunningState>>()
            .set(RunningState::Edit);
    }
}
