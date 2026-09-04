//! Literal-value controls built from `snd_widgets` primitives.

use std::{collections::HashMap, sync::Arc};

use bevy::prelude::*;
use snd_file::RawValue;

pub mod types;
pub use types::*;

#[derive(Component, Clone, Default)]
pub struct NodePropertyMarker(pub smol_str::SmolStr);

#[derive(Component, Clone, Default)]
pub struct PortDefaultMarker {
    pub port: smol_str::SmolStr,
    pub ty:   UiType,
}

/// Requests the editor-owned file picker for a path control without coupling controls to editor
/// commands or workspace policy.
#[derive(Event, Clone, Copy)]
pub struct OpenPathPickerRequest {
    pub target: Entity,
}

pub type LiteralControlFactory = Arc<dyn Fn(&mut Commands, Entity, &RawValue) + Send + Sync>;

#[derive(Resource, Default)]
pub struct LiteralControlRegistry(HashMap<&'static str, LiteralControlFactory>);

impl LiteralControlRegistry {
    pub fn register(&mut self, type_path: &'static str, factory: LiteralControlFactory) {
        self.0.insert(type_path, factory);
    }

    pub fn get(&self, type_path: &str) -> Option<&LiteralControlFactory> { self.0.get(type_path) }
}

pub struct ControlsPlugin;
impl Plugin for ControlsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LiteralControlRegistry>()
            .add_plugins(types::TypeWidgetsPlugin);
    }
}
