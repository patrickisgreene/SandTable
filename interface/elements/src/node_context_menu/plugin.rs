//! Node-context-menu plugin.
use bevy::prelude::*;

pub struct NodeContextMenuPlugin;

impl Plugin for NodeContextMenuPlugin {
    fn build(&self, _app: &mut App) {
        // Row clicks are handled by an observer attached at spawn time (see
        // `select::node_context_menu_row_click`); nothing needs registering here yet.
    }
}
