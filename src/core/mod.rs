pub mod components;
pub mod font;
pub mod themes;
mod workspace_active_graph;
mod workspace_active_profile;
mod workspace_active_theme;
mod workspace_handle;
mod workspace_path;
mod workspace_ref;

use bevy::{app::PluginGroupBuilder, prelude::*};
pub use components::*;
pub use workspace_active_graph::*;
pub use workspace_active_profile::*;
pub use workspace_active_theme::*;
pub use workspace_handle::*;
pub use workspace_path::*;
pub use workspace_ref::*;

pub struct CorePlugins;

impl PluginGroup for CorePlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>().add(font::FontPlugin)
    }
}
