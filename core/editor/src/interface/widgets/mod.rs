pub mod breadcrumb;
pub mod target_status;
pub mod types {
    pub use snd_controls::types::*;
}

use bevy::{app::PluginGroupBuilder, prelude::*};
pub use breadcrumb::*;
pub use snd_widgets::*;
pub use target_status::*;
pub use types::*;

pub struct WidgetPlugins;

impl PluginGroup for WidgetPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(breadcrumb::BreadcrumbPlugin)
            .add(target_status::TargetStatusPlugin)
    }
}
