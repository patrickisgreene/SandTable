use bevy::{
    feathers::{
        theme::{ThemeBackgroundColor, ThemeBorderColor},
        tokens,
    },
    prelude::*,
};
use snd_editor::{PanelRegion, PanelRegistry, UserInterfaceRegions};

use crate::load::layout::LayoutTask;

pub const LEFT_PANEL_WIDTH: f32 = 280.0;
pub const BOTTOM_PANEL_HEIGHT: f32 = 220.0;

pub fn spawn_interface_layout(
    mut done: Local<bool>,
    mut commands: Commands,
    mut tasks: ResMut<LayoutTask>,
    registry: Res<PanelRegistry>,
) {
    if *done {
        return;
    }
    let has_left = registry
        .iter()
        .any(|panel| panel.region == PanelRegion::Left);
    let has_bottom = registry
        .iter()
        .any(|panel| panel.region == PanelRegion::Bottom);

    let root = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            Name::new("User Interface Layout"),
            Pickable::IGNORE,
        ))
        .id();
    let main = commands
        .spawn((
            Node {
                width: percent(100),
                flex_grow: 1.0,
                min_height: px(0),
                flex_direction: FlexDirection::Row,
                ..default()
            },
            ChildOf(root),
            Name::new("Main Interface Region"),
            Pickable::IGNORE,
        ))
        .id();
    let left = commands
        .spawn((
            Node {
                display: if has_left {
                    Display::Flex
                } else {
                    Display::None
                },
                width: px(LEFT_PANEL_WIDTH),
                min_width: px(LEFT_PANEL_WIDTH),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::clip(),
                border: UiRect::right(px(1)),
                ..default()
            },
            ChildOf(main),
            Name::new("Left Panel Region"),
            ThemeBackgroundColor(tokens::PANE_BODY_BG),
            ThemeBorderColor(tokens::PANE_HEADER_BORDER),
        ))
        .id();
    let canvas = commands
        .spawn((
            Node {
                position_type: PositionType::Relative,
                flex_grow: 1.0,
                min_width: px(0),
                height: percent(100),
                overflow: Overflow::clip(),
                border: UiRect::top(px(1)),
                ..default()
            },
            ChildOf(main),
            Name::new("Canvas Region"),
            Pickable::IGNORE,
        ))
        .id();
    let bottom = commands
        .spawn((
            Node {
                display: if has_bottom {
                    Display::Flex
                } else {
                    Display::None
                },
                width: percent(100),
                height: px(BOTTOM_PANEL_HEIGHT),
                min_height: px(BOTTOM_PANEL_HEIGHT),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::clip(),
                ..default()
            },
            ChildOf(root),
            Name::new("Bottom Panel Region"),
            ThemeBackgroundColor(tokens::PANE_BODY_BG),
            ThemeBorderColor(tokens::PANE_HEADER_BORDER),
        ))
        .id();
    let top = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            ChildOf(root),
            Name::new("Top Panel Overlay"),
            Pickable::IGNORE,
            GlobalZIndex(100),
        ))
        .id();
    let floating = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            ChildOf(root),
            Name::new("Floating Panel Overlay"),
            Pickable::IGNORE,
            GlobalZIndex(50),
        ))
        .id();

    commands.insert_resource(UserInterfaceRegions {
        root,
        top,
        canvas,
        left,
        bottom,
        floating,
        has_left,
        has_bottom,
    });
    tasks.remove(LayoutTask::INTERFACE);
    *done = true;
}
