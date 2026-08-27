use bevy::{feathers::theme::UiTheme, prelude::*};
use snd_app::core::{
    WorkspaceActiveProfile, WorkspaceActiveTheme, WorkspaceHandle, themes::ThemeRef,
};
use snd_file::{RecordId, SndContents};

use crate::load::configure::ConfigureTask;

/// Which profile's `"theme"` attribute to resolve -- the active profile if one is set, otherwise
/// [`ThemeRef::default`] (Feathers Dark).
fn active_theme_ref(active_profile: Option<RecordId>, file: &SndContents) -> ThemeRef {
    active_profile
        .and_then(|profile_id| file.profiles.current_revision_state(profile_id).ok())
        .and_then(|state| {
            state
                .attributes
                .get("theme")
                .and_then(ThemeRef::from_attribute)
        })
        .unwrap_or_default()
}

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
) {
    if *done {
        return;
    }
    let Some(file) = files.get(&**handle) else {
        return;
    };

    let theme_ref = active_theme_ref(active_profile.0, file);
    commands.insert_resource(WorkspaceActiveTheme(Some(theme_ref)));
    commands.insert_resource(UiTheme(theme_ref.resolve_props(file)));

    tasks.remove(ConfigureTask::THEME);
    *done = true;
}
