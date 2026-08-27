use bevy::{
    feathers::{theme::UiTheme, tokens},
    prelude::*,
};
use snd_app::core::EditorCamera;
use snd_editor::edit::grid::GridMaterial;

use crate::load::present::PresentTask;

pub fn spawn_grid(
    mut done: Local<bool>,
    mut commands: Commands,
    theme: Res<UiTheme>,
    mut tasks: ResMut<PresentTask>,
    mut materials: ResMut<Assets<GridMaterial>>,
    editor_camera: Query<Entity, With<EditorCamera>>,
) {
    if *done {
        return;
    }
    let Ok(editor_camera) = editor_camera.single() else {
        return;
    };
    commands.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            position_type: PositionType::Absolute,
            ..default()
        },
        GlobalZIndex(-2),
        Pickable::IGNORE,
        UiTargetCamera(editor_camera),
        MaterialNode(
            materials.add(GridMaterial {
                major_line_color: theme
                    .0
                    .color
                    .get(&tokens::TEXT_INPUT_Z_AXIS)
                    .unwrap()
                    .to_linear(),
                minor_line_color: theme
                    .0
                    .color
                    .get(&tokens::TEXT_INPUT_X_AXIS)
                    .unwrap()
                    .to_linear(),
                background_color: theme
                    .0
                    .color
                    .get(&tokens::PANE_BODY_BG)
                    .unwrap()
                    .to_linear(),
                ..Default::default()
            }),
        ),
    ));
    tasks.remove(PresentTask::GRID);
    *done = true;
}
