mod asset;
mod boot;
mod configure;
mod layout;
mod plugin;
mod populate;
mod present;
mod state;

use bevy::{app::PluginGroupBuilder, prelude::*};
pub use plugin::*;
pub use state::*;

pub struct LoadPlugins;

impl PluginGroup for LoadPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(LoadPlugin)
            .add(boot::BootPlugin)
            .add(asset::LoadAssetPlugin)
            .add(populate::LoadPopulatePlugin)
            .add(configure::LoadConfigurePlugin)
            .add(layout::LoadLayoutPlugin)
            .add(present::LoadPresentPlugin)
    }
}
