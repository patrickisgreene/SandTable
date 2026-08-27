use bevy::{app::PluginGroupBuilder, prelude::*};

pub struct CorePlugins;

impl PluginGroup for CorePlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(snd_app::core::font::FontPlugin)
            .add(snd_editor::actions::AppActionsPlugin)
    }
}
