use bevy::prelude::*;
use snd_app::RunningState;

use crate::{edit::commands::OpenWorkspace, widgets::PendingAction};

/// Carries out `pending` unconditionally, without saving first -- the unsaved-changes dialog's
/// Discard button.
pub struct ProceedWithPendingAction {
    pub pending: PendingAction,
}

impl Command for ProceedWithPendingAction {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        world
            .resource_mut::<NextState<RunningState>>()
            .set(RunningState::Edit);
        match self.pending {
            PendingAction::OpenWorkspace(path) => {
                OpenWorkspace { path }.apply(world);
            },
        }
    }
}
