//! Storage-buffer GPU dispatch and host readback for CPU-backed node values.

use bevy::{
    asset::AssetId,
    core_pipeline::schedule::camera_driver,
    platform::collections::HashMap,
    prelude::*,
    render::{
        ExtractSchedule, MainWorld, Render, RenderApp, RenderStartup, RenderSystems,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        gpu_readback::{Readback, ReadbackComplete},
        render_asset::RenderAssets,
        render_resource::{
            BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            BufferInitDescriptor, BufferUsages, CachedComputePipelineId, ComputePassDescriptor,
            ComputePipelineDescriptor, PipelineCache, ShaderStages, ShaderType,
            binding_types::{storage_buffer, storage_buffer_read_only, uniform_buffer},
        },
        renderer::{RenderContext, RenderDevice, RenderGraph},
        storage::{GpuShaderBuffer, ShaderBuffer},
        sync_world::MainEntity,
    },
    shader::Shader,
};
use snd_graph::GpuBufferDecoder;

use crate::{ExecutionError, ExecutionState, RunQueue};

#[derive(ShaderType)]
struct Parameters {
    a: UVec4,
    b: UVec4,
    c: UVec4,
    d: UVec4,
}

#[derive(Component, Clone, ExtractComponent)]
pub struct GpuBufferComputeRequest {
    pub shader:     Handle<Shader>,
    pub input:      Vec<u8>,
    pub output:     Handle<ShaderBuffer>,
    pub parameters: [u32; 16],
    pub workgroups: UVec3,
}

#[derive(Component, Clone)]
pub struct GpuBufferDecoderComponent(pub GpuBufferDecoder);

#[derive(Resource)]
struct Layout(BindGroupLayoutDescriptor);

#[derive(Resource, Default)]
struct Pipelines(HashMap<AssetId<Shader>, CachedComputePipelineId>);

#[derive(Resource, Default)]
struct BindGroups(HashMap<Entity, (BindGroup, Handle<ShaderBuffer>, UVec3)>);

#[derive(Resource, Default)]
struct RenderCompletions(Vec<(Entity, Handle<ShaderBuffer>)>);

#[derive(Resource, Default)]
pub struct MainCompletions(Vec<(Entity, Handle<ShaderBuffer>)>);

#[derive(Component)]
struct PendingReadback {
    node: Entity,
}

fn init_layout(mut commands: Commands) {
    commands.insert_resource(Layout(BindGroupLayoutDescriptor::new(
        "gpu_buffer_compute_request",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                storage_buffer_read_only::<u32>(false),
                uniform_buffer::<Parameters>(false),
                storage_buffer::<u32>(false),
            ),
        ),
    )));
}

fn queue_pipelines(
    layout: Res<Layout>,
    cache: Res<PipelineCache>,
    mut pipelines: ResMut<Pipelines>,
    requests: Query<&GpuBufferComputeRequest>,
) {
    for request in &requests {
        pipelines.0.entry(request.shader.id()).or_insert_with(|| {
            cache.queue_compute_pipeline(ComputePipelineDescriptor {
                label: Some("gpu_buffer_compute_request".into()),
                layout: vec![layout.0.clone()],
                shader: request.shader.clone(),
                entry_point: Some("main".into()),
                ..default()
            })
        });
    }
}

fn prepare_bind_groups(
    layout: Res<Layout>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    requests: Query<(Entity, &GpuBufferComputeRequest)>,
    mut groups: ResMut<BindGroups>,
) {
    groups.0.clear();
    for (entity, request) in &requests {
        let input = device.create_buffer_with_data(&BufferInitDescriptor {
            label:    Some("gpu_buffer_input"),
            contents: &request.input,
            usage:    BufferUsages::STORAGE,
        });
        let bytes = request
            .parameters
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>();
        let parameters = device.create_buffer_with_data(&BufferInitDescriptor {
            label:    Some("gpu_buffer_parameters"),
            contents: &bytes,
            usage:    BufferUsages::UNIFORM,
        });
        let Some(output) = buffers.get(&request.output) else {
            continue;
        };
        let group = device.create_bind_group(
            None,
            &cache.get_bind_group_layout(&layout.0),
            &BindGroupEntries::sequential((
                input.as_entire_binding(),
                parameters.as_entire_binding(),
                output.buffer.as_entire_binding(),
            )),
        );
        groups
            .0
            .insert(entity, (group, request.output.clone(), request.workgroups));
    }
}

fn dispatch(
    mut context: RenderContext,
    cache: Res<PipelineCache>,
    pipelines: Res<Pipelines>,
    groups: Res<BindGroups>,
    requests: Query<(Entity, &MainEntity, &GpuBufferComputeRequest)>,
    mut completions: ResMut<RenderCompletions>,
) {
    let mut pass = context
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor::default());
    for (entity, main, request) in &requests {
        let Some(id) = pipelines.0.get(&request.shader.id()) else {
            continue;
        };
        let Some(pipeline) = cache.get_compute_pipeline(*id) else {
            continue;
        };
        let Some((group, output, workgroups)) = groups.0.get(&entity) else {
            continue;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.dispatch_workgroups(workgroups.x, workgroups.y, workgroups.z);
        completions.0.push((main.id(), output.clone()));
    }
}

fn sync_completions(mut main: ResMut<MainWorld>, mut completed: ResMut<RenderCompletions>) {
    main.resource_mut::<MainCompletions>()
        .0
        .extend(completed.0.drain(..));
}

fn finish_readback(
    event: On<ReadbackComplete>,
    pending: Query<&PendingReadback>,
    decoders: Query<&GpuBufferDecoderComponent>,
    mut commands: Commands,
    mut queue: ResMut<RunQueue>,
    mut state: ResMut<ExecutionState>,
) {
    let Ok(pending) = pending.get(event.entity) else {
        return;
    };
    let result = decoders
        .get(pending.node)
        .map_err(|_| ExecutionError::NodeFailed {
            message: "GPU buffer decoder is missing".into(),
        })
        .and_then(|decoder| (decoder.0)(&event.data));
    commands
        .entity(pending.node)
        .remove::<GpuBufferDecoderComponent>();
    commands.entity(event.entity).despawn();
    super::scheduler::finish_node(&mut queue, &mut state, pending.node, result);
}

pub fn poll_gpu_buffer_executions(
    mut commands: Commands,
    mut completed: ResMut<MainCompletions>,
    requests: Query<(), With<GpuBufferComputeRequest>>,
) {
    for (node, output) in completed.0.drain(..) {
        if requests.get(node).is_err() {
            continue;
        }
        commands.entity(node).remove::<GpuBufferComputeRequest>();
        commands
            .spawn((Readback::buffer(output), PendingReadback { node }))
            .observe(finish_readback);
    }
}

pub struct GpuBufferComputePlugin;

impl Plugin for GpuBufferComputePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MainCompletions>()
            .add_plugins(ExtractComponentPlugin::<GpuBufferComputeRequest>::default());
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render
            .init_resource::<Pipelines>()
            .init_resource::<BindGroups>()
            .init_resource::<RenderCompletions>()
            .add_systems(RenderStartup, init_layout)
            .add_systems(ExtractSchedule, sync_completions.ambiguous_with_all())
            .add_systems(
                Render,
                (
                    queue_pipelines.in_set(RenderSystems::Prepare),
                    prepare_bind_groups.in_set(RenderSystems::PrepareBindGroups),
                ),
            )
            .add_systems(RenderGraph, dispatch.before(camera_driver));
    }
}
