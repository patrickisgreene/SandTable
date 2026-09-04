//! SandTable's curated AI integration.

mod agent;
mod audit;
mod panel;
mod permissions;
mod provider;
mod tools;

pub use agent::*;
pub use audit::*;
use bevy::prelude::*;
pub use permissions::*;
pub use provider::*;
pub use tools::*;

pub struct AiPlugin;

impl Plugin for AiPlugin {
    fn build(&self, app: &mut App) { app.add_plugins((agent::AgentPlugin, panel::AiPanelPlugin)); }
}
