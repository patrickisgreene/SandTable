use bevy::prelude::*;
use snd_app::VerificationFailure;

use crate::edit::open_verification_failed_dialog as open_dialog;

/// The Run button's own "why is this disabled" affordance: clicking it while
/// `snd_exec::GraphValidation` has already gated it off shows the same dialog
/// `editor::commands::RunTarget` would fall back to, without attempting a run first.
pub struct OpenVerificationFailedDialog {
    pub failures: Vec<VerificationFailure>,
}

impl Command for OpenVerificationFailedDialog {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out { open_dialog(world, self.failures); }
}
