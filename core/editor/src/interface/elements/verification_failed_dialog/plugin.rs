use bevy::prelude::*;

pub struct VerificationFailedDialogPlugin;

impl Plugin for VerificationFailedDialogPlugin {
    fn build(&self, _app: &mut App) {
        // Dismissal is an observer attached at spawn time (see
        // `dismiss_verification_failed_backdrop`/`acknowledge_verification_failed`); nothing
        // needs registering here.
    }
}
