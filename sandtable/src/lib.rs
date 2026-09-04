pub mod bootstrap;
mod extension_integration;
mod extension_ui;
pub mod headless;
pub mod load;

mod plugin;

use std::time::Duration;

use bevy::{
    app::{PluginGroupBuilder, ScheduleRunnerPlugin},
    feathers::FeathersPlugins,
    input_focus::InputFocusPlugin,
    pbr::wireframe::WireframePlugin,
    prelude::*,
    render::{
        RenderPlugin,
        settings::{RenderCreation, WgpuFeatures, WgpuSettings},
    },
    winit::WinitPlugin,
};
pub use plugin::*;
use snd_app::CliArgs;

pub struct SandTablePlugins {
    args:     CliArgs,
    /// Set via [`SandTablePlugins::headless`] for `sandtable run` (`design/app/CliArgs.md`) --
    /// no window/winit event loop, driven instead by [`ScheduleRunnerPlugin`] running flat-out
    /// until `headless::HeadlessRunPlugin` (or anything else) sends `AppExit`. `RenderPlugin`
    /// still loads either way -- GPU node execution (`exec::gpu::GpuComputePlugin`) depends on the
    /// `RenderApp` sub-app it creates, regardless of whether there's an actual OS window to
    /// present to.
    headless: bool,
}

impl Default for SandTablePlugins {
    fn default() -> Self {
        Self {
            args:     CliArgs::get(),
            headless: false,
        }
    }
}

impl SandTablePlugins {
    /// The `sandtable run` entry point (`crates/sandtable/src/bin/sandtable.rs`) -- see
    /// [`SandTablePlugins::headless`]'s doc comment.
    pub fn headless(args: CliArgs) -> Self {
        Self {
            args,
            headless: true,
        }
    }
}

impl PluginGroup for SandTablePlugins {
    fn build(self) -> PluginGroupBuilder {
        let headless = self.headless;
        let command = self.args.command();
        let mut group = PluginGroupBuilder::start::<Self>()
            // Note: It is important the asset source plugin loads before
            //       bevy asset plugins. Absolute, not the `default()` (relative
            //       to `FileAssetReader::get_base_path`, i.e. `CARGO_MANIFEST_DIR`
            //       under `cargo run` -- never what we want here) -- see
            //       `SndAssetSourcePlugin::new`'s own doc comment.
            .add(snd_file::asset::SndAssetSourcePlugin::<()>::new(
                self.args.workspace_dir(),
            ))
            .add_group(self.default_plugins())
            .add_group(FeathersPlugins)
            .add(WireframePlugin::default())
            .add(InputFocusPlugin)
            // Note: It is important that this loads after the bevy
            //       asset plugin.
            .add(snd_file::asset::SndAssetLoaderPlugin)
            .add_group(bootstrap::CorePlugins)
            .add(SandTablePlugin {
                args: self.args.clone(),
            })
            .add(snd_graph::GraphPlugin)
            .add(snd_extension::ExtensionPlugin)
            .add(snd_exec::ExecutionPlugin)
            .add(snd_widgets::WidgetsPlugin)
            .add(snd_controls::ControlsPlugin)
            .add(snd_elements::ElementsPlugin)
            .add_group(snd_editor::edit::EditorPlugins)
            .add(snd_system::SystemPlugin)
            .add(snd_geometry::GeometryPlugin)
            .add(snd_geography::GeographyPlugin)
            .add(snd_shader::ShaderPlugin)
            .add(snd_tools::ToolsPlugin)
            .add(snd_ai::AiPlugin)
            .add(extension_integration::ExtensionIntegrationPlugin)
            .add(extension_ui::ExtensionUiPlugin)
            .add_group(snd_editor::InterfacePlugins)
            .add_group(load::LoadPlugins);

        // Bevy's built-in Remote Protocol (BRP) -- a loopback JSON-RPC/HTTP listener for external
        // dev tooling, opt-in only via `--remote` (`design/app/CliArgs.md`; deliberately a
        // different flag from `--mcp`, which is for the separate, not-yet-built Model Context
        // Protocol server design in `design/app/AI.md`). Matched by reference so `command` is
        // still available (by value) for the headless/`Run` check below.
        if let snd_app::Command::Open {
            remote: true,
            remote_port,
            ..
        } = &command
        {
            let mut http_plugin = bevy::remote::http::RemoteHttpPlugin::default();
            if let Some(port) = remote_port {
                http_plugin = http_plugin.with_port(*port);
            }
            group = group
                .add(bevy::remote::RemotePlugin::default())
                .add(http_plugin);
        }

        // Only meaningful for `sandtable run` (`self.headless`); `command` is always
        // `Command::Open { .. }` for the interactive GUI (`self.args.command()`'s own
        // bare-`FILE`-defaults-to-`open` normalization), so this is a no-op group addition there.
        if headless
            && let snd_app::Command::Run {
                graph,
                target,
                direction,
                sequential,
                ..
            } = command
        {
            group = group.add(headless::HeadlessRunPlugin {
                graph,
                target,
                direction,
                sequential,
            });
        }

        group
    }
}

impl SandTablePlugins {
    fn default_plugins(&self) -> PluginGroupBuilder {
        let mut plugins = DefaultPlugins.build();
        plugins = if self.headless {
            // No OS window, no winit event loop -- `headless::HeadlessRunPlugin` drives the app
            // to completion and sends `AppExit` itself; `ScheduleRunnerPlugin::run_loop` replaces
            // winit's runner with one that just repeatedly ticks the schedule until then.
            plugins
                .disable::<WinitPlugin>()
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        present_mode: bevy::window::PresentMode::AutoVsync,
                        ..default()
                    }),
                    ..Default::default()
                })
                .add(ScheduleRunnerPlugin::run_loop(Duration::ZERO))
        } else {
            plugins.set(WindowPlugin {
                primary_window: Window {
                    present_mode: bevy::window::PresentMode::AutoNoVsync,
                    ..Default::default()
                }
                .into(),
                ..Default::default()
            })
        };
        plugins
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
