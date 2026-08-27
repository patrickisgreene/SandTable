use bevy::asset::Handle;
use snd_file::SndContents;

#[derive(Debug, PartialEq, Clone, Hash, Eq)]
pub enum WorkspaceRef {
    Local,
    Remote(Handle<SndContents>),
}
