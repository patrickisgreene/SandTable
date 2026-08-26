use bevy::{prelude::*, shader::Shader};

use super::NodeSpec;
use crate::exec::{ExecutionError, PortValues};

/// A node's own GPU dispatch behavior -- the `ExecutionKind::Gpu` counterpart of `CpuExecute`,
/// opted into via `#[reflect(GpuExecute)]` alongside `#[reflect(NodeSpec)]`, looked up the same way
/// (see `NodeRegistry::get_gpu_execute`).
///
/// Unlike `CpuExecute::execute`, `prepare` runs synchronously on the main thread (never spawned
/// onto `AsyncComputeTaskPool` -- the actual compute dispatch happens one or more frames later, in
/// the render world) and only resolves *which* shader and input texture to dispatch with, not the
/// result: the scheduler (`exec::scheduler::dispatch_ready_nodes`) allocates the output texture
/// itself (every `Gpu` node shares the same fixed contract -- one sampled input texture, one
/// write-only storage output texture of the same size) and hands the finished
/// [`GpuDispatchSpec`] off to the render world.
#[reflect_trait]
pub trait GpuExecute: NodeSpec + Send {
    fn prepare(
        &self,
        inputs: &PortValues,
        asset_server: &AssetServer,
    ) -> Result<GpuDispatchSpec, ExecutionError>;
}

/// What a `GpuExecute::prepare` call resolved to dispatch with -- the shader to run and the
/// texture to run it on. The output texture is not part of this: it's allocated uniformly by the
/// scheduler for every `Gpu` node (see [`GpuExecute`]'s docs).
pub struct GpuDispatchSpec {
    pub shader: Handle<Shader>,
    pub input:  Handle<Image>,
}
