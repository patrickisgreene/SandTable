//! Node-picker plugin.
use bevy::prelude::*;
use snd_app::RunningState;

use super::search::{apply_node_picker_search, update_node_picker_search};

pub struct NodePickerPlugin;

impl Plugin for NodePickerPlugin {
    fn build(&self, app: &mut App) {
        // Row toggling and node selection are both handled by observers attached at spawn time
        // (see `select::pick_node_row` and `tree_view::collapse_tree_row`). Search-text tracking
        // is a plain polling system instead (see `search::update_node_picker_search` for why),
        // chained directly into `apply_node_picker_search` so a keystroke is reflected in the
        // tree the same frame rather than one frame later. The picker can only ever be open in
        // `RunningState::Edit` (see `edit::input::open_node_picker`), so these are too.
        app.add_systems(
            Update,
            (update_node_picker_search, apply_node_picker_search)
                .chain()
                .run_if(in_state(RunningState::Edit)),
        );
    }
}
