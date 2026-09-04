//! The file-picker flow: a centered modal (same shape as `elements::save_as_panel`) wrapping a
//! selectable [`file_browser`] plus a Cancel/confirm row. Runs under
//! `RunningState::Dialog(DialogKind::PickFile)` -- see `editor::edit::open_file_picker`. What a
//! confirmed pick actually does is carried by the [`DialogAction`] this modal was opened with:
//! replace the loaded workspace (falling into the unsaved-changes dialog first if there are
//! unsaved changes), or write the pick into a `PathWidget`'s own text field.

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
    ui::Selected,
    ui_widgets::Activate,
};
pub use plugin::*;
use snd_app::{RunningState, core::WorkspaceDirty};

use crate::{
    edit::commands::{OpenUnsavedChangesDialog, OpenWorkspace, WritePathField},
    widgets::{
        DialogAction, DialogActionKind, PendingAction,
        backdrop::{BACKDROP_Z_INDEX, DarkenedBackdrop, backdrop_tint, stop_click_propagation},
        file_browser::{FileBrowserOptions, file_browser},
        tree_view::TreeRowPath,
    },
};

/// `action` decides what a confirmed pick does; `confirm_label` and `extensions` let callers
/// tailor the modal to their flow (e.g. "Open" + `*.snd` for File > Open vs. "Select" + no filter
/// for a `PathWidget`).
pub fn file_picker(
    dir: PathBuf,
    action: DialogActionKind,
    confirm_label: &'static str,
    extensions: Option<&'static [&'static str]>,
) -> impl Scene {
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
        DialogAction({action})
        BackgroundColor({backdrop_tint()})
        GlobalZIndex(BACKDROP_Z_INDEX)
        on(cancel_file_picker_backdrop)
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
                    file_browser(dir, FileBrowserOptions { selectable: true, extensions, ..default() }),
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
                                on(cancel_file_picker_button)
                            ),
                            (
                                @FeathersButton {
                                    @caption: bsn! { Text({confirm_label}) ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                                    @variant: ButtonVariant::Primary,
                                }
                                on(confirm_file_picker)
                            ),
                        ]
                    )
                ]
            )
        ]
    }
}

fn cancel_file_picker_backdrop(
    click: On<Pointer<Click>>,
    mut next_state: ResMut<NextState<RunningState>>,
    mut commands: Commands,
) {
    next_state.set(RunningState::Edit);
    if let Ok(mut backdrop) = commands.get_entity(click.entity) {
        backdrop.despawn();
    }
}

/// Unlike [`cancel_file_picker_backdrop`], the button firing this isn't the backdrop entity
/// itself, so this walks up to it -- same ancestor-search [`confirm_file_picker`] uses.
fn cancel_file_picker_button(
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

/// Reads the currently [`Selected`] row's [`TreeRowPath`] (a no-op if nothing's selected yet, so
/// the user isn't left wondering why nothing happened) and dispatches based on this modal's own
/// [`DialogAction`]:
/// - `SetPathTarget` writes the pick into that field and returns to `Edit`.
/// - `OpenWorkspace` with a clean workspace queues [`OpenWorkspace`] and returns to `Edit`.
/// - `OpenWorkspace` with unsaved changes falls into the unsaved-changes dialog instead, carrying
///   the pick forward as its pending action -- deliberately *not* returning to `Edit` here, since
///   another dialog is taking over immediately.
fn confirm_file_picker(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    roots: Query<&DialogAction, With<DarkenedBackdrop>>,
    selected: Query<&TreeRowPath, With<Selected>>,
    dirty: Res<WorkspaceDirty>,
    mut next_state: ResMut<NextState<RunningState>>,
    mut commands: Commands,
) {
    let Some(root) = parents
        .iter_ancestors(activate.entity)
        .find(|&entity| roots.contains(entity))
    else {
        return;
    };
    let Ok(action) = roots.get(root) else {
        return;
    };
    let Ok(TreeRowPath(path)) = selected.single() else {
        return;
    };
    let path = path.clone();

    match &action.0 {
        DialogActionKind::SetPathTarget(field) => {
            commands.queue(WritePathField {
                field: *field,
                path,
            });
            next_state.set(RunningState::Edit);
        },
        DialogActionKind::OpenWorkspace if !dirty.0 => {
            commands.queue(OpenWorkspace { path });
            next_state.set(RunningState::Edit);
        },
        DialogActionKind::OpenWorkspace => {
            commands.queue(OpenUnsavedChangesDialog {
                pending: PendingAction::OpenWorkspace(path),
            });
        },
        // Never opened with this action -- only `save_as_panel`/`unsaved_changes_dialog` use it.
        DialogActionKind::Proceed(_) => {},
    }

    if let Ok(mut backdrop) = commands.get_entity(root) {
        backdrop.despawn();
    }
}
