mod blur;
mod generators;
mod operations;
mod output;
mod preview;

use bevy::{asset::embedded_asset, prelude::*};
pub use blur::*;
pub use generators::*;
pub use operations::*;
pub use output::*;
pub use preview::*;

pub struct ImageNodesPlugin;

impl Plugin for ImageNodesPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "./blur/blur.wgsl");
        embedded_asset!(app, "./operations/resize.wgsl");
        embedded_asset!(app, "./operations/crop.wgsl");
        embedded_asset!(app, "./operations/composite.wgsl");
        embedded_asset!(app, "./operations/color_adjust.wgsl");
        app.register_type::<BlurImage>()
            .register_type::<SolidImage>()
            .register_type::<GradientImage>()
            .register_type::<CheckerImage>()
            .register_type::<NoiseImage>()
            .register_type::<ResizeImage>()
            .register_type::<CropImage>()
            .register_type::<CompositeImage>()
            .register_type::<ColorAdjust>()
            .register_type::<ImageInfo>()
            .register_type::<EncodeImage>()
            .register_type::<SaveImage>()
            .register_type::<PreviewImage>()
            .add_systems(Update, preview::sync_preview_image);
    }
}
