use std::collections::BTreeMap;

use bevy::{
    ecs::hierarchy::{ChildOf, Children},
    prelude::*,
};
use smol_str::SmolStr;
use snd_graph::{
    NodeProperties, NodeSpec, NodeStyle, PortAnchor, PortDescriptor, PortDirection, Ports,
    ReflectNodeSpec,
    exec::ExecutionState,
    types::{AssetType, PrimitiveType, Type},
};

use crate::edit::links::Links;

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec)]
pub struct PreviewImage;

impl NodeSpec for PreviewImage {
    fn category(&self) -> Option<SmolStr> { Some("Image".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            resizable: true,
            pull_targetable: true,
            footer: Box::new(preview_slot()),
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports {
        let mut ports = BTreeMap::default();
        ports.insert(
            "image".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Asset(AssetType::Image)),
                direction: PortDirection::Input,
            },
        );
        ports
    }
}

/// Marks the placeholder [`ImageNode`] [`sync_preview_image`] updates in place -- spawned once
/// per card by the static `bsn!` scene, mutated (never respawned) as the resolved image changes.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct PreviewImageSlot;

fn preview_slot() -> impl SceneList {
    bsn_list![
        (
            Node {
                width: percent(100),
                max_height: px(220),
                min_height: px(48),
            }
            ImageNode::default()
            PreviewImageSlot
        )
    ]
}

/// Keeps a `PreviewImage` card's [`PreviewImageSlot`] in sync with whatever image its `"image"`
/// input port is currently linked to. Resolves the upstream (node, port) via the persistent
/// [`Links`]/[`PortAnchor`] graph -- not `RunQueue.inputs_wiring`, which only exists for the
/// duration of a single run -- so the preview keeps showing the last-loaded image even after a run
/// completes and `RunQueue` resets (see `exec::images::register_pending_images`).
pub(super) fn sync_preview_image(
    mut slots: Query<(Entity, &mut ImageNode), With<PreviewImageSlot>>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    anchors: Query<&PortAnchor>,
    cards: Query<(), With<NodeProperties>>,
    links: Res<Links>,
    state: Res<ExecutionState>,
) {
    for (slot, mut node) in &mut slots {
        let Some(card) = parents
            .iter_ancestors(slot)
            .find(|&ancestor| cards.contains(ancestor))
        else {
            continue;
        };

        let Some(image_port) = children_of.iter_descendants(card).find(|&e| {
            anchors
                .get(e)
                .is_ok_and(|anchor| anchor.name.as_str() == "image")
        }) else {
            continue;
        };

        let resolved = links
            .0
            .iter()
            .find(|link| link.to == image_port)
            .and_then(|link| {
                let source_name = anchors.get(link.from).ok()?.name.clone();
                let source_card = parents
                    .iter_ancestors(link.from)
                    .find(|&ancestor| cards.contains(ancestor))?;
                state
                    .node_images
                    .get(&source_card)?
                    .get(&source_name)
                    .cloned()
            });

        if let Some(handle) = resolved
            && node.image != handle
        {
            node.image = handle;
        }
    }
}
