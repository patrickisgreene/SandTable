use bevy::prelude::*;

use crate::app::core::themes::ThemeRef;

/// The theme currently applied to [`bevy::feathers::theme::UiTheme`], resolved by
/// `configure_theme` from the active profile's `"theme"` attribute (falling back to
/// [`ThemeRef::default`] if unset/unparseable/no active profile) -- see THEMES.md's "Selection-
/// aware theme resolution" plan step. `None` only until that resolution has run once.
#[derive(Resource, Debug, PartialEq, Clone, Copy, Hash, Eq, Default)]
pub struct WorkspaceActiveTheme(pub Option<ThemeRef>);
