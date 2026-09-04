use bevy::{app::PluginGroupBuilder, prelude::*};

use crate::{
    EditorCorePlugin, GraphToolsCorePlugin,
    edit::{
        InputPlugin, actions::EditorCommandPlugin, camera::CameraPlugin, grid::GridPlugin,
        links::LinksPlugin, persistence::PersistencePlugin,
    },
};

pub struct EditorPlugins;

impl PluginGroup for EditorPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(EditorCorePlugin)
            .add(GraphToolsCorePlugin)
            .add(GridPlugin)
            .add(CameraPlugin)
            .add(InputPlugin)
            .add(LinksPlugin)
            .add(PersistencePlugin)
            .add(EditorCommandPlugin)
    }
}
