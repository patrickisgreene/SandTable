# Compile Shader

Describes the Shader graph compilation process end to end, per `design/shader/ShaderGraph.md`'s `GraphExecutionKind::Compile`. Two levels are involved: compiling a single stage graph (produces a WESL function stub, not standalone-usable), and the `ShaderProgram` node's cross-stage linking step (produces the actual usable shader).

## 1. Compiling a single stage graph

### Verification

Same shape as System's pre-flight pass (`design/system/SystemExecution.md`): before generating any code, walk the reachable subgraph and collect every problem at once — cycles, missing required inputs, unresolvable `GraphRef`s on any port. No code is generated if verification fails.

### Topological walk

Unlike System (which walks from an explicit trigger node), a stage graph has no trigger — its computation is fully defined by what feeds its fixed output node (`VertexOutput` or `FragmentOutput`, per `design/shader/ShaderNodes.md`). The walk is a `TargetKind::Pull` from that output node, backward through every port it (transitively) depends on, same Kahn's-algorithm topological sort `snd_graph_exec` already provides.

**Compute is the exception**: it has no single fixed output node, so its walk is a `TargetKind::Push` seeded from every `BufferWrite`/`TextureWrite` node in the graph instead of a `Pull` from one node — the same multi-target push pattern System already uses when a run has more than one push-targeted node (`design/system/SystemExecution.md`), reused here rather than invented fresh.

### Code generation

Each node type implements a codegen method (a new reflect trait alongside `CpuExecute`/`GpuExecute`, e.g. `WeslEmit`) that, given its resolved input expressions, emits WESL source contributing to the function body — typically a `let` binding plus the variable name downstream nodes reference as their input. Walking nodes in topological order and calling this per node builds up one WESL function body, ending in the fixed output node's `return`.

**Extension nodes**: for a Compile-kind graph, an extension node's Cli/Wasm backend is invoked **at compile time** (not runtime), and its output is treated as a WESL snippet to splice into the generated function — the same `ExtensionNode`/`PropertyBag` mechanism from `design/NodeGraph.md`, just with the backend's output interpreted differently depending on which `GraphExecutionKind` the owning graph uses.

### Structured regions

A side-effecting `If` owns distinct `then` and `else` Shader graphs through the shared keyed-region
contract. Their ownership, persistence, editor navigation, deletion, and deep duplication are
implemented independently of lowering. The recursive compiler pass must validate both graphs in
the parent stage context and emit them as the two bodies of one WESL `if` statement; it must not
compile or cache either region as an independent Shader-stage artifact.

`Loop` likewise owns a `body` region. Its aggregate `LoopInput` boundary supplies the zero-based
`U32` iteration index and current loop-carried values; `LoopOutput` supplies the next values. The
recursive pass must require one of each boundary, validate their cached interfaces against the
parent Loop declaration, initialize each carried value from `in.<name>`, update it after every body
execution, and publish it through `out.<name>` after the bounded loop completes.

Within each owned region, reachability is seeded from buffer/texture writes and nested structured
control nodes; a Loop body also seeds from its required `LoopOutput`. Disconnected pure
calculations are ignored, while an `If` branch with no effect targets is a valid no-op. Validation
and emission recurse at arbitrary depth, retain the parent stage restrictions, detect owned-region
graph cycles, and merge resource bindings into the enclosing stage artifact. The stage compiler's
dependency fingerprint includes every reachable owned-region revision so editing a child body
invalidates the cached parent artifact.

The parent graph treats each structured node as one ordinary Flow step with `in`/`out` ports.
Those execution-role edges participate in the same dependency ordering as Compute writes, while
emission ignores them as values. The selected branch or repeated body is fully internal to the
structured node, so no branch-specific Flow escapes an `If` and no body Flow escapes a `Loop`.

### Output

A stage graph's `GraphExecutionKind::Compile` artifact is a **WESL function stub**: source text plus its declared interface. For `VertexOutput`: `position` + any named varyings and their types. For `FragmentOutput`: its declared varying reads and the output color type. For Compute (no single output node): the set of buffer/texture bindings referenced by its `BufferRead`/`BufferWrite`/`TextureRead`/`TextureWrite` nodes (name, binding slot, element/pixel type, read/write/read-write access), plus its declared workgroup size (a graph-level property, same "stored as graph metadata" mechanism `design/shader/ShaderGraph.md` already uses for stage selection). This stub is cached keyed by the graph's revision/checksum, same caching model as `design/system/SystemExecution.md`'s `GraphRef` resolution. It is **not** yet a usable shader on its own.

## 2. `ShaderProgram` — cross-stage linking

A new System-graph node (`design/system/SystemNodes.md`) with per-stage input ports (`vertex`, `fragment`, `compute` — mutually exclusive with `vertex`/`fragment` on a given instance, see below), each holding a `GraphRef` value (`design/graph/Value.md`). Its own compile step branches on which ports are populated:

**Vertex + Fragment path** (a render `ShaderProgram`):

1. Resolves and compiles (or reuses the cached compile of) the `vertex`-referenced graph — must be a Vertex-stage Shader graph.
2. Resolves and compiles the `fragment`-referenced graph — must be a Fragment-stage Shader graph.
3. **Validates the interface match**: every `Varying` read the fragment stub declares must exist, by name and matching type, among the varyings the vertex stub's `VertexOutput` declared. A mismatch is a compile error surfaced the same way System's verification surfaces problems — collected, not fail-fast.
4. Emits one combined WESL module: a shared vertex-to-fragment IO struct (built from the validated varying list), the vertex stub's body as `vertex_main()`, the fragment stub's body as `fragment_main()`.
5. Produces a `Value::Asset(Shader)`-typed value wrapping the combined module — this is what actually gets consumed elsewhere in the System graph (e.g. by a Material-consuming node), not the individual stage `GraphRef`s directly.

**Compute path** (a `compute`-only `ShaderProgram`, resolved via this pass's decision that Compute is in scope for v1, `design/shader/ShaderGraph.md`):

1. Resolves and compiles the `compute`-referenced graph — must be a Compute-stage Shader graph.
2. No interface-match validation against another stage — Compute has nothing to link against; its own declared buffer/texture bindings (per `design/shader/CompileShader.md`'s "Output" section) are the entire interface.
3. Emits one WESL module: the compute stub's body as `compute_main()`, annotated with its declared workgroup size and its binding declarations generated directly from the stub's buffer/texture binding list — there is no shared vertex-to-fragment-style IO struct, since Compute has no analogous varying-passing concept.
4. Produces a `Value::Asset(Shader)`-typed value the same shape as the render path's output, wrapping the compute module instead — consumers dispatch it (workgroup count at dispatch time, independent of the fixed per-workgroup size baked into the module) rather than binding it into a render pipeline.

`ShaderProgram` is itself a `Sync`-mode (`NodeExecutionMode`) System node whose "execution" is this compile-and-link step — it runs within a System execution's `GraphRef` resolution (`design/system/SystemExecution.md`, step 3), cached the same way, regardless of which path it takes.

## Open questions (not yet decided)

- ~~Compute-stage handling in `ShaderProgram`~~ — **resolved**, see the new "Compute path" above.
- **`WeslEmit` trait shape** — described conceptually (per-node codegen method building a growing function body); the exact trait signature and how it threads type information through isn't nailed down. Left open intentionally — implementation-time detail, not blocking further design work (per `design/Roadmap.md`).
- ~~Error reporting format~~ — **resolved**: surfaces in the exec bar's error panel (`design/app/Executions.md`'s `exec_panel`), the same place any other node-level execution/compile failure shows up, rather than a dedicated compile-log panel.
