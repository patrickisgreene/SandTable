use bevy::asset::Handle;
use sndfile::SndContents;

#[derive(Debug, PartialEq, Clone)]
pub enum WorkspaceRef {
    Local,
    Remote(Handle<SndContents>),
}
