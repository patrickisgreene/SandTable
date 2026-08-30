# System Graph

The System Graph is the main, built-in Graph Type — the one that maps to actual system execution, matching today's existing (and only) graph implementation. Implemented in `crates/system` (`snd_system`), depending on `snd_graph` (generic engine) and `snd_editor` (to register its node library and UI). Architecturally it is just the first Graph Type crate, not a special case of `snd_graph` itself (per `design/WorkspaceStructure.md`).

## Graph execution kind

System is **always `GraphExecutionKind::Execute`** — the whole graph waits for an explicit trigger, runs on demand, and can have side effects / produce execution records, matching today's behavior exactly. There is no per-node or per-subgraph mixing with `Compile`; that mode is exclusive to Shader/Geometry graphs (per `design/NodeGraph.md`). A System graph that wants a pre-computed artifact (e.g. a shader) gets it by referencing a separate Shader graph via `Value::GraphRef`, not by marking part of itself as `Compile`.

## Per-node execution: `NodeExecutionMode`

Distinct from the graph-level `GraphExecutionKind` above (naming collision resolved during this discussion — see `design/NodeGraph.md`). Individual System nodes still declare **how their own work is scheduled**, unchanged in substance from today's `NodeSpec::execution_kind()`:

```rust
enum NodeExecutionMode {
    Sync,       // runs inline on the main schedule
    Background, // runs via AsyncComputeTaskPool
    Gpu,        // dispatches GPU work
}
```

## Type system

System's concrete `Type` enum (implementing the `GraphTypeSystem` trait from `design/graph/Types.md`) carries over essentially unchanged from today's flat `Type` enum: scalars (`Bool`, numeric types), `String`, `Path`, `Vector`/`Quat`/`Transform`, and asset types (`Image`, `Font`, `Mesh`, `Shader`, `Buffer`, `Atlas`). Category groupings (`Numeric | Vector | Math | Asset`) also carry over unchanged.

### Asset ports accept multiple value sources

An asset-typed port (e.g. `Type::Asset(Shader)`, `Type::Asset(Mesh)`) can be satisfied by any of, chosen per-instance by the user:

- a **link** from another System node's output,
- **`Value::Path`** — load the asset directly from a file on disk (today's existing behavior, e.g. `load_asset.rs`),
- **`Value::GraphRef`** — reference a compiled Shader or Geometry graph elsewhere in the file, resolved to that graph's `Compile`-kind output (new, per `design/graph/Value.md`),
- **`Value::Blob`** — inline data, for small/generated assets.

This means introducing Shader/Geometry as separate Graph Types is additive for System — it gains a new way to source an asset value, without removing or changing the existing file-path-based loading path.

## Compiler / scheduler

Reuses `snd_graph_exec`'s shared compile+scheduler infrastructure unchanged (this pass split it out of what was previously `snd_graph`'s own `exec/` module, per `design/WorkspaceStructure.md`): topological sort (Kahn's algorithm) over the reachable subgraph from a trigger node, in `TargetKind::Push` (downstream) or `TargetKind::Pull` (upstream) direction, with `CyclicGraph` detection. `NodeExecutionMode::Sync` nodes run inline, `Background` via `AsyncComputeTaskPool`, `Gpu` via the GPU dispatch path — all unchanged from today's `exec/scheduler.rs` behavior (now `snd_graph_exec`'s `scheduler.rs`).

## Node library

The concrete node list (math, string, image, mesh, filesystem, console, subgraph, variable, process, utility, plus `constant`/`compute_shader`/`load_asset`) is documented in `design/system/SystemNodes.md`, not here — largely a migration of today's `crates/editor/src/nodes/` into `crates/system/src/nodes/` per `design/DirectoryStructure.md`.

## Open questions (not yet decided)

- ~~Node library changes~~ — **resolved, and clarified**: whether the node list changes is deferred to `design/system/SystemNodes.md` as before. What was actually being asked here — whether the *registered node type set* itself can change while the app is already running — is resolved separately: it can't. The node type registry (built-in nodes plus whichever extensions are present) is scanned and built once, at app startup, same timing as today. Loading an extension mid-session (per `design/app/Extensions.md`'s "no true hot-reload in v1") isn't supported — a restart is required to pick up newly available node types.
- ~~Execution record format~~ — **resolved**: since a referenced `Compile`-kind graph's compile always runs as a child of the referencing System run (via `GraphRef` resolution, `design/system/SystemExecution.md`), its execution state is stored inline, inside the overall execution record's data for the referencing node — not as a separate top-level execution record of its own.
