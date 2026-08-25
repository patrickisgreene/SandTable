pub mod actions;
pub mod components;
pub mod font;
pub mod keybindings;
mod pending_properties_ops;
mod pending_save_conflicts;
mod subgraph_breadcrumb;
pub mod themes;
mod workspace_active_graph;
mod workspace_active_profile;
mod workspace_active_theme;
mod workspace_dirty;
mod workspace_handle;
mod workspace_path;
mod workspace_ref;
mod workspace_save_baseline;
mod workspace_viewed_graph;
mod working_graph_revisions;

pub use actions::*;
use bevy::{app::PluginGroupBuilder, prelude::*};
pub use components::*;
pub use keybindings::*;
pub use pending_properties_ops::*;
pub use pending_save_conflicts::*;
pub use subgraph_breadcrumb::*;
pub use workspace_active_graph::*;
pub use workspace_active_profile::*;
pub use workspace_active_theme::*;
pub use workspace_dirty::*;
pub use workspace_handle::*;
pub use workspace_path::*;
pub use workspace_ref::*;
pub use workspace_save_baseline::*;
pub use workspace_viewed_graph::*;
pub use working_graph_revisions::*;

pub struct CorePlugins;

impl PluginGroup for CorePlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(font::FontPlugin)
            .add(AppActionsPlugin)
    }
}
