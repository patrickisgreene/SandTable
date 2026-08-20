use bevy::asset::Handle;
use sndfile::SndContents;

#[derive(Debug, PartialEq, Clone, Hash, Eq)]
pub enum WorkspaceRef {
    Local,
    Remote(Handle<SndContents>),
}
