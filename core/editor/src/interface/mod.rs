use bevy::{app::PluginGroupBuilder, prelude::*};

pub mod elements;
pub mod widgets;

pub use elements::*;
pub use widgets::*;

pub struct InterfacePlugins;

impl PluginGroup for InterfacePlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add_group(widgets::WidgetPlugins)
            .add_group(elements::ElementsPlugins)
    }
}
