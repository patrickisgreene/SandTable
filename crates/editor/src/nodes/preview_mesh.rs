use std::collections::BTreeMap;

use bevy::{
    asset::RenderAssetUsages,
    camera::{RenderTarget, visibility::RenderLayers},
    ecs::hierarchy::{ChildOf, Children},
    pbr::wireframe::Wireframe,
    prelude::*,
    render::render_resource::TextureFormat,
};
use smol_str::SmolStr;
use snd_graph::{
    NodeProperties, NodeSpec, NodeStyle, PortAnchor, PortDescriptor, PortDirection, Ports,
    ReflectNodeSpec,
    exec::ExecutionState,
    types::{AssetType, PrimitiveType, Type},
};

use crate::edit::links::Links;

/// Fixed square resolution every `PreviewMesh` renders its offscreen view at -- sharp enough to
/// read clearly scaled down into a card's footer, small enough to render every open preview every
/// frame without becoming the app's rendering bottleneck. There's exactly one fixed viewing angle
/// (set in [`spawn_preview_mesh_rigs`]) rather than an interactive orbit camera -- a deliberate v1
/// scope cut, not a technical limit.
const PREVIEW_RESOLUTION: u32 = 512;

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec)]
pub struct PreviewMesh;

impl NodeSpec for PreviewMesh {
    fn category(&self) -> Option<SmolStr> { Some("Mesh".into()) }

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
            "mesh".into(),
            PortDescriptor {
                ty:        Type::Primitive(PrimitiveType::Asset(AssetType::Mesh)),
                direction: PortDirection::Input,
            },
        );
        ports
    }
}

/// Marks the placeholder [`ImageNode`] each `PreviewMesh` card's footer spawns -- the counterpart
/// of `nodes::preview_image::PreviewImageSlot`, but pointed at an offscreen-rendered
/// [`PreviewMeshRig`]'s render target instead of a directly resolved asset, since a mesh (unlike
/// an image) has nothing to show without first being rendered by a camera.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct PreviewMeshSlot;

fn preview_slot() -> impl SceneList {
    bsn_list![
        (
            Node {
                width: percent(100),
                max_height: px(220),
                min_height: px(48),
            }
            ImageNode::default()
            PreviewMeshSlot
        )
    ]
}

/// Attached to a [`PreviewMeshSlot`] once its offscreen rig exists, pointing at the rig's root
/// entity (the mesh holder -- see [`spawn_preview_mesh_rigs`]). Marks "already has a rig", so that
/// system doesn't spawn a second one on top of it.
#[derive(Component, Clone, Copy)]
pub(super) struct PreviewMeshRig(Entity);

/// The reverse of [`PreviewMeshRig`] -- attached to the rig's root (mesh holder) entity, pointing
/// back at the [`PreviewMeshSlot`] that owns it. The rig lives outside the UI hierarchy entirely
/// (see [`spawn_preview_mesh_rigs`]'s docs for why), so it can't rely on `ChildOf` cascade-despawn
/// when its card is deleted -- [`despawn_orphaned_preview_mesh_rigs`] uses this to notice and clean
/// it up instead.
#[derive(Component, Clone, Copy)]
pub(super) struct PreviewMeshRigOwner(Entity);

/// For every [`PreviewMeshSlot`] that doesn't have a [`PreviewMeshRig`] yet, builds one: a render
/// target [`Image`], and a small self-contained 3D rig (mesh holder + camera + light) that renders
/// into it every frame. The rig gets its own unique [`RenderLayers`] -- every `PreviewMesh`
/// instance otherwise defaults to `RenderLayers::layer(0)`, which would make every open preview's
/// camera render every *other* open preview's mesh into the same texture.
///
/// Deliberately spawned as free-standing entities rather than `ChildOf` the card: a
/// `Camera3d`/`PointLight`'s `Transform` needs to mean an actual 3D-world pose, not compose
/// against a `Node` UI entity's own layout-driven transform.
pub(super) fn spawn_preview_mesh_rigs(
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
        // No CPU-side copy needed -- the render only ever gets displayed via this app's own
        // `ImageNode`, same reasoning as `exec::gpu::allocate_output_image`.
        image.asset_usage = RenderAssetUsages::RENDER_WORLD;
        let target = images.add(image);

        // `slot.index_u32()` is unique among every *currently alive* entity, which is exactly
        // the lifetime this rig's isolation needs -- offset by 1 to stay clear of
        // `app::core::EDITOR_LAYER` (layer 0), the main 2D editor camera's own layer.
        // `from_layers`, not the `layer` const constructor -- `layer` is capped at the first
        // `size_of::<usize>()` layers, but a live entity's index routinely exceeds that.
        let layer = RenderLayers::from_layers(&[slot.index_u32() as usize + 1]);
        let material = materials.add(StandardMaterial::default());

        let root = commands
            .spawn((
                Mesh3d::default(),
                MeshMaterial3d(material),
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
                    // `shadow_maps_enabled` already defaults to `false`.
                    PointLight {
                        intensity: 2_000_000.0,
                        ..default()
                    },
                    Transform::from_translation(Vec3::new(3.0, 5.0, 3.0)),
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

/// Cleans up a [`PreviewMeshRig`] once its owning [`PreviewMeshSlot`] is gone (its `PreviewMesh`
/// card was deleted). The rig lives outside the UI hierarchy (see [`spawn_preview_mesh_rigs`]'s
/// docs), so nothing else despawns it -- left alone, it would keep rendering into an unseen
/// texture forever. Despawning the root cascades to its camera/light children via ordinary
/// `ChildOf` hierarchy despawn.
pub(super) fn despawn_orphaned_preview_mesh_rigs(
    mut commands: Commands,
    rigs: Query<(Entity, &PreviewMeshRigOwner)>,
    slots: Query<(), With<PreviewMeshSlot>>,
) {
    for (root, owner) in &rigs {
        if slots.get(owner.0).is_err() {
            commands.entity(root).despawn();
        }
    }
}

/// Keeps a `PreviewMesh` card's rig mesh in sync with whatever mesh its `"mesh"` input port is
/// currently linked to -- the mesh counterpart of `nodes::preview_image::sync_preview_image`,
/// redirected onto the rig's mesh holder (via [`PreviewMeshRig`]) instead of the slot's own
/// `ImageNode` (which always just shows the rig's render target, set once in
/// [`spawn_preview_mesh_rigs`]).
pub(super) fn sync_preview_mesh(
    slots: Query<(Entity, &PreviewMeshRig), With<PreviewMeshSlot>>,
    mut rigs: Query<&mut Mesh3d>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    anchors: Query<&PortAnchor>,
    cards: Query<(), With<NodeProperties>>,
    links: Res<Links>,
    state: Res<ExecutionState>,
) {
    for (slot, rig) in &slots {
        let Some(card) = parents
            .iter_ancestors(slot)
            .find(|&ancestor| cards.contains(ancestor))
        else {
            continue;
        };

        let Some(mesh_port) = children_of.iter_descendants(card).find(|&e| {
            anchors
                .get(e)
                .is_ok_and(|anchor| anchor.name.as_str() == "mesh")
        }) else {
            continue;
        };

        let resolved = links
            .0
            .iter()
            .find(|link| link.to == mesh_port)
            .and_then(|link| {
                let source_name = anchors.get(link.from).ok()?.name.clone();
                let source_card = parents
                    .iter_ancestors(link.from)
                    .find(|&ancestor| cards.contains(ancestor))?;
                state
                    .node_meshes
                    .get(&source_card)?
                    .get(&source_name)
                    .cloned()
            });

        if let Some(handle) = resolved
            && let Ok(mut mesh3d) = rigs.get_mut(rig.0)
            && mesh3d.0 != handle
        {
            mesh3d.0 = handle;
        }
    }
}
