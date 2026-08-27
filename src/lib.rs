pub mod app;
pub mod edit;
pub mod exec;
pub mod graph;
pub mod interface;

mod plugin;

use bevy::{
    app::PluginGroupBuilder,
    feathers::FeathersPlugins,
    input_focus::InputFocusPlugin,
    pbr::wireframe::WireframePlugin,
    prelude::*,
    render::{
        RenderPlugin,
        settings::{RenderCreation, WgpuFeatures, WgpuSettings},
    },
};
pub use interface::*;
pub use plugin::*;

use crate::{app::CliArgs, graph::types::Type};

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
            .add(snd_file::asset::SndAssetSourcePlugin::<Type>::new(
                self.args.workspace_dir(),
            ))
            .add_group(self.default_plugins())
            .add_group(FeathersPlugins)
            .add(WireframePlugin::default())
            .add(InputFocusPlugin)
            // Note: It is important that this loads after the bevy
            //       asset plugin.
            .add(snd_file::asset::SndAssetLoaderPlugin)
            .add_group(app::core::CorePlugins)
            .add(SandTablePlugin {
                args: self.args.clone(),
            })
            .add(graph::nodes::NodesPlugin)
            .add(exec::ExecutionPlugin)
            .add_group(app::load::LoadPlugins)
            .add_group(edit::EditorPlugins)
            .add_group(interface::InterfacePlugins)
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
            // `POLYGON_MODE_LINE` is required for `bevy::pbr::wireframe::WireframePlugin`
            // (added in `SandTablePlugins::build`) -- without it, the renderer logs an error
            // and silently skips every `Wireframe`-marked entity (see
            // `nodes::preview_mesh::PreviewMesh`).
            .set(RenderPlugin {
                render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                    features: WgpuSettings::default().features | WgpuFeatures::POLYGON_MODE_LINE,
                    ..default()
                })),
                ..default()
            })
    }
}
