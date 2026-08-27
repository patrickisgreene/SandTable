mod preview_mesh;

use bevy::prelude::*;
pub use preview_mesh::*;

pub struct MeshNodesPlugin;

impl Plugin for MeshNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<PreviewMesh>().add_systems(
            Update,
            (
                spawn_preview_mesh_rigs,
                despawn_orphaned_preview_mesh_rigs,
                sync_preview_mesh,
            ),
        );
    }
}
