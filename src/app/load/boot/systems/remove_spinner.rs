use bevy::prelude::*;

use crate::app::load::boot::spinner::GraphSpinner;

pub fn remove_spinner(
    mut commands: Commands,
    materials: Query<Entity, With<MaterialNode<GraphSpinner>>>,
) {
    for entity in materials.iter() {
        commands.entity(entity).despawn();
    }
}
