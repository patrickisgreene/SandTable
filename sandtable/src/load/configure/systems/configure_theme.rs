use bevy::{feathers::theme::UiTheme, prelude::*, window::PrimaryWindow};
use snd_app::core::{
    WorkspaceActiveProfile, WorkspaceActiveTheme, WorkspaceHandle,
    themes::{SystemThemePreference, resolve_profile_theme},
};
use snd_file::SndContents;

use crate::load::configure::ConfigureTask;

/// Waits for [`WorkspaceActiveProfile`] (populated by `configure_profile`, which must run first --
/// see `LoadConfigurePlugin`) then resolves and applies the active theme, satisfying THEMES.md's
/// "Initial load" requirement: nothing reads [`UiTheme`] until this has run, since it's gated
/// behind [`ConfigureTask::THEME`] the same as every other `Configure`-stage task.
pub fn configure_theme(
    mut done: Local<bool>,
    mut commands: Commands,
    mut tasks: ResMut<ConfigureTask>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    active_profile: Res<WorkspaceActiveProfile>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut system_theme: ResMut<SystemThemePreference>,
) {
    if *done {
        return;
    }
    let Some(file) = files.get(&**handle) else {
        return;
    };

    system_theme.0 = windows.single().ok().and_then(|window| window.window_theme);
    let theme_ref = resolve_profile_theme(file, active_profile.0, system_theme.0);
    commands.insert_resource(WorkspaceActiveTheme(Some(theme_ref)));
    commands.insert_resource(UiTheme(theme_ref.resolve_props(file)));

    tasks.remove(ConfigureTask::THEME);
    *done = true;
}
