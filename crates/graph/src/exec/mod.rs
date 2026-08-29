//! The execution engine: running a node graph (CPU-only for now -- see `EXECUTION.md`'s "Explicitly
//! out of scope" section) and tracking/persisting the result. Phase 1 ("Creation") built the
//! types this module operates on; Phase 2 ("Implementation") is the compiler (`compile`) and
//! scheduler (`scheduler`) themselves.

mod compile;
mod error;
mod gpu;
mod images;
mod meshes;
mod plugin;
mod port_defaults;
mod record;
mod scheduler;
mod shaders;
mod state;
mod target_kind;
mod value;

pub use compile::*;
pub use error::*;
pub use plugin::*;
pub use record::*;
pub use scheduler::*;
pub use state::*;
pub use target_kind::*;
pub use value::*;
