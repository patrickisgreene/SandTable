use bevy::prelude::*;

use crate::app::load::boot::spinner::GraphSpinner;

pub fn spawn_spinner(mut commands: Commands, mut materials: ResMut<Assets<GraphSpinner>>) {
    commands.spawn((
        Node {
            height: percent(100),
            width: percent(100),
            ..Default::default()
        },
        MaterialNode(materials.add(GraphSpinner::default())),
    ));
}
