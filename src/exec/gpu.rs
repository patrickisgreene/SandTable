//! The render-world half of `ExecutionKind::Gpu` dispatch. `exec::scheduler::dispatch_ready_nodes`
//! resolves a `Gpu` node's `GpuExecute::prepare` into a [`GpuComputeRequest`] component and attaches
//! it directly to the node's own entity; from there this module takes over -- `ExtractComponentPlugin`
//! copies the request into the render world every frame it's present, [`queue_gpu_compute_pipelines`]/
//! [`prepare_gpu_compute_bind_groups`] get it ready to run, and [`dispatch_gpu_compute_requests`]
//! (registered directly into the `RenderGraph` schedule, same as bevy's own
//! `compute_shader_game_of_life` example) records the actual compute pass.
//!
//! Every `Gpu` node shares one fixed dispatch contract (see `graph::node::GpuExecute`'s docs): one
//! sampled `texture_2d<f32>` input read with `textureLoad`, one write-only
//! `texture_storage_2d<rgba8unorm, write>` output the same size, `@workgroup_size(8, 8, 1)`, entry
//! point `"main"`. That fixed shape is what lets one shared [`GpuComputeLayout`] and one shared
//! dispatch system serve every `Gpu` node, regardless of which shader it's running.
//!
//! No CPU readback: the output image never leaves the GPU (`RuntimeValue::Image` is just a
//! `Handle<Image>`, agnostic of whether it was decoded on the CPU or rendered into) -- see
//! `exec::scheduler`'s `dispatch_ready_nodes` for where that handle is allocated and where "done" is
//! reported back into `RunQueue`. Completion is signaled render world -> main world the same way
//! `bevy_render`'s own `gpu_readback` module signals a finished readback: a render-world-only
//! resource collects entities dispatched this frame, and an `ExtractSchedule` system (which alone
//! gets `ResMut<MainWorld>`) drains it into a plain main-world resource every following frame.

use bevy::{
    asset::{AssetId, RenderAssetUsages},
    core_pipeline::schedule::camera_driver,
    image::Image,
    platform::collections::HashMap,
    prelude::*,
    render::{
        ExtractSchedule, MainWorld, Render, RenderApp, RenderStartup, RenderSystems,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        render_asset::RenderAssets,
        render_resource::{
            BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            CachedComputePipelineId, ComputePassDescriptor, ComputePipelineDescriptor,
            PipelineCache, ShaderStages, StorageTextureAccess, TextureFormat, TextureSampleType,
            TextureUsages,
            binding_types::{texture_2d, texture_storage_2d},
        },
        renderer::{RenderContext, RenderDevice, RenderGraph},
        sync_world::MainEntity,
        texture::GpuImage,
    },
    shader::Shader,
};

use super::{ExecutionState, ImageValue, PortValues, RunQueue, RuntimeValue};

/// Every dispatch runs a workgroup this size in x/y -- must match every compute shader's own
/// `@workgroup_size` declaration (see `nodes::blur_image`'s `blur.wgsl`).
const WORKGROUP_SIZE: u32 = 8;

/// Allocates a fresh, empty `size`-shaped image for a `Gpu` node's output -- every such node
/// shares this exact allocation (see this module's own docs for the fixed dispatch contract that
/// makes that possible), so `exec::scheduler::dispatch_ready_nodes` calls this once per `Gpu` node
/// dispatch rather than each `GpuExecute` impl allocating its own. `RenderAssetUsages::RENDER_WORLD`
/// -- no CPU-side copy is kept once uploaded, matching bevy's own `compute_shader_game_of_life`
/// example, since nothing in this app reads a `Gpu` node's output back on the CPU (see this
/// module's docs).
pub(super) fn allocate_output_image(size: UVec2) -> Image {
    let mut image = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8Unorm, None);
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
    image.texture_descriptor.usage =
        TextureUsages::COPY_DST | TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING;
    image
}

/// A pending (or repeating, until removed) GPU dispatch request -- attached directly to a node's
/// own entity by `exec::scheduler::dispatch_ready_nodes`, extracted into the render world every
/// frame it's present. As long as it stays on the entity, `dispatch_gpu_compute_requests` re-records
/// the same dispatch every frame -- harmless (the output is fully overwritten each time) but
/// wasteful, so the main-world side (`exec::scheduler::poll_gpu_executions`) removes it as soon as
/// the first completion signal comes back.
#[derive(Component, Clone, ExtractComponent)]
pub struct GpuComputeRequest {
    pub shader: Handle<Shader>,
    pub input:  Handle<Image>,
    pub output: Handle<Image>,
}

/// The bind group layout every `Gpu` node's dispatch shares -- built once, in the render world's
/// `RenderStartup`.
#[derive(Resource)]
struct GpuComputeLayout(BindGroupLayoutDescriptor);

fn init_gpu_compute_layout(mut commands: Commands) {
    let layout = BindGroupLayoutDescriptor::new(
        "GpuComputeRequest",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_storage_2d(TextureFormat::Rgba8Unorm, StorageTextureAccess::WriteOnly),
            ),
        ),
    );
    commands.insert_resource(GpuComputeLayout(layout));
}

/// One compiled compute pipeline per distinct shader asset in use -- built lazily the first time a
/// `GpuComputeRequest` references a shader `queue_gpu_compute_pipelines` hasn't seen before, never
/// removed (shaders are cheap to keep compiled, and nodes commonly re-run the same shader).
#[derive(Resource, Default)]
struct GpuComputePipelines(HashMap<AssetId<Shader>, CachedComputePipelineId>);

fn queue_gpu_compute_pipelines(
    layout: Res<GpuComputeLayout>,
    pipeline_cache: Res<PipelineCache>,
    mut pipelines: ResMut<GpuComputePipelines>,
    requests: Query<&GpuComputeRequest>,
) {
    for request in &requests {
        pipelines.0.entry(request.shader.id()).or_insert_with(|| {
            pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
                label: Some("gpu_compute_request".into()),
                layout: vec![layout.0.clone()],
                shader: request.shader.clone(),
                entry_point: Some("main".into()),
                ..default()
            })
        });
    }
}

/// This frame's bind group per request entity, plus the output texture's pixel size (needed at
/// dispatch time to compute the workgroup count) -- rebuilt every frame a request's input/output
/// textures are both resident on the GPU. Keyed by the *render-world* entity (unlike
/// `GpuComputeCompletions`, which reports back by `MainEntity` -- this map is only ever read
/// within the render world, in the same frame it was built).
#[derive(Resource, Default)]
struct GpuComputeBindGroups(HashMap<Entity, (BindGroup, UVec2)>);

fn prepare_gpu_compute_bind_groups(
    layout: Res<GpuComputeLayout>,
    pipeline_cache: Res<PipelineCache>,
    render_device: Res<RenderDevice>,
    gpu_images: Res<RenderAssets<GpuImage>>,
    requests: Query<(Entity, &GpuComputeRequest)>,
    mut bind_groups: ResMut<GpuComputeBindGroups>,
) {
    bind_groups.0.clear();
    for (entity, request) in &requests {
        let (Some(input), Some(output)) = (
            gpu_images.get(&request.input),
            gpu_images.get(&request.output),
        ) else {
            // Either texture hasn't finished uploading to the GPU yet -- try again next frame.
            continue;
        };

        let bind_group = render_device.create_bind_group(
            None,
            &pipeline_cache.get_bind_group_layout(&layout.0),
            &BindGroupEntries::sequential((&input.texture_view, &output.texture_view)),
        );
        let size = output.texture_descriptor.size;
        bind_groups
            .0
            .insert(entity, (bind_group, UVec2::new(size.width, size.height)));
    }
}

/// Render-world-only: every `MainEntity` (see `sync_world::MainEntity`) whose dispatch was recorded
/// this frame, drained into the main world's [`GpuComputeSignal`] by [`sync_gpu_completions`] on the
/// next `ExtractSchedule` -- mirrors `bevy_render::gpu_readback`'s own render-world ->
/// main-world signaling.
#[derive(Resource, Default)]
struct GpuComputeCompletions(Vec<Entity>);

fn dispatch_gpu_compute_requests(
    mut render_context: RenderContext,
    pipeline_cache: Res<PipelineCache>,
    pipelines: Res<GpuComputePipelines>,
    bind_groups: Res<GpuComputeBindGroups>,
    requests: Query<(Entity, &MainEntity, &GpuComputeRequest)>,
    mut completions: ResMut<GpuComputeCompletions>,
) {
    let mut pass = render_context
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor::default());

    for (entity, main_entity, request) in &requests {
        let Some(&pipeline_id) = pipelines.0.get(&request.shader.id()) else {
            continue;
        };
        // `None` covers both "still compiling" and "failed to compile" -- either way, nothing to
        // dispatch this frame. A compile failure currently just leaves the node `Running` forever
        // rather than surfacing an `ExecutionError` -- a known gap, not solved in this pass.
        let Some(pipeline) = pipeline_cache.get_compute_pipeline(pipeline_id) else {
            continue;
        };
        let Some((bind_group, size)) = bind_groups.0.get(&entity) else {
            continue;
        };

        pass.set_bind_group(0, bind_group, &[]);
        pass.set_pipeline(pipeline);
        pass.dispatch_workgroups(
            size.x.div_ceil(WORKGROUP_SIZE),
            size.y.div_ceil(WORKGROUP_SIZE),
            1,
        );

        completions.0.push(main_entity.id());
    }
}

/// Main-world: every node entity whose GPU dispatch has been recorded at least once --
/// [`poll_gpu_executions`] drains this every frame, finishing the corresponding node and removing
/// its `GpuComputeRequest` so `dispatch_gpu_compute_requests` stops re-recording it.
#[derive(Resource, Default)]
pub struct GpuComputeSignal(Vec<Entity>);

/// Runs in the render world's `ExtractSchedule` -- the only place with `ResMut<MainWorld>` access,
/// letting a render-world system reach back into a main-world resource directly rather than needing
/// a cross-world channel (same trick `bevy_render::gpu_readback::sync_readbacks` uses).
fn sync_gpu_completions(
    mut main_world: ResMut<MainWorld>,
    mut completions: ResMut<GpuComputeCompletions>,
) {
    if completions.0.is_empty() {
        return;
    }
    let done: Vec<Entity> = completions.0.drain(..).collect();
    main_world.resource_mut::<GpuComputeSignal>().0.extend(done);
}

/// The `Gpu` counterpart of `scheduler::poll_node_executions`: for every node entity
/// [`sync_gpu_completions`] reported as dispatched, finishes it with a `RuntimeValue::Image`
/// pointing at the output texture `scheduler::dispatch_ready_nodes` allocated for it, and removes
/// its `GpuComputeRequest` so the render world stops re-dispatching. A node can appear here more
/// than once if a second frame's dispatch was recorded before this system got a chance to remove
/// the component -- `finish_node` is idempotent (just overwrites the same `Done` result), so that's
/// harmless, not handled specially.
pub fn poll_gpu_executions(
    mut commands: Commands,
    mut queue: ResMut<RunQueue>,
    mut state: ResMut<ExecutionState>,
    mut signal: ResMut<GpuComputeSignal>,
    requests: Query<&GpuComputeRequest>,
) {
    let done: Vec<Entity> = signal.0.drain(..).collect();
    for node in done {
        let Ok(request) = requests.get(node) else {
            continue;
        };
        let mut outputs = PortValues::new();
        outputs.insert(
            "output".into(),
            RuntimeValue::Image(ImageValue(request.output.clone())),
        );
        commands.entity(node).remove::<GpuComputeRequest>();
        super::scheduler::finish_node(&mut queue, &mut state, node, Ok(outputs));
    }
}

pub struct GpuComputePlugin;

impl Plugin for GpuComputePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GpuComputeSignal>();
        app.add_plugins(ExtractComponentPlugin::<GpuComputeRequest>::default());

        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_resource::<GpuComputePipelines>()
            .init_resource::<GpuComputeBindGroups>()
            .init_resource::<GpuComputeCompletions>()
            .add_systems(RenderStartup, init_gpu_compute_layout)
            .add_systems(ExtractSchedule, sync_gpu_completions.ambiguous_with_all())
            .add_systems(
                Render,
                (
                    queue_gpu_compute_pipelines.in_set(RenderSystems::Prepare),
                    prepare_gpu_compute_bind_groups.in_set(RenderSystems::PrepareBindGroups),
                ),
            )
            .add_systems(
                RenderGraph,
                dispatch_gpu_compute_requests.before(camera_driver),
            );
    }
}
