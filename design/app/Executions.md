# Executions

The execution system's app-level state and storage — complementing `design/system/SystemExecution.md`'s description of the run *algorithm* with the live in-session state and the persisted record it produces. Per CLAUDE.md: "stores data about the last executions of the graph... identical to Themes just storing different data." Grounded in the real current implementation (`core/exec/src/{state.rs,record.rs}`, `core/system/src/panels/exec_panel/`).

Note, same situation as `design/app/Themes.md`: current doc comments reference an `EXECUTION.md` design document ("Phase 2," "Phase 3," section "1.4") that doesn't exist anywhere in this repo or its git history. The shapes below are reconstructed from the actual code, not that missing file.

## Live state: `ExecutionState`

A session-scoped `Resource`. During a parallel batch it contains statuses for the disjoint runtime
entities plus aggregate statuses on their visible editor cards:

```rust
struct ExecutionState {
    running: bool, // mirrors RunningState::Executing, kept in sync by the same commands
    error_count: u32,
    last_duration: Option<Duration>,
    average_duration: Option<Duration>,
    latest_log: Option<String>,
    node_status: HashMap<Entity, NodeExecStatus>, // Idle | Running | Done | Failed(ExecutionError)
    node_images: HashMap<Entity, HashMap<SmolStr, Handle<Image>>>, // never cleared between runs
    node_meshes: HashMap<Entity, HashMap<SmolStr, Handle<Mesh>>>,  // same
}
```

Keyed by `Entity` (session-local), unlike the persisted record below which has to key by `GraphNodeId` since an `Entity` doesn't survive save/reload. `node_images`/`node_meshes` deliberately persist across runs so preview nodes (`design/system/SystemNodes.md`'s `PreviewImage`/`PreviewMesh`) keep showing their last-resolved content even after the run that produced it ends.

**Verification failures never touch `ExecutionState`** — per `design/system/SystemExecution.md`/`design/app/States.md`, a failed pre-flight verification short-circuits before `RunningState::Executing` is ever entered, surfacing instead through `DialogKind::VerificationFailed`'s own carried failure list (in practice a rare fallback path now that live validation, per `design/system/SystemExecution.md`, disables the Run action before a trigger with known problems is even possible). `ExecutionState` only ever reflects a run that actually started.

## Persisted: `ExecutionRecord`

Stored in Executions Storage (a list-map database, same shape as Themes/Profiles per CLAUDE.md), one record per past run, encoded as a single blob under a fixed attribute key — deliberate, per today's own doc comment, over flattening into many prefixed keys.

```rust
struct ExecutionRecord {
    target: Option<ExecutionTarget>, // node + Push/Pull kind; None for legacy records
    status: ExecutionRunStatus,  // Running | Succeeded | Failed
    duration: Option<Duration>,
    nodes: BTreeMap<GraphNodeId, NodeExecutionResult>, // { status: Done | Failed, error: Option<String> }
    log: Vec<String>,
    referenced_compiles: BTreeMap<GraphId, CompileSummary>, // NEW
}

struct CompileSummary {
    status: ExecutionRunStatus,
    duration: Option<Duration>,
    cache_hit: bool, // reused an already-cached compiled artifact vs. actually recompiled this run
    error: Option<String>,
}
```

`referenced_compiles` is new, resolving `design/system/SystemExecution.md`'s decision that an execution record should include the Shader/Geometry compiles it relied on via `GraphRef` — keyed by `GraphId` (per `design/app/SubGraph.md`'s naming split), one entry per distinct referenced graph, `cache_hit` distinguishing "already compiled and reused" from "recompiled during this run."

## No standalone compile-history storage

Since manual/standalone graph compilation was explicitly ruled out of v1 scope (`design/app/CliArgs.md`, `design/app/States.md` — compiling only ever happens as a side effect of a System run's `GraphRef` resolution), there's no separate "Compiles" storage domain parallel to Executions. Every compile that ever happens is already captured inside whichever System `ExecutionRecord` triggered it, via `referenced_compiles` above — no duplicate infrastructure needed.

## Storage under the unified op log

Under `design/file/FileFormat.md`'s redesign, `ExecutionRecord` writes become `domain: Executions` operations in the unified append-only log, using the same shared retention-window `Purge` policy as Graph/Themes/Profiles (not Properties' near-immediate purge-eligibility) — identical migration story to `design/app/Profiles.md`/`design/app/Themes.md`.

## UI: `exec_panel`

An error-count badge, a status pill showing the latest log message and current/average runtime, and a Run button opening a popup listing every currently push/pull-targeted node. “Run All” starts those targets as independent members of one parallel batch; each target still persists its own `ExecutionRecord`. The panel ties into `RunningState::{Executing, Trace}` (`design/app/States.md`) for visibility and gating.

## CLI integration

`design/app/CliArgs.md`'s `sandtable run` subcommand writes an `ExecutionRecord` the same way a GUI-triggered run does, and derives its process exit code from `record.status`.

## Open questions (not yet decided)

- **Live progress for in-flight `GraphRef` compilation** — `ExecutionState` has no field yet reflecting "currently compiling referenced graph X" while a run is resolving its `GraphRef`s; whether the exec panel needs to show this isn't designed.
- **Per-node detail within a referenced compile's failure** — `CompileSummary` only carries a summary `error: Option<String>`, not the referenced graph's own per-node failure detail the way the top-level `nodes` map does for the System graph itself.
- **Trace view's presentation of `referenced_compiles`** — deferred to `design/app/UserInterface.md`/`design/interface/*.md`.
