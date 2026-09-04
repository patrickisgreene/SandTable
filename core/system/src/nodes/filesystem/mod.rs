mod operations;
mod path_exists;
mod read_file;
mod write_file;

use bevy::prelude::*;
use operations::*;
use path_exists::*;
use read_file::*;
use write_file::*;

pub struct FilesystemNodesPlugin;

impl Plugin for FilesystemNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<PathExists>()
            .register_type::<WriteText>()
            .register_type::<ReadText>()
            .register_type::<ReadBytes>()
            .register_type::<WriteBytes>()
            .register_type::<FileMetadata>()
            .register_type::<ListDirectory>()
            .register_type::<CreateDirectory>()
            .register_type::<CopyPath>()
            .register_type::<MovePath>()
            .register_type::<DeletePath>();
    }
}
