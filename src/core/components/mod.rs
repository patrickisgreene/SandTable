mod execution;
mod graph;
mod profile;
mod reference_file;
mod theme;

use bevy::{camera::visibility::RenderLayers, prelude::*};
pub use execution::*;
pub use graph::*;
pub use profile::*;
pub use reference_file::*;
pub use theme::*;

#[derive(Component, Default, Debug, Clone, Copy)]
pub struct InterfaceCamera;

#[derive(Component, Default, Debug, Clone, Copy)]
pub struct EditorCamera;

pub const EDITOR_LAYER: RenderLayers = RenderLayers::layer(0);
pub const INTERFACE_LAYER: RenderLayers = RenderLayers::layer(1);
