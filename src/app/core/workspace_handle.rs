use bevy::prelude::*;
use sndfile::SndContents;

#[derive(Resource, Debug, PartialEq, Clone, Deref, DerefMut)]
pub struct WorkspaceHandle(pub Handle<SndContents>);
