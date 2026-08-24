pub mod core;
pub mod editor;
pub mod execution;
pub mod load;
pub mod node;
pub mod nodes;
pub mod types;
pub mod widgets;

mod cli;
mod plugin;
mod state;

use bevy::{
    app::PluginGroupBuilder, feathers::FeathersPlugins, input_focus::InputFocusPlugin, prelude::*,
};
pub use cli::CliArgs;
pub use plugin::*;
pub use state::*;

use crate::types::Type;

pub struct SandTablePlugins {
    args: CliArgs,
}

impl Default for SandTablePlugins {
    fn default() -> Self {
        Self {
            args: CliArgs::get(),
        }
    }
}

impl PluginGroup for SandTablePlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            // Note: It is important the asset source plugin loads before
            //       bevy asset plugins. Absolute, not the `default()` (relative
            //       to `FileAssetReader::get_base_path`, i.e. `CARGO_MANIFEST_DIR`
            //       under `cargo run` -- never what we want here) -- see
            //       `SndAssetSourcePlugin::new`'s own doc comment.
            .add(sndfile::asset::SndAssetSourcePlugin::<Type>::new(
                self.args.workspace_dir(),
            ))
            .add_group(self.default_plugins())
            .add_group(FeathersPlugins)
            .add(InputFocusPlugin)
            // Note: It is important that this loads after the bevy
            //       asset plugin.
            .add(sndfile::asset::SndAssetLoaderPlugin)
            .add_group(core::CorePlugins)
            .add(SandTablePlugin {
                args: self.args.clone(),
            })
            .add(nodes::NodesPlugin)
            .add(execution::ExecutionPlugin)
            .add_group(load::LoadPlugins)
            .add_group(editor::EditorPlugins)
            .add_group(widgets::WidgetPlugins)
    }
}

impl SandTablePlugins {
    fn default_plugins(&self) -> PluginGroupBuilder {
        DefaultPlugins
            .build()
            .set(WindowPlugin {
                primary_window: Window {
                    present_mode: bevy::window::PresentMode::AutoNoVsync,
                    ..Default::default()
                }
                .into(),
                ..Default::default()
            })
            .set(self.args.log_plugin())
            // `file_path` here is inert: `SndAssetSourcePlugin` (added above, before this
            // group) already registered the default asset source with our own absolute
            // `workspace_dir()`, and `AssetPlugin::build`'s own default-source construction
            // only fills in a source that isn't already registered -- see
            // `SndAssetSourcePlugin`'s doc comment. Left at `AssetPlugin::default()` rather
            // than also setting `file_path` here, which would misleadingly suggest it does
            // something.
            .set(AssetPlugin::default())
    }
}
