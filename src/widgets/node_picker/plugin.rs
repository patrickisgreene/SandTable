use bevy::prelude::*;

pub struct NodePickerPlugin;

impl Plugin for NodePickerPlugin {
    fn build(&self, _app: &mut App) {
        // Row toggling and node selection are both handled by observers attached at spawn time
        // (see `select::pick_node_row` and `tree_view::collapse_tree_row`); nothing needs
        // registering here yet.
    }
}
