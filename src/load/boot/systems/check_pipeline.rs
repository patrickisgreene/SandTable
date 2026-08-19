use bevy::prelude::*;

use crate::load::{LoadState, boot::spinner::GraphSpinner};

/// Wait for all pipelines to be done compiling before continuing
pub fn check_pipeline(
    mut state: ResMut<NextState<LoadState>>,
    materials: Res<Assets<GraphSpinner>>,
) {
    if materials.len() > 1 {
        state.set(LoadState::Asset);
    }
}
