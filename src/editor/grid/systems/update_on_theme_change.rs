use bevy::{
    feathers::{theme::UiTheme, tokens},
    prelude::*,
};

use crate::editor::grid::GridMaterial;

pub fn update_on_theme_change(theme: Res<UiTheme>, mut materials: ResMut<Assets<GridMaterial>>) {
    for (_, material) in materials.iter_mut() {
        material.major_line_color = theme
            .0
            .color
            .get(&tokens::TEXT_INPUT_Z_AXIS)
            .unwrap()
            .to_linear();
        material.minor_line_color = theme
            .0
            .color
            .get(&tokens::TEXT_INPUT_X_AXIS)
            .unwrap()
            .to_linear();
        material.background_color = theme
            .0
            .color
            .get(&tokens::PANE_BODY_BG)
            .unwrap()
            .to_linear();
    }
}
