# Shader Graph

The Shader Graph is a built-in extension Graph Type that compiles to WESL shader code, for use as a `Type::Asset(Shader)` value (via a `GraphRef` value, per `design/graph/Value.md`) inside a System graph. Implemented in `extensions/shader` (`snd_shader`), depending on `snd_graph` (node/type definitions) + `snd_graph_exec` (to actually compile) + `snd_editor` and whichever UI-tier crates (`snd_editor_controls`/`snd_editor_elements`) its own UI needs directly — architecturally the same shape as `snd_system`, just not extracted from the current codebase since it doesn't exist yet.

## Graph execution kind

Always `GraphExecutionKind::Compile` (per `design/NodeGraph.md`) — a Shader graph compiles as soon as it's ready, producing a static WESL artifact that other graphs reference as a value. It never waits for a runtime trigger the way a System graph does.

## One graph = one shader stage

A single Shader graph instance targets exactly **one** shader stage — Vertex, Fragment, or Compute — selected as a graph-level property (stored as graph metadata, per CLAUDE.md's "extra parameters for each graph to store information about that specific graph"), not as a per-node choice. In a System graph, each `ShaderGraph` bridge node owns one such child graph and opens it through the same navigation used by `Subgraph`; separate stage outputs connect to `ShaderProgram`. The stage remains editable after creation, with incompatible child nodes reported by Shader verification rather than removed.

## Node paradigm: dual-tier — high-level and low-level, both first-class

Earlier framing of this document restricted Shader graph nodes to high-level shading expressions only, deliberately excluding low-level WESL constructs (if/loop/function-call nodes) on the reasoning that System already serves as the general-purpose, low-level programming environment. That restriction is **removed**: the Shader Graph is dual-tier. High-level, shading-oriented nodes (arithmetic, texture sampling, common shading functions like Fresnel/Noise, vector/color manipulation) remain the default, expected way most shading work gets built — but low-level constructs (raw expressions, control flow, buffer/workgroup access) are **first-class library entries throughout**, not confined to an escape-hatch node or a separate mode. A user can freely mix both tiers in the same graph: a high-level `Fresnel` node feeding into a low-level `If` node feeding into a high-level `Lerp`, for instance.

This also resolves whether Compute fits the paradigm (previously an open question below): it does, using this same dual-tier model — Compute-stage graphs get their own stage-specific low-level nodes (buffer read/write, workgroup/thread-index access, per `design/shader/ShaderNodes.md`) sitting alongside whatever high-level math/utility nodes are meaningful for compute work, rather than needing a fundamentally different paradigm from Vertex/Fragment.

The full concrete node list (both tiers) is designed in `design/shader/ShaderNodes.md`, not here.

## Type system

Shader's concrete `Type` enum (implementing `GraphTypeSystem` from `design/graph/Types.md`) mirrors WESL types directly rather than introducing a higher-level abstraction. V1 includes `Bool`, `I32`, `U32`, and `F32`; two-, three-, and four-component vectors of each scalar; every two- through four-column/row `F32` matrix; sampled, depth, and storage texture dimensions; ordinary and comparison samplers; and buffers. Texture format/access and buffer element declarations are node properties rather than port-link identity.

Only scalar and vector types support inline literals. Numeric scalar and same-width vector conversions require an explicit conversion node; bool, matrix, and resource types do not convert. An internal `Flow` type orders side-effecting control-flow and compute-write nodes but never becomes a WESL value. V1 intentionally excludes `F16`, multisampled textures, pointers, atomics, and abstract numeric types until a concrete node requires them. This minimizes translation work at compile time while keeping the initial type surface bounded.

## Fixed per-stage outputs

Each stage has a fixed set of required outputs mirroring what a WESL entry point must produce — a Vertex-stage graph must ultimately produce a clip-space position, a Fragment-stage graph must ultimately produce a color (or colors, if multiple render targets are supported), and a Compute-stage graph writes to bound buffers/textures rather than returning a value at all. The exact output-node/port shape per stage is deferred to `design/shader/ShaderNodes.md`.

## Open questions (not yet decided)

- ~~Combining stages into one shader program~~ — **resolved**, see `design/shader/CompileShader.md`: a `ShaderProgram` node in the System graph takes per-stage `GraphRef` inputs and performs the cross-stage linking/codegen itself. A single Shader graph's own compile output is just a stage-scoped WESL function stub, not a standalone usable shader.
- ~~Passing varyings/interpolants between stages~~ — **resolved**, see `design/shader/CompileShader.md`: `ShaderProgram`'s compile step validates the fragment stage's `Varying` reads against the vertex stage's `VertexOutput`-declared varyings by name and type.
- ~~Whether Compute stage genuinely fits the shading-expression paradigm~~ — **resolved, in scope for v1**: it fits the dual-tier paradigm described above — Compute is a v1 stage, using the same mix of high-level and (now first-class) low-level nodes as Vertex/Fragment, with its own stage-specific low-level node subset (buffer read/write, workgroup/thread-index, dispatch size) on top.
- **Full concrete node list** — explicitly deferred to `design/shader/ShaderNodes.md` (REDESIGN.md's own stated task).
- **Full compile-to-WESL pipeline** — explicitly deferred to `design/shader/CompileShader.md` (REDESIGN.md's own stated task).
