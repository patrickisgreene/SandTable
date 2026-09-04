use bevy::{
    feathers::{controls::ButtonVariant, display::label_dim, theme::UiTheme},
    prelude::*,
    window::{PrimaryWindow, WindowThemeChanged},
};
use snd_app::core::{
    ActiveProfileSettings, WorkspaceActiveProfile, WorkspaceActiveTheme, WorkspaceHandle,
    WorkspacePath, WorkspaceProfile, WorkspaceRef, WorkspaceTheme,
    themes::{
        DARK_THEME_KEY, LIGHT_THEME_KEY, MANUAL_THEME_KEY, SystemThemePreference, THEME_MODE_KEY,
        ThemeMode, ThemeRef, resolve_profile_theme,
    },
};
use snd_file::{
    RawValue, SndContents,
    oplog::{TargetId, revision_history},
};
use strum::IntoEnumIterator;

use super::{
    ActivateProfileButtonLabel, ActiveProfileTab, ProfileKeybindingsRowsContainer, ProfilePanel,
    ProfileRevisionsTabContent, ProfileSettingsRowsContainer, ProfileSettingsTabContent,
    ProfileTab, RevisionsTabButton, SelectedProfile, SettingsTabButton,
    dropdowns::{ProfileDropdownItems, ProfileDropdownLabel, profile_dropdown_item},
    keybindings::{RecordingBinding, keybinding_row},
    revisions::ProfileRevisionRowsContainer,
    settings::{ProfileSetting, numeric_setting_row, theme_mode_setting_row, theme_setting_row},
};
use crate::{
    actions::AppCommand,
    edit::actions::EditorCommand,
    elements::{ActivePanel, PanelKind, revisions::row::revision_row, theme_panel::SelectedTheme},
    keybindings::{Actions, effective_binding},
};

fn despawn_children(container: Entity, children: &Query<&Children>, commands: &mut Commands) {
    if let Ok(existing) = children.get(container) {
        for child in existing.iter() {
            commands.entity(child).despawn();
        }
    }
}

/// Resolves every live consumer from the active profile whenever either the selection or profile
/// data changes. Updating the theme panel's preview selection prevents its live-preview system
/// from restoring a previously browsed theme after this system applies the profile theme.
pub(super) fn sync_active_profile(
    active_profile: Res<WorkspaceActiveProfile>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    mut settings: ResMut<ActiveProfileSettings>,
    mut active_theme: ResMut<WorkspaceActiveTheme>,
    mut selected_theme: ResMut<SelectedTheme>,
    mut ui_theme: ResMut<UiTheme>,
    system_theme: Res<SystemThemePreference>,
) {
    if !(active_profile.is_changed() || files.is_changed() || system_theme.is_changed()) {
        return;
    }
    let Some(file) = files.get(&handle.0) else {
        return;
    };

    *settings = ActiveProfileSettings::resolve(file, active_profile.0);
    let theme_ref = resolve_profile_theme(file, active_profile.0, system_theme.0);
    active_theme.0 = Some(theme_ref);
    selected_theme.0 = Some(theme_ref);
    *ui_theme = UiTheme(theme_ref.resolve_props(file));
}

/// Retains Bevy's latest system-theme notification for the primary window. Theme application is
/// left to [`sync_active_profile`], keeping all profile/default resolution in one place.
pub(super) fn capture_system_theme(
    mut messages: MessageReader<WindowThemeChanged>,
    primary_window: Query<Entity, With<PrimaryWindow>>,
    mut preference: ResMut<SystemThemePreference>,
) {
    let Ok(primary_window) = primary_window.single() else {
        return;
    };
    for message in messages.read() {
        if message.window == primary_window {
            preference.0 = Some(message.theme);
        }
    }
}

/// Keeps the explicit action's caption honest while the user browses profiles.
pub(super) fn sync_activate_button(
    selected: Res<SelectedProfile>,
    active_profile: Res<WorkspaceActiveProfile>,
    mut labels: Query<&mut Text, With<ActivateProfileButtonLabel>>,
) {
    if !(selected.is_changed() || active_profile.is_changed()) {
        return;
    }
    let caption = if selected.0.is_some() && selected.0 == active_profile.0 {
        "Active"
    } else {
        "Activate"
    };
    for mut label in &mut labels {
        label.0 = caption.into();
    }
}

/// Spawns a [`WorkspaceProfile`] entity for any `file.profiles` record that doesn't have one yet.
/// `load::populate::systems::spawn_profiles` only ever runs once, during boot -- it can't see a
/// profile created at runtime (`new_profile::on_new_profile_clicked`), so without this, a
/// just-created profile would be invisible in every dropdown that reads `Query<&WorkspaceProfile>`
/// until the app restarts. Mirrors `widgets::theme_panel::sync::sync_new_theme_entities` exactly.
pub(super) fn sync_new_profile_entities(
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    existing: Query<&WorkspaceProfile>,
    mut commands: Commands,
) {
    if !files.is_changed() {
        return;
    }
    let Some(file) = files.get(&handle.0) else {
        return;
    };
    for profile_id in file.profiles.keys() {
        if existing.iter().any(|profile| profile.id == *profile_id) {
            continue;
        }
        let Ok(state) = file.profiles.current_revision_state(*profile_id) else {
            continue;
        };
        commands.spawn(WorkspaceProfile {
            id: *profile_id,
            label: state
                .attributes
                .get("label")
                .and_then(RawValue::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| profile_id.to_string())
                .into(),
            reference: WorkspaceRef::Local,
            ..Default::default()
        });
    }
}

/// Shows/hides the profile panel based on whether it's the currently active header tab.
pub(super) fn sync_profile_panel_visibility(
    active: Res<ActivePanel>,
    mut panel: Query<&mut Node, With<ProfilePanel>>,
) {
    if !active.is_changed() {
        return;
    }
    if let Ok(mut node) = panel.single_mut() {
        node.display = if active.0 == Some(PanelKind::Profiles) {
            Display::Flex
        } else {
            Display::None
        };
    }
}

/// Shows/hides the Settings vs Revisions content block and restyles the two tab buttons.
pub(super) fn sync_profile_tab(
    tab: Res<ActiveProfileTab>,
    mut settings_content: Query<
        &mut Node,
        (
            With<ProfileSettingsTabContent>,
            Without<ProfileRevisionsTabContent>,
        ),
    >,
    mut revisions_content: Query<
        &mut Node,
        (
            With<ProfileRevisionsTabContent>,
            Without<ProfileSettingsTabContent>,
        ),
    >,
    mut buttons: Query<(
        Has<SettingsTabButton>,
        Has<RevisionsTabButton>,
        &mut ButtonVariant,
    )>,
) {
    if !tab.is_changed() {
        return;
    }
    if let Ok(mut node) = settings_content.single_mut() {
        node.display = if tab.0 == ProfileTab::Settings {
            Display::Flex
        } else {
            Display::None
        };
    }
    if let Ok(mut node) = revisions_content.single_mut() {
        node.display = if tab.0 == ProfileTab::Revisions {
            Display::Flex
        } else {
            Display::None
        };
    }
    for (is_settings, is_revisions, mut variant) in &mut buttons {
        let selected = (is_settings && tab.0 == ProfileTab::Settings)
            || (is_revisions && tab.0 == ProfileTab::Revisions);
        *variant = if selected {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Plain
        };
    }
}

/// Rebuilds the profile-select dropdown's item list whenever the panel opens, from every
/// currently-loaded [`WorkspaceProfile`]. Seeds [`SelectedProfile`] from
/// [`WorkspaceActiveProfile`] the first time it's unset.
pub(super) fn sync_profile_dropdown_items(
    active: Res<ActivePanel>,
    profiles: Query<&WorkspaceProfile>,
    active_profile: Res<WorkspaceActiveProfile>,
    mut selected: ResMut<SelectedProfile>,
    container: Query<Entity, With<ProfileDropdownItems>>,
    children: Query<&Children>,
    mut label: Query<&mut Text, With<ProfileDropdownLabel>>,
    mut commands: Commands,
) {
    if !(active.is_changed() && active.0 == Some(PanelKind::Profiles)) {
        return;
    }
    if selected.0.is_none() {
        selected.0 = active_profile.0;
    }

    let Ok(container) = container.single() else {
        return;
    };
    despawn_children(container, &children, &mut commands);
    for profile in &profiles {
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![profile_dropdown_item(
                profile.id,
                profile.label.to_string()
            )]);
    }

    if let Some(selected_id) = selected.0
        && let Some(profile) = profiles.iter().find(|p| p.id == selected_id)
        && let Ok(mut text) = label.single_mut()
    {
        text.0 = profile.label.to_string();
    }
}

/// Despawns/respawns the Settings tab's theme-mode/theme rows and sensitivity fields whenever
/// the tab is active and something that could change them happens: the panel/tab just opened, the
/// selected profile changed, or the workspace asset changed (an edit landed, from this panel or
/// elsewhere). Full rebuild is simplest here -- same "nothing mid-edit to preserve" reasoning as
/// `widgets::revisions::sync::sync_revision_rows`.
pub(super) fn sync_settings_rows(
    active: Res<ActivePanel>,
    tab: Res<ActiveProfileTab>,
    selected: Res<SelectedProfile>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    themes: Query<&WorkspaceTheme>,
    container: Query<Entity, With<ProfileSettingsRowsContainer>>,
    children: Query<&Children>,
    mut commands: Commands,
) {
    if active.0 != Some(PanelKind::Profiles) || tab.0 != ProfileTab::Settings {
        return;
    }
    if !(active.is_changed() || tab.is_changed() || selected.is_changed() || files.is_changed()) {
        return;
    }
    let Ok(container) = container.single() else {
        return;
    };
    despawn_children(container, &children, &mut commands);

    let Some(profile_id) = selected.0 else {
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![label_dim("No profile selected")]);
        return;
    };
    let Some(contents) = files.get(&handle.0) else {
        return;
    };
    let Ok(state) = contents.profiles.current_revision_state(profile_id) else {
        return;
    };

    let theme_label = |theme_ref: ThemeRef| match theme_ref {
        ThemeRef::Builtin(builtin) => Some(builtin.label().to_string()),
        ThemeRef::Custom(id) => themes
            .iter()
            .find(|theme| theme.id == id)
            .map(|theme| theme.label.to_string()),
    };
    let mode = state
        .attributes
        .get(THEME_MODE_KEY)
        .and_then(ThemeMode::from_attribute)
        .unwrap_or_default();
    commands
        .entity(container)
        .queue_spawn_related_scenes::<Children>(bsn_list![theme_mode_setting_row(
            profile_id, mode
        )]);
    let theme_rows: &[(&'static str, &'static str, ThemeRef)] = match mode {
        ThemeMode::Manual => &[("Theme", MANUAL_THEME_KEY, ThemeRef::default())],
        ThemeMode::FollowSystem => &[
            (
                "Light theme",
                LIGHT_THEME_KEY,
                ThemeRef::Builtin(snd_app::core::themes::BuiltinTheme::FeathersLight),
            ),
            ("Dark theme", DARK_THEME_KEY, ThemeRef::default()),
        ],
    };
    for &(label, key, fallback) in theme_rows {
        let selected_theme = state
            .attributes
            .get(key)
            .and_then(ThemeRef::from_attribute)
            .unwrap_or(fallback);
        let label_text = theme_label(selected_theme).unwrap_or_else(|| "(missing)".to_string());
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![theme_setting_row(
                profile_id, label, key, label_text
            )]);
    }

    for setting in ProfileSetting::iter() {
        let value = state
            .attributes
            .get(setting.key())
            .and_then(RawValue::as_f32)
            .unwrap_or_else(|| setting.default_value());
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![numeric_setting_row(
                profile_id, setting, value
            )]);
    }
}

/// Despawns/respawns the Revisions tab's row list -- same shape as
/// `widgets::revisions::sync::sync_revision_rows`, keyed off [`SelectedProfile`] instead of
/// `WorkspaceViewedGraph`.
pub(super) fn sync_profile_revision_rows(
    active: Res<ActivePanel>,
    tab: Res<ActiveProfileTab>,
    selected: Res<SelectedProfile>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    path: Option<Res<WorkspacePath>>,
    container: Query<Entity, With<ProfileRevisionRowsContainer>>,
    children: Query<&Children>,
    mut commands: Commands,
) {
    if active.0 != Some(PanelKind::Profiles) || tab.0 != ProfileTab::Revisions {
        return;
    }
    if !(active.is_changed() || tab.is_changed() || selected.is_changed() || files.is_changed()) {
        return;
    }
    let Ok(container) = container.single() else {
        return;
    };
    despawn_children(container, &children, &mut commands);

    let Some(profile_id) = selected.0 else {
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![label_dim("No profile selected")]);
        return;
    };
    let Some(_contents) = files.get(&handle.0) else {
        return;
    };
    let Some(path) = path else { return };
    let target = TargetId::Profile(profile_id);
    let Ok(revisions) = revision_history(&path.0, &target) else {
        return;
    };

    if revisions.is_empty() {
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![label_dim("No revisions yet")]);
        return;
    }

    let current_seq = revisions.last().map(|revision| revision.seq);
    for revision in revisions.iter().rev() {
        let is_current = current_seq == Some(revision.seq);
        let author = revision.author.0.simple().to_string();
        let header = format!(
            "{}  {}  by {}{}",
            revision.seq,
            revision.timestamp.format("%Y-%m-%d %H:%M:%S UTC"),
            &author[..8],
            if is_current { "  · current" } else { "" }
        );
        let count = revision.operations.len();
        let summary = format!("{count} operation{}", if count == 1 { "" } else { "s" });
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![revision_row(
                target.clone(),
                revision.seq,
                header,
                summary,
                !is_current,
            )]);
    }
}

/// Despawns/respawns the keybindings subpane's row list -- one row per bindable action (every
/// `AppCommand`, and every `EditorCommand` for which [`EditorCommand::is_bindable`] holds).
/// Rebuilds on the same triggers as [`sync_settings_rows`], plus whenever [`RecordingBinding`]
/// changes (so the recording row's button caption flips to "..." and back without waiting for
/// some other change).
pub(super) fn sync_keybinding_rows(
    active: Res<ActivePanel>,
    tab: Res<ActiveProfileTab>,
    selected: Res<SelectedProfile>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    recording: Res<RecordingBinding>,
    container: Query<Entity, With<ProfileKeybindingsRowsContainer>>,
    children: Query<&Children>,
    mut commands: Commands,
) {
    if active.0 != Some(PanelKind::Profiles) || tab.0 != ProfileTab::Settings {
        return;
    }
    if !(active.is_changed()
        || tab.is_changed()
        || selected.is_changed()
        || files.is_changed()
        || recording.is_changed())
    {
        return;
    }
    let Ok(container) = container.single() else {
        return;
    };
    despawn_children(container, &children, &mut commands);

    let Some(profile_id) = selected.0 else {
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![label_dim("No profile selected")]);
        return;
    };
    let state = files
        .get(&handle.0)
        .and_then(|contents| contents.profiles.current_revision_state(profile_id).ok());

    let actions = AppCommand::iter().map(Actions::App).chain(
        EditorCommand::iter()
            .filter(EditorCommand::is_bindable)
            .map(Actions::Editor),
    );
    for action in actions {
        let label = match action {
            Actions::App(action) => action.label(),
            Actions::Editor(action) => action.label(),
            // `actions` above only ever yields `App`/`Editor` -- see `Actions::Void`'s doc
            // comment for why it's never produced by `AppCommand::iter`/`EditorCommand::iter`.
            Actions::Void => unreachable!(),
        };
        let binding = effective_binding(state.as_ref(), action);
        let is_recording = recording.0 == Some((profile_id, action));
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![keybinding_row(
                profile_id,
                action,
                label,
                &binding,
                is_recording
            )]);
    }
}
