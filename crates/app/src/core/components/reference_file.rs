use bevy::prelude::*;
use snd_file::SndContents;

#[derive(Component)]
pub struct WorkspaceReferenceFile {
    pub id:     usize,
    pub handle: Handle<SndContents>,
}
