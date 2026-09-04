//! Runtime-loadable SandTable extensions.

mod backend;
mod manifest;
mod protocol;
mod registry;

pub use backend::*;
pub use manifest::*;
pub use protocol::*;
pub use registry::*;

pub const SANDTABLE_API_VERSION: u32 = 1;
pub const MAX_PROTOCOL_BYTES: usize = 8 * 1024 * 1024;
