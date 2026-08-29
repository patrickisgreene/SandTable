//! The Save-As flow: a centered modal (mirrors `file_panel`'s dropdown/backdrop pair, dismissable
//! by clicking outside it) wrapping a [`file_browser`] -- shown for context, so the user can see
//! what's already in the workspace directory -- plus its [`FileBrowserNameInput`] and a
//! Save/Cancel row. Opened by `editor::persistence::attempt_save` when there's no
//! [`WorkspacePath`](crate::core::WorkspacePath) yet to save to, or directly via a Save As
//! menu/keybinding. Runs under `RunningState::Dialog(DialogKind::SaveAs)` -- see
//! `editor::persistence::open_save_as_panel_with`.

mod plugin;

use std::path::PathBuf;

use bevy::{
    ecs::hierarchy::ChildOf,
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        theme::{ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    text::EditableText,
    ui_widgets::Activate,
};
pub use plugin::*;
use snd_app::RunningState;

use crate::{
    edit::commands::FinishSaveAs,
    widgets::{
        DialogAction, DialogActionKind,
        backdrop::{BACKDROP_Z_INDEX, DarkenedBackdrop, backdrop_tint, stop_click_propagation},
        file_browser::{FileBrowserNameInput, FileBrowserOptions, file_browser},
    },
};

/// Carries the directory a new file gets saved into -- set once at spawn from
/// `CliArgs::workspace_dir`, read by [`confirm_save_as`] when building the final path. Lives on
/// the same entity as [`DarkenedBackdrop`], so both it and the despawn target are one query away
/// from a click anywhere in the panel.
#[derive(Component, Debug, Default, Clone)]
struct SaveAsTargetDir(PathBuf);

/// `action` carries what should happen after a successful save: nothing extra (`Proceed(None)`,
/// opened directly from a menu/keybinding) or a pending action to chain into once the save lands
/// clean (opened from the unsaved-changes flow) -- see [`confirm_save_as`].
pub fn save_as_panel(workspace_dir: PathBuf, action: DialogActionKind) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            display: Display::Flex,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
        }
        DarkenedBackdrop
        SaveAsTargetDir({workspace_dir.clone()})
        DialogAction({action})
        BackgroundColor({backdrop_tint()})
        GlobalZIndex(BACKDROP_Z_INDEX)
        on(cancel_save_as_backdrop)
        Children [
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    padding: px(10),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(10)),
                }
                ThemeBorderColor(tokens::PANE_HEADER_BORDER)
                ThemeBackgroundColor(tokens::PANE_HEADER_BG)
                on(stop_click_propagation)
                Children [
                    file_browser(workspace_dir, FileBrowserOptions { name_field: true, ..default() }),
                    (
                        Node {
                            display: Display::Flex,
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::FlexEnd,
                            column_gap: px(8),
                        }
                        Children [
                            (
                                @FeathersButton {
                                    @caption: bsn! { Text("Cancel") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                                    @variant: ButtonVariant::Normal,
                                }
                                on(cancel_save_as_button)
                            ),
                            (
                                @FeathersButton {
                                    @caption: bsn! { Text("Save") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                                    @variant: ButtonVariant::Primary,
                                }
                                on(confirm_save_as)
                            ),
                        ]
                    )
                ]
            )
        ]
    }
}

fn cancel_save_as_backdrop(
    click: On<Pointer<Click>>,
    mut next_state: ResMut<NextState<RunningState>>,
    mut commands: Commands,
) {
    next_state.set(RunningState::Edit);
    if let Ok(mut backdrop) = commands.get_entity(click.entity) {
        backdrop.despawn();
    }
}

/// Unlike [`cancel_save_as_backdrop`], the button firing this isn't the backdrop entity itself,
/// so this walks up to it -- same ancestor-search [`confirm_save_as`] uses.
fn cancel_save_as_button(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    roots: Query<(), With<DarkenedBackdrop>>,
    mut next_state: ResMut<NextState<RunningState>>,
    mut commands: Commands,
) {
    if let Some(root) = parents
        .iter_ancestors(activate.entity)
        .find(|&entity| roots.contains(entity))
        && let Ok(mut backdrop) = commands.get_entity(root)
    {
        next_state.set(RunningState::Edit);
        backdrop.despawn();
    }
}

/// Reads the current [`FileBrowserNameInput`] text directly (not synced to a component -- see
/// its own doc comment for why), builds `<workspace_dir>/<name>.snd`, and dispatches
/// [`FinishSaveAs`], carrying forward whatever pending action `DialogActionKind::Proceed` this
/// modal was opened with. No-ops (leaving the panel open) if the field is empty, so the user isn't left
/// wondering why nothing happened to an unnamed file.
fn confirm_save_as(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    roots: Query<(&SaveAsTargetDir, &DialogAction), With<DarkenedBackdrop>>,
    inputs: Query<&EditableText, With<FileBrowserNameInput>>,
    mut commands: Commands,
) {
    let Some(root) = parents
        .iter_ancestors(activate.entity)
        .find(|&entity| roots.contains(entity))
    else {
        return;
    };
    let Ok((target_dir, action)) = roots.get(root) else {
        return;
    };
    let Ok(name) = inputs.single() else {
        return;
    };
    let name = name.value().into_iter().collect::<PathBuf>();
    if name.is_empty() {
        return;
    }
    let pending = match &action.0 {
        DialogActionKind::Proceed(pending) => pending.clone(),
        DialogActionKind::OpenWorkspace | DialogActionKind::SetPathTarget(_) => None,
    };

    commands.queue(FinishSaveAs {
        path: target_dir.0.join(name).with_extension("snd"),
        pending,
    });
    if let Ok(mut backdrop) = commands.get_entity(root) {
        backdrop.despawn();
    }
}
