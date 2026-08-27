mod str_contains;
mod to_string;

use bevy::prelude::*;

pub struct StringNodesPlugin;

impl Plugin for StringNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<str_contains::StrContains>()
            .register_type::<to_string::ToString>();
    }
}
