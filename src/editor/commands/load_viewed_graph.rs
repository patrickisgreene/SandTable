use std::collections::{BTreeMap, HashMap};

use bevy::{
    ecs::{hierarchy::Children, system::SystemState},
    prelude::*,
};
use smol_str::SmolStr;
use sndfile::{GraphNodeId, SndConnection, SndContents, SndData};

use crate::{
    core::{EditorCamera, WorkspaceHandle, WorkspaceViewedGraph},
    editor::links::{Link, LinkCurve, Links},
    node::{NodeRegistry, PortAnchor, PortDirection},
    widgets::{NodeProperties, node_card},
};

/// Populates the canvas from the currently *viewed* graph's stored CRDT state -- the load-path
/// counterpart to `AddNode`/`DuplicateNode` writing to it. Queued once at startup (from
/// `load::present::systems::spawn_active_graph`) and again whenever the user enters or exits a
/// subgraph (`EnterSubgraph`/`ExitToRoot`). A `Command` (direct `&mut World` access) rather than a
/// plain system: building each link needs to query the `PortAnchor`s a just-spawned card's scene
/// produced, and `Commands::spawn_scene`'s spawn is deferred until the next sync point, so a
/// regular system couldn't see them in the same pass.
pub struct LoadViewedGraph;

/// Reads a `String`/`Float` out of a node's `node_meta` bag by key, tolerating a missing or
/// mismatched entry (warns and falls back) rather than panicking -- this is user-authored data
/// accumulated across sessions, not a value this app just wrote itself.
fn meta_string(meta: Option<&BTreeMap<SmolStr, SndData>>, key: &str) -> Option<String> {
    match meta.and_then(|meta| meta.get(key)) {
        Some(SndData::String(s)) => Some(s.clone()),
        Some(_) => {
            warn!("LoadViewedGraph: node_meta[{key:?}] isn't a string, ignoring");
            None
        },
        None => None,
    }
}

fn meta_float(meta: Option<&BTreeMap<SmolStr, SndData>>, key: &str) -> f32 {
    match meta.and_then(|meta| meta.get(key)) {
        Some(SndData::Float(f)) => *f,
        Some(_) => {
            warn!("LoadViewedGraph: node_meta[{key:?}] isn't a float, defaulting to 0.0");
            0.0
        },
        None => 0.0,
    }
}

/// Depth-first search under `root` (`root` included) for a [`PortAnchor`] with the given `name`/
/// `direction` -- a node's own [`crate::node::Ports`] is keyed by name, so at most one match is
/// possible per node. Plain `&World` traversal rather than a `Query`, matching the rest of this
/// command's direct-`World` style.
fn find_port(world: &World, root: Entity, name: &str, direction: PortDirection) -> Option<Entity> {
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Some(anchor) = world.get::<PortAnchor>(entity)
            && anchor.direction == direction
            && anchor.name.as_str() == name
        {
            return Some(entity);
        }
        if let Some(children) = world.get::<Children>(entity) {
            stack.extend(children.iter());
        }
    }
    None
}

impl Command for LoadViewedGraph {
    type Out = ();

    fn apply(self, world: &mut World) -> Self::Out {
        let Some(graph_id) = world.resource::<WorkspaceViewedGraph>().0 else {
            warn!("LoadViewedGraph: no viewed graph, nothing to load");
            return;
        };
        let handle = world.resource::<WorkspaceHandle>().0.clone();
        let Some(file) = world.resource::<Assets<SndContents>>().get(&handle) else {
            warn!("LoadViewedGraph: workspace asset not loaded");
            return;
        };
        let state = match file.graph.current_revision_state(graph_id) {
            Ok(state) => state,
            Err(errors) => {
                warn!("LoadViewedGraph: failed to read viewed graph's state: {errors:?}");
                return;
            },
        };

        // Resolve every stored node's `NodeSpec` up front, in one scoped `NodeRegistry` borrow,
        // before spawning anything -- `get_descriptor` only needs read access to `AppTypeRegistry`,
        // so this doesn't conflict with the spawns below.
        let resolved: Vec<_> = {
            let mut system_state = SystemState::<NodeRegistry>::new(world);
            let registry = system_state.get(world).unwrap();
            state
                .nodes
                .iter()
                .filter_map(|(id, props)| {
                    let meta = state.node_meta.get(id);
                    let Some(type_path) = meta_string(meta, "type_path") else {
                        warn!("LoadViewedGraph: node {id} has no stored type_path, skipping");
                        return None;
                    };
                    let Some(node) = registry.get_descriptor(&type_path, props) else {
                        warn!("LoadViewedGraph: unknown node type {type_path:?} for node {id}, skipping");
                        return None;
                    };
                    let x = meta_float(meta, "x");
                    let y = meta_float(meta, "y");
                    Some((*id, node, props.clone(), x, y))
                })
                .collect()
        };

        let editor_camera = world
            .query_filtered::<Entity, With<EditorCamera>>()
            .single(world)
            .ok();

        let mut entities: HashMap<GraphNodeId, Entity> = HashMap::new();
        for (id, node, props, x, y) in resolved {
            match world.spawn_scene(node_card(&*node, id, x, y)) {
                Ok(mut entity) => {
                    entity.insert(NodeProperties(props));
                    if let Some(editor_camera) = editor_camera {
                        entity.insert(UiTargetCamera(editor_camera));
                    }
                    entities.insert(id, entity.id());
                },
                Err(err) => warn!("LoadViewedGraph: failed to spawn node card for {id}: {err}"),
            }
        }

        for (from_id, to_id, connection) in &state.links {
            let SndConnection {
                from_port, to_port, ..
            } = connection;
            let (Some(&from_card), Some(&to_card)) = (entities.get(from_id), entities.get(to_id))
            else {
                warn!(
                    "LoadViewedGraph: link {from_id}->{to_id} references a missing node, skipping"
                );
                continue;
            };
            let (Some(from), Some(to)) = (
                find_port(world, from_card, from_port, PortDirection::Output),
                find_port(world, to_card, to_port, PortDirection::Input),
            ) else {
                warn!(
                    "LoadViewedGraph: link {from_id}->{to_id} references a missing port \
                     ({from_port:?}/{to_port:?}), skipping"
                );
                continue;
            };
            world.resource_mut::<Links>().0.push(Link {
                from,
                to,
                curve: LinkCurve::default(),
            });
        }
    }
}
