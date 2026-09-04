use bevy::{
    feathers::{
        theme::{ThemeBackgroundColor, ThemeBorderColor},
        tokens,
    },
    picking::events::Drag,
    prelude::*,
    window::PrimaryWindow,
};
use snd_editor::{PanelEntry, PanelRegion, PanelRegistry, PanelSpawnContext, UserInterfaceRegions};

use crate::load::present::PresentTask;

#[derive(Component, Clone, Copy)]
pub struct RegisteredPanelHost {
    pub(crate) region: PanelRegion,
    pub(crate) index:  usize,
}

#[derive(Component, Clone, Copy)]
pub struct PanelTab {
    pub(crate) region: PanelRegion,
    pub(crate) index:  usize,
}

#[derive(Component)]
pub struct FloatingPanelWindow;

#[derive(Component)]
struct FloatingPanelDragHandle(Entity);

pub fn spawn_registered_panels(
    mut done: Local<bool>,
    mut commands: Commands,
    mut tasks: ResMut<PresentTask>,
    registry: Res<PanelRegistry>,
    regions: Res<UserInterfaceRegions>,
) {
    if *done {
        return;
    }

    for region in [PanelRegion::Left, PanelRegion::Bottom] {
        let entries: Vec<_> = registry
            .iter()
            .filter(|panel| panel.region == region)
            .collect();
        if !entries.is_empty() {
            spawn_docked_region(&mut commands, region, &entries, &regions);
        }
    }
    for (order, panel) in registry
        .iter()
        .filter(|panel| panel.region == PanelRegion::Floating)
        .enumerate()
    {
        spawn_floating_panel(&mut commands, panel, order, regions.floating);
    }
    for (order, panel) in registry
        .iter()
        .filter(|panel| panel.region == PanelRegion::Overlay)
        .enumerate()
    {
        spawn_overlay_panel(&mut commands, panel, order, regions.floating);
    }

    tasks.remove(PresentTask::PANELS);
    *done = true;
}

fn spawn_docked_region(
    commands: &mut Commands,
    region: PanelRegion,
    entries: &[&PanelEntry],
    regions: &UserInterfaceRegions,
) {
    let parent = match region {
        PanelRegion::Left => regions.left,
        PanelRegion::Bottom => regions.bottom,
        PanelRegion::Floating | PanelRegion::Overlay => unreachable!(),
    };
    let tabs = commands
        .spawn((
            Node {
                display: if entries.len() > 1 {
                    Display::Flex
                } else {
                    Display::None
                },
                width: percent(100),
                height: px(34),
                min_height: px(34),
                flex_direction: FlexDirection::Row,
                column_gap: px(4),
                padding: UiRect::all(px(4)),
                ..default()
            },
            ChildOf(parent),
            Name::new("Panel Tabs"),
            ThemeBackgroundColor(tokens::PANE_HEADER_BG),
        ))
        .id();
    let content = commands
        .spawn((
            Node {
                position_type: PositionType::Relative,
                width: percent(100),
                flex_grow: 1.0,
                min_height: px(0),
                overflow: Overflow::clip(),
                ..default()
            },
            ChildOf(parent),
            Name::new("Panel Content"),
        ))
        .id();

    for (index, panel) in entries.iter().enumerate() {
        commands.spawn((
            Button,
            Interaction::None,
            Node {
                padding: UiRect::axes(px(10), px(5)),
                ..default()
            },
            ChildOf(tabs),
            PanelTab { region, index },
            ThemeBackgroundColor(tokens::BUTTON_BG),
            children![Text::new(panel.title)],
        ));
        let host = commands
            .spawn((
                Node {
                    display: if index == 0 {
                        Display::Flex
                    } else {
                        Display::None
                    },
                    position_type: PositionType::Relative,
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                ChildOf(content),
                RegisteredPanelHost { region, index },
                Name::new(panel.title),
            ))
            .id();
        (panel.spawn)(
            commands,
            &PanelSpawnContext {
                region_parent: host,
                region,
                order: index,
            },
        );
    }
}

fn spawn_overlay_panel(commands: &mut Commands, panel: &PanelEntry, order: usize, parent: Entity) {
    let host = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            ChildOf(parent),
            RegisteredPanelHost {
                region: PanelRegion::Overlay,
                index:  order,
            },
            Name::new(panel.title),
            Pickable::IGNORE,
            GlobalZIndex(60 + order as i32),
        ))
        .id();
    (panel.spawn)(
        commands,
        &PanelSpawnContext {
            region_parent: host,
            region: PanelRegion::Overlay,
            order,
        },
    );
}

fn spawn_floating_panel(commands: &mut Commands, panel: &PanelEntry, order: usize, parent: Entity) {
    let offset = 24.0 + order as f32 * 28.0;
    let window = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(offset),
                top: px(offset),
                width: px(360),
                min_height: px(120),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            ChildOf(parent),
            FloatingPanelWindow,
            Name::new(panel.title),
            ThemeBackgroundColor(tokens::PANE_BODY_BG),
            ThemeBorderColor(tokens::PANE_HEADER_BORDER),
            GlobalZIndex(60 + order as i32),
        ))
        .id();
    commands
        .spawn((
            Node {
                width: percent(100),
                height: px(34),
                min_height: px(34),
                padding: UiRect::axes(px(10), px(6)),
                ..default()
            },
            ChildOf(window),
            FloatingPanelDragHandle(window),
            ThemeBackgroundColor(tokens::PANE_HEADER_BG),
            children![Text::new(panel.title)],
        ))
        .observe(drag_floating_panel);
    let host = commands
        .spawn((
            Node {
                position_type: PositionType::Relative,
                width: percent(100),
                flex_grow: 1.0,
                min_height: px(0),
                ..default()
            },
            ChildOf(window),
            RegisteredPanelHost {
                region: PanelRegion::Floating,
                index:  order,
            },
        ))
        .id();
    (panel.spawn)(
        commands,
        &PanelSpawnContext {
            region_parent: host,
            region: PanelRegion::Floating,
            order,
        },
    );
}

fn drag_floating_panel(
    drag: On<Pointer<Drag>>,
    handles: Query<&FloatingPanelDragHandle>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut nodes: Query<(&mut Node, &mut GlobalZIndex), With<FloatingPanelWindow>>,
    mut stack_order: Local<i32>,
) {
    let Ok(handle) = handles.get(drag.entity) else {
        return;
    };
    let (Ok(window), Ok((mut node, mut z_index))) = (windows.single(), nodes.get_mut(handle.0))
    else {
        return;
    };
    *stack_order += 1;
    z_index.0 = 60 + (*stack_order % 30);
    let left = match node.left {
        Val::Px(value) => value,
        _ => 0.0,
    };
    let top = match node.top {
        Val::Px(value) => value,
        _ => 0.0,
    };
    node.left = px((left + drag.delta.x).clamp(0.0, (window.width() - 80.0).max(0.0)));
    node.top = px((top + drag.delta.y).clamp(0.0, (window.height() - 34.0).max(0.0)));
}

pub fn switch_panel_tabs(
    tabs: Query<(&Interaction, &PanelTab), Changed<Interaction>>,
    mut hosts: Query<(&RegisteredPanelHost, &mut Node)>,
) {
    for (interaction, tab) in &tabs {
        if *interaction != Interaction::Pressed {
            continue;
        }
        for (host, mut node) in &mut hosts {
            if host.region == tab.region {
                node.display = if host.index == tab.index {
                    Display::Flex
                } else {
                    Display::None
                };
            }
        }
    }
}

pub fn clamp_floating_panels(
    windows: Query<&Window, (With<PrimaryWindow>, Changed<Window>)>,
    mut panels: Query<&mut Node, With<FloatingPanelWindow>>,
) {
    let Ok(window) = windows.single() else { return };
    for mut node in &mut panels {
        let left = match node.left {
            Val::Px(value) => value,
            _ => 0.0,
        };
        let top = match node.top {
            Val::Px(value) => value,
            _ => 0.0,
        };
        node.left = px(left.clamp(0.0, (window.width() - 80.0).max(0.0)));
        node.top = px(top.clamp(0.0, (window.height() - 34.0).max(0.0)));
    }
}
