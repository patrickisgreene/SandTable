use bevy::{app::PluginGroupBuilder, prelude::*};

use crate::editor::{
    InputPlugin, camera::CameraPlugin, grid::GridPlugin, links::LinksPlugin,
    persistence::PersistencePlugin,
};

pub struct EditorPlugins;

impl PluginGroup for EditorPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(GridPlugin)
            .add(CameraPlugin)
            .add(InputPlugin)
            .add(LinksPlugin)
            .add(PersistencePlugin)
    }
}
