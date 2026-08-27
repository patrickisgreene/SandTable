//! The conflict-resolution panel: a blocking modal (no backdrop-click dismissal -- there's no
//! sensible "cancel" for a save that's already been attempted) listing every conflicting store
//! instance from a [`PendingSaveConflicts`](crate::core::PendingSaveConflicts) session, each with
//! a raw diff dump and Keep-Mine/Keep-Theirs buttons. Rebuilt from scratch by [`sync`] whenever
//! that resource changes, rather than incrementally patched -- conflicts are rare and the row
//! count is small, so a respawn is simpler than a live-diffed list.

mod plugin;
mod sync;

use bevy::{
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
use snd_file::{ConflictResolution, SndSaveConflicts};

use crate::{
    edit::{
        commands::EditorCommandsExt,
        persistence::{ConflictRow, ConflictTarget, flatten_conflicts},
    },
    interface::widgets::{
        backdrop::{BACKDROP_Z_INDEX, DarkenedBackdrop, backdrop_tint},
        tree_view::scroll_box,
    },
};

/// Marks the whole conflicts overlay (backdrop + panel) so [`sync::sync_conflict_panel`] can find
/// and despawn a stale one before rebuilding.
#[derive(Component, Clone, Copy, Default)]
struct ConflictPanelRoot;

/// Carries a row's [`ConflictTarget`] on its two resolution buttons. A thin wrapper rather than
/// deriving `Component` on `ConflictTarget` itself: bsn!'s component-attachment syntax wants a
/// `TypeName({expr})` tuple-struct constructor for an already-built value (the same pattern
/// `widgets::save_as_panel::SaveAsTargetDir` uses), not a bare enum value.
#[derive(Component, Default, Clone, Copy)]
struct ConflictRowTarget(ConflictTarget);

fn conflict_panel(conflicts: &SndSaveConflicts) -> impl Scene {
    let rows: Vec<Box<dyn SceneList>> = flatten_conflicts(conflicts)
        .into_iter()
        .map(conflict_row)
        .collect();

    bsn! {
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            display: Display::Flex,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
        }
        ConflictPanelRoot
        DarkenedBackdrop
        BackgroundColor({backdrop_tint()})
        GlobalZIndex(BACKDROP_Z_INDEX)
        Children [
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    width: px(560),
                    max_height: px(560),
                    padding: px(14),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(10)),
                }
                ThemeBorderColor(tokens::PANE_HEADER_BORDER)
                ThemeBackgroundColor(tokens::PANE_HEADER_BG)
                Children [
                    label("Someone else changed this file -- resolve each conflict below"),
                    scroll_box(rows),
                ]
            )
        ]
    }
}

fn conflict_row(row: ConflictRow) -> Box<dyn SceneList> {
    let ConflictRow {
        target,
        description,
    } = row;

    Box::new(bsn_list![(
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            padding: px(8),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(6)),
        }
        ThemeBorderColor(tokens::PANE_HEADER_DIVIDER)
        Children [
            (Text(description) ThemeTextColor(tokens::TEXT_INPUT_TEXT) ThemedText),
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    column_gap: px(8),
                }
                Children [
                    (
                        ConflictRowTarget({target})
                        @FeathersButton {
                            @caption: bsn! { Text("Keep Mine") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                            @variant: ButtonVariant::Primary,
                        }
                        on(resolve_keep_mine)
                    ),
                    (
                        ConflictRowTarget({target})
                        @FeathersButton {
                            @caption: bsn! { Text("Keep Theirs") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                            @variant: ButtonVariant::Normal,
                        }
                        on(resolve_keep_theirs)
                    ),
                ]
            )
        ]
    )])
}

fn resolve_keep_mine(
    activate: On<Activate>,
    targets: Query<&ConflictRowTarget>,
    mut commands: Commands,
) {
    if let Ok(&ConflictRowTarget(target)) = targets.get(activate.entity) {
        commands.resolve_save_conflict(target, ConflictResolution::KeepMine);
    }
}

fn resolve_keep_theirs(
    activate: On<Activate>,
    targets: Query<&ConflictRowTarget>,
    mut commands: Commands,
) {
    if let Ok(&ConflictRowTarget(target)) = targets.get(activate.entity) {
        commands.resolve_save_conflict(target, ConflictResolution::KeepTheirs);
    }
}
