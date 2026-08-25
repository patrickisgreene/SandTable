use bevy::prelude::*;

use crate::app::AppState;

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq, SubStates)]
#[source(AppState = AppState::Loading)]
pub enum LoadState {
    /// State for the loading spinner to get setup.
    #[default]
    Boot,
    /// State to begin the asset load process.
    Asset,
    /// State that reads from the workspace file and
    /// inserts the necessary data.
    Populate,
    /// Create the base Ui elements.
    Layout,
    /// State that sets user preferences based on the loaded file.
    Configure,
    /// Generate Ui elements and make sure the app is ready for use.
    Present,
}
