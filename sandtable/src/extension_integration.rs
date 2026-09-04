//! Runtime bridge from loadable extension manifests into the graph, execution, and panel
//! registries. Manifest data is cloned at startup; extension reload is intentionally not v1.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_editor::{PanelEntry, PanelRegion, PanelSpawnContext, RegisterPanelExt};
use snd_exec::{GraphExecutionKind, GraphExecutionRegistry};
use snd_extension::{
    ConversionKind, ExtensionRegistry, GraphExecutionManifest, GraphTypeManifest, PanelManifest,
    PanelRegionManifest, PortDirectionManifest,
};
use snd_graph::{
    ConversionResult, DynamicNodeRegistry, DynamicTypeConstraint, ErasedPortType, ExtensionId,
    ExtensionNode, ExtensionPortDirection, ExtensionPortSpec, GraphTypeRegistry,
};

#[derive(Resource, Default, Clone)]
pub struct DeclarativePanelRegistry(HashMap<SmolStr, DeclarativePanelRegistration>);

impl DeclarativePanelRegistry {
    pub fn get(&self, id: &str) -> Option<&DeclarativePanelRegistration> { self.0.get(id) }
}

#[derive(Clone)]
pub struct DeclarativePanelRegistration {
    pub extension_id: SmolStr,
    pub graph_type:   SmolStr,
    pub panel:        PanelManifest,
}

#[derive(Component, Debug, Clone, Copy)]
pub struct PendingDeclarativePanel {
    pub region: PanelRegion,
    pub order:  usize,
}

fn spawn_declarative_panel(commands: &mut Commands, context: &PanelSpawnContext) {
    commands
        .entity(context.region_parent)
        .insert(PendingDeclarativePanel {
            region: context.region,
            order:  context.order,
        });
}

pub struct ExtensionIntegrationPlugin;

impl Plugin for ExtensionIntegrationPlugin {
    fn build(&self, app: &mut App) {
        let registrations = app
            .world()
            .get_resource::<ExtensionRegistry>()
            .map(|registry| {
                registry
                    .iter()
                    .filter_map(|(extension_id, extension)| {
                        extension
                            .manifest
                            .graph_type
                            .clone()
                            .map(|graph| (extension_id.into(), graph))
                    })
                    .collect::<Vec<(SmolStr, GraphTypeManifest)>>()
            })
            .unwrap_or_default();

        app.init_resource::<DeclarativePanelRegistry>();
        let mut graph_type_ids = HashSet::new();
        for (extension_id, graph) in registrations {
            let collides_with_registered = app
                .world()
                .resource::<GraphTypeRegistry>()
                .contains(&graph.id);
            if collides_with_registered || !graph_type_ids.insert(graph.id.clone()) {
                error!(
                    "extension '{}' declares duplicate Graph Type id '{}'",
                    extension_id, graph.id
                );
                continue;
            }
            let missing_value_types = {
                let registry = app.world().resource::<AppTypeRegistry>().read();
                graph
                    .types
                    .iter()
                    .filter(|ty| registry.get_with_type_path(&ty.value).is_none())
                    .map(|ty| ty.value.clone())
                    .collect::<Vec<_>>()
            };
            if !missing_value_types.is_empty() {
                error!(
                    "extension '{}' Graph Type '{}' references unregistered host value types: {}",
                    extension_id,
                    graph.id,
                    missing_value_types
                        .iter()
                        .map(SmolStr::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                continue;
            }
            register_graph_type(app, &extension_id, &graph);
            register_nodes(app, &extension_id, &graph);
            register_execution(app, &graph);
            if let Some(panel) = graph.panel.clone() {
                register_panel(app, extension_id.clone(), graph.id.clone(), panel);
            }
        }
    }
}

fn register_graph_type(app: &mut App, _extension_id: &str, graph: &GraphTypeManifest) {
    let types = graph
        .types
        .iter()
        .map(|ty| (ty.name.clone(), (ty.literal, ty.value.clone())))
        .collect::<HashMap<_, _>>();
    let categories = graph
        .categories
        .iter()
        .map(|category| {
            (
                category.name.clone(),
                category.members.iter().cloned().collect::<HashSet<_>>(),
            )
        })
        .collect::<HashMap<_, _>>();
    let conversions = graph
        .conversions
        .iter()
        .map(|conversion| {
            (
                (conversion.from.clone(), conversion.to.clone()),
                match conversion.result {
                    ConversionKind::Cast => ConversionResult::Cast,
                    ConversionKind::Risky => ConversionResult::Risky,
                    ConversionKind::WithNode => ConversionResult::WithNode,
                },
            )
        })
        .collect::<HashMap<_, _>>();
    let graph_id = graph.id.clone();
    app.world_mut()
        .resource_mut::<GraphTypeRegistry>()
        .register_dynamic(graph.id.clone(), move |a, b| {
            if a.is_array() != b.is_array() {
                return None;
            }
            let candidates = |port: &ErasedPortType| -> Result<Vec<SmolStr>, ()> {
                let out = match port.dynamic_constraint().ok_or(())? {
                    DynamicTypeConstraint::Any => Some(types.keys().cloned().collect()),
                    DynamicTypeConstraint::Exact(ty) => Some(vec![ty.clone()]),
                    DynamicTypeConstraint::AnyOf(values) => Some(values.clone()),
                    DynamicTypeConstraint::Category(category) => categories
                        .get(category.as_str())
                        .map(|members| members.iter().cloned().collect()),
                };
                Ok(out.unwrap_or_default())
            };
            if a.graph_type() != graph_id || b.graph_type() != graph_id {
                return None;
            }
            candidates(a)
                .into_iter()
                .flatten()
                .flat_map(|from| {
                    candidates(b).into_iter().flatten().filter_map({
                        let conversions = &conversions;
                        move |to| {
                            if from == to {
                                Some(ConversionResult::None)
                            } else {
                                conversions.get(&(from.clone(), to)).copied()
                            }
                        }
                    })
                })
                .min()
        });
}

fn register_nodes(app: &mut App, extension_id: &str, graph: &GraphTypeManifest) {
    let types = graph
        .types
        .iter()
        .enumerate()
        .map(|(index, ty)| {
            let hue = ((index * 67) % 360) as f32;
            (
                ty.name.clone(),
                (ty.literal, Color::hsl(hue, 0.55, 0.58), ty.value.clone()),
            )
        })
        .collect::<HashMap<_, _>>();
    let extension_id = ExtensionId::new(extension_id).expect("validated extension id");
    let mut registry = app.world_mut().resource_mut::<DynamicNodeRegistry>();
    for node in &graph.node_types {
        registry.register(ExtensionNode {
            extension_id:     extension_id.clone(),
            node_type:        node.id.clone(),
            graph_type:       graph.id.clone(),
            display_label:    node.label.clone(),
            display_category: node.category.clone(),
            ports:            node
                .ports
                .iter()
                .map(|port| {
                    let (literal, color, value_type) = types.get(&port.ty).cloned().unwrap_or((
                        false,
                        Color::srgb(0.4, 0.45, 0.55),
                        SmolStr::new(""),
                    ));
                    ExtensionPortSpec {
                        name: port.name.clone(),
                        ty: port.ty.clone(),
                        direction: match port.direction {
                            PortDirectionManifest::Input => ExtensionPortDirection::Input,
                            PortDirectionManifest::Output => ExtensionPortDirection::Output,
                        },
                        array: port.array,
                        color,
                        literal,
                        value_type: ui_type_name(&value_type).into(),
                    }
                })
                .collect(),
            properties:       Default::default(),
        });
    }
}

fn ui_type_name(value_type: &str) -> &str {
    match value_type.rsplit("::").next().unwrap_or(value_type) {
        "u32" => "U32",
        "u64" => "U64",
        "i32" => "I32",
        "i64" => "I64",
        "f32" => "F32",
        "f64" => "F64",
        "String" | "string" => "String",
        "bool" | "Bool" => "Bool",
        "Path" | "PathBuf" => "Path",
        other => other,
    }
}

fn register_execution(app: &mut App, graph: &GraphTypeManifest) {
    let kind = match graph.execution {
        GraphExecutionManifest::Compile => GraphExecutionKind::Compile,
        GraphExecutionManifest::Execute => GraphExecutionKind::Execute,
    };
    app.world_mut()
        .resource_mut::<GraphExecutionRegistry>()
        .register(graph.id.clone(), kind);
}

fn register_panel(app: &mut App, extension_id: SmolStr, graph_type: SmolStr, panel: PanelManifest) {
    let id: &'static str =
        Box::leak(format!("extension:{extension_id}:{}", graph_type).into_boxed_str());
    let title: &'static str = Box::leak(panel.title.to_string().into_boxed_str());
    let region = match panel.region {
        PanelRegionManifest::Left => PanelRegion::Left,
        PanelRegionManifest::Bottom => PanelRegion::Bottom,
        PanelRegionManifest::Floating => PanelRegion::Floating,
    };
    app.world_mut()
        .resource_mut::<DeclarativePanelRegistry>()
        .0
        .insert(
            id.into(),
            DeclarativePanelRegistration {
                extension_id,
                graph_type,
                panel,
            },
        );
    app.register_panel(PanelEntry {
        id,
        title,
        region,
        spawn: spawn_declarative_panel,
    });
}
