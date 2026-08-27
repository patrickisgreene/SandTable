mod log_value;

use bevy::prelude::*;
pub use log_value::*;

pub struct ConsoleNodesPlugin;

impl Plugin for ConsoleNodesPlugin {
    fn build(&self, app: &mut App) { app.register_type::<LogValue>(); }
}
