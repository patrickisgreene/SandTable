use bevy::{
    asset::RenderAssetUsages,
    camera::{RenderTarget, visibility::RenderLayers},
    ecs::hierarchy::{ChildOf, Children},
    pbr::wireframe::Wireframe,
    prelude::*,
    render::render_resource::TextureFormat,
};
use smol_str::SmolStr;
use snd_editor::edit::links::Links;
use snd_exec::{ExecutionError, ExecutionState, PortValues};
use snd_graph::{
    CpuExecute, NodeProperties, NodeSpec, NodeStyle, PortAnchor, PortDescriptor, Ports,
    ReflectCpuExecute, ReflectNodeSpec,
};

use crate::{PortType, Type};

const PREVIEW_RESOLUTION: u32 = 512;

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct PreviewMesh;

impl NodeSpec for PreviewMesh {
    fn category(&self) -> Option<SmolStr> { Some("Assets".into()) }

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
            "mesh".into(),
            PortDescriptor::input(PortType::exact(Type::Mesh)),
        )]
        .into()
    }
}

impl CpuExecute for PreviewMesh {
    fn execute(&self, _: &PortValues) -> Result<PortValues, ExecutionError> { Ok(default()) }
}

#[derive(Component, Clone, Copy, Default)]
struct PreviewMeshSlot;
#[derive(Component, Clone, Copy)]
struct PreviewMeshRig(Entity);
#[derive(Component, Clone, Copy)]
struct PreviewMeshRigOwner(Entity);

fn preview_slot() -> impl SceneList {
    bsn_list![(
        Node { width: px(128), height: px(128) }
        ImageNode::default()
        PreviewMeshSlot
    )]
}

fn spawn_preview_mesh_rigs(
    mut commands: Commands,
    slots: Query<Entity, (With<PreviewMeshSlot>, Without<PreviewMeshRig>)>,
    mut slot_images: Query<&mut ImageNode>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for slot in &slots {
        let mut image = Image::new_target_texture(
            PREVIEW_RESOLUTION,
            PREVIEW_RESOLUTION,
            TextureFormat::Rgba8UnormSrgb,
            None,
        );
        image.asset_usage = RenderAssetUsages::RENDER_WORLD;
        let target = images.add(image);
        let layer = RenderLayers::from_layers(&[slot.index_u32() as usize + 1]);
        let root = commands
            .spawn((
                Mesh3d::default(),
                MeshMaterial3d(materials.add(StandardMaterial::default())),
                Wireframe,
                Transform::IDENTITY,
                layer.clone(),
                PreviewMeshRigOwner(slot),
            ))
            .with_children(|rig| {
                rig.spawn((
                    Camera3d::default(),
                    Camera {
                        clear_color: ClearColorConfig::Custom(Color::srgb(0.1, 0.1, 0.12)),
                        ..default()
                    },
                    RenderTarget::from(target.clone()),
                    Transform::from_translation(Vec3::new(2.5, 2.0, 4.0))
                        .looking_at(Vec3::ZERO, Vec3::Y),
                    layer.clone(),
                ));
                rig.spawn((
                    PointLight {
                        intensity: 2_000_000.0,
                        ..default()
                    },
                    Transform::from_xyz(3.0, 5.0, 3.0),
                    layer,
                ));
            })
            .id();
        commands.entity(slot).insert(PreviewMeshRig(root));
        if let Ok(mut node) = slot_images.get_mut(slot) {
            node.image = target;
        }
    }
}

fn despawn_orphaned_preview_mesh_rigs(
    mut commands: Commands,
    rigs: Query<(Entity, &PreviewMeshRigOwner)>,
    slots: Query<(), With<PreviewMeshSlot>>,
) {
    for (root, owner) in &rigs {
        if !slots.contains(owner.0) {
            commands.entity(root).despawn();
        }
    }
}

fn sync_preview_mesh(
    slots: Query<(Entity, &PreviewMeshRig), With<PreviewMeshSlot>>,
    mut rigs: Query<&mut Mesh3d>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    anchors: Query<&PortAnchor>,
    cards: Query<(), With<NodeProperties>>,
    links: Res<Links>,
    state: Res<ExecutionState>,
) {
    for (slot, rig) in &slots {
        let Some(card) = parents
            .iter_ancestors(slot)
            .find(|&entity| cards.contains(entity))
        else {
            continue;
        };
        let Some(input) = children.iter_descendants(card).find(|&entity| {
            anchors.get(entity).is_ok_and(|anchor| {
                anchor.name == "mesh" && anchor.direction == snd_graph::PortDirection::Input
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
                    .node_meshes
                    .get(&source_card)?
                    .get(&source_port)
                    .cloned()
            });
        if let Some(handle) = resolved
            && let Ok(mut mesh) = rigs.get_mut(rig.0)
            && mesh.0 != handle
        {
            mesh.0 = handle;
        }
    }
}

pub struct PreviewMeshPlugin;
impl Plugin for PreviewMeshPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<PreviewMesh>().add_systems(
            Update,
            (
                spawn_preview_mesh_rigs,
                despawn_orphaned_preview_mesh_rigs,
                sync_preview_mesh,
            ),
        );
    }
}
