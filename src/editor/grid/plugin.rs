use bevy::{asset::embedded_asset, feathers::theme::UiTheme, prelude::*};

use super::{GridMaterial, systems};
use crate::editor::camera::{pan_camera, zoom_camera};

pub struct GridPlugin;

impl Plugin for GridPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "./grid.wgsl");
        app.add_plugins(UiMaterialPlugin::<GridMaterial>::default());
        app.add_systems(
            Update,
            (
                systems::sync_grid_view,
                systems::update_on_theme_change.run_if(resource_changed::<UiTheme>),
            )
                .after(pan_camera)
                .after(zoom_camera),
        );
    }
}
