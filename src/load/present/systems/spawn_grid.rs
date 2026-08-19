use bevy::prelude::*;

use crate::{core::EDITOR_LAYER, editor::grid::GridMaterial, load::present::PresentTask};

pub fn spawn_grid(
    mut done: Local<bool>,
    mut commands: Commands,
    mut tasks: ResMut<PresentTask>,
    mut materials: ResMut<Assets<GridMaterial>>,
) {
    if *done {
        return;
    }
    commands.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            position_type: PositionType::Absolute,
            ..default()
        },
        GlobalZIndex(-2),
        Pickable::IGNORE,
        EDITOR_LAYER,
        MaterialNode(materials.add(GridMaterial::default())),
    ));
    tasks.remove(PresentTask::GRID);
    *done = true;
}
