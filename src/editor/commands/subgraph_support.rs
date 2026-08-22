use std::collections::BTreeMap;

use bevy::{ecs::system::SystemState, prelude::*, reflect::TypePath};
use smol_str::SmolStr;
use sndfile::{
    SndContents, SndData,
    graph::{GraphEdit, GraphEditOperations},
};

use crate::{
    core::{SubgraphBreadcrumbEntry, WorkspaceActiveGraph, WorkspaceHandle},
    editor::{links::Links, persistence::GraphWriter},
    nodes::{
        SUBGRAPH_INPUT_PORT_PREFIX, SUBGRAPH_OUTPUT_PORT_PREFIX, SubgraphInput, SubgraphOutput,
    },
    widgets::{NodeGraphId, variables::VariableType},
};

/// Despawns every currently-spawned card and clears `Links` -- shared first step of both
/// `EnterSubgraph` and `ExitToRoot`. No such "reset the canvas" operation exists elsewhere: every
/// other load path (`LoadViewedGraph` at startup) only ever runs once against an empty canvas.
pub(super) fn clear_canvas(world: &mut World) {
    let cards: Vec<Entity> = world
        .query_filtered::<Entity, With<NodeGraphId>>()
        .iter(world)
        .collect();
    for card in cards {
        world.entity_mut(card).despawn();
    }
    world.resource_mut::<Links>().0.clear();
}

/// Recomputes `entry`'s `Subgraph` card's cached `input.*`/`output.*` properties (in the root
/// graph) from its nested graph's current `SubgraphInput`/`SubgraphOutput` declarations, writing
/// back only if changed. A pure CRDT-level operation -- the `Subgraph` card itself isn't spawned
/// as an ECS entity while its subgraph is being viewed (entering a subgraph despawns the whole
/// parent canvas, `Subgraph` card included), so there's no live card to update in place. Called
/// once, synchronously, from `ExitToRoot`, right before it reloads the root graph and that card
/// becomes visible again -- since the CRDT itself stays current continuously as the user edits
/// inside the subgraph, resyncing at exactly that moment means the card's displayed ports are
/// never stale at any point the user can actually see them, which is equivalent to "live" from
/// their perspective under root-only nesting (the `Subgraph` card and its `SubgraphInput`/
/// `SubgraphOutput` children are never spawned as ECS entities at the same time, so no
/// continuously-running system could watch both sides anyway).
pub(super) fn resync_subgraph_ports(world: &mut World, entry: &SubgraphBreadcrumbEntry) {
    let Some(root_graph_id) = world.resource::<WorkspaceActiveGraph>().0 else {
        return;
    };
    let handle = world.resource::<WorkspaceHandle>().0.clone();

    let (desired, current_props) = {
        let Some(file) = world.resource::<Assets<SndContents>>().get(&handle) else {
            return;
        };

        let Ok(inner) = file.graph.current_revision_state(entry.subgraph_id) else {
            return;
        };
        let input_path = <SubgraphInput as TypePath>::type_path();
        let output_path = <SubgraphOutput as TypePath>::type_path();

        let mut desired: BTreeMap<SmolStr, SndData> = BTreeMap::new();
        for (id, props) in &inner.nodes {
            let type_path = inner
                .node_meta
                .get(id)
                .and_then(|meta| meta.get("type_path"));
            let Some(SndData::String(type_path)) = type_path else {
                continue;
            };
            let prefix = if type_path.as_str() == input_path {
                SUBGRAPH_INPUT_PORT_PREFIX
            } else if type_path.as_str() == output_path {
                SUBGRAPH_OUTPUT_PORT_PREFIX
            } else {
                continue;
            };
            // A freshly-created `SubgraphInput`/`SubgraphOutput` card has no properties at all
            // until something is edited on it (see `AddNode`) -- but its live `NodeSpec` still
            // has a concrete `ty` (defaulting to `VariableType::default()`) the instant `name` is
            // set, and already shows a port on that basis. Requiring `"type"` to be literally
            // present here would skip any port whose type was never touched, even though the
            // card itself is already showing one -- so a missing `"type"` falls back to the same
            // default `SubgraphInput`/`SubgraphOutput::apply_property` would leave it at, rather
            // than being treated as "not declared".
            let Some(SndData::String(name)) = props.get("name") else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            let ty = match props.get("type") {
                Some(SndData::String(ty)) => ty.parse::<VariableType>().unwrap_or_default(),
                _ => VariableType::default(),
            };
            let key = SmolStr::new(format!("{prefix}{name}"));
            if desired.contains_key(&key) {
                warn!(
                    "Subgraph: duplicate port name {name:?} across input/output declarations, \
                     later one wins"
                );
            }
            desired.insert(key, SndData::String(ty.to_string()));
        }

        let Ok(root) = file.graph.current_revision_state(root_graph_id) else {
            return;
        };
        let Some(current_props) = root.nodes.get(&entry.node) else {
            return;
        };
        (desired, current_props.clone())
    };

    let current_ports: BTreeMap<SmolStr, SndData> = current_props
        .iter()
        .filter(|(k, _)| {
            k.starts_with(SUBGRAPH_INPUT_PORT_PREFIX) || k.starts_with(SUBGRAPH_OUTPUT_PORT_PREFIX)
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if current_ports == desired {
        return;
    }

    let mut new_props = current_props;
    new_props.retain(|k, _| {
        !k.starts_with(SUBGRAPH_INPUT_PORT_PREFIX) && !k.starts_with(SUBGRAPH_OUTPUT_PORT_PREFIX)
    });
    new_props.extend(desired);

    let mut ops = GraphEditOperations::new();
    ops.push(GraphEdit::AddGraphNode(entry.node, new_props));

    let mut state = SystemState::<GraphWriter>::new(world);
    if let Ok(mut writer) = state.get_mut(world) {
        writer.revise_graph(root_graph_id, ops);
    }
    state.apply(world);
}
