//! The Run button's popup: "Run All" (present but inert -- see `EXECUTION.md` 2.4/3.3) plus one
//! row per node currently carrying a [`TargetKind`] (see `editor::commands::{PushTarget,
//! PullTarget}`), each with its own Run button that dispatches `editor::commands::RunTarget`.

use bevy::{
    feathers::{
        constants::{fonts, size},
        controls::{ButtonVariant, FeathersScrollbar},
        theme::{ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor, ThemeToken, ThemedText},
        tokens,
    },
    prelude::*,
    text::FontSourceTemplate,
    ui_widgets::{Activate, ControlOrientation, ScrollArea},
    window::PrimaryWindow,
};

use super::{PANEL_BOTTOM_MARGIN, PILL_HEIGHT, PLAY_ICON};
use crate::{
    edit::commands::EditorCommandsExt,
    graph::NodeRegistry,
    interface::{
        elements::{NodeProperties, NodeTypePath},
        widgets::{
            IconButton, TargetKind,
            backdrop::{BACKDROP_Z_INDEX, DarkenedBackdrop, backdrop_tint, stop_click_propagation},
        },
    },
};

pub(super) fn open_run_menu(
    _activate: On<Activate>,
    window: Query<&Window, With<PrimaryWindow>>,
    cards: Query<(Entity, &TargetKind, &NodeTypePath, &NodeProperties)>,
    registry: NodeRegistry,
    mut commands: Commands,
) {
    let Ok(window) = window.single() else {
        return;
    };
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
}

/// Same backdrop/dismiss/z-index contract as `widgets::context_menu::context_menu`, but anchors
/// `content` by its bottom-left corner (`x` in from the screen's left edge, `bottom` up from its
/// bottom edge) instead of top-left, so it grows *upward*. The Run button sits right at the
/// bottom of the screen -- a menu anchored top-left there would mostly render off-screen. No
/// existing helper in `widgets::context_menu` supports this anchor direction (see its own docs --
/// it's always top-left), so this stays its own copy rather than a generalization nothing else
/// asks for yet.
fn context_menu_from_bottom(x: f32, bottom: f32, content: impl SceneList) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
        }
        DarkenedBackdrop
        BackgroundColor({backdrop_tint()})
        GlobalZIndex(BACKDROP_Z_INDEX)
        on(dismiss_backdrop)
        Children [
            (
                Node {
                    position_type: PositionType::Absolute,
                    left: {px(x)},
                    bottom: {px(bottom)},
                }
                on(stop_click_propagation)
                Children [ { content } ]
            )
        ]
    }
}

fn dismiss_backdrop(event: On<Pointer<Click>>, mut commands: Commands) {
    commands.entity(event.entity).despawn();
}

/// Gap between the pill's own bottom margin/height and the popup above it -- see
/// [`context_menu_from_bottom`].
pub(super) const MENU_GAP: f32 = 8.0;

/// "Run All" plus one row per target, in a fixed-height scrollable list -- this can potentially
/// hold tens of targets, so it's a data-grid-style table (small text, zebra-striped rows, name
/// left, its own icon-only Run button right) in a scroll area rather than a short list of
/// clickable menu items. Structure (a `min_height`-0 `Row` wrapper around a `flex_grow`
/// `ScrollArea` plus a `FeathersScrollbar`) copied from `widgets::variables::variables_panel`,
/// the closest existing scrollable-list precedent.
fn target_list_panel(targets: Vec<(Entity, String, TargetKind)>) -> impl Scene {
    let mut rows: Vec<Box<dyn SceneList>> = vec![Box::new(bsn_list![run_all_row(0)])];
    rows.extend(targets.into_iter().enumerate().map(
        |(index, (target, name, kind))| -> Box<dyn SceneList> {
            let emphasize = matches!(kind, TargetKind::Push);
            Box::new(bsn_list![target_row(index + 1, target, name, emphasize)])
        },
    ));

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            width: px(280),
            min_height: px(120),
            max_height: px(320),
            padding: px(10),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(10)),
        }
        ThemeBackgroundColor(tokens::PANE_HEADER_BG)
        ThemeBorderColor(tokens::PANE_HEADER_BORDER)
        Children [
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    column_gap: px(4),
                    flex_grow: 1.0,
                    min_height: px(0),
                }
                Children [
                    (
                        #TargetRowsScroll
                        Node {
                            display: Display::Flex,
                            flex_direction: FlexDirection::Column,
                            // No `row_gap` -- the zebra stripe (see `target_row`) needs rows
                            // flush against each other to read as continuous bands, not a list
                            // of separate chips.
                            overflow: Overflow::scroll_y(),
                            flex_grow: 1.0,
                        }
                        ScrollArea
                        Children [ { rows } ]
                    ),
                    @FeathersScrollbar {
                        @target: #TargetRowsScroll,
                        @orientation: ControlOrientation::Vertical,
                    }
                ]
            )
        ]
    }
}

fn row_stripe(index: usize) -> ThemeToken {
    if index % 2 == 1 {
        tokens::LISTROW_BG
    } else {
        tokens::PANE_HEADER_BG
    }
}

/// The "Run All" row -- per `EXECUTION.md` 2.4/3.3, stays present but inert until parallel
/// multi-target runs (a real, deliberately deferred future direction) exist to give it something
/// to do. No `on(...)` handler, unlike [`target_row`]'s button.
fn run_all_row(index: usize) -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            height: px(22),
            column_gap: px(8),
            padding: UiRect::horizontal(px(6)),
        }
        ThemeBackgroundColor({row_stripe(index)})
        Children [
            (
                Node { flex_grow: 1.0 }
                Children [
                    (
                        Text("Run All")
                        ThemedText
                        ThemeTextColor(tokens::LISTROW_TEXT)
                        TextFont {
                            font: FontSourceTemplate::Handle(fonts::REGULAR),
                            font_size: size::EXTRA_SMALL_FONT,
                            weight: FontWeight::NORMAL,
                        }
                    )
                ]
            ),
            (
                @IconButton {
                    @icon: PLAY_ICON,
                    @variant: ButtonVariant::Primary,
                    @font_size: FontSize::Px(12.0)
                }
                Node {
                    height: px(18),
                    padding: UiRect::horizontal(px(6)),
                }
            )
        ]
    }
}

/// Marks a target row's Run button with the node it runs, so [`run_target_row`] knows what to
/// dispatch.
#[derive(Component, Clone, Copy)]
struct RunTargetRow(Entity);

impl Default for RunTargetRow {
    fn default() -> Self { Self(Entity::PLACEHOLDER) }
}

/// One data-grid row: the target's name on the left (taking up all leftover width, small text),
/// an icon-only Run button pinned to the right. `index` drives zebra striping via the real
/// `tokens::LISTROW_BG` token bevy_feathers already defines for alternating list/grid rows.
/// `emphasize` marks a Push target's button `Primary` (a Pull target stays `Normal`), so the two
/// read as visually distinct -- see `EXECUTION.md` 3.3.
fn target_row(
    index: usize,
    target: Entity,
    name: impl Into<String>,
    emphasize: bool,
) -> impl Scene {
    let name = name.into();
    let variant = if emphasize {
        ButtonVariant::Primary
    } else {
        ButtonVariant::Normal
    };

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            height: px(22),
            column_gap: px(8),
            padding: UiRect::horizontal(px(6)),
        }
        ThemeBackgroundColor({row_stripe(index)})
        Children [
            (
                Node { flex_grow: 1.0 }
                Children [
                    (
                        Text(name)
                        ThemedText
                        ThemeTextColor(tokens::LISTROW_TEXT)
                        TextFont {
                            font: FontSourceTemplate::Handle(fonts::REGULAR),
                            font_size: size::EXTRA_SMALL_FONT,
                            weight: FontWeight::NORMAL,
                        }
                    )
                ]
            ),
            (
                @IconButton {
                    @variant: variant,
                    @icon: PLAY_ICON,
                    @font_size: FontSize::Px(12.0)
                }
                Node {
                    height: px(18),
                    padding: UiRect::horizontal(px(6)),
                }
                template_value(RunTargetRow(target))
                on(run_target_row)
            )
        ]
    }
}

fn run_target_row(activate: On<Activate>, rows: Query<&RunTargetRow>, mut commands: Commands) {
    let Ok(row) = rows.get(activate.entity) else {
        return;
    };
    commands.run_target(row.0);
}
