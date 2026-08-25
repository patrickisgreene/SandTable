use bevy::prelude::*;
use sndfile::SndContents;

#[derive(Component)]
pub struct WorkspaceReferenceFile {
    pub id:     usize,
    pub handle: Handle<SndContents>,
}
