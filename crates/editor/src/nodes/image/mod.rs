mod blur;
mod preview;

use bevy::{asset::embedded_asset, prelude::*};
pub use blur::*;
pub use preview::*;

pub struct ImageNodesPlugin;

impl Plugin for ImageNodesPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "./blur/blur.wgsl");
        app.register_type::<BlurImage>()
            .register_type::<PreviewImage>();

        app.add_systems(Update, sync_preview_image);
    }
}
