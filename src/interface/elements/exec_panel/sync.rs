use bevy::{
    feathers::{
        controls::ButtonVariant,
        theme::UiTheme,
        tokens,
    },
    prelude::*,
};

use super::{EDIT_ICON, ExecPanelLabel, ExecPanelPill, PLAY_ICON, RunButton, STOP_ICON, label_text};
use crate::{
    app::RunningState,
    exec::{ExecutionState, NodeExecStatus},
    graph::NodeRegistry,
    interface::{
        elements::{
            NodeProperties, NodeTypePath,
            file_panel::FileHeaderPill,
        },
        widgets::Icon,
    },
};

/// Keeps every [`ExecPanelLabel`]-tagged text node in the pill current with [`ExecutionState`],
/// whenever it changes -- the live counterpart to `super::label_text`'s use at spawn time. The
/// `StatusLog` line prefers a failing node's own message (see [`failure_message`]) over the
/// generic run-summary `ExecutionState::latest_log` -- that's how you find out *what* broke, not
/// just that something did.
pub(super) fn sync_exec_panel(
    state: Res<ExecutionState>,
    registry: NodeRegistry,
    nodes: Query<(&NodeTypePath, &NodeProperties)>,
    mut labels: Query<(&ExecPanelLabel, &mut Text)>,
) {
    if !state.is_changed() {
        return;
    }

    let failure = failure_message(&state, &registry, &nodes);
    for (&label, mut text) in &mut labels {
        text.0 = match (label, &failure) {
            (ExecPanelLabel::StatusLog, Some(message)) => message.clone(),
            _ => label_text(label, &state),
        };
    }
}

/// Some failing node's own error, as `"{label}: {error}"` -- `None` while nothing has failed
/// since the last run started (`editor::commands::RunTarget` clears `node_status` when it starts
/// a new one). Which failing node gets picked when more than one has failed isn't meaningful --
/// this is "here's *a* reason to go look", not a full error log (see `ExecutionRecord` for that).
fn failure_message(
    state: &ExecutionState,
    registry: &NodeRegistry,
    nodes: &Query<(&NodeTypePath, &NodeProperties)>,
) -> Option<String> {
    let (&entity, error) = state
        .node_status
        .iter()
        .find_map(|(entity, status)| match status {
            NodeExecStatus::Failed(error) => Some((entity, error)),
            _ => None,
        })?;

    let (type_path, properties) = nodes.get(entity).ok()?;
    let node = registry.get_descriptor(&type_path.0, &properties.0)?;
    Some(format!("{}: {error}", node.label()))
}

/// Immediately resets the pill borders and run button to their edit-mode appearance when
/// [`RunningState`] enters [`RunningState::Edit`]. This runs in `OnEnter(RunningState::Edit)`
/// so the visual update happens in the same frame as the state transition, avoiding a one-frame
/// flash of the previous state's colors (yellow during execution, red/green during trace).
pub(super) fn reset_edit_appearance(
    theme: Res<UiTheme>,
    mut exec_pill: Query<&mut BorderColor, With<ExecPanelPill>>,
    mut file_pill: Query<&mut BorderColor, (With<FileHeaderPill>, Without<ExecPanelPill>)>,
    mut button: Query<(&mut ButtonVariant, &Children), With<RunButton>>,
    icon_query: Query<&Icon>,
    mut text_query: Query<&mut Text, Without<super::ExecPanelLabel>>,
) {
    let default_border = theme.color(&tokens::PANE_HEADER_BORDER);

    if let Ok(mut bc) = exec_pill.single_mut() {
        bc.set_all(default_border);
    }

    if let Ok(mut bc) = file_pill.single_mut() {
        bc.set_all(default_border);
    }

    if let Ok((mut variant, children)) = button.single_mut() {
        *variant = ButtonVariant::Primary;
        for child in children.iter() {
            if icon_query.get(child).is_ok()
                && let Ok(mut text) = text_query.get_mut(child)
            {
                text.0 = PLAY_ICON.to_string();
            }
        }
    }
}

/// Overrides the exec pill and file header pill border colors and the run button's icon/variant
/// based on [`RunningState`]: yellow border + stop icon during execution, edit icon during trace
/// viewing, default theme border + play icon in edit mode. These pills intentionally omit
/// [`ThemeBorderColor`] so bevy_feathers' `update_theme` system doesn't overwrite the colors
/// we set here; the default border color is read from [`UiTheme`] each frame instead.
pub(super) fn sync_panel_running_state(
    state: Res<State<RunningState>>,
    theme: Res<UiTheme>,
    execution: Res<ExecutionState>,
    mut exec_pill: Query<&mut BorderColor, With<ExecPanelPill>>,
    mut file_pill: Query<&mut BorderColor, (With<FileHeaderPill>, Without<ExecPanelPill>)>,
    mut button: Query<(&mut ButtonVariant, &Children), With<RunButton>>,
    icon_query: Query<&Icon>,
    mut text_query: Query<&mut Text, Without<super::ExecPanelLabel>>,
) {
    let default_border = theme.color(&tokens::PANE_HEADER_BORDER);

    let (border_color, button_variant, icon_text) = match state.get() {
        RunningState::Edit => (default_border, ButtonVariant::Primary, PLAY_ICON),
        RunningState::Executing => (
            Color::srgb(1.0, 1.0, 0.0),
            ButtonVariant::Normal,
            STOP_ICON,
        ),
        RunningState::Trace { .. } => {
            let border = if execution.error_count > 0 {
                Color::srgb(0.9, 0.3, 0.3)
            } else {
                Color::srgb(0.3, 0.8, 0.3)
            };
            (border, ButtonVariant::Normal, EDIT_ICON)
        },
    };

    if let Ok(mut bc) = exec_pill.single_mut() {
        bc.set_all(border_color);
    }

    if let Ok(mut bc) = file_pill.single_mut() {
        bc.set_all(border_color);
    }

    if let Ok((mut variant, children)) = button.single_mut() {
        *variant = button_variant;
        for child in children.iter() {
            if icon_query.get(child).is_ok()
                && let Ok(mut text) = text_query.get_mut(child)
            {
                text.0 = icon_text.to_string();
            }
        }
    }
}
