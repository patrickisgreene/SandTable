//! Context-menu lifecycle plugin.
use bevy::prelude::*;

pub struct ContextMenuPlugin;

impl Plugin for ContextMenuPlugin {
    fn build(&self, _app: &mut App) {
        // Dismissal is handled by an observer attached at spawn time (see
        // `on_backdrop_click`); nothing needs registering here yet.
    }
}
