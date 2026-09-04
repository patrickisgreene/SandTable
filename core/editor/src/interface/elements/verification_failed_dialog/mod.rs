//! Pre-flight verification failure list: the rare fallback/detail view for
//! `design/system/SystemExecution.md`'s "Live validation" section -- reached either via `RunTarget`
//! finding problems the live inline markers/Run-button gating (`snd_exec::GraphValidation`)
//! somehow didn't already block (e.g. a problem inside a collapsed `Subgraph` not currently
//! viewed), or via the Run button's own "why is this disabled" click while it's gated off. Runs
//! under `RunningState::Dialog(DialogKind::VerificationFailed(failures))` -- see
//! `editor::edit::open_verification_failed_dialog`. Same backdrop/dismiss shape as
//! `unsaved_changes_dialog`, minus that dialog's Cancel/Discard/Save branching -- this one only
//! ever has a single "OK" acknowledgement, since nothing here is a decision to make, just
//! information to see.

mod plugin;

use bevy::{
    ecs::hierarchy::ChildOf,
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        display::{label, label_dim},
        theme::{ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    ui_widgets::Activate,
};
pub use plugin::*;
use snd_app::RunningState;

use crate::widgets::backdrop::{
    BACKDROP_Z_INDEX, DarkenedBackdrop, backdrop_tint, stop_click_propagation,
};

/// `messages` is pre-formatted (one line per [`snd_app::VerificationFailure`]) by
/// `editor::edit::open_verification_failed_dialog`'s caller -- this scene itself stays free of
/// `NodeRegistry`/`GraphState` lookups, matching every other dialog's "just render what you're
/// handed" shape.
pub fn verification_failed_dialog(messages: Vec<String>) -> impl Scene {
    let rows: Vec<Box<dyn SceneList>> = if messages.is_empty() {
        vec![Box::new(bsn_list![label_dim(
            "No further detail is available.".to_string()
        )])]
    } else {
        messages
            .into_iter()
            .map(|message| -> Box<dyn SceneList> { Box::new(bsn_list![label_dim(message)]) })
            .collect()
    };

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
        BackgroundColor({backdrop_tint()})
        GlobalZIndex(BACKDROP_Z_INDEX)
        on(dismiss_verification_failed_backdrop)
        Children [
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    padding: px(10),
                    max_width: px(420),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(10)),
                }
                ThemeBorderColor(tokens::PANE_HEADER_BORDER)
                ThemeBackgroundColor(tokens::PANE_HEADER_BG)
                on(stop_click_propagation)
                Children [
                    label("This graph has problems and can't be run:"),
                    (
                        Node {
                            display: Display::Flex,
                            flex_direction: FlexDirection::Column,
                            row_gap: px(4),
                        }
                        Children [ { rows } ]
                    ),
                    (
                        Node {
                            display: Display::Flex,
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::FlexEnd,
                        }
                        Children [
                            (
                                @FeathersButton {
                                    @caption: bsn! { Text("OK") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                                    @variant: ButtonVariant::Primary,
                                }
                                on(acknowledge_verification_failed)
                            ),
                        ]
                    )
                ]
            )
        ]
    }
}

fn dismiss_verification_failed_backdrop(
    click: On<Pointer<Click>>,
    mut next_state: ResMut<NextState<RunningState>>,
    mut commands: Commands,
) {
    next_state.set(RunningState::Edit);
    if let Ok(mut backdrop) = commands.get_entity(click.entity) {
        backdrop.despawn();
    }
}

/// Unlike [`dismiss_verification_failed_backdrop`], the OK button firing this isn't the backdrop
/// entity itself, so this walks up to it -- same ancestor-search pattern
/// `unsaved_changes_dialog`'s own button handlers use.
fn acknowledge_verification_failed(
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
