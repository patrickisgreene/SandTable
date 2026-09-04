use std::collections::{BTreeMap, HashMap};

use bevy::{
    ecs::{hierarchy::Children, system::SystemState},
    prelude::*,
};
use smol_str::SmolStr;
use snd_app::core::{EditorCamera, WorkspaceHandle, WorkspaceViewedGraph};
use snd_file::{GraphNodeId, RawValue, SndConnection, SndContents};
use snd_graph::{
    NodeProperties, NodeRegistry, PortAnchor, PortDirection, apply_meta_name, node_meta_string,
    port_defaults_from_meta,
};

use crate::{
    edit::links::{Link, LinkCurve, Links},
    interface::{
        elements::node_card,
        widgets::{TargetKind, attach_target_ring},
    },
};

/// Populates the canvas from the currently *viewed* graph's stored CRDT state -- the load-path
/// counterpart to `AddNode`/`DuplicateNode` writing to it. Queued once at startup (from
/// `load::present::systems::spawn_active_graph`) and again whenever the user enters or exits a
/// subgraph (`EnterSubgraph`/`ExitToRoot`). A `Command` (direct `&mut World` access) rather than a
/// plain system: building each link needs to query the `PortAnchor`s a just-spawned card's scene
/// produced, and `Commands::spawn_scene`'s spawn is deferred until the next sync point, so a
/// regular system couldn't see them in the same pass.
pub struct LoadViewedGraph;

fn meta_float(meta: Option<&BTreeMap<SmolStr, RawValue>>, key: &str) -> f32 {
    match meta.and_then(|meta| meta.get(key)).map(RawValue::as_f32) {
        Some(Some(f)) => f,
        Some(None) => {
            warn!("LoadViewedGraph: node_meta[{key:?}] isn't a float, defaulting to 0.0");
            0.0
        },
        None => 0.0,
    }
}

/// Reads a persisted `target_kind` back into the [`TargetKind`] [`crate::editor::commands::PushTarget`]/
/// [`crate::editor::commands::PullTarget`] wrote -- an unrecognized or absent value (never
/// targeted, or hand-edited data) is `None` rather than a warning, since "not targeted" is the
/// overwhelmingly common case.
fn meta_target_kind(meta: Option<&BTreeMap<SmolStr, RawValue>>) -> Option<TargetKind> {
    match node_meta_string(meta, "target_kind").as_deref() {
        Some("push") => Some(TargetKind::Push),
        Some("pull") => Some(TargetKind::Pull),
        _ => None,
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
                .filter_map(|(id, data)| {
                    let meta = state.node_meta.get(id);
                    let Some(type_path) = node_meta_string(meta, "type_path") else {
                        warn!("LoadViewedGraph: node {id} has no stored type_path, skipping");
                        return None;
                    };
                    let Some(mut node) = registry.get_descriptor(&type_path, data) else {
                        warn!("LoadViewedGraph: unknown node type {type_path:?} for node {id}, skipping");
                        return None;
                    };
                    apply_meta_name(&mut *node, node_meta_string(meta, "name").as_deref());
                    let x = meta_float(meta, "x");
                    let y = meta_float(meta, "y");
                    let target_kind = meta_target_kind(meta);
                    let port_defaults = port_defaults_from_meta(meta);
                    Some((*id, node, data.clone(), x, y, target_kind, port_defaults))
                })
                .collect()
        };

        let editor_camera = world
            .query_filtered::<Entity, With<EditorCamera>>()
            .single(world)
            .ok();

        let mut entities: HashMap<GraphNodeId, Entity> = HashMap::new();
        let mut targeted: Vec<(Entity, TargetKind)> = Vec::new();
        for (id, node, props, x, y, target_kind, port_defaults) in resolved {
            match world.spawn_scene(node_card(&*node, id, x, y)) {
                Ok(mut entity) => {
                    entity.insert(NodeProperties(props));
                    entity.insert(port_defaults);
                    if let Some(editor_camera) = editor_camera {
                        entity.insert(UiTargetCamera(editor_camera));
                    }
                    if let Some(kind) = target_kind {
                        targeted.push((entity.id(), kind));
                    }
                    entities.insert(id, entity.id());
                },
                Err(err) => warn!("LoadViewedGraph: failed to spawn node card for {id}: {err}"),
            }
        }
        // Reattach each targeted card's ring after every card exists, matching
        // `editor::commands::{PushTarget, PullTarget}`'s own visual + persisted state -- so a
        // reopened file shows the same rings it had when saved (see `EXECUTION.md` 1.5).
        for (card, kind) in targeted {
            attach_target_ring(world, card, kind);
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
