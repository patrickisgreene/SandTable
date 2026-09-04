//! Literal-control plugin.
use bevy::prelude::*;

use super::{animate_shake, reject_invalid_keystroke, revalidate_number_input_text};

pub struct TypeWidgetsPlugin;

impl Plugin for TypeWidgetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(reject_invalid_keystroke)
            .add_observer(revalidate_number_input_text)
            .add_systems(Update, animate_shake);
    }
}
