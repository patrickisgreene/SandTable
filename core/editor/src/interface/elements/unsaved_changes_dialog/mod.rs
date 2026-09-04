//! Unsaved-changes confirmation: a Cancel/Discard/Save row shown before some other action (so far
//! only opening a different workspace, via [`PendingAction::OpenWorkspace`]) is allowed to
//! proceed. Runs under `RunningState::Dialog(DialogKind::UnsavedChanges)` -- see
//! `editor::edit::open_unsaved_changes_dialog`.

mod plugin;

use bevy::{
    ecs::hierarchy::ChildOf,
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        display::label,
        theme::{ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    ui_widgets::Activate,
};
pub use plugin::*;
use snd_app::RunningState;

use crate::{
    edit::commands::{ProceedWithPendingAction, SaveThenProceed},
    widgets::{
        DialogAction, DialogActionKind, PendingAction,
        backdrop::{BACKDROP_Z_INDEX, DarkenedBackdrop, backdrop_tint, stop_click_propagation},
    },
};

pub fn unsaved_changes_dialog(pending: PendingAction) -> impl Scene {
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
        DialogAction({DialogActionKind::Proceed(Some(pending))})
        BackgroundColor({backdrop_tint()})
        GlobalZIndex(BACKDROP_Z_INDEX)
        on(cancel_unsaved_changes_backdrop)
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
                    label("This workspace has unsaved changes."),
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
                                on(cancel_unsaved_changes_button)
                            ),
                            (
                                @FeathersButton {
                                    @caption: bsn! { Text("Discard") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                                    @variant: ButtonVariant::Normal,
                                }
                                on(discard_unsaved_changes)
                            ),
                            (
                                @FeathersButton {
                                    @caption: bsn! { Text("Save") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                                    @variant: ButtonVariant::Primary,
                                }
                                on(save_unsaved_changes)
                            ),
                        ]
                    )
                ]
            )
        ]
    }
}

fn cancel_unsaved_changes_backdrop(
    click: On<Pointer<Click>>,
    mut next_state: ResMut<NextState<RunningState>>,
    mut commands: Commands,
) {
    next_state.set(RunningState::Edit);
    if let Ok(mut backdrop) = commands.get_entity(click.entity) {
        backdrop.despawn();
    }
}

/// Unlike [`cancel_unsaved_changes_backdrop`], the button firing this isn't the backdrop entity
/// itself, so this walks up to it -- same ancestor-search [`discard_unsaved_changes`]/
/// [`save_unsaved_changes`] use.
fn cancel_unsaved_changes_button(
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

/// Carries out the pending action unconditionally, without saving first.
fn discard_unsaved_changes(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    roots: Query<&DialogAction, With<DarkenedBackdrop>>,
    mut commands: Commands,
) {
    let Some(root) = parents
        .iter_ancestors(activate.entity)
        .find(|&entity| roots.contains(entity))
    else {
        return;
    };
    let Ok(DialogAction(DialogActionKind::Proceed(Some(pending)))) = roots.get(root) else {
        return;
    };
    commands.queue(ProceedWithPendingAction {
        pending: pending.clone(),
    });
    if let Ok(mut backdrop) = commands.get_entity(root) {
        backdrop.despawn();
    }
}

/// Saves (falling into Save As first if there's no path yet), then carries out the pending
/// action only if that save actually landed clean.
fn save_unsaved_changes(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    roots: Query<&DialogAction, With<DarkenedBackdrop>>,
    mut commands: Commands,
) {
    let Some(root) = parents
        .iter_ancestors(activate.entity)
        .find(|&entity| roots.contains(entity))
    else {
        return;
    };
    let Ok(DialogAction(DialogActionKind::Proceed(Some(pending)))) = roots.get(root) else {
        return;
    };
    commands.queue(SaveThenProceed {
        pending: pending.clone(),
    });
    if let Ok(mut backdrop) = commands.get_entity(root) {
        backdrop.despawn();
    }
}
