use bevy::{
    ecs::hierarchy::{ChildOf, Children},
    prelude::*,
};
use smol_str::SmolStr;
use snd_editor::edit::links::Links;
use snd_exec::{ExecutionError, ExecutionState, PortValues};
use snd_graph::{
    CpuExecute, NodeProperties, NodeSpec, NodeStyle, PortAnchor, PortDescriptor, Ports,
    ReflectCpuExecute, ReflectNodeSpec,
};

use crate::{PortType, Type};

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct PreviewImage;

impl NodeSpec for PreviewImage {
    fn category(&self) -> Option<SmolStr> { Some("Image".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            resizable: true,
            pull_targetable: true,
            footer: Box::new(preview_slot()),
            ..default()
        }
    }

    fn ports(&self) -> Ports {
        [(
            "image".into(),
            PortDescriptor::input(PortType::exact(Type::Image)),
        )]
        .into()
    }
}

impl CpuExecute for PreviewImage {
    fn execute(&self, _: &PortValues) -> Result<PortValues, ExecutionError> { Ok(default()) }
}

#[derive(Component, Clone, Copy, Default)]
pub(super) struct PreviewImageSlot;

fn preview_slot() -> impl SceneList {
    bsn_list![(
        Node { width: px(128), height: px(128) }
        ImageNode::default()
        PreviewImageSlot
    )]
}

pub(super) fn sync_preview_image(
    mut slots: Query<(Entity, &mut ImageNode), With<PreviewImageSlot>>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    anchors: Query<&PortAnchor>,
    cards: Query<(), With<NodeProperties>>,
    links: Res<Links>,
    state: Res<ExecutionState>,
) {
    for (slot, mut image) in &mut slots {
        let Some(card) = parents
            .iter_ancestors(slot)
            .find(|&entity| cards.contains(entity))
        else {
            continue;
        };
        let Some(input) = children.iter_descendants(card).find(|&entity| {
            anchors.get(entity).is_ok_and(|anchor| {
                anchor.name == "image" && anchor.direction == snd_graph::PortDirection::Input
            })
        }) else {
            continue;
        };
        let resolved = links
            .0
            .iter()
            .find(|link| link.to == input)
            .and_then(|link| {
                let source_port = anchors.get(link.from).ok()?.name.clone();
                let source_card = parents
                    .iter_ancestors(link.from)
                    .find(|&entity| cards.contains(entity))?;
                state
                    .node_images
                    .get(&source_card)?
                    .get(&source_port)
                    .cloned()
            });
        if let Some(handle) = resolved
            && image.image != handle
        {
            image.image = handle;
        }
    }
}
