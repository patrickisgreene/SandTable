pub mod conflict_panel;
pub mod file_panel;
pub mod file_picker;
pub mod node;
pub mod node_context_menu {
    pub use snd_elements::node_context_menu::*;
}
pub mod node_picker {
    pub use snd_elements::node_picker::*;
}
pub mod profile_panel;
pub mod revisions;
pub mod save_as_panel;
pub mod theme_panel;
pub mod unsaved_changes_dialog;
pub mod variables;
pub mod verification_failed_dialog;

use bevy::{app::PluginGroupBuilder, prelude::*};
pub use conflict_panel::*;
pub use file_panel::*;
pub use file_picker::*;
pub use node::*;
pub use node_context_menu::*;
pub use node_picker::*;
pub use profile_panel::*;
pub use revisions::*;
pub use save_as_panel::*;
pub use theme_panel::*;
pub use unsaved_changes_dialog::*;
pub use variables::*;
pub use verification_failed_dialog::*;

pub struct ElementsPlugins;

impl PluginGroup for ElementsPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(node::NodePlugin)
            .add(file_panel::FilePanelPlugin)
            .add(variables::VariablesPlugin)
            .add(revisions::RevisionsPlugin)
            .add(profile_panel::ProfilePanelPlugin)
            .add(theme_panel::ThemePanelPlugin)
            .add(save_as_panel::SaveAsPanelPlugin)
            .add(conflict_panel::ConflictPanelPlugin)
            .add(file_picker::FilePickerPlugin)
            .add(unsaved_changes_dialog::UnsavedChangesDialogPlugin)
            .add(verification_failed_dialog::VerificationFailedDialogPlugin)
    }
}
