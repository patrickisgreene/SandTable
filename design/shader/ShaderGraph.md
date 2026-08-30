# Shader Graph

The Shader Graph is a built-in extension Graph Type that compiles to WESL shader code, for use as a `Type::Asset(Shader)` value (via a `GraphRef` value, per `design/graph/Value.md`) inside a System graph. Implemented in `crates/shader` (`snd_shader`), depending on `snd_graph` (node/type definitions) + `snd_graph_exec` (to actually compile) + `snd_editor` and whichever UI-tier crates (`snd_editor_controls`/`snd_editor_elements`) its own UI needs directly — architecturally the same shape as `snd_system`, just not extracted from the current codebase since it doesn't exist yet.

## Graph execution kind

Always `GraphExecutionKind::Compile` (per `design/NodeGraph.md`) — a Shader graph compiles as soon as it's ready, producing a static WESL artifact that other graphs reference as a value. It never waits for a runtime trigger the way a System graph does.

## One graph = one shader stage

A single Shader graph instance targets exactly **one** shader stage — Vertex, Fragment, or Compute — selected as a graph-level property (stored as graph metadata, per CLAUDE.md's "extra parameters for each graph to store information about that specific graph"), not as a per-node choice. A full render effect needing both a vertex and fragment stage is built from two separate Shader graph instances, referenced together (exact combination mechanism is an open question below — belongs to `design/shader/CompileShader.md`).

## Node paradigm: dual-tier — high-level and low-level, both first-class

Earlier framing of this document restricted Shader graph nodes to high-level shading expressions only, deliberately excluding low-level WESL constructs (if/loop/function-call nodes) on the reasoning that System already serves as the general-purpose, low-level programming environment. That restriction is **removed**: the Shader Graph is dual-tier. High-level, shading-oriented nodes (arithmetic, texture sampling, common shading functions like Fresnel/Noise, vector/color manipulation) remain the default, expected way most shading work gets built — but low-level constructs (raw expressions, control flow, buffer/workgroup access) are **first-class library entries throughout**, not confined to an escape-hatch node or a separate mode. A user can freely mix both tiers in the same graph: a high-level `Fresnel` node feeding into a low-level `If` node feeding into a high-level `Lerp`, for instance.

This also resolves whether Compute fits the paradigm (previously an open question below): it does, using this same dual-tier model — Compute-stage graphs get their own stage-specific low-level nodes (buffer read/write, workgroup/thread-index access, per `design/shader/ShaderNodes.md`) sitting alongside whatever high-level math/utility nodes are meaningful for compute work, rather than needing a fundamentally different paradigm from Vertex/Fragment.

The full concrete node list (both tiers) is designed in `design/shader/ShaderNodes.md`, not here.

## Type system

Shader's concrete `Type` enum (implementing `GraphTypeSystem` from `design/graph/Types.md`) mirrors WESL's own primitive types directly rather than a higher-level abstraction — e.g. `F32`, `I32`, `U32`, `Vec2/Vec3/Vec4<f32>`, `Mat3x3/Mat4x4`, `Texture2d`, `Sampler`. This minimizes translation work at compile time since a port's type maps ~1:1 to the WESL type it compiles to. Full enumeration is deferred to `design/shader/ShaderNodes.md`/`CompileShader.md` as the node set is worked out.

## Fixed per-stage outputs

Each stage has a fixed set of required outputs mirroring what a WESL entry point must produce — a Vertex-stage graph must ultimately produce a clip-space position, a Fragment-stage graph must ultimately produce a color (or colors, if multiple render targets are supported), and a Compute-stage graph writes to bound buffers/textures rather than returning a value at all. The exact output-node/port shape per stage is deferred to `design/shader/ShaderNodes.md`.

## Open questions (not yet decided)

- ~~Combining stages into one shader program~~ — **resolved**, see `design/shader/CompileShader.md`: a `ShaderProgram` node in the System graph takes per-stage `GraphRef` inputs and performs the cross-stage linking/codegen itself. A single Shader graph's own compile output is just a stage-scoped WESL function stub, not a standalone usable shader.
- ~~Passing varyings/interpolants between stages~~ — **resolved**, see `design/shader/CompileShader.md`: `ShaderProgram`'s compile step validates the fragment stage's `Varying` reads against the vertex stage's `VertexOutput`-declared varyings by name and type.
- ~~Whether Compute stage genuinely fits the shading-expression paradigm~~ — **resolved, in scope for v1**: it fits the dual-tier paradigm described above — Compute is a v1 stage, using the same mix of high-level and (now first-class) low-level nodes as Vertex/Fragment, with its own stage-specific low-level node subset (buffer read/write, workgroup/thread-index, dispatch size) on top.
- **Full concrete node list** — explicitly deferred to `design/shader/ShaderNodes.md` (REDESIGN.md's own stated task).
- **Full compile-to-WESL pipeline** — explicitly deferred to `design/shader/CompileShader.md` (REDESIGN.md's own stated task).
