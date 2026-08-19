use bevy::prelude::*;
use sndfile::SndContents;

use crate::{core::WorkspaceHandle, load::LoadState};

pub fn check_asset(
    mut state: ResMut<NextState<LoadState>>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
) {
    if files.get(&**handle).is_some() {
        state.set(LoadState::Populate);
    }
}
