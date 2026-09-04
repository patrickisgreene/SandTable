mod entry;
mod reference_file;

use bevy::{camera::visibility::RenderLayers, prelude::*};
pub use entry::*;
pub use reference_file::*;

#[derive(Component, Default, Debug, Clone, Copy)]
pub struct InterfaceCamera;

#[derive(Component, Default, Debug, Clone, Copy)]
pub struct EditorCamera;

pub const EDITOR_LAYER: RenderLayers = RenderLayers::layer(0);
pub const INTERFACE_LAYER: RenderLayers = RenderLayers::layer(1);

pub type WorkspaceGraph = WorkspaceEntry<GraphMarker>;
pub type WorkspaceExecution = WorkspaceEntry<ExecutionMarker>;
pub type WorkspaceProfile = WorkspaceEntry<ProfileMarker>;
pub type WorkspaceTheme = WorkspaceEntry<ThemeMarker>;

pub struct GraphMarker;
pub struct ExecutionMarker;
pub struct ProfileMarker;
pub struct ThemeMarker;
