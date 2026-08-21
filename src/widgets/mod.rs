pub mod context_menu;
pub mod editable_label;
pub mod enum_select;
pub mod file_browser;
pub mod node;
pub mod node_picker;
pub mod tree_view;
pub mod types;

use bevy::{app::PluginGroupBuilder, prelude::*};
pub use context_menu::*;
pub use editable_label::*;
pub use enum_select::*;
pub use file_browser::*;
pub use node::*;
pub use node_picker::*;
pub use tree_view::*;
pub use types::*;

pub struct WidgetPlugins;

impl PluginGroup for WidgetPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(context_menu::ContextMenuPlugin)
            .add(tree_view::TreeViewPlugin)
            .add(file_browser::FileBrowserPlugin)
            .add(node_picker::NodePickerPlugin)
            .add(types::TypeWidgetsPlugin)
            .add(node::NodePlugin)
            .add(editable_label::EditableLabelPlugin)
    }
}
