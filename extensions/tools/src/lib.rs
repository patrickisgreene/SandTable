//! Built-in graph-agnostic editor tools.

use bevy::{
    ecs::system::SystemState,
    feathers::{controls::FeathersDisclosureToggle, theme::ThemeBackgroundColor, tokens},
    prelude::*,
    ui::Checked,
    ui_widgets::ValueChange,
};
use snd_app::core::EditorCamera;
use snd_editor::{
    CanvasViewport, PanelEntry, PanelRegion, PanelSpawnContext, RegisterPanelExt, RegisterToolExt,
    RunGraphTool, SupportedGraphTypes, ToolDescriptor, ToolId, ToolOptionDescriptor,
    ToolOptionValue, ToolRequest, ToolScope, edit::persistence::GraphWriter,
    elements::NodeWorldPosition, interface::widgets::IconButton,
};
use snd_file::{
    RawValue,
    graph::{GraphEdit, GraphEditOperations},
};
use snd_graph::NodeGraphId;

const X_GAP: f32 = 48.0;
const Y_GAP: f32 = 36.0;

pub struct ToolsPlugin;
impl Plugin for ToolsPlugin {
    fn build(&self, app: &mut App) {
        app.register_graph_tool(auto_layout_descriptor())
            .register_graph_tool(collapse_descriptor())
            .register_graph_tool(frame_descriptor())
            .register_panel(PanelEntry {
                id:     "graph_tools",
                title:  "Graph Tools",
                region: PanelRegion::Overlay,
                spawn:  spawn_panel,
            })
            .add_observer(run_tool_button);
    }
}

fn auto_layout_descriptor() -> ToolDescriptor {
    ToolDescriptor {
        id:                    ToolId::host("auto_layout"),
        label:                 "Auto Layout".into(),
        icon:                  "\u{f1049}".into(),
        supported_graph_types: SupportedGraphTypes::Any,
        options:               vec![ToolOptionDescriptor::Select {
            id:      "algorithm".into(),
            label:   "Algorithm".into(),
            choices: vec!["grid".into(), "layered".into()],
            default: "layered".into(),
        }],
        default_scope:         ToolScope::ViewedGraph,
        handler:               auto_layout,
    }
}
fn collapse_descriptor() -> ToolDescriptor {
    ToolDescriptor {
        id:                    ToolId::host("collapse"),
        label:                 "Collapse / Expand".into(),
        icon:                  "\u{f422}".into(),
        supported_graph_types: SupportedGraphTypes::Any,
        options:               vec![ToolOptionDescriptor::Select {
            id:      "action".into(),
            label:   "Action".into(),
            choices: vec!["collapse".into(), "expand".into(), "toggle".into()],
            default: "toggle".into(),
        }],
        default_scope:         ToolScope::ViewedGraph,
        handler:               collapse_expand,
    }
}
fn frame_descriptor() -> ToolDescriptor {
    ToolDescriptor {
        id:                    ToolId::host("frame_view"),
        label:                 "Frame View".into(),
        icon:                  "\u{f065}".into(),
        supported_graph_types: SupportedGraphTypes::Any,
        options:               vec![],
        default_scope:         ToolScope::ViewedGraph,
        handler:               frame_view,
    }
}

fn targets(request: &ToolRequest, id: uuid::Uuid) -> bool {
    request.scope == ToolScope::ViewedGraph || request.selected.contains(&id)
}

fn auto_layout(world: &mut World, request: &ToolRequest) -> Result<(), String> {
    let mut query = world.query::<(&NodeGraphId, &mut NodeWorldPosition, &ComputedNode)>();
    let mut cards: Vec<_> = query
        .iter_mut(world)
        .filter(|(id, ..)| targets(request, id.0))
        .map(|(id, position, node)| (id.0, position.0, node.size() * node.inverse_scale_factor()))
        .collect();
    if cards.is_empty() {
        return Err("No eligible nodes".into());
    }
    cards.sort_by(|a, b| {
        a.1.y
            .total_cmp(&b.1.y)
            .then(a.1.x.total_cmp(&b.1.x))
            .then(a.0.cmp(&b.0))
    });
    let anchor = cards
        .iter()
        .fold(Vec2::splat(f32::INFINITY), |acc, card| acc.min(card.1));
    let columns = (cards.len() as f32).sqrt().ceil() as usize;
    let cell = cards.iter().fold(Vec2::ZERO, |acc, card| acc.max(card.2)) + Vec2::new(X_GAP, Y_GAP);
    let positions: Vec<_> = cards
        .iter()
        .enumerate()
        .map(|(index, card)| {
            (
                card.0,
                anchor
                    + Vec2::new(
                        (index % columns) as f32 * cell.x,
                        (index / columns) as f32 * cell.y,
                    ),
            )
        })
        .collect();
    for (id, mut position, _) in query.iter_mut(world) {
        if let Some((_, next)) = positions.iter().find(|(target, _)| *target == id.0) {
            position.0 = *next;
        }
    }
    let mut ops = GraphEditOperations::new();
    for (id, position) in positions {
        ops.push(GraphEdit::UpdateNodeMeta(
            id,
            "x".into(),
            RawValue::from_f32(position.x),
        ));
        ops.push(GraphEdit::UpdateNodeMeta(
            id,
            "y".into(),
            RawValue::from_f32(position.y),
        ));
    }
    let mut writer = SystemState::<GraphWriter>::new(world);
    {
        let Ok(mut graph_writer) = writer.get_mut(world) else {
            return Err("workspace graph writer is unavailable".into());
        };
        graph_writer.revise(ops);
    }
    writer.apply(world);
    Ok(())
}

fn collapse_expand(world: &mut World, request: &ToolRequest) -> Result<(), String> {
    let action = match request.options.get("action") {
        Some(ToolOptionValue::Choice(value)) => value.as_str(),
        _ => "toggle",
    };
    let mut card_query = world.query::<(Entity, &NodeGraphId)>();
    let cards: Vec<_> = card_query
        .iter(world)
        .filter(|(_, id)| targets(request, id.0))
        .map(|(entity, _)| entity)
        .collect();
    let mut toggle_query =
        world.query_filtered::<(Entity, Has<Checked>), With<FeathersDisclosureToggle>>();
    let toggles: Vec<_> = toggle_query.iter(world).collect();
    let mut found = Vec::new();
    for (toggle, expanded) in toggles {
        let mut current = Some(toggle);
        let mut owned = false;
        while let Some(entity) = current {
            if cards.contains(&entity) {
                owned = true;
                break;
            }
            current = world.get::<ChildOf>(entity).map(ChildOf::parent);
        }
        if owned {
            found.push((toggle, expanded));
        }
    }
    if found.is_empty() {
        return Err("No collapsible nodes".into());
    }
    let expand = match action {
        "collapse" => false,
        "expand" => true,
        _ => found.iter().all(|(_, expanded)| !*expanded),
    };
    for (toggle, _) in found {
        world.trigger(ValueChange {
            source:   toggle,
            value:    expand,
            is_final: true,
        });
    }
    Ok(())
}

fn frame_view(world: &mut World, request: &ToolRequest) -> Result<(), String> {
    let mut query = world.query::<(&NodeGraphId, &NodeWorldPosition, &ComputedNode)>();
    let cards: Vec<_> = query
        .iter(world)
        .filter(|(id, ..)| targets(request, id.0))
        .map(|(_, pos, node)| (pos.0, node.size() * node.inverse_scale_factor()))
        .collect();
    if cards.is_empty() {
        return Err("No nodes to frame".into());
    }
    let min = cards
        .iter()
        .fold(Vec2::splat(f32::INFINITY), |acc, (pos, _)| acc.min(*pos));
    let max = cards
        .iter()
        .fold(Vec2::splat(f32::NEG_INFINITY), |acc, (pos, size)| {
            acc.max(*pos + *size)
        });
    let viewport = world.resource::<CanvasViewport>().size.max(Vec2::ONE);
    let padding = Vec2::new((viewport.x * 0.1).max(32.0), (viewport.y * 0.1).max(32.0));
    let available = (viewport - padding * 2.0).max(Vec2::ONE);
    let scale = ((max - min).x / available.x)
        .max((max - min).y / available.y)
        .clamp(0.05, 20.0);
    let mut camera =
        world.query_filtered::<(&mut Transform, &mut Projection), With<EditorCamera>>();
    let Ok((mut transform, mut projection)) = camera.single_mut(world) else {
        return Err("Editor camera unavailable".into());
    };
    transform.translation = ((min + max) * 0.5).extend(transform.translation.z);
    if let Projection::Orthographic(orthographic) = &mut *projection {
        orthographic.scale = scale;
    }
    Ok(())
}

#[derive(Component)]
struct ToolButton(ToolId);
fn spawn_panel(commands: &mut Commands, context: &PanelSpawnContext) {
    let root = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(16),
                top: percent(50),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(6)),
                row_gap: px(6),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            ThemeBackgroundColor(tokens::PANE_HEADER_BG),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.15)),
            BoxShadow(vec![ShadowStyle {
                color:         Color::BLACK.with_alpha(0.5),
                x_offset:      px(0),
                y_offset:      px(6),
                spread_radius: px(-4),
                blur_radius:   px(16),
            }]),
            Pickable::IGNORE,
            Name::new("Graph Tools"),
        ))
        .id();
    for (label, icon, id) in [
        ("Auto Layout", "\u{f1049}", "auto_layout"),
        ("Collapse / Expand", "\u{f422}", "collapse"),
        ("Frame View", "\u{f065}", "frame_view"),
    ] {
        commands
            .spawn_scene(bsn! {
                @IconButton {
                    @icon: {icon},
                    @font_size: FontSize::Px(24.0)
                }
            })
            .insert((
                ChildOf(root),
                ToolButton(ToolId::host(id)),
                Name::new(label),
            ));
    }
    commands.entity(context.region_parent).add_child(root);
}
fn run_tool_button(click: On<Pointer<Click>>, buttons: Query<&ToolButton>, mut commands: Commands) {
    if let Ok(button) = buttons.get(click.entity) {
        commands.queue(RunGraphTool {
            id: button.0.clone(),
        });
    }
}
