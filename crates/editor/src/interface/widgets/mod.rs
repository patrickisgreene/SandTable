pub mod backdrop;
pub mod breadcrumb;
pub mod context_menu;
pub mod dialog;
pub mod editable_label;
pub mod enum_select;
pub mod file_browser;
mod icon;
mod scrollbar;
pub mod target_status;
pub mod tree_view;
pub mod types;

pub use backdrop::*;
use bevy::{app::PluginGroupBuilder, prelude::*};
pub use breadcrumb::*;
pub use context_menu::*;
pub use dialog::*;
pub use editable_label::*;
pub use enum_select::*;
pub use file_browser::*;
pub use icon::*;
use scrollbar::ScrollbarVisibilityPlugin;
pub use target_status::*;
pub use tree_view::*;
pub use types::*;

pub struct WidgetPlugins;

impl PluginGroup for WidgetPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(backdrop::BackdropPlugin)
            .add(context_menu::ContextMenuPlugin)
            .add(tree_view::TreeViewPlugin)
            .add(file_browser::FileBrowserPlugin)
            .add(types::TypeWidgetsPlugin)
            .add(breadcrumb::BreadcrumbPlugin)
            .add(target_status::TargetStatusPlugin)
            .add(ScrollbarVisibilityPlugin)
    }
}
