use bevy::prelude::*;

use crate::app::RunningState;

/// Leaves `RunningState::Executing`/`Trace` and returns to `RunningState::Edit`, re-enabling every
/// graph-mutating system gated on it. No-op if already in `Edit`. Doesn't touch `ExecutionState` --
/// a `Trace` view still wants its last run's status/log visible after returning to editing.
pub struct ReturnToEdit;

impl Command for ReturnToEdit {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        world
            .resource_mut::<NextState<RunningState>>()
            .set(RunningState::Edit);
    }
}
