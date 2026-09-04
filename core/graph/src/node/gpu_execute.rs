use std::sync::Arc;

use bevy::{prelude::*, shader::Shader};
use smol_str::SmolStr;

use super::{ExecutionError, NodeSpec, PortValues};

/// A node's own GPU dispatch behavior -- the `NodeExecutionMode::Gpu` counterpart of `CpuExecute`,
/// opted into via `#[reflect(GpuExecute)]` alongside `#[reflect(NodeSpec)]`, looked up the same way
/// (see `NodeRegistry::get_gpu_execute`).
///
/// Unlike `CpuExecute::execute`, `prepare` runs synchronously on the main thread (never spawned
/// onto `AsyncComputeTaskPool` -- the actual compute dispatch happens one or more frames later, in
/// the render world) and only resolves *which* shader and input texture to dispatch with, not the
/// result. The scheduler allocates the requested output texture and hands the dispatch to the
/// render world. The shared v1 ABI supports up to two sampled images, 64 bytes of parameters,
/// and one RGBA8 output with either inherited or explicit dimensions.
#[reflect_trait]
pub trait GpuExecute: NodeSpec + Send {
    fn prepare(
        &self,
        _inputs: &PortValues,
        _asset_server: &AssetServer,
    ) -> Result<GpuDispatchSpec, ExecutionError> {
        Err(ExecutionError::NodeFailed {
            message: "GPU node does not provide an image dispatch".into(),
        })
    }

    /// Prepares a storage-buffer dispatch. Implementations use this path for CPU-backed values
    /// such as Geometry volumes that must be uploaded before dispatch and reconstructed after
    /// GPU-to-host readback.
    fn prepare_buffer(
        &self,
        _inputs: &PortValues,
        _asset_server: &AssetServer,
    ) -> Result<Option<GpuBufferDispatchSpec>, ExecutionError> {
        Ok(None)
    }
}

pub type GpuBufferDecoder =
    Arc<dyn Fn(&[u8]) -> Result<PortValues, ExecutionError> + Send + Sync + 'static>;

/// A storage-buffer compute dispatch. The v1 buffer ABI is a read-only byte buffer at binding 0,
/// a 64-byte uniform parameter block at binding 1, and a read-write byte buffer at binding 2.
/// `decode` runs on the main thread only after Bevy has completed GPU-to-host readback.
pub struct GpuBufferDispatchSpec {
    pub shader:      Handle<Shader>,
    pub input:       Vec<u8>,
    pub output_size: usize,
    pub parameters:  [u32; 16],
    pub workgroups:  UVec3,
    pub decode:      GpuBufferDecoder,
}

/// What a `GpuExecute::prepare` call resolved to dispatch with -- the shader to run and the
/// textures and parameter data to bind. Outputs are allocated by the scheduler from `output_size`
/// (or the first input's dimensions when omitted).
pub struct GpuDispatchSpec {
    pub shader:      Handle<Shader>,
    pub inputs:      Vec<Handle<Image>>,
    pub output_size: Option<UVec2>,
    pub parameters:  [u32; 16],
    pub output_port: SmolStr,
}

impl GpuDispatchSpec {
    pub fn unary(shader: Handle<Shader>, input: Handle<Image>) -> Self {
        Self {
            shader,
            inputs: vec![input],
            output_size: None,
            parameters: [0; 16],
            output_port: "output".into(),
        }
    }
}
