use bevy::{asset::embedded_asset, feathers::theme::UiTheme, prelude::*};

use super::{GridMaterial, systems};
use crate::{
    app::AppState,
    edit::camera::{pan_camera, zoom_camera},
};

pub struct GridPlugin;

impl Plugin for GridPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "./grid.wgsl");
        app.add_plugins(UiMaterialPlugin::<GridMaterial>::default());
        // Pure camera-driven rendering, so it stays active in every `RunningState` (Edit,
        // Executing, Trace) -- only gated on `AppState::Running` to skip it while still Loading,
        // before the grid/camera even exist.
        app.add_systems(
            Update,
            (
                systems::sync_grid_view,
                systems::update_on_theme_change.run_if(resource_changed::<UiTheme>),
            )
                .after(pan_camera)
                .after(zoom_camera)
                .run_if(in_state(AppState::Running)),
        );
    }
}
