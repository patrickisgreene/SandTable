use bevy::prelude::*;

use crate::app::load::LoadState;

/// TODO: Wait for all pipelines to be done compiling before continuing
pub fn check_pipeline(mut state: ResMut<NextState<LoadState>>) { state.set(LoadState::Asset); }
