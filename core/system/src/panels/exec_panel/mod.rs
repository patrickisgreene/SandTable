//! System execution control panel: an error-count badge, status, runtime, and run controls.
//! log message and current/average runtime, and a Run button that opens a popup listing every
//! currently push/pull-targeted node (see [`menu`]). Ported from `examples/exec_panel.rs` --
//! layout unchanged, but every value is now driven by [`snd_exec::ExecutionState`]
//! (see [`sync::sync_exec_panel`]) instead of hardcoded, the same way `target_status` was ported.

mod menu;
mod plugin;
mod sync;

use std::time::Duration;

use bevy::{
    feathers::{
        constants::{fonts, size},
        controls::ButtonVariant,
        theme::{ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    text::FontSourceTemplate,
    ui_widgets::Activate,
    window::PrimaryWindow,
};
use menu::*;
pub use plugin::*;
use snd_app::RunningState;
use snd_editor::{
    edit::commands::{EditorCommandsExt, OpenVerificationFailedDialog},
    widgets::TargetKind,
};
use snd_exec::{ExecutionState, GraphValidation};
use snd_graph::{NodeProperties, NodeRegistry, NodeTypePath};
use snd_widgets::IconButton;

/// Font Awesome's "play" glyph -- see `examples/exec_panel.rs`'s original doc comment for the
/// caveat about it being unverified against an actual Nerd Font render.
const PLAY_ICON: &str = "\u{f04b}";
/// Font Awesome's "stop" glyph.
const STOP_ICON: &str = "\u{f04d}";
/// Font Awesome's "pencil" glyph.
const EDIT_ICON: &str = "\u{f303}";

/// Gap between the bottom of the screen and the pill -- shared by [`exec_panel`] (to position the
/// pill itself) and [`menu::open_run_menu`] (to anchor the popup just above it).
pub(super) const PANEL_BOTTOM_MARGIN: f32 = 16.0;
/// The pill's own height -- shared the same way as [`PANEL_BOTTOM_MARGIN`].
pub(super) const PILL_HEIGHT: f32 = 48.0;

/// Which live value a text node inside the pill displays -- attached to that node directly so
/// [`sync::sync_exec_panel`] can update every one of them with a single query instead of one
/// `Query` per label (which would each need pairwise `Without<..>` bounds against the others to
/// satisfy Bevy's conflict checker, the way `file_panel::menu::sync_file_menu` does for its own
/// two markers).
#[derive(Component, Clone, Copy, Default)]
pub enum ExecPanelLabel {
    ErrorCount,
    #[default]
    StatusLog,
    RuntimeCurrent,
    RuntimeAverage,
}

/// Marks the exec panel's outer pill so [`sync::sync_panel_running_state`] can override its
/// border color based on [`RunningState`].
#[derive(Component, Clone, Copy, Default)]
pub struct ExecPanelPill;

/// Marks the exec panel's run/stop/edit button so [`sync::sync_panel_running_state`] can swap
/// its icon and variant, and [`handle_run_click`] can dispatch the correct command.
#[derive(Component, Clone, Copy, Default)]
pub struct RunButton;

/// The text a given label currently reads, from `state` -- used both to build the pill's initial
/// scene (see below) and by [`sync::sync_exec_panel`] to keep it live.
pub(super) fn label_text(label: ExecPanelLabel, state: &ExecutionState) -> String {
    match label {
        ExecPanelLabel::ErrorCount => format!("{}", state.error_count),
        ExecPanelLabel::StatusLog => state.latest_log.clone().unwrap_or_default(),
        ExecPanelLabel::RuntimeCurrent => format_duration(state.last_duration),
        ExecPanelLabel::RuntimeAverage => {
            format!("avg {}", format_duration(state.average_duration))
        },
    }
}

fn format_duration(duration: Option<Duration>) -> String {
    match duration {
        Some(duration) => format!("{:.2}s", duration.as_secs_f32()),
        None => "--".into(),
    }
}

/// Full-width, transparent root that centers the pill near the bottom of the screen -- same
/// "absolutely positioned, `justify_content: Center`" trick `file_panel`'s own root uses to
/// center its pill near the top.
pub fn exec_panel(state: &ExecutionState) -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            position_type: PositionType::Absolute,
            width: percent(100),
            justify_content: JustifyContent::Center,
            bottom: {px(PANEL_BOTTOM_MARGIN)},
        }
        Pickable::IGNORE
        Children [ exec_pill(state) ]
    }
}

fn exec_pill(state: &ExecutionState) -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            height: {px(PILL_HEIGHT)},
            min_width: px(520),
            padding: UiRect::horizontal(px(10)),
            column_gap: px(14),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(6)),
        }
        ThemeBackgroundColor(tokens::PANE_HEADER_BG)
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.15))
        ExecPanelPill
        BoxShadow({vec![ShadowStyle {
            color: Color::BLACK.with_alpha(0.5),
            x_offset: px(0),
            y_offset: px(6),
            spread_radius: px(-4),
            blur_radius: px(16),
        }]})
        Children [
            error_count_badge(state),
            status_panel(state),
            run_button(),
        ]
    }
}

/// Small pill: a red dot plus an error count, driven by [`ExecutionState::error_count`].
fn error_count_badge(state: &ExecutionState) -> impl Scene {
    let label = label_text(ExecPanelLabel::ErrorCount, state);

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            height: px(28),
            padding: UiRect::horizontal(px(10)),
            column_gap: px(6),
            border_radius: BorderRadius::all(px(6)),
        }
        ThemeBackgroundColor(tokens::TEXT_INPUT_LABEL_BG)
        Children [
            (
                Node {
                    width: px(8),
                    height: px(8),
                    border_radius: BorderRadius::all(px(4)),
                }
                BackgroundColor(bevy::color::palettes::tailwind::RED_500)
            ),
            (
                Text(label)
                ThemedText
                ThemeTextColor(tokens::TEXT_INPUT_TEXT)
                TextFont {
                    font: FontSourceTemplate::Handle(fonts::REGULAR),
                    font_size: size::COMPACT_FONT,
                    weight: FontWeight::NORMAL,
                }
                template_value(ExecPanelLabel::ErrorCount)
            )
        ]
    }
}

/// The pill's center: a box (same background the error badge uses) that grows to fill the space
/// between the badge and the Run button. A small rounded, primary-colored accent bar marks the
/// start of the latest log message on the left -- flush against the error badge -- with the
/// stacked current/average runtime on the right.
fn status_panel(state: &ExecutionState) -> impl Scene {
    let log_message = label_text(ExecPanelLabel::StatusLog, state);

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            flex_grow: 1.0,
            column_gap: px(10),
            padding: UiRect { left: px(10), right: px(14), top: px(2), bottom: px(2) },
            border: UiRect { left: px(4) },
            border_radius: BorderRadius::all(px(6)),
        }
        ThemeBackgroundColor(tokens::TEXT_INPUT_LABEL_BG)
        // Same color as `ButtonVariant::Primary`. On the panel's own border (not a separate
        // child element inset by its padding) so the accent sits flush against the panel's own
        // left edge, following its `border_radius` into the rounded corner rather than floating
        // as a bar in the middle of the box.
        ThemeBorderColor(tokens::BUTTON_PRIMARY_BG)
        Children [
            (
                // `min_width: px(0)` overrides flexbox's default min-content width, which
                // would otherwise refuse to let this shrink/clip below the log message's full
                // intrinsic text width and push the pill wider than intended.
                Node {
                    display: Display::Flex,
                    flex_grow: 1.0,
                    min_width: px(0),
                    overflow: Overflow::clip_x(),
                }
                Children [
                    (
                        Text(log_message)
                        ThemedText
                        ThemeTextColor(tokens::TEXT_INPUT_TEXT)
                        TextFont {
                            font: FontSourceTemplate::Handle(fonts::REGULAR),
                            font_size: size::EXTRA_SMALL_FONT,
                            weight: FontWeight::NORMAL,
                        }
                        template_value(ExecPanelLabel::StatusLog)
                    )
                ]
            ),
            runtime_label(state),
        ]
    }
}

/// Stacked small-above-large runtime readout -- `average` is the small ancestor-style line,
/// `current` the large one, same relationship `breadcrumb_box` uses between the filename and an
/// open subgraph's name.
fn runtime_label(state: &ExecutionState) -> impl Scene {
    let current = label_text(ExecPanelLabel::RuntimeCurrent, state);
    let average = label_text(ExecPanelLabel::RuntimeAverage, state);

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
        }
        Children [
            (
                Text(average)
                ThemedText
                ThemeTextColor(tokens::TEXT_INPUT_TEXT)
                TextFont {
                    font: FontSourceTemplate::Handle(fonts::REGULAR),
                    font_size: size::EXTRA_SMALL_FONT,
                    weight: FontWeight::NORMAL,
                }
                template_value(ExecPanelLabel::RuntimeAverage)
            ),
            (
                Text(current)
                ThemedText
                ThemeTextColor(tokens::TEXT_INPUT_TEXT)
                TextFont {
                    font: FontSourceTemplate::Handle(fonts::REGULAR),
                    font_size: size::MEDIUM_FONT,
                    weight: FontWeight::NORMAL,
                }
                template_value(ExecPanelLabel::RuntimeCurrent)
            )
        ]
    }
}

/// The pill's primary action -- pinned to the far right since [`status_panel`]'s own `flex_grow`
/// consumes all the space between it and the error badge, opposite corner from
/// `file_panel::header_pill`'s File-menu button. Swaps icon and behavior based on
/// [`RunningState`]: play/menu in Edit, stop in Executing, pencil/return in Trace.
fn run_button() -> impl Scene {
    bsn! {
        @IconButton {
            @icon: PLAY_ICON,
            @variant: ButtonVariant::Primary,
            @font_size: FontSize::Px(32.0)
        }
        RunButton
        on(handle_run_click)
    }
}

/// Routes the run button's click to the right command based on [`RunningState`]: opens the run
/// target menu in Edit, soft-stops execution in Executing, or returns to Edit in Trace. While in
/// Edit with a currently-invalid graph (per [`GraphValidation`] -- see
/// [`sync::sync_run_button_gating`]'s matching disable), the button is disabled and clicking it at
/// all shouldn't normally be possible; this still checks defensively and, if it somehow fires
/// anyway, shows the "why is this disabled" detail (`design/system/SystemExecution.md`'s "Live
/// validation" section) instead of the target menu.
fn handle_run_click(
    _activate: On<Activate>,
    state: Res<State<RunningState>>,
    validation: Res<GraphValidation>,
    window: Query<&Window, With<PrimaryWindow>>,
    cards: Query<(Entity, &TargetKind, &NodeTypePath, &NodeProperties)>,
    registry: NodeRegistry,
    mut commands: Commands,
) {
    match state.get() {
        RunningState::Edit => {
            if !validation.is_valid() {
                commands.queue(OpenVerificationFailedDialog {
                    failures: validation.failures.clone(),
                });
                return;
            }

            let Ok(window) = window.single() else { return };
            let Some(cursor) = window.cursor_position() else {
                return;
            };

            let targets: Vec<(Entity, String, TargetKind)> = cards
                .iter()
                .filter_map(|(entity, &kind, type_path, properties)| {
                    let node = registry.get_descriptor(&type_path.0, &properties.0)?;
                    Some((entity, node.label().to_string(), kind))
                })
                .collect();

            commands.spawn_scene(context_menu_from_bottom(
                cursor.x,
                PANEL_BOTTOM_MARGIN + PILL_HEIGHT + MENU_GAP,
                bsn_list![target_list_panel(targets)],
            ));
        },
        RunningState::Executing => commands.stop_execution(),
        RunningState::Trace { .. } => commands.return_to_edit(),
        RunningState::Dialog(_) => {},
    }
}
