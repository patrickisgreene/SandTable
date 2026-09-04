use bevy::{
    feathers::{display::label_dim, theme::UiTheme},
    prelude::*,
    ui::Checked,
};
use snd_app::core::{
    WorkspaceActiveProfile, WorkspaceActiveTheme, WorkspaceHandle, WorkspacePath, WorkspaceRef,
    WorkspaceTheme,
    themes::{BuiltinTheme, ThemeRef},
};
use snd_file::{
    SndContents,
    oplog::{TargetId, revision_history},
};
use strum::IntoEnumIterator;

use super::{
    SelectedTheme, ThemeColorRowsContainer, ThemePanel, ThemeRevisionRowsContainer,
    dropdowns::{ThemeDropdownItems, ThemeDropdownLabel, theme_dropdown_item},
    row::color_row,
    save_as::SaveAsNewThemeButton,
    save_switch::{ThemeSaveSwitch, profile_theme_edits_persist},
};
use crate::elements::{ActivePanel, PanelKind, revisions::row::revision_row};

pub(super) fn sync_theme_revision_rows(
    active: Res<ActivePanel>,
    selected: Res<SelectedTheme>,
    path: Option<Res<WorkspacePath>>,
    files: Res<Assets<SndContents>>,
    container: Query<Entity, With<ThemeRevisionRowsContainer>>,
    children: Query<&Children>,
    mut commands: Commands,
) {
    if active.0 != Some(PanelKind::Appearance)
        || !(active.is_changed() || selected.is_changed() || files.is_changed())
    {
        return;
    }
    let Ok(container) = container.single() else {
        return;
    };
    despawn_children(container, &children, &mut commands);
    let (Some(ThemeRef::Custom(id)), Some(path)) = (selected.0, path) else {
        return;
    };
    let target = TargetId::Theme(id);
    let Ok(history) = revision_history(&path.0, &target) else {
        return;
    };
    let current = history.last().map(|revision| revision.seq);
    for revision in history.iter().rev() {
        let is_current = current == Some(revision.seq);
        let author = revision.author.0.simple().to_string();
        let header = format!(
            "{}  {}  by {}{}",
            revision.seq,
            revision.timestamp.format("%Y-%m-%d %H:%M:%S UTC"),
            &author[..8],
            if is_current { "  · current" } else { "" }
        );
        let count = revision.operations.len();
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![revision_row(
                target.clone(),
                revision.seq,
                header,
                format!("{count} operation{}", if count == 1 { "" } else { "s" }),
                !is_current
            )]);
    }
}

fn despawn_children(container: Entity, children: &Query<&Children>, commands: &mut Commands) {
    if let Ok(existing) = children.get(container) {
        for child in existing.iter() {
            commands.entity(child).despawn();
        }
    }
}

/// A theme ref's display label -- a builtin's static label, or a custom theme's `WorkspaceTheme`
/// label if it's still loaded.
fn theme_label(theme_ref: ThemeRef, themes: &Query<&WorkspaceTheme>) -> String {
    match theme_ref {
        ThemeRef::Builtin(builtin) => builtin.label().to_string(),
        ThemeRef::Custom(id) => themes
            .iter()
            .find(|theme| theme.id == id)
            .map(|theme| theme.label.to_string())
            .unwrap_or_else(|| "(missing theme)".to_string()),
    }
}

/// Shows/hides the theme panel based on whether it's the currently active header tab.
pub(super) fn sync_theme_panel_visibility(
    active: Res<ActivePanel>,
    mut panel: Query<&mut Node, With<ThemePanel>>,
) {
    if !active.is_changed() {
        return;
    }
    if let Ok(mut node) = panel.single_mut() {
        node.display = if active.0 == Some(PanelKind::Appearance) {
            Display::Flex
        } else {
            Display::None
        };
    }
}

/// Rebuilds the theme-select dropdown's item list whenever the panel opens: the fixed
/// [`BuiltinTheme`]s first, then every loaded [`WorkspaceTheme`] (custom theme record). Seeds
/// [`SelectedTheme`] from [`WorkspaceActiveTheme`] the first time it's unset.
pub(super) fn sync_theme_dropdown_items(
    active: Res<ActivePanel>,
    active_theme: Res<WorkspaceActiveTheme>,
    themes: Query<&WorkspaceTheme>,
    mut selected: ResMut<SelectedTheme>,
    container: Query<Entity, With<ThemeDropdownItems>>,
    children: Query<&Children>,
    mut label: Query<&mut Text, With<ThemeDropdownLabel>>,
    mut commands: Commands,
) {
    if !(active.is_changed() && active.0 == Some(PanelKind::Appearance)) {
        return;
    }
    if selected.0.is_none() {
        selected.0 = active_theme.0;
    }

    let Ok(container) = container.single() else {
        return;
    };
    despawn_children(container, &children, &mut commands);

    for builtin in BuiltinTheme::iter() {
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![theme_dropdown_item(
                ThemeRef::Builtin(builtin),
                builtin.label().to_string()
            )]);
    }
    for theme in &themes {
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![theme_dropdown_item(
                ThemeRef::Custom(theme.id),
                theme.label.to_string()
            )]);
    }

    if let Some(selected_ref) = selected.0
        && let Ok(mut text) = label.single_mut()
    {
        text.0 = theme_label(selected_ref, &themes);
    }
}

/// Despawns/respawns the color-token row list whenever the panel's open and something that could
/// change it happens: the panel just opened, the selected theme changed, or the workspace asset
/// changed. Full rebuild is simplest -- same "nothing mid-edit to preserve" reasoning as
/// `widgets::revisions::sync::sync_revision_rows` (these rows are read-only for now regardless).
pub(super) fn sync_color_rows(
    active: Res<ActivePanel>,
    selected: Res<SelectedTheme>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    container: Query<Entity, With<ThemeColorRowsContainer>>,
    children: Query<&Children>,
    mut commands: Commands,
) {
    if active.0 != Some(PanelKind::Appearance) {
        return;
    }
    if !(active.is_changed() || selected.is_changed() || files.is_changed()) {
        return;
    }
    let Ok(container) = container.single() else {
        return;
    };
    despawn_children(container, &children, &mut commands);

    let Some(theme_ref) = selected.0 else {
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![label_dim("No theme selected")]);
        return;
    };
    let Some(contents) = files.get(&handle.0) else {
        return;
    };

    let props = theme_ref.resolve_props(contents);
    let mut tokens: Vec<_> = props
        .color
        .iter()
        .map(|(token, color)| (token.to_string(), *color))
        .collect();
    tokens.sort_by(|(a, _), (b, _)| a.cmp(b));

    for (token, color) in tokens {
        commands
            .entity(container)
            .queue_spawn_related_scenes::<Children>(bsn_list![color_row(token, color, theme_ref)]);
    }
}

/// Keeps the save switch's [`Checked`] state matching the active profile's
/// `"theme_edits_persist"` attribute (`false`/unset if there's no active profile, or it has no
/// value stored yet). Runs whenever the panel's open and something that could change the answer
/// happens: the panel just opened, the active profile changed, or the workspace asset changed.
pub(super) fn sync_save_switch(
    active: Res<ActivePanel>,
    active_profile: Res<WorkspaceActiveProfile>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    switches: Query<Entity, With<ThemeSaveSwitch>>,
    checked: Query<(), With<Checked>>,
    mut commands: Commands,
) {
    if active.0 != Some(PanelKind::Appearance) {
        return;
    }
    if !(active.is_changed() || active_profile.is_changed() || files.is_changed()) {
        return;
    }
    let Ok(switch) = switches.single() else {
        return;
    };

    let persist = active_profile
        .0
        .is_some_and(|id| profile_theme_edits_persist(id, &handle, &files));

    let is_checked = checked.contains(switch);
    if persist && !is_checked {
        commands.entity(switch).insert(Checked);
    } else if !persist && is_checked {
        commands.entity(switch).remove::<Checked>();
    }
}

/// Applies [`SelectedTheme`] straight onto [`UiTheme`] so the whole app re-skins live as it's
/// browsed -- not gated on the panel being open, since closing the panel shouldn't revert what's
/// already applied. Also re-applies on `files.is_changed()` so a picker edit to the selected
/// custom theme's record (once that lands) is visible immediately, not just on reselection. This
/// only changes what's *rendered*; it never writes anything back -- [`WorkspaceActiveTheme`]
/// (the profile-driven theme) is untouched, so it's still there to fall back to.
pub(super) fn sync_live_theme_preview(
    selected: Res<SelectedTheme>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    mut ui_theme: ResMut<UiTheme>,
) {
    if !(selected.is_changed() || files.is_changed()) {
        return;
    }
    let Some(theme_ref) = selected.0 else {
        return;
    };
    let Some(contents) = files.get(&handle.0) else {
        return;
    };
    *ui_theme = UiTheme(theme_ref.resolve_props(contents));
}

/// Spawns a [`WorkspaceTheme`] entity for any `file.themes` record that doesn't have one yet.
/// `load::populate::systems::spawn_themes` only ever runs once, during boot -- it can't see a
/// custom theme created at runtime (e.g. `save_as::on_save_as_clicked`'s builtin fork), so without
/// this, a just-created theme would be invisible in every dropdown that reads `Query<&WorkspaceTheme>`
/// until the app restarts.
pub(super) fn sync_new_theme_entities(
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    existing: Query<&WorkspaceTheme>,
    mut commands: Commands,
) {
    if !files.is_changed() {
        return;
    }
    let Some(file) = files.get(&handle.0) else {
        return;
    };
    for theme_id in file.themes.keys() {
        if existing.iter().any(|theme| theme.id == *theme_id) {
            continue;
        }
        let Ok(state) = file.themes.current_revision_state(*theme_id) else {
            continue;
        };
        commands.spawn(WorkspaceTheme {
            id: *theme_id,
            label: state
                .attributes
                .get("label")
                .and_then(|x| x.as_str().map(str::to_string))
                .unwrap_or_else(|| theme_id.to_string())
                .into(),
            reference: WorkspaceRef::Local,
            ..Default::default()
        });
    }
}

/// Shows the "Save As New Theme" button only while a builtin theme is selected -- builtins are
/// read-only (see THEMES.md's decision), so this is the only way to start editing one.
pub(super) fn sync_save_as_button(
    active: Res<ActivePanel>,
    selected: Res<SelectedTheme>,
    mut buttons: Query<&mut Node, With<SaveAsNewThemeButton>>,
) {
    if active.0 != Some(PanelKind::Appearance) {
        return;
    }
    if !(active.is_changed() || selected.is_changed()) {
        return;
    }
    let Ok(mut node) = buttons.single_mut() else {
        return;
    };
    node.display = if matches!(selected.0, Some(ThemeRef::Builtin(_))) {
        Display::Flex
    } else {
        Display::None
    };
}
