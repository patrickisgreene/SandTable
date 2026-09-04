//! Interpreter for the deliberately small, host-owned extension panel vocabulary.

use std::collections::BTreeMap;

use bevy::{
    feathers::controls::{FeathersTextInput, FeathersTextInputContainer},
    input_focus::InputFocus,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures_lite::future},
    text::EditableText,
};
use smol_str::SmolStr;
use snd_app::core::{WorkspaceHandle, WorkspaceViewedGraph};
use snd_editor::PanelRegistry;
use snd_exec::ExecutionState;
use snd_extension::{
    ExtensionRegistry, PanelEvent, PanelEventOutput, PanelEventRequest, PanelItem, PanelLayout,
    PanelWidget,
};
use snd_file::{RawValue, SndContents, graph::graph_type};

use crate::{
    extension_integration::{DeclarativePanelRegistry, PendingDeclarativePanel},
    load::present::systems::{FloatingPanelWindow, PanelTab, RegisteredPanelHost},
};

#[derive(Component)]
struct DeclarativePanelRoot {
    extension_id: SmolStr,
    graph_type:   SmolStr,
    form:         BTreeMap<SmolStr, RawValue>,
    bindings:     BTreeMap<SmolStr, RawValue>,
    error:        Option<String>,
}

#[derive(Component, Default, Clone)]
struct PanelField {
    id:          SmolStr,
    number:      bool,
    was_focused: bool,
}

#[derive(Component)]
struct PanelButton(SmolStr);

#[derive(Component)]
struct PanelBinding(SmolStr);

#[derive(Component)]
struct PanelErrorText;

#[derive(Component)]
struct PanelInvocation(Task<Result<PanelEventOutput, snd_extension::BackendError>>);

pub struct ExtensionUiPlugin;

impl Plugin for ExtensionUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                materialize_panels,
                sync_panel_visibility,
                sync_fields,
                invoke_buttons,
                poll_invocations,
                sync_binding_text,
                sync_texture_previews,
                sync_error_text,
            )
                .chain(),
        );
    }
}

fn materialize_panels(
    mut commands: Commands,
    pending: Query<(Entity, &PendingDeclarativePanel), Added<PendingDeclarativePanel>>,
    panels: Res<PanelRegistry>,
    declarations: Res<DeclarativePanelRegistry>,
) {
    for (host, pending) in &pending {
        let Some(entry) = panels
            .iter()
            .filter(|entry| entry.region == pending.region)
            .nth(pending.order)
        else {
            continue;
        };
        let Some(registration) = declarations.get(entry.id) else {
            continue;
        };
        let root = commands
            .spawn((
                Node {
                    width: percent(100),
                    height: percent(100),
                    padding: UiRect::all(px(10)),
                    overflow: Overflow::clip_y(),
                    ..default()
                },
                ChildOf(host),
                DeclarativePanelRoot {
                    extension_id: registration.extension_id.clone(),
                    graph_type:   registration.graph_type.clone(),
                    form:         initial_form(&registration.panel.layout),
                    bindings:     default(),
                    error:        None,
                },
                Name::new(registration.panel.title.to_string()),
            ))
            .id();
        spawn_layout(&mut commands, root, &registration.panel.layout);
        commands.spawn((
            Text::new(""),
            TextColor(Color::srgb(0.9, 0.25, 0.25)),
            ChildOf(root),
            PanelErrorText,
        ));
    }
}

fn initial_form(layout: &PanelLayout) -> BTreeMap<SmolStr, RawValue> {
    let mut form = BTreeMap::new();
    visit_widgets(layout, &mut |widget| match widget {
        PanelWidget::TextField { id, value, .. } => {
            form.insert(id.clone(), RawValue::from_string(value.to_string()));
        },
        PanelWidget::NumberField { id, value, .. } => {
            form.insert(id.clone(), RawValue::from_f64(*value));
        },
        _ => {},
    });
    form
}

fn visit_widgets(layout: &PanelLayout, visit: &mut impl FnMut(&PanelWidget)) {
    let items = match layout {
        PanelLayout::Row(items) | PanelLayout::Column(items) => items,
    };
    for item in items {
        match item {
            PanelItem::Layout(layout) => visit_widgets(layout, visit),
            PanelItem::Widget(widget) => visit(widget),
        }
    }
}

fn spawn_layout(commands: &mut Commands, parent: Entity, layout: &PanelLayout) {
    let (direction, items) = match layout {
        PanelLayout::Row(items) => (FlexDirection::Row, items),
        PanelLayout::Column(items) => (FlexDirection::Column, items),
    };
    let container = commands
        .spawn((
            Node {
                width: percent(100),
                flex_direction: direction,
                flex_wrap: FlexWrap::Wrap,
                row_gap: px(8),
                column_gap: px(8),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    for item in items {
        match item {
            PanelItem::Layout(layout) => spawn_layout(commands, container, layout),
            PanelItem::Widget(widget) => spawn_widget(commands, container, widget),
        }
    }
}

fn spawn_widget(commands: &mut Commands, parent: Entity, widget: &PanelWidget) {
    match widget {
        PanelWidget::Label { text, bind, .. } => {
            let mut entity = commands.spawn((Text::new(text.to_string()), ChildOf(parent)));
            if let Some(bind) = bind {
                entity.insert(PanelBinding(bind.clone()));
            }
        },
        PanelWidget::TexturePreview { bind, .. } => {
            commands.spawn((
                ImageNode::default(),
                Node {
                    width: percent(100),
                    min_height: px(120),
                    ..default()
                },
                ChildOf(parent),
                PanelBinding(bind.clone()),
            ));
        },
        PanelWidget::StatusIndicator { bind, .. } => {
            commands.spawn((
                Text::new("Idle"),
                ChildOf(parent),
                PanelBinding(bind.clone()),
            ));
        },
        PanelWidget::Button { id, text } => {
            commands.spawn((
                Button,
                Interaction::None,
                Node {
                    padding: UiRect::axes(px(10), px(6)),
                    ..default()
                },
                ChildOf(parent),
                PanelButton(id.clone()),
                children![Text::new(text.to_string())],
            ));
        },
        PanelWidget::TextField { id, label, value } => {
            let mut entity = commands.spawn_scene(text_field_scene(
                id.clone(),
                label.to_string(),
                value.to_string(),
                false,
            ));
            entity.insert(ChildOf(parent));
        },
        PanelWidget::NumberField { id, label, value } => {
            let mut entity = commands.spawn_scene(text_field_scene(
                id.clone(),
                label.to_string(),
                value.to_string(),
                true,
            ));
            entity.insert(ChildOf(parent));
        },
    }
}

fn text_field_scene(id: SmolStr, label: String, value: String, number: bool) -> impl Scene {
    bsn! {
        Node { flex_direction: FlexDirection::Column, row_gap: px(3) }
        Children [
            Text(label),
            (
                @FeathersTextInputContainer
                Node { width: px(160) }
                Children [
                    (
                        @FeathersTextInput
                        EditableText::new(value)
                        PanelField { id, number, was_focused: false }
                    )
                ]
            )
        ]
    }
}

fn sync_panel_visibility(
    workspace: Option<Res<WorkspaceHandle>>,
    viewed: Option<Res<WorkspaceViewedGraph>>,
    assets: Res<Assets<SndContents>>,
    panel_registry: Res<PanelRegistry>,
    declarations: Res<DeclarativePanelRegistry>,
    parents: Query<&ChildOf>,
    mut panels: Query<
        (Entity, &PendingDeclarativePanel, &mut Node),
        (
            With<RegisteredPanelHost>,
            Without<PanelTab>,
            Without<FloatingPanelWindow>,
        ),
    >,
    mut tabs: Query<
        (&PanelTab, &mut Node),
        (Without<RegisteredPanelHost>, Without<FloatingPanelWindow>),
    >,
    mut windows: Query<
        &mut Node,
        (
            With<FloatingPanelWindow>,
            Without<RegisteredPanelHost>,
            Without<PanelTab>,
        ),
    >,
) {
    let viewed_type = workspace
        .as_deref()
        .and_then(|handle| assets.get(&handle.0))
        .zip(viewed.as_deref().and_then(|viewed| viewed.0))
        .map(|(workspace, graph)| graph_type(&workspace.graph, graph));
    for (entity, host, mut node) in &mut panels {
        let visible = panel_registry
            .iter()
            .filter(|entry| entry.region == host.region)
            .nth(host.order)
            .and_then(|entry| declarations.get(entry.id))
            .is_some_and(|panel| viewed_type == Some(panel.graph_type.as_str()));
        node.display = if visible {
            Display::Flex
        } else {
            Display::None
        };
        for (tab, mut tab_node) in &mut tabs {
            if tab.region == host.region && tab.index == host.order {
                tab_node.display = if visible {
                    Display::Flex
                } else {
                    Display::None
                };
            }
        }
        if host.region == snd_editor::PanelRegion::Floating
            && let Some(window) = parents
                .iter_ancestors(entity)
                .find(|entity| windows.contains(*entity))
            && let Ok(mut window_node) = windows.get_mut(window)
        {
            window_node.display = if visible {
                Display::Flex
            } else {
                Display::None
            };
        }
    }
}

fn sync_fields(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    focus: Res<InputFocus>,
    mut fields: Query<(Entity, &EditableText, &mut PanelField)>,
    parents: Query<&ChildOf>,
    mut roots: Query<(Entity, &mut DeclarativePanelRoot), Without<PanelInvocation>>,
    registry: Res<ExtensionRegistry>,
    viewed: Option<Res<WorkspaceViewedGraph>>,
) {
    for (entity, text, mut field) in &mut fields {
        let focused = focus.get() == Some(entity);
        let commit =
            (field.was_focused && !focused) || (focused && keyboard.just_pressed(KeyCode::Enter));
        field.was_focused = focused;
        if !commit {
            continue;
        }
        let Some(root) = parents
            .iter_ancestors(entity)
            .find(|entity| roots.contains(*entity))
        else {
            continue;
        };
        let Ok((root_entity, mut panel)) = roots.get_mut(root) else {
            continue;
        };
        let text = text.value().into_iter().collect::<String>();
        let value = if field.number {
            match text.parse::<f64>() {
                Ok(value) => RawValue::from_f64(value),
                Err(_) => {
                    panel.error = Some(format!("'{}' is not a number", field.id));
                    continue;
                },
            }
        } else {
            RawValue::from_string(text)
        };
        panel.form.insert(field.id.clone(), value.clone());
        start_invocation(
            &mut commands,
            root_entity,
            &panel,
            PanelEvent::Commit { value },
            field.id.clone(),
            &registry,
            viewed.as_deref().and_then(|viewed| viewed.0),
        );
    }
}

fn invoke_buttons(
    mut commands: Commands,
    buttons: Query<(Entity, &Interaction, &PanelButton), Changed<Interaction>>,
    parents: Query<&ChildOf>,
    roots: Query<(Entity, &DeclarativePanelRoot), Without<PanelInvocation>>,
    registry: Res<ExtensionRegistry>,
    viewed: Option<Res<WorkspaceViewedGraph>>,
) {
    for (entity, interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let Some(root) = parents
            .iter_ancestors(entity)
            .find(|entity| roots.contains(*entity))
        else {
            continue;
        };
        let Ok((root, panel)) = roots.get(root) else {
            continue;
        };
        start_invocation(
            &mut commands,
            root,
            panel,
            PanelEvent::Click,
            button.0.clone(),
            &registry,
            viewed.as_deref().and_then(|viewed| viewed.0),
        );
    }
}

fn start_invocation(
    commands: &mut Commands,
    root: Entity,
    panel: &DeclarativePanelRoot,
    event: PanelEvent,
    widget_id: SmolStr,
    registry: &ExtensionRegistry,
    graph_id: Option<snd_file::graph::GraphId>,
) {
    let Some(graph_id) = graph_id else { return };
    let request = PanelEventRequest {
        panel_event: event,
        extension_id: snd_graph::ExtensionId::new(panel.extension_id.clone())
            .expect("validated extension id"),
        graph_type: panel.graph_type.clone(),
        graph_id,
        widget_id,
        form: panel.form.clone(),
    };
    let registry = registry.clone();
    let task = AsyncComputeTaskPool::get().spawn(async move { registry.invoke_panel(&request) });
    commands.entity(root).insert(PanelInvocation(task));
}

fn poll_invocations(
    mut commands: Commands,
    mut panels: Query<(Entity, &mut DeclarativePanelRoot, &mut PanelInvocation)>,
) {
    for (entity, mut panel, mut invocation) in &mut panels {
        let Some(result) = future::block_on(future::poll_once(&mut invocation.0)) else {
            continue;
        };
        match result {
            Ok(output) => {
                panel.bindings.extend(output.bindings);
                panel.error = None;
            },
            Err(error) => panel.error = Some(error.to_string()),
        }
        commands.entity(entity).remove::<PanelInvocation>();
    }
}

fn sync_binding_text(
    roots: Query<&DeclarativePanelRoot>,
    parents: Query<&ChildOf>,
    mut texts: Query<(Entity, &PanelBinding, &mut Text)>,
    execution: Option<Res<ExecutionState>>,
) {
    for (entity, binding, mut text) in &mut texts {
        let Some(root) = parents
            .iter_ancestors(entity)
            .find(|entity| roots.contains(*entity))
        else {
            continue;
        };
        let Ok(panel) = roots.get(root) else { continue };
        if binding.0 == "status.compile_result" {
            let value = execution
                .as_deref()
                .map(|state| {
                    if state.running {
                        "Running".to_string()
                    } else if state.error_count > 0 {
                        format!("Failed ({} errors)", state.error_count)
                    } else if state.last_duration.is_some() {
                        "Ready".to_string()
                    } else {
                        "Idle".to_string()
                    }
                })
                .unwrap_or_else(|| "Unavailable".into());
            **text = value;
            continue;
        }
        let key = binding
            .0
            .rsplit_once('.')
            .map_or(binding.0.as_str(), |(_, key)| key);
        let Some(value) = panel.bindings.get(key) else {
            continue;
        };
        **text = value
            .as_str()
            .map(ToOwned::to_owned)
            .or_else(|| value.as_f64().map(|value| value.to_string()))
            .or_else(|| value.as_bool().map(|value| value.to_string()))
            .unwrap_or_else(|| format!("{} value available", value.type_path));
    }
}

fn sync_error_text(
    roots: Query<&DeclarativePanelRoot>,
    parents: Query<&ChildOf>,
    mut errors: Query<(Entity, &mut Text), With<PanelErrorText>>,
) {
    for (entity, mut text) in &mut errors {
        let Some(root) = parents
            .iter_ancestors(entity)
            .find(|entity| roots.contains(*entity))
        else {
            continue;
        };
        if let Ok(panel) = roots.get(root) {
            **text = panel.error.clone().unwrap_or_default();
        }
    }
}

fn sync_texture_previews(
    roots: Query<&DeclarativePanelRoot>,
    parents: Query<&ChildOf>,
    asset_server: Res<AssetServer>,
    mut previews: Query<(Entity, &PanelBinding, &mut ImageNode)>,
) {
    for (entity, binding, mut image) in &mut previews {
        let Some(root) = parents
            .iter_ancestors(entity)
            .find(|entity| roots.contains(*entity))
        else {
            continue;
        };
        let Ok(panel) = roots.get(root) else {
            continue;
        };
        let key = binding
            .0
            .rsplit_once('.')
            .map_or(binding.0.as_str(), |(_, key)| key);
        if let Some(path) = panel.bindings.get(key).and_then(RawValue::as_path) {
            image.image = asset_server.load(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_layout_collects_initial_form_values() {
        let layout = PanelLayout::Column(vec![PanelItem::Layout(PanelLayout::Row(vec![
            PanelItem::Widget(PanelWidget::TextField {
                id:    "name".into(),
                label: "Name".into(),
                value: "main".into(),
            }),
            PanelItem::Widget(PanelWidget::NumberField {
                id:    "scale".into(),
                label: "Scale".into(),
                value: 2.5,
            }),
        ]))]);
        let form = initial_form(&layout);
        assert_eq!(form.get("name").and_then(RawValue::as_str), Some("main"));
        assert_eq!(form.get("scale").and_then(RawValue::as_f64), Some(2.5));
    }
}
