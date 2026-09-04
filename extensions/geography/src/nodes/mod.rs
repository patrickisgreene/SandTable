//! Built-in Geography node categories.

mod bridges;
mod construction;
mod fields;
mod geometry_util;
mod import;
mod metadata;
mod output;
mod raster;
mod raster_util;
mod topology;
mod value;

use bevy::prelude::*;
pub use bridges::*;
pub use construction::*;
pub use fields::*;
pub use geometry_util::GeometryFamily;
pub use import::*;
pub use metadata::*;
pub use output::*;
pub use raster::*;
pub use topology::*;

/// Registers the full built-in Geography node library.
pub struct GeographyNodesPlugin;

impl Plugin for GeographyNodesPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(import::ImportNodesPlugin)
            .add_plugins(bridges::GeographyBridgeNodesPlugin)
            .add_plugins(output::OutputNodesPlugin)
            .add_plugins(metadata::MetadataNodesPlugin)
            .add_plugins(construction::ConstructionNodesPlugin)
            .add_plugins(fields::FieldsNodesPlugin)
            .add_plugins(topology::TopologyNodesPlugin)
            .add_plugins(raster::RasterNodesPlugin);
    }
}
