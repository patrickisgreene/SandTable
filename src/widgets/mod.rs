pub mod backdrop;
pub mod breadcrumb;
pub mod conflict_panel;
pub mod context_menu;
pub mod editable_label;
pub mod enum_select;
pub mod exec_panel;
pub mod file_browser;
pub mod file_panel;
mod icon;
pub mod node;
pub mod node_context_menu;
pub mod node_picker;
pub mod profile_panel;
pub mod revisions;
pub mod save_as_panel;
pub mod target_status;
pub mod theme_panel;
pub mod tree_view;
pub mod types;
pub mod variables;

pub use backdrop::*;
use bevy::{app::PluginGroupBuilder, prelude::*};
pub use breadcrumb::*;
pub use conflict_panel::*;
pub use context_menu::*;
pub use editable_label::*;
pub use enum_select::*;
pub use exec_panel::*;
pub use file_browser::*;
pub use file_panel::*;
pub use icon::*;
pub use node::*;
pub use node_context_menu::*;
pub use node_picker::*;
pub use profile_panel::*;
pub use revisions::*;
pub use save_as_panel::*;
pub use target_status::*;
pub use theme_panel::*;
pub use tree_view::*;
pub use types::*;
pub use variables::*;

pub struct WidgetPlugins;

impl PluginGroup for WidgetPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(backdrop::BackdropPlugin)
            .add(context_menu::ContextMenuPlugin)
            .add(tree_view::TreeViewPlugin)
            .add(file_browser::FileBrowserPlugin)
            .add(node_picker::NodePickerPlugin)
            .add(node_context_menu::NodeContextMenuPlugin)
            .add(types::TypeWidgetsPlugin)
            .add(node::NodePlugin)
            .add(editable_label::EditableLabelPlugin)
            .add(file_panel::FilePanelPlugin)
            .add(variables::VariablesPlugin)
            .add(revisions::RevisionsPlugin)
            .add(profile_panel::ProfilePanelPlugin)
            .add(theme_panel::ThemePanelPlugin)
            .add(breadcrumb::BreadcrumbPlugin)
            .add(save_as_panel::SaveAsPanelPlugin)
            .add(conflict_panel::ConflictPanelPlugin)
            .add(target_status::TargetStatusPlugin)
            .add(exec_panel::ExecPanelPlugin)
    }
}
