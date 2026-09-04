//! Tree-view plugin.
use bevy::prelude::*;

pub struct TreeViewPlugin;

impl Plugin for TreeViewPlugin {
    fn build(&self, _app: &mut App) {
        // Row expand/collapse is handled by an observer attached at spawn time
        // (see `collapse::collapse_tree_row`); nothing needs registering here yet.
    }
}
