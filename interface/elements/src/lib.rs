//! Reusable composed editor elements built from controls and widgets.

use bevy::prelude::*;
use smol_str::SmolStr;

pub mod node_context_menu;
pub mod node_picker;
pub use node_context_menu::*;
pub use node_picker::*;

/// Mutation intent emitted by reusable elements and interpreted by `snd_editor`.
#[derive(Event, Clone)]
pub enum EditorUiRequest {
    AddNode { type_path: SmolStr },
    DuplicateNode { node: Entity },
    DeleteNode { node: Entity },
    PullTarget { node: Entity },
    PushTarget { node: Entity },
}

pub struct ElementsPlugin;
impl Plugin for ElementsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            node_picker::NodePickerPlugin,
            node_context_menu::NodeContextMenuPlugin,
        ));
    }
}
