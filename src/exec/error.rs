use smol_str::SmolStr;

use crate::graph::types::Type;

/// Everything that can go wrong running a single node's [`CpuExecute::execute`](crate::node::CpuExecute::execute),
/// or scheduling one -- surfaced through `ExecutionState` (live UI) and folded into an
/// `execution::ExecutionRecord` (persisted history) by the scheduler.
#[derive(Debug, Clone, derive_more::Display, derive_more::Error)]
pub enum ExecutionError {
    #[display("missing input '{port}'")]
    MissingInput { port: SmolStr },
    #[display("type mismatch on '{port}': expected {expected}, got {actual}")]
    TypeMismatch {
        port:     SmolStr,
        expected: Type,
        actual:   Type,
    },
    #[display("{message}")]
    NodeFailed { message: String },
    #[display("node task panicked or was cancelled")]
    TaskFailed,
    #[display("graph contains a cycle reachable from the run target")]
    CyclicGraph,
}
