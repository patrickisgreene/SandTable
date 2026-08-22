use bevy::prelude::*;

use crate::editor::persistence::open_save_as_panel as open_panel;

/// Opens the Save-As panel unconditionally -- for an explicit "Save As" action, which (unlike
/// plain "Save") should always let the user pick a new name/location even if the workspace
/// already has one.
pub struct OpenSaveAsPanel;

impl Command for OpenSaveAsPanel {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out { open_panel(world); }
}
