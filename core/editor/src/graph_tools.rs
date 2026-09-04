//! Extensible graph-tool registration and session-local state.

use std::collections::{BTreeMap, BTreeSet};

use bevy::{
    feathers::{theme::UiTheme, tokens},
    prelude::*,
};
use smol_str::SmolStr;
use snd_app::{RunningState, core::WorkspaceViewedGraph};
use snd_file::{GraphNodeId, graph::GraphId};
use snd_graph::NodeGraphId;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ToolId(pub SmolStr);
impl ToolId {
    pub fn host(id: impl Into<SmolStr>) -> Self { Self(format!("sandtable:{}", id.into()).into()) }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ToolOptionValue {
    Bool(bool),
    Choice(SmolStr),
    Number(f64),
    Text(String),
}

#[derive(Debug, Clone)]
pub enum ToolOptionDescriptor {
    Checkbox {
        id:      SmolStr,
        label:   SmolStr,
        default: bool,
    },
    Select {
        id:      SmolStr,
        label:   SmolStr,
        choices: Vec<SmolStr>,
        default: SmolStr,
    },
}
impl ToolOptionDescriptor {
    pub fn id(&self) -> &SmolStr {
        match self {
            Self::Checkbox { id, .. } | Self::Select { id, .. } => id,
        }
    }

    pub fn default_value(&self) -> ToolOptionValue {
        match self {
            Self::Checkbox { default, .. } => ToolOptionValue::Bool(*default),
            Self::Select { default, .. } => ToolOptionValue::Choice(default.clone()),
        }
    }
}

#[derive(Debug, Clone)]
pub enum SupportedGraphTypes {
    Any,
    Only(BTreeSet<SmolStr>),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolScope {
    Selection,
    ViewedGraph,
}

pub struct ToolRequest {
    pub id:       ToolId,
    pub graph:    GraphId,
    pub scope:    ToolScope,
    pub selected: BTreeSet<GraphNodeId>,
    pub options:  BTreeMap<SmolStr, ToolOptionValue>,
}
pub type NativeToolHandler = fn(&mut World, &ToolRequest) -> Result<(), String>;

#[derive(Clone)]
pub struct ToolDescriptor {
    pub id:                    ToolId,
    pub label:                 SmolStr,
    pub icon:                  SmolStr,
    pub supported_graph_types: SupportedGraphTypes,
    pub options:               Vec<ToolOptionDescriptor>,
    pub default_scope:         ToolScope,
    pub handler:               NativeToolHandler,
}

#[derive(Resource, Default)]
pub struct ToolRegistry(Vec<ToolDescriptor>);
impl ToolRegistry {
    pub fn register(&mut self, descriptor: ToolDescriptor) {
        assert!(
            self.0.iter().all(|tool| tool.id != descriptor.id),
            "graph tool '{}' is already registered",
            descriptor.id.0
        );
        let mut option_ids = BTreeSet::new();
        for option in &descriptor.options {
            assert!(
                option_ids.insert(option.id().clone()),
                "duplicate option '{}' for graph tool '{}'",
                option.id(),
                descriptor.id.0
            );
            if let ToolOptionDescriptor::Select {
                choices, default, ..
            } = option
            {
                assert!(
                    !choices.is_empty() && choices.contains(default),
                    "invalid select default for graph tool '{}'",
                    descriptor.id.0
                );
            }
        }
        self.0.push(descriptor);
    }

    pub fn iter(&self) -> impl Iterator<Item = &ToolDescriptor> { self.0.iter() }

    pub fn get(&self, id: &ToolId) -> Option<&ToolDescriptor> {
        self.0.iter().find(|tool| &tool.id == id)
    }
}

pub trait RegisterToolExt {
    fn register_graph_tool(&mut self, descriptor: ToolDescriptor) -> &mut Self;
}
impl RegisterToolExt for App {
    fn register_graph_tool(&mut self, descriptor: ToolDescriptor) -> &mut Self {
        self.init_resource::<ToolRegistry>();
        self.world_mut()
            .resource_mut::<ToolRegistry>()
            .register(descriptor);
        self
    }
}

#[derive(Resource, Default)]
pub struct GraphSelection(pub BTreeMap<GraphId, BTreeSet<GraphNodeId>>);
impl GraphSelection {
    pub fn selected(&self, graph: GraphId) -> BTreeSet<GraphNodeId> {
        self.0.get(&graph).cloned().unwrap_or_default()
    }

    pub fn replace(&mut self, graph: GraphId, selected: impl IntoIterator<Item = GraphNodeId>) {
        self.0.insert(graph, selected.into_iter().collect());
    }

    pub fn toggle(&mut self, graph: GraphId, node: GraphNodeId) {
        let selected = self.0.entry(graph).or_default();
        if !selected.remove(&node) {
            selected.insert(node);
        }
    }
}

#[derive(Resource, Default)]
pub struct ToolSessionState {
    pub options: BTreeMap<ToolId, BTreeMap<SmolStr, ToolOptionValue>>,
    pub scopes:  BTreeMap<ToolId, ToolScope>,
    pub status:  BTreeMap<ToolId, String>,
}

pub struct RunGraphTool {
    pub id: ToolId,
}
impl Command for RunGraphTool {
    type Out = ();

    fn apply(self, world: &mut World) {
        if !world.resource::<State<RunningState>>().get().is_edit() {
            return;
        }
        let Some(graph) = world.resource::<WorkspaceViewedGraph>().0 else {
            return;
        };
        let Some(descriptor) = world.resource::<ToolRegistry>().get(&self.id).cloned() else {
            return;
        };
        let selected = world.resource::<GraphSelection>().selected(graph);
        let state = world.resource::<ToolSessionState>();
        let scope = state
            .scopes
            .get(&self.id)
            .copied()
            .unwrap_or(descriptor.default_scope);
        if scope == ToolScope::Selection && selected.is_empty() {
            world
                .resource_mut::<ToolSessionState>()
                .status
                .insert(self.id, "Select at least one node".into());
            return;
        }
        let options = state.options.get(&self.id).cloned().unwrap_or_else(|| {
            descriptor
                .options
                .iter()
                .map(|option| (option.id().clone(), option.default_value()))
                .collect()
        });
        let request = ToolRequest {
            id: self.id.clone(),
            graph,
            scope,
            selected,
            options,
        };
        let result = (descriptor.handler)(world, &request);
        world.resource_mut::<ToolSessionState>().status.insert(
            self.id,
            result
                .map(|_| "Complete".into())
                .unwrap_or_else(|error| error),
        );
    }
}

pub struct GraphToolsCorePlugin;
impl Plugin for GraphToolsCorePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ToolRegistry>()
            .init_resource::<GraphSelection>()
            .init_resource::<ToolSessionState>()
            .add_observer(select_card_on_click)
            .add_systems(Update, sync_selection_highlight);
    }
}

fn sync_selection_highlight(
    selection: Res<GraphSelection>,
    viewed: Option<Res<WorkspaceViewedGraph>>,
    theme: Res<UiTheme>,
    cards: Query<(Entity, &NodeGraphId, Option<&Outline>)>,
    mut commands: Commands,
) {
    if !selection.is_changed() && viewed.as_ref().is_none_or(|viewed| !viewed.is_changed()) {
        return;
    }
    let selected = viewed
        .as_ref()
        .and_then(|viewed| viewed.0)
        .map(|graph| selection.selected(graph))
        .unwrap_or_default();
    for (entity, id, outline) in &cards {
        if selected.contains(&id.0) {
            commands.entity(entity).insert(Outline::new(
                px(2),
                px(2),
                theme.color(&tokens::FOCUS_RING),
            ));
        } else if outline.is_some() {
            commands.entity(entity).remove::<Outline>();
        }
    }
}

fn select_card_on_click(
    click: On<Pointer<Click>>,
    running: Res<State<RunningState>>,
    viewed: Res<WorkspaceViewedGraph>,
    keyboard: Res<ButtonInput<KeyCode>>,
    parents: Query<&ChildOf>,
    cards: Query<&NodeGraphId>,
    mut selection: ResMut<GraphSelection>,
) {
    if !running.get().is_edit() || click.event.button != PointerButton::Primary {
        return;
    }
    let Some(graph) = viewed.0 else {
        return;
    };
    let card = std::iter::once(click.entity)
        .chain(parents.iter_ancestors(click.entity))
        .find_map(|entity| cards.get(entity).ok());
    let Some(card) = card else {
        return;
    };
    let control = keyboard.pressed(KeyCode::ControlLeft) || keyboard.pressed(KeyCode::ControlRight);
    if control {
        selection.toggle(graph, card.0);
    } else {
        selection.replace(graph, [card.0]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_op(_: &mut World, _: &ToolRequest) -> Result<(), String> { Ok(()) }
    fn descriptor(id: &str) -> ToolDescriptor {
        ToolDescriptor {
            id:                    ToolId::host(id),
            label:                 id.into(),
            icon:                  "".into(),
            supported_graph_types: SupportedGraphTypes::Any,
            options:               vec![],
            default_scope:         ToolScope::ViewedGraph,
            handler:               no_op,
        }
    }

    #[test]
    #[should_panic(expected = "already registered")]
    fn duplicate_tool_ids_are_rejected() {
        let mut registry = ToolRegistry::default();
        registry.register(descriptor("same"));
        registry.register(descriptor("same"));
    }

    #[test]
    fn selection_is_restored_per_graph() {
        let first = uuid::Uuid::new_v4();
        let second = uuid::Uuid::new_v4();
        let node = uuid::Uuid::new_v4();
        let mut selection = GraphSelection::default();
        selection.replace(first, [node]);
        assert_eq!(selection.selected(first), BTreeSet::from([node]));
        assert!(selection.selected(second).is_empty());
    }
}
