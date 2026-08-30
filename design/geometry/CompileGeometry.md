# Compile Geometry

Describes the Geometry graph compilation process, per `design/geometry/GeometryGraph.md`'s `GraphExecutionKind::Compile`. Unlike Shader, this is **not** text-based code generation — it's direct computation, reusing System's own execution machinery, just run once ahead-of-time instead of per-trigger.

## Verification

Same shape as System's pre-flight pass and a single stage graph's compile-time verification (`design/system/SystemExecution.md`, `design/shader/CompileShader.md`): before running anything, walk the reachable subgraph and collect every problem at once — cycles, missing required inputs, unresolvable `GraphRef`s. Nothing runs if verification fails.

## Topological walk

A Geometry graph has no trigger node — like a Shader stage graph, its computation is fully defined by what feeds its fixed `MeshOutput` node (`design/geometry/GeometryNodes.md`). The walk is a `TargetKind::Pull` from `MeshOutput`, backward through every dependency, same topological sort `snd_graph_exec` provides.

## Execution (not codegen)

Nodes in the topologically-sorted subgraph are **actually run**, once, in order — reusing exactly the same `CpuExecute`/`GpuExecute` reflect traits and `NodeExecutionMode::{Sync, Background, Gpu}` dispatch (`design/system/SystemGraph.md`) that System uses for its own on-demand execution. There is no intermediate representation or generated source: a `Sphere` node's `CpuExecute` directly computes vertex/index data; a `Boolean` node's `CpuExecute` directly computes the resulting mesh from its two mesh inputs; and so on, exactly like a System node's `CpuExecute` computes its output value directly.

**Extension nodes**: invoked at compile time (per `design/NodeGraph.md`'s Cli/Wasm backend, same as Shader), but here the backend's output is treated as **mesh data to merge in** — e.g. raw vertex/index/attribute buffers the extension computed externally — rather than a code snippet, since Geometry compilation has no code-generation step to splice into.

## Internal geometry primitives flow through the same execution

Per `design/geometry/GeometryGraph.md`, intermediate values on the way to `MeshOutput` can be Points/Curves/Volumes/Meshes, not just Mesh — this doesn't change the execution model above, it just means a given node's `CpuExecute`/`GpuExecute` output value can be any of those primitive types, consumed by whichever downstream node expects it, exactly as any other typed port value flows through System's execution.

## Output

The compiled artifact is the concrete **Mesh** data itself (vertex/index buffers + attribute channels) produced by `MeshOutput`'s resolved input — not generated source, not an intermediate format. It's cached keyed by the graph's revision/checksum, same caching model as `design/system/SystemExecution.md`'s `GraphRef` resolution, and consumed as a `Value::Asset(Mesh)` wherever it's referenced.

## Open questions (not yet decided)

- ~~GPU-heavy geometry nodes~~ — **resolved, needed**: `NodeExecutionMode::Gpu` is needed for v1, specifically for nodes working over very large images or meshes where CPU execution wouldn't be practical (e.g. a GPU-based subdivision or displacement node reading a high-resolution texture). A GPU-computed node's output is read back to host memory as part of that node's own execution step before being handed to the next node in the topological order — no special-casing in the compile walk itself, same as `NodeExecutionMode::Gpu` nodes already work in System (`design/system/SystemGraph.md`).
- ~~Determinism / caching granularity~~ — **resolved**: the whole graph compiles as a single unit — one cache entry, keyed by the graph's overall revision/checksum (per "Output" above), not per-node/per-value caching. A single-node edit invalidates and recompiles the whole graph on next reference, same granularity as Shader's stage-graph compile. Finer-grained incremental recompilation is explicitly not pursued for v1.
