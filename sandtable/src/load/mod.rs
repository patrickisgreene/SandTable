pub mod asset;
pub mod boot;
pub mod configure;
pub mod layout;
pub mod plugin;
pub mod populate;
pub mod present;
pub mod state;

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
