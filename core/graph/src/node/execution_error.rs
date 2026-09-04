use smol_str::SmolStr;
use snd_app::NodeDiagnostic;

/// Everything that can go wrong running a single node's [`CpuExecute::execute`](crate::node::CpuExecute::execute),
/// or scheduling one -- surfaced through `ExecutionState` (live UI) and folded into an
/// `execution::ExecutionRecord` (persisted history) by the scheduler.
#[derive(Debug, Clone, derive_more::Display, derive_more::Error)]
pub enum ExecutionError {
    /// Internal scheduler signal: a referenced compile job is still advancing across frames.
    #[display("compile is pending")]
    CompilePending,
    #[display("missing input '{port}'")]
    MissingInput { port: SmolStr },
    #[display("type mismatch on '{port}': expected {expected}, got {actual}")]
    TypeMismatch {
        port:     SmolStr,
        expected: SmolStr,
        actual:   SmolStr,
    },
    #[display("{message}")]
    NodeFailed { message: String },
    #[display("{}", format_diagnostics(diagnostics))]
    Diagnostics { diagnostics: Vec<NodeDiagnostic> },
    #[display("node task panicked or was cancelled")]
    TaskFailed,
    #[display("graph contains a cycle reachable from the run target")]
    CyclicGraph,
}

fn format_diagnostics(diagnostics: &[NodeDiagnostic]) -> String {
    diagnostics
        .iter()
        .map(NodeDiagnostic::describe)
        .collect::<Vec<_>>()
        .join("; ")
}
