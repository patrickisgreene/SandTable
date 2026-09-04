use bevy::prelude::*;

use crate::core::themes::ThemeRef;

/// The theme currently applied to [`bevy::feathers::theme::UiTheme`], after resolving the active
/// profile's manual or follow-system settings. `None` only until configuration has run once.
#[derive(Resource, Debug, PartialEq, Clone, Copy, Hash, Eq, Default)]
pub struct WorkspaceActiveTheme(pub Option<ThemeRef>);
