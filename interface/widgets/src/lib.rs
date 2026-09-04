//! Graph-agnostic UI primitives shared by the editor and Graph Type crates.

pub mod backdrop;
pub mod context_menu;
pub mod dialog;
pub mod editable_label;
pub mod enum_select;
pub mod file_browser;
mod icon;
mod scrollbar;
pub mod tree_view;

pub use backdrop::*;
use bevy::prelude::*;
pub use context_menu::*;
pub use dialog::*;
pub use editable_label::*;
pub use enum_select::*;
pub use file_browser::*;
pub use icon::*;
use scrollbar::ScrollbarVisibilityPlugin;
pub use tree_view::*;

pub struct WidgetsPlugin;
impl Plugin for WidgetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            backdrop::BackdropPlugin,
            context_menu::ContextMenuPlugin,
            tree_view::TreeViewPlugin,
            file_browser::FileBrowserPlugin,
            ScrollbarVisibilityPlugin,
        ));
    }
}
