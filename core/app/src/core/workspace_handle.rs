use bevy::prelude::*;
use snd_file::SndContents;

#[derive(Resource, Debug, PartialEq, Clone, Deref, DerefMut)]
pub struct WorkspaceHandle(pub Handle<SndContents>);
