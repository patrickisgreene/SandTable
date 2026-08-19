use bevy::prelude::*;

#[derive(Resource, Debug, Deref, DerefMut)]
pub struct WorkspaceReferenceFiles {
    inner: HashMap<PathBuf, Handle>,
}
