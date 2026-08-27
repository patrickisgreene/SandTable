mod path_exists;
mod read_file;
mod write_file;

use bevy::prelude::*;
use path_exists::*;
use read_file::*;
use write_file::*;

pub struct FilesystemNodesPlugin;

impl Plugin for FilesystemNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<PathExists>()
            .register_type::<WriteFile>()
            .register_type::<ReadTextFile>();
    }
}
